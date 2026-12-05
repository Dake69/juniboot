using HarmonyLib;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using StardewModdingAPI.Events;
using StardewValley.Mods;

namespace Juniboot.Control;

internal static class CompatibilityRendering
{
    private static readonly Dictionary<RenderSteps, RenderingStepEventArgs> steps = new();
    private static readonly RenderedWorldEventArgs world = new();
    private static readonly RenderedActiveMenuEventArgs menu = new();
    private static AccessTools.FieldRef<SpriteBatch, bool> isOpen = null!;
    private static GameLoopHub hub = null!;

    internal static void Install(Harmony harmony, GameLoopHub events)
    {
        hub = events;
        isOpen = AccessTools.FieldRefAccess<SpriteBatch, bool>("_beginCalled");
        var arguments = new[] { typeof(RenderSteps), typeof(SpriteBatch), typeof(GameTime), typeof(RenderTarget2D) };
        harmony.Patch(AccessTools.DeclaredMethod(typeof(ModHooks), nameof(ModHooks.OnRendering), arguments),
            prefix: new HarmonyMethod(typeof(CompatibilityRendering), nameof(OnRendering)));
        harmony.Patch(AccessTools.DeclaredMethod(typeof(ModHooks), nameof(ModHooks.OnRendered), arguments),
            postfix: new HarmonyMethod(typeof(CompatibilityRendering), nameof(OnRendered)));
    }

    private static void OnRendering(RenderSteps __0, SpriteBatch __1, RenderTarget2D? __3)
    {
        if (!hub.RenderingStep.HasListeners)
            return;
        if (!steps.TryGetValue(__0, out var args))
            steps.Add(__0, args = new(__0));
        Draw(hub.RenderingStep, args, __1, __3);
    }

    private static void OnRendered(RenderSteps __0, SpriteBatch __1, RenderTarget2D? __3)
    {
        if (__0 == RenderSteps.HUD && NativeMeters.HasMeters && isOpen(__1))
            NativeMeters.Draw(__1);
        else if (__0 == RenderSteps.World && hub.RenderedWorld.HasListeners)
            Draw(hub.RenderedWorld, world, __1, __3);
        else if (__0 == RenderSteps.Menu && hub.RenderedActiveMenu.HasListeners)
            Draw(hub.RenderedActiveMenu, menu, __1, __3);
    }

    private static void Draw<T>(ModEvent<T> listeners, T args, SpriteBatch batch, RenderTarget2D? target) where T : EventArgs
    {
        if (isOpen(batch))
        {
            listeners.Raise(args);
            return;
        }

        var graphics = batch.GraphicsDevice;
        bool bindTarget = graphics.RenderTargetCount == 0 && target is { IsDisposed: false };
        if (bindTarget)
            graphics.SetRenderTarget(target);
        try
        {
            batch.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, SamplerState.PointClamp);
            try { listeners.Raise(args); }
            finally { if (isOpen(batch)) batch.End(); }
        }
        finally
        {
            if (bindTarget)
                graphics.SetRenderTarget(null);
        }
    }
}
