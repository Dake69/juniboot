using System.Runtime.CompilerServices;
using System.Text.Json;
using HarmonyLib;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using StardewModdingAPI;
using StardewValley;
using StardewValley.TerrainFeatures;
using xTile;
using xTile.Display;
using xTile.Layers;
using XPoint = xTile.Dimensions.Location;
using XRectangle = xTile.Dimensions.Rectangle;

namespace Juniboot.Control;

internal static class SeamlessWorld
{
    private const int TileSize = 64;

    private readonly record struct Endpoint(string Map, int Direction, int Edge, int Anchor);
    // Keep this wire representation identical to the Rust SDK.
    private sealed record Definition(string From, int Direction, int FromEdge, int FromAnchor,
        string To, int ToEdge, int ToAnchor, int Radius);

    private readonly record struct Join(Endpoint Here, Endpoint There, int Radius)
    {
        internal bool Horizontal => Here.Direction is 1 or 3;
        internal bool Positive => Here.Direction is 1 or 2;
        internal Point Offset => Horizontal
            ? new((Here.Edge - There.Edge) * TileSize, (Here.Anchor - There.Anchor) * TileSize)
            : new((Here.Anchor - There.Anchor) * TileSize, (Here.Edge - There.Edge) * TileSize);
        internal int Normal(Point point) => Horizontal ? point.X : point.Y;
        internal int Tangent(Point point) => Horizontal ? point.Y : point.X;
        internal bool Matches(Warp warp) => !warp.npcOnly.Value && warp.TargetName == There.Map
            && Normal(new(warp.X, warp.Y)) == (Positive ? Here.Edge : Here.Edge - 1)
            && Math.Abs(Tangent(new(warp.X, warp.Y)) - Here.Anchor) <= Radius;
    }

    private readonly record struct Scene(GameLocation Current, GameLocation Neighbor, Join Join)
    {
        internal SeamTerrain.Transition Transition
        {
            get
            {
                var here = new SeamTerrain.Side(Current.Map, Join.Here.Edge, Join.Here.Anchor);
                var there = new SeamTerrain.Side(Neighbor.Map, Join.There.Edge, Join.There.Anchor);
                return Join.Positive ? new(here, there, Join.Horizontal) : new(there, here, Join.Horizontal);
            }
        }
    }
    private sealed record Crossing(Scene Scene, Vector2 Player, XRectangle Camera);
    private static readonly ConditionalWeakTable<Map, LoadedMap> loaded = new();
    private sealed class LoadedMap { internal string? Season; }

    private static NativeMod? owner;
    private static ILookup<string, Join>? joins;
    private static bool installed, skippedFade;
    private static Crossing? crossing;
    private static readonly Scene?[] routesBySide = new Scene?[4];
    private static readonly Scene?[] candidateRoutes = new Scene?[4];
    private static readonly List<Scene> visibleRoutes = new(4);
    private static GameLocation? routeLocation, drawingLocation;
    private static Func<Game1, bool> finishWarp = null!;
    private static SpriteBatch? previewBatch;
    private static readonly RasterizerState previewClip = new() { ScissorTestEnable = true, CullMode = CullMode.None };
    private readonly record struct VergePlant(int Normal, int Tangent, bool Tall, bool Flip);
    private static readonly Dictionary<SeamTerrain.Transition, VergePlant[]> verges = new();

    internal static NativeReply Set(NativeMod mod, string? definition)
    {
        if (owner is { Listening: true } && owner != mod)
            return NativeReply.Unavailable;
        if (definition == null)
        {
            owner = null;
            joins = null;
            routeLocation = null;
            Array.Clear(routesBySide);
            verges.Clear();
            SeamTerrain.Clear();
            return NativeReply.Ok;
        }

        var routes = JsonSerializer.Deserialize<Definition[]>(definition);
        if (routes == null || routes.Length is 0 or > 128 || routes.Any(route => route == null
            || string.IsNullOrWhiteSpace(route.From) || string.IsNullOrWhiteSpace(route.To) || route.From == route.To
            || route.Direction is < 0 or > 3 || route.Radius is < 0 or > 16
            || new[] { route.FromEdge, route.ToEdge, route.FromAnchor, route.ToAnchor }.Any(p => p is < 0 or > 1024)))
            return NativeReply.BadArgument;

        if (!installed)
            Install();
        SeamTerrain.Clear();
        routeLocation = null;
        Array.Clear(routesBySide);
        verges.Clear();
        joins = routes.SelectMany(route =>
        {
            var start = new Endpoint(route.From, route.Direction, route.FromEdge, route.FromAnchor);
            var end = new Endpoint(route.To, (route.Direction + 2) % 4, route.ToEdge, route.ToAnchor);
            return new[] { new Join(start, end, route.Radius), new Join(end, start, route.Radius) };
        }).ToLookup(route => route.Here.Map, StringComparer.Ordinal);
        owner = mod;
        PrepareStartingArea();
        return NativeReply.Ok;
    }

    private static void PrepareStartingArea()
    {
        if (Game1.mapDisplayDevice is not TiledDisplay display || Game1.currentLocation is not { } current)
            return;
        SeamTerrain.BeginFrame(Game1.currentSeason);
        var upcoming = new HashSet<GameLocation> { current };
        foreach (Join join in joins![current.NameOrUniqueName])
        {
            if (Resolve(current, join) is { } scene)
                upcoming.Add(scene.Neighbor);
        }
        // The bus stop's two exits may enter the frame simultaneously at small zoom
        // levels. Bake both overlaps before gameplay so neither one stalls a walk.
        if (Game1.getLocationFromName("BusStop") is { } busStop)
            upcoming.Add(busStop);
        foreach (var location in upcoming)
        foreach (Join join in joins[location.NameOrUniqueName])
        {
            if (Resolve(location, join) is not { } scene)
                continue;
            PrepareMap(scene.Current);
            PrepareMap(scene.Neighbor);
            SeamTerrain.GetGround(display, scene.Transition);
        }
    }

    private static void PrepareMap(GameLocation location)
    {
        if (location.Map is not { } map)
            return;
        var entry = loaded.GetOrCreateValue(map);
        string season = Game1.GetSeasonForLocation(location).ToString();
        if (entry.Season == season)
            return;
        location.updateSeasonalTileSheets(map);
        map.LoadTileSheets(Game1.mapDisplayDevice);
        entry.Season = season;
    }

    private static void Install()
    {
        var harmony = new Harmony("juniboot.seamless-world");
        var game = typeof(Game1);
        var complete = AccessTools.DeclaredMethod(game, "onFadeToBlackComplete", Type.EmptyTypes)
            ?? throw new MissingMethodException(game.FullName, "onFadeToBlackComplete");
        finishWarp = AccessTools.MethodDelegate<Func<Game1, bool>>(complete);
        Patch(typeof(Farmer), nameof(Farmer.warpFarmer), new[] { typeof(Warp), typeof(int) },
            nameof(BeforeWalk), finalizer: nameof(AfterWalk));
        Patch(game, nameof(Game1.fadeScreenToBlack), Type.EmptyTypes, nameof(BeforeFade));
        Patch(game, nameof(Game1.UpdateViewPort), new[] { typeof(bool), typeof(Point) },
            nameof(FollowAcrossEdges));
        Patch(game, nameof(Game1.DrawWorld), new[] { typeof(GameTime), typeof(RenderTarget2D) },
            nameof(BeforeWorld), finalizer: nameof(AfterWorld));
        Patch(game, "isOutdoorMapSmallerThanViewport", Type.EmptyTypes, nameof(SkipEdgeMask));
        Patch(typeof(GameLocation), nameof(GameLocation.draw), new[] { typeof(SpriteBatch) }, nameof(DrawNeighborObjects));
        Patch(typeof(GameLocation), nameof(GameLocation.drawWater), new[] { typeof(SpriteBatch) }, nameof(DrawNeighborWater));
        Patch(typeof(GameLocation), nameof(GameLocation.drawFloorDecorations), new[] { typeof(SpriteBatch) }, nameof(DrawNeighborFloor));
        Patch(typeof(Layer), nameof(Layer.Draw), new[] {
            typeof(IDisplayDevice), typeof(XRectangle), typeof(XPoint), typeof(bool), typeof(int), typeof(float)
        }, nameof(DrawJoinedLayer));
        installed = true;

        void Patch(Type type, string method, Type[] args, string? prefix = null, string? postfix = null, string? finalizer = null)
        {
            var target = AccessTools.DeclaredMethod(type, method, args) ?? throw new MissingMethodException(type.FullName, method);
            harmony.Patch(target, Hook(prefix), Hook(postfix), finalizer: Hook(finalizer));
        }
        static HarmonyMethod? Hook(string? name) => name == null ? null : new(typeof(SeamlessWorld), name);
    }

    private static bool Active => owner is { Listening: true } && joins != null
        && Context.IsWorldReady && !Game1.IsMultiplayer && !Game1.eventUp && !Game1.newDay
        && !Game1.viewportFreeze && !Game1.IsFakedBlackScreen() && !Game1.game1.takingMapScreenshot
        && Game1.farmEvent == null && !Game1.killScreen
        && !Game1.globalFade && !Game1.fadeToBlack && !Game1.fadeIn && Game1.currentMinigame == null;

    private static Scene? Resolve(GameLocation current, Join join)
    {
        if (!current.IsOutdoors || !Game1.isLocationAccessible(join.There.Map)
            || Game1.getLocationFromName(join.There.Map) is not { IsOutdoors: true } neighbor
            || Game1.weatherIcon == 1 && (Game1.whereIsTodaysFest == current.Name || Game1.whereIsTodaysFest == neighbor.Name))
            return null;
        if (!HasExit(current, join) || !HasExit(neighbor, new Join(join.There, join.Here, join.Radius)))
            return null;
        return new(current, neighbor, join);

        static bool HasExit(GameLocation location, Join route)
        {
            foreach (var warp in location.warps)
            {
                if (route.Matches(warp))
                    return true;
            }
            return false;
        }
    }

    private static bool SelectRoutes(GameLocation current, Point pixel)
    {
        if (!ReferenceEquals(routeLocation, current))
        {
            Array.Clear(routesBySide);
            routeLocation = current;
        }
        bool valid = false;
        Span<int> best = stackalloc int[4];
        best.Fill(int.MaxValue);
        Array.Clear(candidateRoutes);
        foreach (Join join in joins![current.NameOrUniqueName])
        {
            int side = join.Here.Direction;
            int score = Math.Abs(join.Tangent(pixel) - (join.Here.Anchor * TileSize + TileSize / 2));
            if (routesBySide[side]?.Join == join)
                score -= TileSize;
            if (score < best[side] && Resolve(current, join) is { } scene)
            {
                best[side] = score;
                candidateRoutes[side] = scene;
                valid = true;
            }
        }
        Array.Copy(candidateRoutes, routesBySide, routesBySide.Length);
        return valid;
    }

    private static void BeforeWalk(Farmer __instance, Warp w, int warp_collide_direction, out Crossing? __state)
    {
        __state = null;
        if (!Active || crossing != null || w == null || !ReferenceEquals(__instance, Game1.player)
            || Game1.dialogueUp || Game1.player.isRidingHorse() || warp_collide_direction < 0
            || Game1.currentLocation is not { IsOutdoors: true } current)
            return;
        foreach (Join join in joins![current.NameOrUniqueName])
        {
            if (join.Here.Direction != warp_collide_direction || !join.Matches(w) || Resolve(current, join) is not { } scene)
                continue;
            __state = crossing = new(scene, Game1.player.Position, Game1.viewport);
            skippedFade = false;
            return;
        }
    }

    private static bool BeforeFade()
    {
        if (crossing == null || !Game1.isWarping
            || !ReferenceEquals(Game1.locationRequest?.Location, crossing.Scene.Neighbor))
            return true;
        skippedFade = true;
        return false;
    }

    private static void AfterWalk(Crossing? __state, Exception? __exception)
    {
        if (__state == null)
            return;
        crossing = null;
        if (!skippedFade || __exception != null)
            return;
        skippedFade = false;
        Game1.nonWarpFade = false;
        if (!finishWarp(Game1.game1) || !ReferenceEquals(Game1.currentLocation, __state.Scene.Neighbor))
            return;

        Join join = __state.Scene.Join;
        Point offset = join.Offset;
        var player = Game1.player;
        Vector2 stock = player.Position;
        Vector2 position = __state.Player - offset.ToVector2();
        var box = player.GetBoundingBox();
        box.Offset((int)(position.X - stock.X), (int)(position.Y - stock.Y));
        int edge = join.There.Edge * TileSize;
        int shiftX = 0, shiftY = 0;
        if (join.Horizontal)
            shiftX = join.Positive ? Math.Max(0, edge + 2 - box.Left) : Math.Min(0, edge - 2 - box.Right);
        else
            shiftY = join.Positive ? Math.Max(0, edge + 2 - box.Top) : Math.Min(0, edge - 2 - box.Bottom);

        box.Offset(shiftX, shiftY);
        if (!Game1.currentLocation.isCollidingPosition(box, Game1.viewport, isFarmer: true, 0, glider: false, player))
            player.Position = position + new Vector2(shiftX, shiftY);

        Game1.viewport.X = __state.Camera.X - offset.X;
        Game1.viewport.Y = __state.Camera.Y - offset.Y;
        Game1.viewportPositionLerp = Game1.currentViewportTarget = new(Game1.viewport.X, Game1.viewport.Y);
        Game1.previousViewportPosition = Game1.viewportPositionLerp;
        Game1.forceSnapOnNextViewportUpdate = false;
    }

    private static bool FollowAcrossEdges(bool overrideFreeze, Point centerPoint)
    {
        if (!Active || Game1.currentLocation is not { IsOutdoors: true } current
            || !SelectRoutes(current, Game1.player.StandingPixel))
            return true;
        var map = current.Map;
        var viewport = Game1.viewport;
        int left = routesBySide[3] is { } west ? west.Join.Here.Edge * TileSize - viewport.Width / 2 : 0;
        int top = routesBySide[0] is { } north ? north.Join.Here.Edge * TileSize - viewport.Height / 2 : 0;
        int right = routesBySide[1] is { } east ? east.Join.Here.Edge * TileSize + viewport.Width / 2 : map.DisplayWidth;
        int bottom = routesBySide[2] is { } south ? south.Join.Here.Edge * TileSize + viewport.Height / 2 : map.DisplayHeight;
        foreach (var route in routesBySide)
        {
            if (route is not { } scene)
                continue;
            Point offset = scene.Join.Offset;
            if (scene.Join.Horizontal)
            {
                top = Math.Min(top, offset.Y);
                bottom = Math.Max(bottom, offset.Y + scene.Neighbor.Map.DisplayHeight);
            }
            else
            {
                left = Math.Min(left, offset.X);
                right = Math.Max(right, offset.X + scene.Neighbor.Map.DisplayWidth);
            }
        }
        Vector2 previous = new(viewport.X, viewport.Y);
        Vector2 target = new(Place(centerPoint.X, viewport.Width, left, right), Place(centerPoint.Y, viewport.Height, top, bottom));
        Vector2 position = Game1.viewportPositionLerp;
        if (overrideFreeze || Game1.forceSnapOnNextViewportUpdate)
            position = target;
        else
        {
            // Both the interpolation state and the target stay in location coordinates.
            // A different visible exit never moves the camera to a different anchor.
            position.X = Step(position.X, target.X);
            position.Y = Step(position.Y, target.Y);
        }
        Game1.previousViewportPosition = previous;
        Game1.currentViewportTarget = target;
        Game1.viewportPositionLerp = position;
        Game1.viewport.X = (int)position.X;
        Game1.viewport.Y = (int)position.Y;
        Game1.forceSnapOnNextViewportUpdate = false;
        return false;

        static int Place(int center, int size, int min, int max) => max - min < size
            ? (min + max - size) / 2 : Math.Clamp(center - size / 2, min, max - size);
        static float Step(float current, float target) => current + Math.Clamp((target - current) * 0.30f, -12f, 12f);
    }

    private static void BeforeWorld()
    {
        drawingLocation = null;
        visibleRoutes.Clear();
        if (!Active || Game1.currentLocation is not { IsOutdoors: true } current
            || !SelectRoutes(current, Game1.player.StandingPixel))
            return;
        foreach (var route in routesBySide)
        {
            if (route is not { } scene)
                continue;
            var join = scene.Join;
            int edge = join.Here.Edge * TileSize;
            int start = join.Horizontal ? Game1.viewport.X : Game1.viewport.Y;
            int size = join.Horizontal ? Game1.viewport.Width : Game1.viewport.Height;
            int distance = join.Positive ? edge - start - size : start - edge;
            if (distance > SeamTerrain.Width * TileSize || scene.Neighbor.Map == null)
                continue;
            PrepareMap(scene.Neighbor);
            visibleRoutes.Add(scene);
        }
        SeamTerrain.BeginFrame(Game1.currentSeason);
        drawingLocation = current;
    }

    private static void AfterWorld()
    {
        drawingLocation = null;
        visibleRoutes.Clear();
    }

    private static bool SkipEdgeMask(ref bool __result)
    {
        if (drawingLocation == null)
            return true;
        __result = false;
        return false;
    }

    private static void DrawNeighborObjects(GameLocation __instance, SpriteBatch b)
    {
        DrawNeighbor(__instance, b, SpriteSortMode.FrontToBack, 96, static (location, batch) => location.draw(batch));
        if (!ReferenceEquals(__instance, drawingLocation))
            return;
        foreach (var scene in visibleRoutes)
            DrawVerges(scene, b);
    }

    private static void DrawVerges(Scene scene, SpriteBatch b)
    {
        if (Game1.mapDisplayDevice is not TiledDisplay tiled)
            return;
        var join = scene.Join;
        var transition = scene.Transition;
        var texture = Bush.texture.Value;
        var season = Game1.GetSeasonForLocation(scene.Current);
        int frame = (int)season * 64;
        var source = new Rectangle(frame % texture.Width, frame / texture.Width * 48, 32, 48);
        if (!verges.TryGetValue(transition, out var plants))
        {
            var sampled = new List<VergePlant>();
            int clearance = Math.Max(3, join.Radius + 1);
            for (int side = -1; side <= 1; side += 2)
            {
                for (int distance = clearance; distance < 30;)
                {
                    int tangent = distance * side;
                    uint variation = unchecked((uint)(tangent * 137 + transition.Low.Anchor * 29) * 2654435761u);
                    int normal = (int)((variation >> 26) % 5) - 2;
                    if (SeamTerrain.CanDressVerge(tiled, transition, normal, tangent))
                        sampled.Add(new(normal, tangent, (variation & 16) != 0, (variation & 32) != 0));
                    distance += 2 + (int)(variation % 3);
                }
            }
            verges.Add(transition, plants = sampled.ToArray());
        }
        foreach (var plant in plants)
        {
            int n = (join.Here.Edge + plant.Normal) * TileSize;
            int t = (join.Here.Anchor + plant.Tangent) * TileSize;
            var world = join.Horizontal ? new Vector2(n, t) : new Vector2(t, n);
            var position = Game1.GlobalToLocal(Game1.viewport, world);
            if (position.X < -192 || position.Y < -192 || position.X > Game1.viewport.Width + 192
                || position.Y > Game1.viewport.Height + 192)
                continue;
            var brush = source;
            if (plant.Tall)
            {
                brush = season switch
                {
                    Season.Fall => new(48, 128, 48, 48),
                    Season.Winter => new(0, 176, 48, 48),
                    _ => new(0, 128, 48, 48),
                };
            }
            b.Draw(texture, position, brush, Color.White, 0f, new Vector2(0, 32),
                4f, plant.Flip ? SpriteEffects.FlipHorizontally : SpriteEffects.None, (world.Y + 50) / 10000f);
        }
    }

    private static void DrawNeighborWater(GameLocation __instance, SpriteBatch b)
        => DrawNeighbor(__instance, b, SpriteSortMode.Deferred, 0, (location, batch) =>
        {
            int animation = location.waterAnimationIndex;
            float position = location.waterPosition;
            bool flip = location.waterTileFlip;
            location.waterAnimationIndex = __instance.waterAnimationIndex;
            location.waterPosition = __instance.waterPosition;
            location.waterTileFlip = __instance.waterTileFlip;
            try { location.drawWater(batch); }
            finally
            {
                location.waterAnimationIndex = animation;
                location.waterPosition = position;
                location.waterTileFlip = flip;
            }
        });

    private static void DrawNeighborFloor(GameLocation __instance, SpriteBatch b)
        => DrawNeighbor(__instance, b, SpriteSortMode.FrontToBack, 0, static (location, batch) => location.drawFloorDecorations(batch));

    private static void DrawNeighbor(GameLocation current, SpriteBatch batch, SpriteSortMode sort, int bleed,
        Action<GameLocation, SpriteBatch> draw)
    {
        if (!ReferenceEquals(current, drawingLocation))
            return;
        foreach (var scene in visibleRoutes)
            DrawNeighborScene(scene, batch, sort, bleed, draw);
    }

    private static void DrawNeighborScene(Scene scene, SpriteBatch batch, SpriteSortMode sort, int bleed,
        Action<GameLocation, SpriteBatch> draw)
    {
        if (scene.Neighbor.currentEvent != null)
            return;
        var viewport = Game1.viewport;
        var graphics = batch.GraphicsDevice;
        var bounds = graphics.Viewport.Bounds;
        Join join = scene.Join;
        int edge = join.Here.Edge * TileSize;
        int x = join.Horizontal ? Math.Clamp(edge - viewport.X, 0, bounds.Width) : 0;
        int y = join.Horizontal ? 0 : Math.Clamp(edge - viewport.Y, 0, bounds.Height);
        if (join.Horizontal && (join.Positive ? x == bounds.Width : x == 0)
            || !join.Horizontal && (join.Positive ? y == bounds.Height : y == 0))
            return;

        Rectangle clip = bounds;
        if (join.Horizontal)
        {
            if (join.Positive) clip.X += Math.Max(0, x - bleed);
            clip.Width = join.Positive ? bounds.Right - clip.X : Math.Min(bounds.Width, x + bleed);
        }
        else
        {
            if (join.Positive) clip.Y += Math.Max(0, y - bleed);
            clip.Height = join.Positive ? bounds.Bottom - clip.Y : Math.Min(bounds.Height, y + bleed);
        }
        // Perpendicular neighbors share the corners. Horizontal routes own the overlap so
        // a second actor or a second animated water surface never draws over the first.
        if (!join.Horizontal)
        {
            foreach (var neighbor in visibleRoutes)
            {
                if (!neighbor.Join.Horizontal)
                    continue;
                int boundary = neighbor.Join.Here.Edge * TileSize - viewport.X + bounds.X;
                if (neighbor.Join.Positive)
                    clip.Width = Math.Min(clip.Width, boundary - clip.X);
                else if (boundary > clip.X)
                {
                    clip.Width -= boundary - clip.X;
                    clip.X = boundary;
                }
            }
            if (clip.Width <= 0)
                return;
        }
        if (previewBatch?.GraphicsDevice != graphics || previewBatch.IsDisposed)
        {
            previewBatch?.Dispose();
            previewBatch = new SpriteBatch(graphics);
        }
        Rectangle originalClip = graphics.ScissorRectangle;
        RasterizerState originalRasterizer = graphics.RasterizerState;
        Viewport originalViewport = graphics.Viewport;
        Point offset = join.Offset;
        Game1.viewport.X -= offset.X;
        Game1.viewport.Y -= offset.Y;
        graphics.ScissorRectangle = clip;
        try
        {
            previewBatch.Begin(sort, BlendState.AlphaBlend, SamplerState.PointClamp, rasterizerState: previewClip);
            try { draw(scene.Neighbor, previewBatch); }
            finally { previewBatch.End(); }
        }
        finally
        {
            graphics.RasterizerState = originalRasterizer;
            if (!graphics.Viewport.Equals(originalViewport))
                graphics.Viewport = originalViewport;
            graphics.ScissorRectangle = originalClip;
            Game1.viewport = viewport;
        }
    }

    private readonly record struct LayerRoute(Scene Scene, Point Offset, Layer? Neighbor,
        SeamTerrain.Strip? Ground, SeamTerrain.Outline? Outline);
    private static readonly List<LayerRoute> layerRoutes = new(4);

    private static bool DrawJoinedLayer(Layer __instance, IDisplayDevice displayDevice, XRectangle mapViewport,
        XPoint displayOffset, bool wrapAround, int pixelZoom, float sort_offset)
    {
        if (drawingLocation == null || visibleRoutes.Count == 0 || wrapAround || pixelZoom != 4
            || !ReferenceEquals(drawingLocation.Map.GetLayer(__instance.Id), __instance))
            return true;
        string id = __instance.Id;
        bool ground = id == "Back";
        bool scenery = id.StartsWith("Front", StringComparison.Ordinal) || id.StartsWith("AlwaysFront", StringComparison.Ordinal)
            || id.StartsWith("Buildings", StringComparison.Ordinal);
        var tiled = displayDevice as TiledDisplay;
        layerRoutes.Clear();
        foreach (var scene in visibleRoutes)
        {
            var transition = scene.Transition;
            layerRoutes.Add(new(scene, new Point(scene.Join.Offset.X / TileSize, scene.Join.Offset.Y / TileSize),
                scene.Neighbor.Map.GetLayer(id), ground && tiled != null ? SeamTerrain.GetGround(tiled, transition) : null,
                !ground && tiled != null ? SeamTerrain.GetOutline(tiled, transition) : null));
        }

        int startX = FloorTile(mapViewport.X), endX = FloorTile(mapViewport.X + mapViewport.Width - 1);
        int startY = FloorTile(mapViewport.Y), endY = FloorTile(mapViewport.Y + mapViewport.Height - 1);
        for (int y = startY; y <= endY; y++)
        for (int x = startX; x <= endX; x++)
        {
            var cell = new Point(x, y);
            var screen = new XPoint(x * TileSize - mapViewport.X + displayOffset.X,
                y * TileSize - mapViewport.Y + displayOffset.Y);
            int selected = ClosestRoute(cell);
            var route = layerRoutes[selected];
            var join = route.Scene.Join;
            int normal = join.Normal(cell) - join.Here.Edge;
            int tangent = join.Tangent(cell) - join.Here.Anchor;
            int across = join.Positive ? normal : -normal - 1;
            if (tiled != null && route.Ground?.DrawTile(tiled, join.Horizontal, normal, tangent, screen) == true)
                continue;

            Point there = cell - route.Offset;
            if (ground && tiled != null)
            {
                var land = across >= 0 ? route.Neighbor : __instance;
                Point local = across >= 0 ? there : cell;
                if (land != null && SeamTerrain.DrawOutskirts(tiled, land, local, screen))
                    continue;
            }
            var neighborTile = route.Neighbor == null ? null : Sample(route.Neighbor, there.X, there.Y, ground);
            var currentTile = Sample(__instance, x, y, ground);
            float depth = sort_offset < 0 ? 0f : Math.Clamp(((y + 1) * TileSize + sort_offset) / 10000f, 0f, 1f);
            if (route.Outline is not { } outline)
            {
                var tile = across >= 0 ? neighborTile : currentTile;
                if (ground)
                    tile ??= across >= 0 ? currentTile : neighborTile;
                if (tile != null) displayDevice.DrawTile(tile, screen, depth);
                continue;
            }

            bool neighborOwns = join.Positive == (normal >= outline.At(tangent));
            if (currentTile != null && outline.Keeps(__instance, x, y, !neighborOwns))
                DrawDetail(__instance, currentTile, cell, cell, neighbor: false);
            if (neighborTile != null && outline.Keeps(route.Neighbor!, there.X, there.Y, neighborOwns))
                DrawDetail(route.Neighbor!, neighborTile, there, cell, neighbor: true);

            void DrawDetail(Layer layer, xTile.Tiles.Tile tile, Point local, Point world, bool neighbor)
            {
                if (tiled != null && scenery && Math.Abs(tangent) > join.Radius)
                {
                    int direction = neighbor ? (join.Here.Direction + 2) % 4 : join.Here.Direction;
                    Point walk = direction switch { 0 => new(0, -1), 1 => new(1, 0), 2 => new(0, 1), _ => new(-1, 0) };
                    Point next = world + walk;
                    Point nextLocal = local + walk;
                    int n = join.Normal(next) - join.Here.Edge, t = join.Tangent(next) - join.Here.Anchor;
                    bool preferred = neighbor == (join.Positive == (n >= outline.At(t)));
                    bool continues = outline.Keeps(layer, nextLocal.X, nextLocal.Y, preferred)
                        && Sample(layer, nextLocal.X, nextLocal.Y, ground: false) != null;
                    if (Math.Abs(across) <= SeamTerrain.Width && !continues && !outline.HasExtension(id, n, t)
                        && SeamTerrain.DrawSceneryEdge(tiled, tile, direction, screen, depth))
                        return;
                    int outer = local.X == 0 && x > startX ? 3 : local.X == layer.LayerWidth - 1 && x < endX ? 1
                        : local.Y == 0 && y > startY ? 0 : local.Y == layer.LayerHeight - 1 && y < endY ? 2 : -1;
                    if (outer >= 0 && outer != direction && SeamTerrain.DrawSceneryEdge(tiled, tile, outer, screen, depth))
                        return;
                }
                displayDevice.DrawTile(tile, screen, depth);
            }
        }

        foreach (var route in layerRoutes)
        {
            if (route.Outline is not { } outline || !outline.Extensions.TryGetValue(id, out var extensions))
                continue;
            Join join = route.Scene.Join;
            foreach (var piece in extensions)
            {
                int n = join.Here.Edge + piece.Normal;
                int t = join.Here.Anchor + piece.Tangent;
                int x = join.Horizontal ? n : t;
                int y = join.Horizontal ? t : n;
                if (x < startX || x > endX || y < startY || y > endY
                    || !ReferenceEquals(layerRoutes[ClosestRoute(new(x, y))].Scene.Neighbor, route.Scene.Neighbor))
                    continue;
                float depth = sort_offset < 0 ? 0f : Math.Clamp(((y + 1) * TileSize + sort_offset) / 10000f, 0f, 1f);
                displayDevice.DrawTile(piece.Tile, new(x * TileSize - mapViewport.X + displayOffset.X,
                    y * TileSize - mapViewport.Y + displayOffset.Y), depth);
            }
        }
        layerRoutes.Clear();
        return false;
    }

    private static int ClosestRoute(Point cell)
    {
        int selected = 0, best = int.MinValue;
        for (int i = 0; i < layerRoutes.Count; i++)
        {
            var join = layerRoutes[i].Scene.Join;
            int normal = join.Normal(cell) - join.Here.Edge;
            int depth = join.Positive ? normal : -normal - 1;
            // Match object clipping in the small corner shared by two neighbors.
            if (depth >= 0 && join.Horizontal)
                depth += 2048;
            if (depth > best)
            {
                selected = i;
                best = depth;
            }
        }
        return selected;
    }

    private static xTile.Tiles.Tile? Sample(Layer layer, int x, int y, bool ground)
    {
        bool outside = x < 0 || x >= layer.LayerWidth || y < 0 || y >= layer.LayerHeight;
        if (!outside)
            return layer.Tiles[x, y];
        if (!ground)
            return null;
        // Beyond an exposed corner keep the area's soil, not a reflected copy of its cliffs.
        int innerX = Math.Min(2, (layer.LayerWidth - 1) / 2);
        int innerY = Math.Min(2, (layer.LayerHeight - 1) / 2);
        return layer.Tiles[Math.Clamp(x, innerX, layer.LayerWidth - innerX - 1),
            Math.Clamp(y, innerY, layer.LayerHeight - innerY - 1)];
    }

    internal static int FloorTile(int pixel) => pixel >= 0 ? pixel / TileSize : (pixel - TileSize + 1) / TileSize;

}
