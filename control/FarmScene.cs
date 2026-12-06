using System.Diagnostics;
using System.Security.Cryptography;
using HarmonyLib;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using StardewModdingAPI;
using StardewValley;
using StardewValley.Menus;

namespace Juniboot.Control;

internal static class FarmScene
{
    private const int FrameWidth = 32;
    private const int FrameHeight = 48;
    private static readonly int[] FrontFrames = { 1, 0, 2, 0 };
    private static readonly int[] BackFrames = { 13, 12, 14, 12 };
    private static readonly string? Root = Environment.GetEnvironmentVariable("JUNIBOOT_FARM_SCENES");
    private static readonly string? RenderSlot = Environment.GetEnvironmentVariable("JUNIBOOT_FARM_RENDER_SLOT");
    private static readonly string? RenderSaves = Environment.GetEnvironmentVariable("JUNIBOOT_FARM_RENDER_SAVES");
    private static readonly Stopwatch RenderTimer = Stopwatch.StartNew();
    private static bool loading;
    private static bool isPreview => !string.IsNullOrEmpty(RenderSlot) && !string.IsNullOrEmpty(RenderSaves);

    internal static void Install(Harmony harmony)
    {
        if (isPreview)
        {
            harmony.Patch(AccessTools.Method(typeof(StardewValley.Program), nameof(StardewValley.Program.GetSavesFolder)),
                prefix: new HarmonyMethod(typeof(FarmScene), nameof(ChooseRenderSaves)));
        }
    }

    private static bool ChooseRenderSaves(ref string __result)
    {
        __result = RenderSaves!;
        return false;
    }

    internal static void CheckTitle()
    {
        if (isPreview && RenderTimer.Elapsed > TimeSpan.FromSeconds(90))
        {
            Console.Error.WriteLine("[Juniboot] Timed out while loading a copy of the farm.");
            Environment.Exit(1);
        }
        if (!isPreview || loading || Game1.activeClickableMenu is not TitleMenu ||
            Game1.gameMode == Game1.loadingMode || !Context.IsMainPlayer)
            return;

        loading = true;
        if (Path.GetFileName(RenderSlot) != RenderSlot || RenderSlot is "." or ".." ||
            !File.Exists(Path.Combine(RenderSaves!, RenderSlot!, RenderSlot!)))
            throw new InvalidOperationException("The farm preview requires an isolated copy of the save.");

        Game1.activeClickableMenu = null;
        SaveGame.Load(RenderSlot!);
    }

    internal static void AfterSave(DirectoryInfo? save)
    {
        if (string.IsNullOrEmpty(Root) || save == null || !Context.IsMainPlayer || Context.ScreenId != 0)
            return;

        bool captured = false;
        try
        {
            if (Game1.getFarm() is not Farm farm || farm.Map == null)
                return;
            string saveInfo = Path.Combine(save.FullName, "SaveGameInfo");
            if (!File.Exists(saveInfo))
                return;
            using var metadata = File.OpenRead(saveInfo);
            using var sha256 = SHA256.Create();
            string key = Convert.ToHexString(sha256.ComputeHash(metadata)).ToLowerInvariant();
            string destination = Path.Combine(Root, key);
            if (Directory.Exists(destination))
            {
                captured = true;
                return;
            }

            string stage = Path.Combine(Root, ".capture-" + Guid.NewGuid().ToString("N"));
            string ready = Path.Combine(stage, "ready");
            Directory.CreateDirectory(ready);
            try
            {
                string render = Path.Combine(stage, "farm");
                CaptureFarm(farm, render);
                File.Copy(render + ".png", Path.Combine(ready, "farm.png"));
                CaptureFarmer(Path.Combine(ready, "walk.png"), 2, FrontFrames);
                CaptureFarmer(Path.Combine(ready, "walk-away.png"), 0, BackFrames);
                if (!Directory.Exists(destination))
                    Directory.Move(ready, destination);
                captured = true;
                Console.WriteLine("[Juniboot] Farm profile scene captured.");
                TrimCache(destination);
            }
            finally
            {
                DeleteCacheDirectory(stage);
            }
        }
        catch (Exception error)
        {
            Console.Error.WriteLine($"[Juniboot] Could not capture the farm profile scene: {error.GetBaseException().Message}");
        }
        finally
        {
            if (isPreview)
                Environment.Exit(captured ? 0 : 1);
        }
    }

    private static void CaptureFarm(Farm farm, string path)
    {
        var field = AccessTools.FieldRefAccess<Game1, GameLocation>("instanceGameLocation");
        ref var location = ref field(Game1.game1);
        var oldLocation = location;
        var map = farm.Map;
        bool hadRegion = map.Properties.TryGetValue("ScreenshotRegion", out var region);
        float scale = Math.Min(0.5f, 3072f / Math.Max(map.DisplayWidth, map.DisplayHeight));
        try
        {
            map.Properties.Remove("ScreenshotRegion");
            location = farm;
            if (Game1.game1.takeMapScreenshot(scale, path, null!) == null || !File.Exists(path + ".png"))
                throw new IOException("Stardew Valley did not produce a complete farm screenshot.");
        }
        finally
        {
            location = oldLocation;
            if (hadRegion)
                map.Properties["ScreenshotRegion"] = region;
        }
    }

    private static void CaptureFarmer(string path, int facing, int[] frames)
    {
        Farmer farmer = Game1.player.CreateFakeEventFarmer();
        var device = Game1.graphics.GraphicsDevice;
        var targets = device.GetRenderTargets();
        using var buffer = new RenderTarget2D(device, FrameWidth * frames.Length, FrameHeight, false,
            SurfaceFormat.Color, DepthFormat.None, 0, RenderTargetUsage.PreserveContents);
        using var frameBuffer = new RenderTarget2D(device, FrameWidth * 4, FrameHeight * 4);
        var viewport = device.Viewport;
        using var batch = new SpriteBatch(device);
        try
        {
            device.SetRenderTarget(buffer);
            device.Clear(Color.Transparent);
            farmer.faceDirection(facing);
            for (int frame = 0; frame < frames.Length; frame++)
            {
                device.SetRenderTarget(frameBuffer);
                device.Clear(Color.Transparent);
                batch.Begin(Game1.isUsingBackToFrontSorting ? SpriteSortMode.BackToFront : SpriteSortMode.FrontToBack,
                    BlendState.AlphaBlend, SamplerState.PointClamp,
                    DepthStencilState.None, RasterizerState.CullNone);
                farmer.FarmerRenderer.draw(batch, farmer, frames[frame], new Vector2(32, 32), 0.1f);
                batch.End();

                device.SetRenderTarget(buffer);
                batch.Begin(SpriteSortMode.Deferred, BlendState.Opaque, SamplerState.PointClamp);
                batch.Draw(frameBuffer, new Rectangle(frame * FrameWidth, 0, FrameWidth, FrameHeight), Color.White);
                batch.End();
            }
        }
        finally
        {
            device.SetRenderTargets(targets);
            device.Viewport = viewport;
            farmer.FarmerRenderer.unload();
        }
        using var stream = File.Create(path);
        buffer.SaveAsPng(stream, buffer.Width, buffer.Height);
    }

    private static void TrimCache(string latest)
    {
        foreach (var old in new DirectoryInfo(Root!).EnumerateDirectories()
            .Where(item => item.Name.Length == 64 && item.Name.All(Uri.IsHexDigit) && item.FullName != latest)
            .OrderByDescending(item => item.LastWriteTimeUtc)
            .Skip(31))
        {
            DeleteCacheDirectory(old.FullName);
        }
        foreach (var abandoned in new DirectoryInfo(Root!).EnumerateDirectories(".capture-*")
            .Where(item => item.LastWriteTimeUtc < DateTime.UtcNow.AddDays(-1)))
            DeleteCacheDirectory(abandoned.FullName);
    }

    private static void DeleteCacheDirectory(string directory)
    {
        try { Directory.Delete(directory, recursive: true); }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }
    }
}
