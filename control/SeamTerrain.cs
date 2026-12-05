using System.Runtime.CompilerServices;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using xTile;
using xTile.Display;
using xTile.Layers;
using xTile.Tiles;
using XPoint = xTile.Dimensions.Location;

namespace Juniboot.Control;

internal static class SeamTerrain
{
    internal const int Width = 6;
    private const int SceneryReach = 3;
    private const int SourceTile = 16;
    private const int GameTile = 64;

    internal readonly record struct Side(Map Map, int Edge, int Anchor);
    internal readonly record struct Transition(Side Low, Side High, bool Horizontal);
    internal sealed record Strip(Texture2D Texture, int TangentStart)
    {
        internal bool DrawTile(TiledDisplay device, bool horizontal, int n, int t, XPoint screen)
        {
            int x = (horizontal ? n + Width : t - TangentStart) * SourceTile;
            int y = (horizontal ? t - TangentStart : n + Width) * SourceTile;
            if (x < 0 || y < 0 || x + SourceTile > Texture.Width || y + SourceTile > Texture.Height)
                return false;
            device.SpriteBatchAlpha.Draw(Texture, new Rectangle(screen.X, screen.Y, GameTile, GameTile),
                new Rectangle(x, y, SourceTile, SourceTile), device.ModulationColour);
            return true;
        }
    }
    internal sealed record Outline(int Start, int[] Cuts)
    {
        internal readonly Dictionary<(Layer Layer, int X, int Y), bool> Scenery = new();
        internal readonly Dictionary<string, List<Decoration>> Extensions = new(StringComparer.Ordinal);
        internal int At(int tangent) => (uint)(tangent - Start) < Cuts.Length ? Cuts[tangent - Start] : 0;
        internal bool Keeps(Layer layer, int x, int y, bool defaultValue)
            => Scenery.TryGetValue((layer, x, y), out bool keep) ? keep : defaultValue;

        internal bool HasExtension(string layer, int normal, int tangent)
        {
            if (!Extensions.TryGetValue(layer, out var pieces))
                return false;
            foreach (var piece in pieces)
            {
                if (piece.Normal == normal && piece.Tangent == tangent)
                    return true;
            }
            return false;
        }
    }
    internal readonly record struct Decoration(int Normal, int Tangent, Tile Tile);
    private sealed record Sheet(Color[] Pixels, int Width);
    private readonly record struct EdgeKey(Texture2D Texture, int X, int Y, int Direction);
    private static readonly Dictionary<Transition, Strip?> strips = new();
    private static readonly Dictionary<Transition, Outline> outlines = new();
    private static readonly ConditionalWeakTable<Texture2D, Sheet> sheets = new();
    private static readonly Dictionary<EdgeKey, Texture2D?> edgeTiles = new();
    private static string? season;

    internal static void Clear()
    {
        foreach (var strip in strips.Values)
            strip?.Texture.Dispose();
        strips.Clear();
        outlines.Clear();
        foreach (var texture in edgeTiles.Values)
            texture?.Dispose();
        edgeTiles.Clear();
    }

    internal static void BeginFrame(string currentSeason)
    {
        if (season != currentSeason || strips.Count > 64 || outlines.Count > 64)
        {
            Clear();
            season = currentSeason;
        }
    }

    internal static Strip? GetGround(TiledDisplay device, Transition transition)
    {
        if (!strips.TryGetValue(transition, out var strip))
        {
            strip = BuildGround(device, transition);
            strips.Add(transition, strip);
        }
        return strip;
    }

    internal static bool DrawOutskirts(TiledDisplay device, Layer layer, Point cell, XPoint screen)
    {
        if (cell.X >= 0 && cell.X < layer.LayerWidth && cell.Y >= 0 && cell.Y < layer.LayerHeight)
            return false;
        int x = ReflectedCoordinate(cell.X, layer.LayerWidth, out bool flipX);
        int y = ReflectedCoordinate(cell.Y, layer.LayerHeight, out bool flipY);
        if (layer.Tiles[x, y] is not { } tile)
            return false;
        var image = tile.TileSheet.GetTileImageBounds(tile.TileIndex);
        var texture = device.GetTileTexture(tile.TileSheet);
        var flip = (flipX ? SpriteEffects.FlipHorizontally : SpriteEffects.None)
            | (flipY ? SpriteEffects.FlipVertically : SpriteEffects.None);
        device.SpriteBatchAlpha.Draw(texture, new Rectangle(screen.X, screen.Y, GameTile, GameTile),
            new Rectangle(image.X, image.Y, image.Width, image.Height), device.ModulationColour,
            0f, Vector2.Zero, flip, 0f);
        return true;
    }

    internal static bool DrawSceneryEdge(TiledDisplay device, Tile tile, int direction, XPoint screen, float depth)
    {
        if (tile is not StaticTile || tile.Properties.ContainsKey("Action")
            || tile.Properties.ContainsKey("@Rotation") || tile.Properties.ContainsKey("@Flip"))
            return false;
        var image = tile.TileSheet.GetTileImageBounds(tile.TileIndex);
        var source = device.GetTileTexture(tile.TileSheet);
        var key = new EdgeKey(source, image.X, image.Y, direction);
        if (!edgeTiles.TryGetValue(key, out var fade))
        {
            if (edgeTiles.Count >= 512)
                return false;
            fade = MakeSceneryEdge(device, tile, direction);
            edgeTiles.Add(key, fade);
        }
        if (fade == null)
            return false;
        device.SpriteBatchAlpha.Draw(fade, new Rectangle(screen.X, screen.Y, GameTile, GameTile), null,
            device.ModulationColour, 0f, Vector2.Zero, SpriteEffects.None, depth);
        return true;
    }

    internal static bool CanDressVerge(TiledDisplay device, Transition transition, int n, int t)
    {
        var low = transition.Low.Map.GetLayer("Back");
        var high = transition.High.Map.GetLayer("Back");
        Color first = Approach(device, low, transition.Low, transition.Horizontal, n, t).PixelAt(7, 7);
        Color second = Approach(device, high, transition.High, transition.Horizontal, n, t).PixelAt(7, 7);
        return LooksLikeSoil(first) && LooksLikeSoil(second)
            && (IsVegetation(first) || IsVegetation(second));

        static bool LooksLikeSoil(Color c) => c.A >= 128 && c.B < Math.Max(c.R, c.G) + 10;
        static bool IsVegetation(Color c) => c.G >= c.R + 12 && c.G >= c.B + 12;
    }

    private static Texture2D? MakeSceneryEdge(TiledDisplay device, Tile tile, int direction)
    {
        var sample = Read(device, tile);
        int edgeCoverage = 0;
        for (int i = 0; i < SourceTile; i++)
        {
            var edge = direction switch { 0 => new Point(i, 0), 1 => new(15, i), 2 => new(i, 15), _ => new(0, i) };
            if (Pixel(sample, edge.X, edge.Y).A >= 128)
                edgeCoverage++;
        }
        if (edgeCoverage < 4)
            return null;
        var pixels = new Color[SourceTile * SourceTile];
        for (int y = 0; y < SourceTile; y++)
        for (int x = 0; x < SourceTile; x++)
        {
            int along = direction is 1 or 3 ? y : x;
            int distance = direction switch { 0 => y, 1 => 15 - x, 2 => 15 - y, _ => x };
            float scallop = 1.8f * MathF.Sin(along * 0.41f) + 1.3f * MathF.Sin(along * 1.07f);
            float coverage = MathHelper.SmoothStep(0f, 1f, (distance + scallop - 1f) / 8f);
            pixels[y * SourceTile + x] = Pixel(sample, x, y) * coverage;
        }
        var texture = new Texture2D(device.SpriteBatchAlpha.GraphicsDevice, SourceTile, SourceTile);
        texture.SetData(pixels);
        return texture;
    }

    private static Strip? BuildGround(TiledDisplay device, Transition transition)
    {
        var low = transition.Low.Map.GetLayer("Back");
        var high = transition.High.Map.GetLayer("Back");
        if (low == null && high == null)
            return null;
        bool horizontal = transition.Horizontal;
        int tangent = Math.Min(-transition.Low.Anchor, -transition.High.Anchor) - 16;
        int end = Math.Max(TangentSize(low, horizontal) - transition.Low.Anchor,
            TangentSize(high, horizontal) - transition.High.Anchor) + 16;
        int columns = horizontal ? Width * 2 : end - tangent;
        int rows = horizontal ? end - tangent : Width * 2;
        if (columns > 256 || rows > 256)
            return null;

        int stride = columns * SourceTile;
        var pixels = new Color[stride * rows * SourceTile];
        var outline = GetOutline(device, transition);
        var lowGround = GroundColors(device, low, transition.Low, horizontal, false, tangent, end);
        var highGround = GroundColors(device, high, transition.High, horizontal, true, tangent, end);
        var borders = new float[(end - tangent) * SourceTile];
        for (int i = 0; i < borders.Length; i++)
        {
            int position = tangent * SourceTile + i;
            float tile = (position - SourceTile / 2f) / SourceTile;
            int first = (int)MathF.Floor(tile);
            float edge = MathHelper.SmoothStep(outline.At(first), outline.At(first + 1), tile - first) * SourceTile;
            float verge = MathHelper.SmoothStep(0f, 1f, (Math.Abs(position) - 30f) / 50f);
            edge += (8f + verge * 11f) * MathF.Sin(position * 0.071f)
                + (4f + verge * 7f) * MathF.Sin(position * 0.17f)
                + 2f * MathF.Sin(position * 0.43f);
            borders[i] = edge;
        }
        for (int row = 0; row < rows; row++)
        for (int column = 0; column < columns; column++)
        {
            int n = (horizontal ? column : row) - Width;
            int t = (horizontal ? row : column) + tangent;
            var first = Approach(device, low, transition.Low, horizontal, n, t);
            var second = Approach(device, high, transition.High, horizontal, n, t);
            for (int y = 0; y < SourceTile; y++)
            for (int x = 0; x < SourceTile; x++)
            {
                int normalPixel = n * SourceTile + (horizontal ? x : y);
                int tangentPixel = t * SourceTile + (horizontal ? y : x);
                Color left = first.PixelAt(x, y);
                Color right = second.PixelAt(x, y);
                int along = tangentPixel - tangent * SourceTile;
                float cut = borders[(t - tangent) * SourceTile + (horizontal ? y : x)];
                if (left.A == 0) left = GroundPixel(lowGround, along, normalPixel, tangentPixel);
                if (right.A == 0) right = GroundPixel(highGround, along, normalPixel, tangentPixel);
                // Reflected river tiles must never paint a rectangular pool across a dry bank.
                // Keep the receiver's terrain in those pixels while preserving connected water.
                if (first.NormalReflected && IsWater(left) && right.A != 0 && !IsWater(right))
                    left = right;
                if (second.NormalReflected && IsWater(right) && left.A != 0 && !IsWater(left))
                    right = left;
                pixels[(row * SourceTile + y) * stride + column * SourceTile + x]
                    = MixGround(left, right, normalPixel, tangentPixel, cut);
            }
        }
        ShapeGroundEdges(pixels, stride, rows * SourceTile);
        var texture = new Texture2D(device.SpriteBatchAlpha.GraphicsDevice, stride, rows * SourceTile);
        texture.SetData(pixels);
        return new(texture, tangent);
    }

    private static void ShapeGroundEdges(Color[] colors, int width, int height)
    {
        // Stock maps paint large tile-aligned blocks under their trees. Preserve
        // their lighting and texture, but break up the straight edge of the block.
        Smooth(vertical: true);
        Smooth(vertical: false);

        void Smooth(bool vertical)
        {
            int across = vertical ? width : height;
            int along = vertical ? height : width;
            int stride = vertical ? 1 : width;
            for (int edge = SourceTile; edge < across; edge += SourceTile)
            for (int row = 3; row < along - 3; row++)
            {
                int center = Index(edge, row);
                var before = colors[center - stride * 3];
                var after = colors[center + stride * 2];
                int material = MaterialChange(before, after);
                if (material == 0)
                    continue;
                int aligned = 0;
                for (int nearby = -3; nearby <= 3; nearby++)
                {
                    if (nearby == 0)
                        continue;
                    int here = Index(edge, row + nearby);
                    var a = colors[here - stride * 3];
                    var b = colors[here + stride * 2];
                    if (MaterialChange(a, b) == material)
                        aligned++;
                }
                if (aligned < 4)
                    continue;
                if (Math.Abs(material) == 2)
                {
                    // This is a painted grass/sand edge, where changing the silhouette
                    // looks better than blending the two colours into translucent mud.
                    int move = (int)MathF.Round(3f * MathF.Sin(row * 0.21f) + 2f * MathF.Sin(row * 0.47f));
                    for (int offset = 0; offset < Math.Abs(move); offset++)
                    {
                        int target = move > 0 ? offset : -offset - 1;
                        int donor = move > 0 ? -offset - 1 : offset;
                        var a = colors[center + target * stride];
                        var b = colors[center + donor * stride];
                        if (MaterialChange(a, b) != 0)
                            colors[center + target * stride] = b;
                    }
                    continue;
                }
                for (int offset = -5; offset <= 4; offset++)
                {
                    int index = center + offset * stride;
                    var original = colors[index];
                    if (SoilKind(original) != 1)
                        continue;
                    float weight = (1f - Math.Abs(offset + 0.5f) / 5f) * 0.48f;
                    var ink = offset < 0 ? after : before;
                    colors[index] = Color.Lerp(original, ink, weight);
                }
            }

            int Index(int edge, int row) => vertical ? row * width + edge : edge * width + row;
        }

        static int SoilKind(Color color)
        {
            if (color.A < 128) return 0;
            if (color.G >= color.R + 14 && color.G >= color.B + 14) return 1;
            return color.R >= color.G + 8 && color.G >= color.B + 15 ? 2 : 0;
        }

        static int MaterialChange(Color before, Color after)
        {
            int a = SoilKind(before), b = SoilKind(after);
            if (a == 0 || b == 0)
                return 0;
            if (a != b)
                return 2 * Math.Sign(b - a);
            return a == 1 && Math.Abs(after.G - before.G) >= 14 ? Math.Sign(after.G - before.G) : 0;
        }
    }

    private static bool IsWater(Color color) => color.B > color.R + 18 && color.B >= color.G + 8;

    private readonly record struct GroundTap((Sheet? Sheet, int X, int Y) Tile,
        bool FlipX, bool FlipY, bool NormalReflected)
    {
        internal Color PixelAt(int x, int y)
            => Pixel(Tile, FlipX ? SourceTile - 1 - x : x, FlipY ? SourceTile - 1 - y : y);
    }

    private static GroundTap Approach(TiledDisplay device, Layer? layer, Side side, bool horizontal, int n, int t)
    {
        if (layer == null)
            return default;
        // Continue the actual edge pixels into the overlap. Reflect the texels as well
        // as tile coordinates so the sample remains continuous at the original bounds.
        int x = horizontal ? side.Edge + n : side.Anchor + t;
        int y = horizontal ? side.Anchor + t : side.Edge + n;
        x = ReflectedCoordinate(x, layer.LayerWidth, out bool flipX);
        y = ReflectedCoordinate(y, layer.LayerHeight, out bool flipY);
        return new(Read(device, layer.Tiles[x, y]), flipX, flipY, horizontal ? flipX : flipY);
    }

    private static int ReflectedCoordinate(int value, int length, out bool flipped)
    {
        int period = length * 2;
        int position = value % period;
        if (position < 0) position += period;
        flipped = position >= length;
        return flipped ? period - position - 1 : position;
    }

    private static Color[] GroundColors(TiledDisplay device, Layer? layer, Side side,
        bool horizontal, bool positive, int start, int end)
    {
        var colors = new Color[end - start + 2];
        if (layer == null)
            return colors;
        for (int i = 0; i < colors.Length; i++)
        {
            int along = start + i - 1;
            int red = 0, green = 0, blue = 0, count = 0;
            // Transparent and off-map cells get the local soil color, without repeating
            // the painted map edges, fences, or stripes from an adjacent row.
            for (int depth = 1; depth <= 4; depth++)
            {
                var sample = Read(device, Sample(layer, side, horizontal, positive ? depth - 1 : -depth, along, ground: true));
                for (int y = 2; y < SourceTile; y += 4)
                for (int x = 2; x < SourceTile; x += 4)
                {
                    var pixel = Pixel(sample, x, y);
                    if (pixel.A < 250)
                        continue;
                    red += pixel.R;
                    green += pixel.G;
                    blue += pixel.B;
                    count++;
                }
            }
            if (count > 0) colors[i] = new Color(red / count, green / count, blue / count);
        }
        return colors;
    }

    private static Color GroundPixel(Color[] palette, int along, int n, int t)
    {
        int index = along / SourceTile + 1;
        Color center = palette[index], before = palette[index - 1], after = palette[index + 1];
        if (center.A == 0)
            center = before.A != 0 ? before : after;
        if (center.A == 0)
            return center;
        if (before.A == 0) before = center;
        if (after.A == 0) after = center;
        float distance = (along % SourceTile + 0.5f) / SourceTile;
        Color shade = Color.Lerp(Color.Lerp(before, center, 0.6f), Color.Lerp(center, after, 0.6f), distance);
        int variation = (int)(Noise(n >> 1, t >> 1) * 13f) - 6;
        return new Color(Math.Clamp(shade.R + variation, 0, 255),
            Math.Clamp(shade.G + variation, 0, 255), Math.Clamp(shade.B + variation, 0, 255));
    }

    internal static Outline GetOutline(TiledDisplay device, Transition transition)
    {
        if (outlines.TryGetValue(transition, out var cached))
            return cached;

        const int radius = SceneryReach;
        const int choices = radius * 2 + 1;
        bool horizontal = transition.Horizontal;
        string[] names = { "Buildings", "Front", "AlwaysFront" };
        var low = names.Select(transition.Low.Map.GetLayer).ToArray();
        var high = names.Select(transition.High.Map.GetLayer).ToArray();
        int start = Math.Min(-transition.Low.Anchor, -transition.High.Anchor);
        var lowGround = transition.Low.Map.GetLayer("Back");
        var highGround = transition.High.Map.GetLayer("Back");
        int end = Math.Max(TangentSize(lowGround, horizontal) - transition.Low.Anchor,
            TangentSize(highGround, horizontal) - transition.High.Anchor);
        var parents = new sbyte[end - start, choices];
        var previous = new int[choices];
        var current = new int[choices];
        for (int t = start; t < end; t++)
        {
            for (int index = 0; index < choices; index++)
            {
                int cut = index - radius;
                int cost = Math.Abs(cut) * 2;
                // Keep the crossing centered on the legal path. Farther away, favor open space.
                if (Math.Abs(t) <= 1)
                    cost += Math.Abs(cut) * 8;
                for (int layer = 0; layer < names.Length; layer++)
                {
                    var a = Read(device, Sample(low[layer], transition.Low, horizontal, cut - 1, t, ground: false));
                    var b = Read(device, Sample(low[layer], transition.Low, horizontal, cut, t, ground: false));
                    var c = Read(device, Sample(high[layer], transition.High, horizontal, cut - 1, t, ground: false));
                    var d = Read(device, Sample(high[layer], transition.High, horizontal, cut, t, ground: false));
                    bool clipsLow = lowGround != null && transition.Low.Edge + cut >= NormalSize(lowGround, horizontal);
                    bool clipsHigh = highGround != null && transition.High.Edge + cut <= 0;
                    for (int p = 0; p < SourceTile; p++)
                    {
                        Color lowKept = Pixel(a, horizontal ? 15 : p, horizontal ? p : 15);
                        Color lowLost = Pixel(b, horizontal ? 0 : p, horizontal ? p : 0);
                        Color highLost = Pixel(c, horizontal ? 15 : p, horizontal ? p : 15);
                        Color highKept = Pixel(d, horizontal ? 0 : p, horizontal ? p : 0);
                        if (lowKept.A > 128 && (lowLost.A > 128 || clipsLow)) cost += 5;
                        if (highKept.A > 128 && (highLost.A > 128 || clipsHigh)) cost += 5;
                        if ((lowKept.A > 128) != (highKept.A > 128)) cost++;
                        else if (lowKept.A > 128 && ColorDistance(lowKept, highKept) > 85) cost += 2;
                    }
                }
                int parent = index;
                int best = previous[index];
                for (int candidate = Math.Max(0, index - 1); candidate <= Math.Min(choices - 1, index + 1); candidate++)
                {
                    int score = previous[candidate] + Math.Abs(candidate - index) * 9;
                    if (score < best)
                    {
                        best = score;
                        parent = candidate;
                    }
                }
                current[index] = best + cost;
                parents[t - start, index] = (sbyte)parent;
            }
            (previous, current) = (current, previous);
        }
        int selected = Array.IndexOf(previous, previous.Min());
        var cuts = new int[parents.GetLength(0)];
        for (int i = cuts.Length - 1; i >= 0; i--)
        {
            cuts[i] = selected - radius;
            selected = parents[i, selected];
        }
        var result = new Outline(start, cuts);
        var lowScenery = KeepSceneryTogether(result, transition.Low, horizontal, positive: false);
        var highScenery = KeepSceneryTogether(result, transition.High, horizontal, positive: true);
        CompleteCanopies(result, lowScenery, highScenery, transition.Low, horizontal, false);
        CompleteCanopies(result, highScenery, lowScenery, transition.High, horizontal, true);
        RestoreFarmCanopy(result, transition);
        outlines.Add(transition, result);
        return result;
    }

    private static void RestoreFarmCanopy(Outline outline, Transition transition)
    {
        // The standard farm stores only the western part of this tree. The bus stop
        // uses the same canopy in full, but splits it across its upper layers.
        if (!transition.Horizontal || transition.Low.Edge != 80 || transition.Low.Anchor != 17
            || transition.High.Edge != 10 || transition.High.Anchor != 23
            || transition.Low.Map.GetLayer("Front") is not { LayerWidth: 80, LayerHeight: > 24 } farm
            || transition.High.Map.GetLayer("AlwaysFront") is not { LayerWidth: > 11, LayerHeight: > 26 } donor
            || farm.Tiles[79, 19]?.TileIndex != 43 || donor.Tiles[9, 22]?.TileIndex != 44)
            return;
        if (!outline.Extensions.TryGetValue("Front", out var extensions))
            outline.Extensions.Add("Front", extensions = new());
        for (int row = 21; row <= 26; row++)
        for (int column = 9; column <= 11; column++)
        {
            if (donor.Tiles[column, row] is { } tile)
                extensions.Add(new(column - 9, row - 20, tile));
        }
    }

    private readonly record struct Piece(Layer Layer, int X, int Y, Tile Tile);

    private static List<Piece[]> KeepSceneryTogether(Outline outline, Side side, bool horizontal, bool positive)
    {
        var canopies = new List<Piece[]>();
        var layers = side.Map.Layers.Where(layer => layer.Id.StartsWith("Front", StringComparison.Ordinal)
            || layer.Id.StartsWith("AlwaysFront", StringComparison.Ordinal) || layer.Id == "Buildings").ToArray();
        var pieces = new Dictionary<Point, List<Piece>>();
        foreach (Layer layer in layers)
        {
            int start = Math.Max(0, side.Edge - Width - 3);
            int end = Math.Min(NormalSize(layer, horizontal), side.Edge + Width + 3);
            for (int n = start; n < end; n++)
            for (int t = 0; t < TangentSize(layer, horizontal); t++)
            {
                var cell = horizontal ? new Point(n, t) : new Point(t, n);
                if (layer.Tiles[cell.X, cell.Y] is not StaticTile tile)
                    continue;
                if (!pieces.TryGetValue(cell, out var matches))
                    pieces.Add(cell, matches = new());
                matches.Add(new(layer, cell.X, cell.Y, tile));
            }
        }

        Point[] directions = { new(1, 0), new(-1, 0), new(0, 1), new(0, -1) };
        var visited = new HashSet<Piece>();
        var group = new List<Piece>();
        foreach (var matches in pieces.Values)
        foreach (var seed in matches)
        {
            if (!visited.Add(seed))
                continue;
            group.Clear();
            group.Add(seed);
            for (int index = 0; index < group.Count; index++)
            {
                var point = group[index];
                var from = point.Tile.TileSheet.GetTileImageBounds(point.Tile.TileIndex);
                foreach (var direction in directions)
                {
                    if (!pieces.TryGetValue(new Point(point.X, point.Y) + direction, out var neighbors))
                        continue;
                    foreach (var neighbor in neighbors)
                    {
                        if (!ReferenceEquals(point.Tile.TileSheet, neighbor.Tile.TileSheet))
                            continue;
                        var to = neighbor.Tile.TileSheet.GetTileImageBounds(neighbor.Tile.TileIndex);
                        if (to.X - from.X == direction.X * SourceTile && to.Y - from.Y == direction.Y * SourceTile
                            && visited.Add(neighbor))
                            group.Add(neighbor);
                    }
                }
            }

            if (group.Count is < 4 or > 64 || !group.Any(piece => piece.Layer.Id != "Buildings"))
                continue;
            if (group.Count >= 8 && group.All(piece => piece.Layer.Id.StartsWith("Front", StringComparison.Ordinal)
                || piece.Layer.Id.StartsWith("AlwaysFront", StringComparison.Ordinal)))
                canopies.Add(group.ToArray());
            int kept = 0, bottom = group.Max(piece => piece.Y);
            int rootsKept = 0, roots = 0;
            bool fits = true;
            foreach (var piece in group)
            {
                int normal = (horizontal ? piece.X : piece.Y) - side.Edge;
                int tangent = (horizontal ? piece.Y : piece.X) - side.Anchor;
                bool keep = positive == (normal >= outline.At(tangent));
                if (keep) kept++;
                if (piece.Y == bottom)
                {
                    roots++;
                    if (keep) rootsKept++;
                }
                fits &= positive ? normal >= -SceneryReach : normal < SceneryReach;
            }
            if (kept == 0 || kept == group.Count)
                continue;
            // Keep a canopy with its trunk, even if its leaves extend across the join.
            bool show = fits && (rootsKept * 2 > roots || rootsKept * 2 == roots && kept * 2 >= group.Count);
            foreach (var piece in group)
            {
                // Preserve interactive or collision-bearing tiles if the rest of the scenery moves away.
                if (show || piece.Layer.Id != "Buildings")
                    outline.Scenery[(piece.Layer, piece.X, piece.Y)] = show;
            }
        }
        return canopies;
    }

    private static void CompleteCanopies(Outline outline, List<Piece[]> targets, List<Piece[]> donors,
        Side side, bool horizontal, bool positive)
    {
        foreach (var target in targets)
        {
            Piece origin = target[0];
            // Only fill pieces missing from a stock map edge. A fence or house
            // can span several tiles too, so require a matching complete canopy.
            if (!target.Any(piece => horizontal
                    ? piece.X == (positive ? 0 : piece.Layer.LayerWidth - 1)
                    : piece.Y == (positive ? 0 : piece.Layer.LayerHeight - 1)))
                continue;
            string sheet = SheetName(origin.Tile);
            if (!sheet.Contains("outdoors", StringComparison.OrdinalIgnoreCase))
                continue;
            var indices = target.Select(piece => piece.Tile.TileIndex).ToHashSet();
            var donor = donors.Where(group => group.Length > target.Length && SheetName(group[0].Tile) == sheet
                    && group.Count(piece => indices.Contains(piece.Tile.TileIndex)) * 4 >= indices.Count * 3)
                .OrderBy(group => group.Length).FirstOrDefault();
            if (donor == null)
                continue;
            var start = origin.Tile.TileSheet.GetTileImageBounds(origin.Tile.TileIndex);
            var missing = new List<Decoration>();
            foreach (var piece in donor)
            {
                if (indices.Contains(piece.Tile.TileIndex))
                    continue;
                var cell = piece.Tile.TileSheet.GetTileImageBounds(piece.Tile.TileIndex);
                int x = origin.X + (cell.X - start.X) / SourceTile;
                int y = origin.Y + (cell.Y - start.Y) / SourceTile;
                int normal = (horizontal ? x : y) - side.Edge;
                int tangent = (horizontal ? y : x) - side.Anchor;
                int raw = horizontal ? x : y;
                bool outside = raw < 0 || raw >= NormalSize(origin.Layer, horizontal);
                if (outside && Math.Abs(normal) <= SceneryReach && Math.Abs(tangent) >= 2)
                    missing.Add(new(normal, tangent, piece.Tile));
            }
            if (missing.Count == 0)
                continue;
            if (!outline.Extensions.TryGetValue(origin.Layer.Id, out var adornments))
                outline.Extensions.Add(origin.Layer.Id, adornments = new());
            adornments.AddRange(missing);
            foreach (var piece in target)
                outline.Scenery[(piece.Layer, piece.X, piece.Y)] = true;
        }

        static string SheetName(Tile tile) => Path.GetFileNameWithoutExtension(tile.TileSheet.ImageSource.Replace('\\', '/'));
    }

    private static int TangentSize(Layer? layer, bool horizontal) => layer == null ? 0
        : horizontal ? layer.LayerHeight : layer.LayerWidth;

    private static int NormalSize(Layer layer, bool horizontal) => horizontal ? layer.LayerWidth : layer.LayerHeight;

    private static Tile? Sample(Layer? layer, Side side, bool horizontal, int n, int t, bool ground)
    {
        if (layer == null)
            return null;
        int along = side.Anchor + t;
        int span = TangentSize(layer, horizontal);
        int normal = side.Edge + n;
        if (ground)
            along = Reflect(along, span);
        int x = horizontal ? normal : along;
        int y = horizontal ? along : normal;
        return x >= 0 && x < layer.LayerWidth && y >= 0 && y < layer.LayerHeight ? layer.Tiles[x, y] : null;
    }

    private static int Reflect(int index, int size)
    {
        if (index >= 0 && index < size)
            return index;
        return index < 0 ? Math.Min(size - 1, (-index - 1) % 3) : Math.Max(0, size - 1 - (index - size) % 3);
    }

    private static (Sheet? Sheet, int X, int Y) Read(TiledDisplay device, Tile? tile)
    {
        if (tile == null)
            return default;
        var bounds = tile.TileSheet.GetTileImageBounds(tile.TileIndex);
        var texture = device.GetTileTexture(tile.TileSheet);
        if (texture.IsDisposed || bounds.Width != SourceTile || bounds.Height != SourceTile
            || bounds.X < 0 || bounds.Y < 0 || bounds.X + SourceTile > texture.Width || bounds.Y + SourceTile > texture.Height)
            return default;
        return (sheets.GetValue(texture, image =>
        {
            var pixels = new Color[image.Width * image.Height];
            image.GetData(pixels);
            return new(pixels, image.Width);
        }), bounds.X, bounds.Y);
    }

    private static Color Pixel((Sheet? Sheet, int X, int Y) sample, int x, int y) => sample.Sheet == null ? Color.Transparent
        : sample.Sheet.Pixels[(sample.Y + y) * sample.Sheet.Width + sample.X + x];

    private static Color MixGround(Color a, Color b, int n, int t, float cut)
    {
        if (a.A == 0) return b;
        if (b.A == 0) return a;
        float edge = MathHelper.SmoothStep(cut, 0, Math.Clamp(Math.Abs(n) / (float)(Width * SourceTile), 0f, 1f));
        float noise = (Noise(t, n) - 0.5f) * 0.12f;
        float mix = MathHelper.SmoothStep(0f, 1f, 0.5f + (n - edge) / 40f + noise);
        return Color.Lerp(a, b, mix);
    }

    private static int ColorDistance(Color a, Color b) => Math.Abs(a.R - b.R) + Math.Abs(a.G - b.G) + Math.Abs(a.B - b.B);

    private static float Noise(int x, int y)
    {
        uint hash = unchecked((uint)(x * 374761393 + y * 668265263));
        hash = (hash ^ (hash >> 13)) * 1274126177u;
        return (hash >> 24) / 255f;
    }
}
