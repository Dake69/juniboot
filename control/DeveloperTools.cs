using HarmonyLib;
using Microsoft.Xna.Framework;
using StardewValley;

namespace Juniboot.Control;

internal static class DeveloperTools
{
    private static string? directory;
    private static RuntimeDiagnostics.Report? lastReport;
    private static int captureOnExit;

    public static void Install(string outputDirectory)
    {
        directory = outputDirectory;
        var harmony = new Harmony("juniboot.diagnostics");
        try
        {
            InstallTiming(harmony, "Update", nameof(BeforeUpdate));
            InstallTiming(harmony, "Draw", nameof(BeforeDraw));
            InstallGameSection(harmony, typeof(Game1), "UpdateLocations", typeof(GameTime));
            InstallGameSection(harmony, typeof(GameLocation), nameof(GameLocation.UpdateWhenCurrentLocation), typeof(GameTime));
            InstallGameSection(harmony, typeof(GameLocation), nameof(GameLocation.performTenMinuteUpdate), typeof(int));
            InstallGameSection(harmony, typeof(StardewValley.Pathfinding.PathFindController), "findPathForNPCSchedules",
                typeof(Point), typeof(Point), typeof(GameLocation), typeof(int), typeof(Character));
        }
        catch (Exception error)
        {
            harmony.UnpatchAll(harmony.Id);
            Console.Error.WriteLine($"[Juniboot] Game timing hooks unavailable: {error.Message}");
        }
        ChatCommands.Register("juniboot_profile", (arguments, chat) =>
        {
            if (arguments.Length > 1 && arguments[1].Equals("stop", StringComparison.OrdinalIgnoreCase))
                chat.addInfoMessage($"Juniboot report: {SaveCapture()}");
            else
            {
                RuntimeDiagnostics.Start();
                chat.addInfoMessage("Juniboot is recording. Use /juniboot_profile stop to export.");
            }
        }, _ => "/juniboot_profile [start|stop]");
        ChatCommands.Register("juniboot_asset", (arguments, chat) =>
        {
            string key = AssetName.Normalize(string.Join(' ', arguments.Skip(1)));
            if (key.Length == 0)
            {
                chat.addInfoMessage("Use /juniboot_asset <asset name>.");
                return;
            }
            var entries = RuntimeDiagnostics.GetAssets(key);
            foreach (var entry in entries.TakeLast(6))
                chat.addInfoMessage($"{entry.Owner}: {entry.Action} ({entry.Priority})");
            if (entries.Length == 0)
                chat.addInfoMessage($"No recorded operations for {key}.");
        }, _ => "/juniboot_asset <asset name>");

        if (Environment.GetEnvironmentVariable("JUNIBOOT_PROFILE_CAPTURE") == "1")
        {
            RuntimeDiagnostics.Start();
            captureOnExit = 1;
            AppDomain.CurrentDomain.ProcessExit += (_, _) =>
            {
                if (Interlocked.Exchange(ref captureOnExit, 0) != 0 && RuntimeDiagnostics.IsRecording)
                {
                    try { SaveCapture(includePatches: false); }
                    catch (Exception error) { Console.Error.WriteLine($"[Juniboot] Diagnostic export failed: {error.Message}"); }
                }
            };
        }
    }

    private static void InstallTiming(Harmony harmony, string method, string prefix)
    {
        var target = AccessTools.DeclaredMethod(typeof(GameRunner), method, new[] { typeof(GameTime) })
            ?? throw new MissingMethodException(typeof(GameRunner).FullName, method);
        harmony.Patch(target, prefix: new HarmonyMethod(typeof(DeveloperTools), prefix),
            finalizer: new HarmonyMethod(typeof(DeveloperTools), nameof(FinishTiming)));
    }

    private static bool installedPathfinding;

    private static void BeforeUpdate(out RuntimeDiagnostics.Scope __state)
    {
        if (!installedPathfinding && Game1.gameMode == Game1.playingGameMode)
        {
            installedPathfinding = true;
            PathfindingOptimization.TryInstall();
        }
        __state = RuntimeDiagnostics.Measure("game", "Stardew Valley", "Update");
    }

    private static void InstallGameSection(Harmony harmony, Type type, string name, params Type[] parameters)
    {
        var method = AccessTools.DeclaredMethod(type, name, parameters);
        if (method != null)
            harmony.Patch(method, prefix: new HarmonyMethod(typeof(DeveloperTools), nameof(BeforeGameSection)),
                finalizer: new HarmonyMethod(typeof(DeveloperTools), nameof(FinishTiming)));
    }

    private static void BeforeGameSection(System.Reflection.MethodBase __originalMethod, out RuntimeDiagnostics.Scope __state) =>
        __state = RuntimeDiagnostics.Measure("simulation", "Stardew Valley", __originalMethod.Name);

    private static void BeforeDraw(out RuntimeDiagnostics.Scope __state)
    {
        if (RuntimeDiagnostics.IsRecording)
            RuntimeDiagnostics.Frame();
        __state = RuntimeDiagnostics.Measure("game", "Stardew Valley", "Draw");
    }

    private static void FinishTiming(RuntimeDiagnostics.Scope __state) => __state.Dispose();

    internal static bool Available => directory != null;

    internal static ModWindow Menu(Action<ModWindow> open, TileSelection? tile)
    {
        var menu = ModMenu.Create("Developer tools", "Performance, assets, and patches")
            .Button("Performance capture", () => open(PerformanceMenu(open)))
            .Button("Recent asset operations", () => open(AssetMenu(RuntimeDiagnostics.GetAssets())))
            .Button("Methods patched by multiple owners", () => open(SharedPatchesMenu()))
            .Button("Export asset and Harmony report", ExportInspection);
        if (tile != null)
            menu.Button("Inspect selected tile", () => open(TileMenu(tile, open)));
        return menu.Build();
    }

    private static ModWindow PerformanceMenu(Action<ModWindow> open)
    {
        var menu = ModMenu.Create("Performance", "Frame intervals and inclusive CPU timings");
        if (RuntimeDiagnostics.IsRecording)
            menu.Button("Stop and export", () =>
            {
                SaveCapture();
                open(PerformanceMenu(open));
            });
        else
            menu.Button("Start capture", () =>
            {
                RuntimeDiagnostics.Start();
                if (Game1.activeClickableMenu is ControlMenu panel)
                    panel.Close();
                else if (StardewValley.Menus.TitleMenu.subMenu is ControlMenu title)
                    title.Close();
            });
        if (lastReport?.Performance is { } result)
        {
            menu.Text(FormattableString.Invariant($"Frame p95 {result.FrameP95Ms:F1} ms / p99 {result.FrameP99Ms:F1} ms"));
            menu.Text(FormattableString.Invariant($"{result.Frames} frame intervals / {result.AllocatedBytes / 1048576d:F1} MiB allocated"));
            menu.Text($"GC collections: {result.Gen0Collections} / {result.Gen1Collections} / {result.Gen2Collections}");
            foreach (var metric in result.Metrics.Where(metric => metric.Kind is "mod event" or "asset edit").Take(10))
                menu.Text(FormattableString.Invariant($"{metric.Owner}: {metric.TotalMs:F1} ms - {metric.Operation}"));
        }
        return menu.Build();
    }

    private static ModWindow AssetMenu(RuntimeDiagnostics.AssetOperation[] entries, string? name = null)
    {
        var menu = ModMenu.Create("Asset operations", name ?? "Latest completed operations");
        foreach (var entry in entries.TakeLast(40).Reverse())
        {
            menu.Text($"{entry.Name} | {entry.Owner}");
            menu.Text($"{entry.Action} | Priority {entry.Priority}" + (entry.Detail != null ? $" | {entry.Detail}" : ""));
        }
        if (entries.Length == 0)
            menu.Text("No asset operations recorded.");
        return menu.Build();
    }

    private static ModWindow SharedPatchesMenu()
    {
        var menu = ModMenu.Create("Shared Harmony targets", "Methods with patches from multiple owners");
        bool found = false;
        foreach (var method in Harmony.GetAllPatchedMethods().OrderBy(method => method.DeclaringType?.FullName)
                     .ThenBy(method => method.Name))
        {
            var owners = Harmony.GetPatchInfo(method)?.Owners;
            if (owners is not { Count: > 1 })
                continue;
            found = true;
            menu.Text($"{method.DeclaringType?.Name}.{method.Name}");
            menu.Text(string.Join(", ", owners));
        }
        if (!found)
            menu.Text("No methods patched by multiple owners.");
        return menu.Build();
    }

    internal static TileSelection? SelectTile()
    {
        if (Game1.gameMode != Game1.playingGameMode || Game1.currentLocation is not { Map: { } map } location)
            return null;
        var tile = Game1.currentCursorTile;
        int x = (int)tile.X, y = (int)tile.Y;
        string asset = AssetName.Normalize(location.mapPath.Value);
        var lines = new List<string>();
        foreach (var layer in map.Layers)
        {
            if ((uint)x >= (uint)layer.LayerWidth || (uint)y >= (uint)layer.LayerHeight || layer.Tiles[x, y] is not { } entry)
                continue;
            lines.Add($"{layer.Id}: {entry.TileSheet.Id} / {entry.TileIndex}");
            foreach (var (key, value) in entry.Properties)
                lines.Add($"{key} = {value}");
        }
        return new TileSelection(location.NameOrUniqueName, asset, x, y, lines.ToArray());
    }

    private static ModWindow TileMenu(TileSelection tile, Action<ModWindow> open)
    {
        var menu = ModMenu.Create("Map tile", $"{tile.Location} / {tile.X}, {tile.Y}").Text(tile.Asset)
            .Button("Map patch history", () => open(AssetMenu(RuntimeDiagnostics.GetAssets(tile.Asset), tile.Asset)));
        foreach (string line in tile.Layers)
            menu.Text(line);
        return menu.Build();
    }

    private static string SaveCapture(bool includePatches = true)
    {
        var report = RuntimeDiagnostics.Stop();
        if (includePatches)
            report.Patches = GetPatches();
        lastReport = report;
        string path = RuntimeDiagnostics.WriteReport(directory!, report);
        Console.Error.WriteLine($"[Juniboot] Diagnostics saved to {path}");
        return path;
    }

    private static void ExportInspection()
    {
        var report = new RuntimeDiagnostics.Report { Version = 1, Assets = RuntimeDiagnostics.GetAssets(), Patches = GetPatches() };
        string path = RuntimeDiagnostics.WriteReport(directory!, report);
        Console.Error.WriteLine($"[Juniboot] Asset and patch report saved to {path}");
        Game1.showGlobalMessage("Juniboot report exported");
    }

    private static object[] GetPatches() => Harmony.GetAllPatchedMethods()
        .OrderBy(method => method.DeclaringType?.FullName, StringComparer.Ordinal).ThenBy(method => method.Name, StringComparer.Ordinal)
        .Select(method =>
        {
            var info = Harmony.GetPatchInfo(method);
            return new
            {
                Method = $"{method.DeclaringType?.FullName}.{method}",
                Prefixes = Describe(info?.Prefixes),
                Postfixes = Describe(info?.Postfixes),
                Transpilers = Describe(info?.Transpilers),
                Finalizers = Describe(info?.Finalizers),
            };
        }).ToArray();

    private static object[] Describe(IEnumerable<Patch>? patches) => patches?.Select(patch => new
    {
        Owner = patch.owner,
        Priority = patch.priority,
        Patch = $"{patch.PatchMethod.DeclaringType?.FullName}.{patch.PatchMethod.Name}",
        Before = patch.before,
        After = patch.after,
    }).ToArray() ?? Array.Empty<object>();

    internal sealed record TileSelection(string Location, string Asset, int X, int Y, string[] Layers);
}
