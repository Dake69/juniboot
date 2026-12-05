using System.Diagnostics;
using System.Globalization;
using HarmonyLib;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using StardewValley;
using XRectangle = xTile.Dimensions.Rectangle;

namespace Juniboot.Control;

internal static class HighRefresh
{
    private static readonly TimeSpan RenderStep = TimeSpan.FromTicks(TimeSpan.TicksPerSecond / 120);
    private static readonly GameTime simulationTime = new();
    private static NativeMod? owner;
    private static GameRunner? runner;
    private static TimeSpan originalStep;
    private static bool installed, extraFrame;
    private static long sampleStart;
    private static int updates, draws, measuredUpdates, measuredDraws;
    private static Vector2 previousPlayer, currentPlayer, drawingOffset;
    private static Point previousCamera, currentCamera;
    private static GameLocation? sampledLocation;
    private static bool canInterpolate, drawing;

    internal static NativeReply Set(NativeMod mod, bool enabled)
    {
        if (owner != null && !ReferenceEquals(owner, mod))
            return NativeReply.Unavailable;
        if (enabled == (owner != null))
            return NativeReply.Ok;
        if (GameRunner.instance is not { IsFixedTimeStep: true } host || Game1.graphics?.GraphicsDevice == null)
            return NativeReply.Unavailable;
        if (enabled && Math.Abs(host.TargetElapsedTime.Ticks - RenderStep.Ticks * 2) > 1)
            return NativeReply.Unavailable;

        if (!installed)
        {
            var harmony = new Harmony("juniboot.high-refresh");
            Patch(harmony, typeof(Game), "DoUpdate", new[] { typeof(GameTime) }, nameof(BeforeUpdate), nameof(AfterUpdate));
            Patch(harmony, typeof(GameRunner), "Draw", new[] { typeof(GameTime) }, null, nameof(AfterDraw));
            Patch(harmony, typeof(Game1), nameof(Game1.DrawWorld), new[] { typeof(GameTime), typeof(RenderTarget2D) },
                nameof(BeforeWorld), finalizer: nameof(AfterWorld));
            Patch(harmony, typeof(Character), nameof(Character.getLocalPosition), new[] { typeof(XRectangle) },
                null, nameof(InterpolateFarmer));
            installed = true;
        }

        var graphics = Game1.graphics;
        if (enabled)
            originalStep = host.TargetElapsedTime;
        var device = graphics.GraphicsDevice;
        var settings = device.PresentationParameters.Clone();
        var interval = !enabled && graphics.SynchronizeWithVerticalRetrace ? PresentInterval.One : PresentInterval.Immediate;
        if (settings.PresentationInterval != interval)
        {
            settings.PresentationInterval = interval;
            device.Reset(settings);
        }
        if (enabled)
            graphics.PreparingDeviceSettings += PreferImmediatePresentation;
        else
            graphics.PreparingDeviceSettings -= PreferImmediatePresentation;
        host.TargetElapsedTime = enabled ? RenderStep : originalStep;
        runner = enabled ? host : null;
        owner = enabled ? mod : null;
        extraFrame = true;
        sampledLocation = null;
        canInterpolate = false;
        updates = draws = measuredUpdates = measuredDraws = 0;
        sampleStart = Stopwatch.GetTimestamp();
        return NativeReply.Ok;
    }

    internal static NativeReply Read()
    {
        return NativeReply.From(string.Create(CultureInfo.InvariantCulture,
            $"{(owner == null ? 60 : 120)}\0{measuredDraws}\0{measuredUpdates}"));
    }

    private static void Patch(Harmony harmony, Type type, string method, Type[] args,
        string? prefix, string? postfix = null, string? finalizer = null)
    {
        var target = AccessTools.DeclaredMethod(type, method, args) ?? throw new MissingMethodException(type.FullName, method);
        harmony.Patch(target, Hook(prefix), Hook(postfix), finalizer: Hook(finalizer));
        static HarmonyMethod? Hook(string? name) => name == null ? null : new(typeof(HighRefresh), name);
    }

    private static bool BeforeUpdate(Game __instance, ref GameTime gameTime, out bool __state)
    {
        __state = false;
        if (!ReferenceEquals(__instance, runner))
            return true;
        extraFrame = !extraFrame;
        if (extraFrame)
            return false;
        simulationTime.TotalGameTime = gameTime.TotalGameTime;
        simulationTime.ElapsedGameTime = originalStep;
        simulationTime.IsRunningSlowly = gameTime.IsRunningSlowly;
        gameTime = simulationTime;
        __state = true;
        return true;
    }

    private static void AfterUpdate(bool __state)
    {
        if (!__state || runner == null)
            return;
        updates++;
        if (!Game1.hasLoadedGame || Game1.player == null)
        {
            canInterpolate = false;
            sampledLocation = null;
            return;
        }
        var location = Game1.currentLocation;
        var camera = new Point(Game1.viewport.X, Game1.viewport.Y);
        var player = Game1.player.Position;
        canInterpolate = Game1.hasLoadedGame && !Game1.IsMultiplayer
            && !Game1.eventUp && !Game1.viewportFreeze && !Game1.fadeToBlack && !Game1.globalFade
            && !Game1.newDay && !Game1.player.isRidingHorse() && Game1.currentMinigame == null
            && location != null && ReferenceEquals(location, sampledLocation)
            && Vector2.DistanceSquared(player, currentPlayer) < 32 * 32
            && Math.Abs(camera.X - currentCamera.X) < 32 && Math.Abs(camera.Y - currentCamera.Y) < 32;
        previousPlayer = currentPlayer;
        previousCamera = currentCamera;
        currentPlayer = player;
        currentCamera = camera;
        sampledLocation = location;
    }

    private static void PreferImmediatePresentation(object? sender, PreparingDeviceSettingsEventArgs args)
    {
        // Stardew asks for its saved VSync setting again whenever the window is resized.
        args.GraphicsDeviceInformation.PresentationParameters.PresentationInterval = PresentInterval.Immediate;
    }

    [HarmonyBefore("juniboot.seamless-world")]
    private static void BeforeWorld(out XRectangle? __state)
    {
        __state = null;
        if (!canInterpolate || Game1.game1.takingMapScreenshot || !ReferenceEquals(Game1.currentLocation, sampledLocation))
            return;
        var viewport = Game1.viewport;
        if (viewport.X != currentCamera.X || viewport.Y != currentCamera.Y)
            return;
        __state = viewport;
        float fraction = extraFrame ? 0.5f : 0f;
        Game1.viewport.X = (int)MathHelper.Lerp(previousCamera.X, currentCamera.X, fraction);
        Game1.viewport.Y = (int)MathHelper.Lerp(previousCamera.Y, currentCamera.Y, fraction);
        drawingOffset = Vector2.Lerp(previousPlayer, currentPlayer, fraction) - currentPlayer;
        drawing = true;
    }

    private static void AfterWorld(XRectangle? __state)
    {
        if (__state is { } viewport)
        {
            Game1.viewport = viewport;
            drawing = false;
        }
    }

    private static void InterpolateFarmer(Character __instance, ref Vector2 __result)
    {
        if (drawing && ReferenceEquals(__instance, Game1.player))
            __result += drawingOffset;
    }

    private static void AfterDraw()
    {
        if (runner == null)
            return;
        draws++;
        long now = Stopwatch.GetTimestamp();
        double seconds = (now - sampleStart) / (double)Stopwatch.Frequency;
        if (seconds < 1)
            return;
        measuredDraws = (int)Math.Round(draws / seconds);
        measuredUpdates = (int)Math.Round(updates / seconds);
        sampleStart = now;
        draws = updates = 0;
    }
}
