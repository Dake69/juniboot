using System.Diagnostics;
using System.Reflection;
using System.Text.Json;

namespace Juniboot;

public static class BakedEntry
{
    internal const string Prefix = "Juniboot.Baked.";

    public static void Initialize()
    {
        long start = Stopwatch.GetTimestamp();
        try
        {
            var game = Assembly.GetEntryAssembly()
                ?? throw new InvalidOperationException("The baked game has no entry assembly.");
            using var input = OpenResource(game, Prefix + "Plan");
            var plan = JsonSerializer.Deserialize(input, StartupJsonContext.Default.StartupPlan)
                ?? throw new InvalidDataException("Missing baked launch plan.");
            string directory = AppContext.BaseDirectory;
            foreach (var mod in plan.Mods)
            {
                if (mod.Assembly != null)
                    mod.Assembly = Path.GetFullPath(mod.Assembly, directory);
                if (mod.Native != null)
                    foreach (var target in mod.Native.Libraries.Keys.ToArray())
                        mod.Native.Libraries[target] = Path.GetFullPath(mod.Native.Libraries[target], directory);
                if (mod.PackagePath != null)
                    mod.PackagePath = Path.GetFullPath(mod.PackagePath, directory);
            }

            plan.ControlSettings = Environment.GetEnvironmentVariable("JUNIBOOT_BAKED_SETTINGS")
                ?? Path.Combine(directory, "Juniboot", "mod-settings.json");
            plan.Receipt = Environment.GetEnvironmentVariable("JUNIBOOT_BAKED_RECEIPT");
            Environment.SetEnvironmentVariable("JUNIBOOT_BAKED_SETTINGS", null);
            Environment.SetEnvironmentVariable("JUNIBOOT_BAKED_RECEIPT", null);
            plan.ReportStartup = plan.Receipt != null;
            StartupHook.RunPlan(plan, start, game);
        }
        catch (Exception error)
        {
            Console.Error.WriteLine($"[Juniboot Bake] Startup failed: {error}");
        }
    }

    internal static Stream OpenResource(Assembly game, string name) =>
        game.GetManifestResourceStream(name) ?? throw new InvalidDataException($"Missing baked resource '{name}'.");
}
