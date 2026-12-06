using System.Diagnostics;
using System.Reflection;
using System.Runtime.Loader;
using System.Text.Json;
using System.Text.Json.Serialization;
using Juniboot;

internal static class StartupHook
{
    private const int ProtocolVersion = 1;
    private static readonly double MillisecondsPerTick = 1000.0 / Stopwatch.Frequency;

    public static void Initialize()
    {
        const string planVariable = "JUNIBOOT_PLAN";
        string? planPath = Environment.GetEnvironmentVariable(planVariable);
        if (string.IsNullOrEmpty(planPath))
            return;

        Environment.SetEnvironmentVariable(planVariable, null);
        RemoveOwnHookFromEnvironment();

        long start = Stopwatch.GetTimestamp();
        try
        {
            using var input = File.OpenRead(planPath);
            var plan = JsonSerializer.Deserialize(input, StartupJsonContext.Default.StartupPlan)
                ?? throw new InvalidDataException("Empty Juniboot startup plan.");
            RunPlan(plan, start);
        }
        catch (Exception error)
        {
            Log($"Startup hook failed: {error}");
        }
    }

    internal static void RunPlan(StartupPlan plan, long start, Assembly? bakedGame = null)
    {
        if (plan.ProtocolVersion != 0 && plan.ProtocolVersion != ProtocolVersion)
            throw new InvalidDataException($"Unsupported Juniboot startup plan protocol {plan.ProtocolVersion}.");

        var active = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var control = new ControlSession(plan.ControlSettings);
        var compatibility = new CompatibilitySession(plan.ControlSettings, plan.Mods, active);
        var panel = plan.ControlSettings == null ? null : control;
        bool hasNative = plan.Mods.Any(mod => mod.Native != null);
        bool hasCompatibility = plan.Mods.Any(mod => mod.Compatibility);
        bool captureFarm = !string.IsNullOrEmpty(Environment.GetEnvironmentVariable("JUNIBOOT_FARM_SCENES"));
        if (bakedGame != null && (hasCompatibility || hasNative || captureFarm))
        {
            LoadCompatibilityDependencies(bakedGame);
            InstallRuntime(panel, plan.AssetBundle, active, bakedGame, compatibility,
                () => InitializeMods(plan, start, bakedGame, active, control, compatibility), hasNative, hasCompatibility);
            return;
        }

        InitializeMods(plan, start, bakedGame, active, control, compatibility);
        if (panel != null || plan.AssetBundle != null || compatibility.HasAssetTargets || HasCompanionRuntime())
            InstallRuntime(panel, plan.AssetBundle, active, bakedGame, compatibility);
    }

    private static void InitializeMods(StartupPlan plan, long start, Assembly? bakedGame, HashSet<string> active,
        ControlSession control, CompatibilitySession compatibility)
    {
        var assemblies = new Dictionary<string, Assembly>(StringComparer.OrdinalIgnoreCase);
        List<ModMetrics>? metrics = plan.ReportStartup ? new(plan.Mods.Length) : null;
        foreach (var mod in plan.Mods)
        {
            var missing = Array.Find(mod.Requires, id => !active.Contains(id));
            if (missing != null)
            {
                compatibility.Registry?.MarkFailed(mod.Id);
                Log($"Skipped {mod.Id}: dependency {missing} failed to initialize");
                metrics?.Add(new ModMetrics { Id = mod.Id, Version = mod.Version, Status = "dependencyFailed", Dependency = missing });
                control.Mods.Add(new(mod.Id, mod.DisplayName, mod.Version, "dependencyFailed", Array.Empty<ControlOption>(), Array.Empty<ModWindow>()));
                continue;
            }

            long stageStart = Stopwatch.GetTimestamp();
            double assemblyMs = 0;
            double initializeMs = 0;
            bool invoking = false;
            string? failure = null;
            var registration = new ModSettingsRegistration(control, mod.Id);
            try
            {
                if (plan.AssetErrors?.TryGetValue(mod.Id, out string? assetError) == true)
                    throw new InvalidDataException(assetError);
                Assembly? assembly = null;
                var initialize = mod.Assembly == null ? null : ResolveEntry(mod, bakedGame, compatibility, assemblies, out assembly);
                assemblyMs = ElapsedMs(stageStart);
                invoking = initialize != null || mod.Native != null;
                stageStart = Stopwatch.GetTimestamp();
                ModSettings.Registration = registration;
                initialize?.Invoke();
                if (mod.Native != null)
                    NativeMod.Initialize(mod, compatibility);
                compatibility.RegisterAssets(mod.Id, registration.Assets);
                initializeMs = ElapsedMs(stageStart);
                if (assembly != null)
                    assemblies.Add(mod.Id, assembly);
                active.Add(mod.Id);
                Log(FormattableString.Invariant($"Loaded {mod.Id} {mod.Version} | assembly {assemblyMs:F2} ms | initialize {initializeMs:F2} ms"));
            }
            catch (Exception error)
            {
                compatibility.Registry?.MarkFailed(mod.Id);
                failure = error.Message;
                if (invoking)
                    initializeMs = ElapsedMs(stageStart);
                else
                    assemblyMs = ElapsedMs(stageStart);
                Log($"Failed to initialize {mod.Id} ({(invoking ? "entry point" : "assembly")}): {error}");
            }
            finally
            {
                ModSettings.Registration = null;
            }
            string status = failure == null ? "loaded" : "failed";
            control.Mods.Add(new(mod.Id, mod.DisplayName, mod.Version, status,
                failure == null ? registration.Options : Array.Empty<ControlOption>(),
                failure == null ? registration.Windows : Array.Empty<ModWindow>()));
            metrics?.Add(new ModMetrics
            {
                Id = mod.Id, Version = mod.Version, Status = status,
                AssemblyMs = assemblyMs, InitializeMs = initializeMs, Error = failure,
            });
        }

        compatibility.RefreshRegisteredAssets();
        double hookMs = ElapsedMs(start);
        string mode = bakedGame == null ? "Startup hook" : "Baked startup";
        Log(FormattableString.Invariant($"{mode} initialized {active.Count}/{plan.Mods.Length} mods in {hookMs:F2} ms"));
        if (plan.Receipt == null)
            return;
        string temporary = plan.Receipt + ".tmp";
        if (metrics == null)
        {
            File.WriteAllText(temporary, "ok");
        }
        else
        {
            using var output = File.Create(temporary);
            var report = new StartupMetrics { ProtocolVersion = ProtocolVersion, HookMs = hookMs, Mods = metrics };
            JsonSerializer.Serialize(output, report, StartupJsonContext.Default.StartupMetrics);
        }
        File.Move(temporary, plan.Receipt);
    }

    private static void LoadCompatibilityDependencies(Assembly game)
    {
        var context = AssemblyLoadContext.Default;
        LoadJsonRuntime();
        using var harmony = BakedEntry.OpenResource(game, BakedEntry.Prefix + "Harmony");
        context.LoadFromStream(harmony);
    }

    private static void LoadJsonRuntime()
    {
        var context = AssemblyLoadContext.Default;
        if (context.Assemblies.Any(assembly => assembly.GetName().Name == "Newtonsoft.Json"))
            return;
        using var json = BakedEntry.OpenResource(typeof(StartupHook).Assembly, "Juniboot.Json");
        context.LoadFromStream(json);
    }

    private static bool HasCompanionRuntime()
    {
        var directory = Path.GetDirectoryName(typeof(StartupHook).Assembly.Location);
        return directory != null && File.Exists(Path.Combine(directory, "Juniboot.Control.dll"))
            && File.Exists(Path.Combine(directory, "0Harmony.dll"));
    }

    private static void InstallRuntime(ControlSession? session, string? assetBundle, HashSet<string> active,
        Assembly? bakedGame, CompatibilitySession compatibility, Action? initialize = null,
        bool hasNative = false, bool hasCompatibility = false)
    {
        try
        {
            var context = AssemblyLoadContext.Default;
            Assembly panel;
            if (bakedGame == null)
            {
                string directory = Path.GetDirectoryName(typeof(StartupHook).Assembly.Location)!;
                context.LoadFromAssemblyPath(Path.Combine(directory, "0Harmony.dll"));
                panel = context.LoadFromAssemblyPath(Path.Combine(directory, "Juniboot.Control.dll"));
            }
            else
            {
                if (!context.Assemblies.Any(assembly => assembly.GetName().Name == "0Harmony"))
                {
                    using var harmony = BakedEntry.OpenResource(bakedGame, BakedEntry.Prefix + "Harmony");
                    context.LoadFromStream(harmony);
                }
                using var control = BakedEntry.OpenResource(bakedGame, BakedEntry.Prefix + "Control");
                panel = context.LoadFromStream(control);
            }
            if (assetBundle != null)
                InstallComponent(panel, "TextureBundle", assetBundle, active);
            InstallComponent(panel, "BootSplash");
            if (session != null || initialize != null || Environment.GetEnvironmentVariable("JUNIBOOT_PROFILE_CAPTURE") != null)
                InstallComponent(panel, "DeveloperTools", session?.DiagnosticsDirectory
                    ?? Path.Combine(AppContext.BaseDirectory, "Juniboot", "diagnostics"));
            if (initialize != null || compatibility.HasAssetTargets)
            {
                LoadJsonRuntime();
                InstallComponent(panel, "CompatibilityAssets", compatibility);
            }
            if (hasNative)
                InstallComponent(panel, "NativeGame");
            if (initialize != null)
                InstallComponent(panel, "CompatibilityEvents", compatibility, initialize, hasCompatibility);
            if (session != null)
                InstallComponent(panel, "ControlEntry", session);
        }
        catch (Exception error)
        {
            Log($"Could not load Juniboot runtime: {error.GetBaseException()}");
        }
    }

    private static void InstallComponent(Assembly assembly, string name, params object[] arguments)
    {
        try
        {
            var entry = assembly.GetType($"Juniboot.Control.{name}", throwOnError: true)!;
            entry.GetMethod("Install", BindingFlags.Public | BindingFlags.Static)!.Invoke(null, arguments);
        }
        catch (Exception error)
        {
            Log($"Could not install {name}: {error.GetBaseException()}");
        }
    }

    private static void RemoveOwnHookFromEnvironment()
    {
        const string hooksVariable = "DOTNET_STARTUP_HOOKS";
        var hooks = Environment.GetEnvironmentVariable(hooksVariable);
        if (hooks == null)
            return;

        var path = typeof(StartupHook).Assembly.Location;
        var comparison = OperatingSystem.IsWindows()
            ? StringComparison.OrdinalIgnoreCase
            : StringComparison.Ordinal;
        var remaining = hooks.Split(Path.PathSeparator)
            .Where(hook => !string.Equals(hook, path, comparison));
        var value = string.Join(Path.PathSeparator, remaining);
        Environment.SetEnvironmentVariable(hooksVariable, value.Length == 0 ? null : value);
    }

    private static Action ResolveEntry(PlannedMod mod, Assembly? bakedGame, CompatibilitySession compatibility,
        Dictionary<string, Assembly> loaded, out Assembly assembly)
    {
        var dependencies = mod.Compatibility
            ? mod.Requires.Where(loaded.ContainsKey).Select(id => loaded[id]).ToArray()
            : Array.Empty<Assembly>();
        var context = new ModLoadContext(mod.Id, mod.Assembly!, mod.Compatibility, dependencies);
        if (bakedGame != null && mod.EmbeddedEntry != null)
        {
            using var stream = BakedEntry.OpenResource(bakedGame, mod.EmbeddedEntry);
            assembly = context.LoadFromStream(stream);
        }
        else
        {
            assembly = context.LoadFromAssemblyPath(mod.Assembly!);
        }
        if (mod.Compatibility)
        {
            var entries = assembly.GetTypes().Where(type => !type.IsAbstract
                && typeof(StardewModdingAPI.Mod).IsAssignableFrom(type)).ToArray();
            if (entries.Length != 1)
                throw new InvalidDataException($"Expected one compatible mod entry in {mod.Id}, found {entries.Length}.");
            return () => compatibility.Initialize(entries[0], mod);
        }
        var type = assembly.GetType(mod.EntryType!, throwOnError: true)!;
        var entry = type.GetMethod("Initialize", BindingFlags.Public | BindingFlags.Static | BindingFlags.DeclaredOnly,
            binder: null, types: Type.EmptyTypes, modifiers: null);
        if (entry == null || entry.ReturnType != typeof(void) || entry.ContainsGenericParameters)
            throw new MissingMethodException(mod.EntryType, "public static void Initialize()");

        return entry.CreateDelegate<Action>();
    }

    private static double ElapsedMs(long start) => (Stopwatch.GetTimestamp() - start) * MillisecondsPerTick;

    private static void Log(string message) => Console.Error.WriteLine($"[Juniboot] {message}");
}

internal sealed class StartupPlan
{
    public int ProtocolVersion { get; set; }
    public bool ReportStartup { get; set; }
    public PlannedMod[] Mods { get; set; } = null!;
    public string? Receipt { get; set; }
    public string? ControlSettings { get; set; }
    public string? AssetBundle { get; set; }
    public Dictionary<string, string>? AssetErrors { get; set; }
}

internal sealed class PlannedMod
{
    public string Id { get; set; } = null!;
    public string? Name { get; set; }
    internal string DisplayName => string.IsNullOrWhiteSpace(Name) ? Id : Name;
    public string Version { get; set; } = null!;
    public string? Assembly { get; set; }
    public string? EmbeddedEntry { get; set; }
    public string? EntryType { get; set; }
    public bool Compatibility { get; set; }
    public string? ContentPackFor { get; set; }
    public string? PackagePath { get; set; }
    public ApiManifestData? ApiManifest { get; set; }
    public NativeManifest? Native { get; set; }
    public string[] Requires { get; set; } = null!;
}

[JsonSerializable(typeof(StartupMetrics))]
[JsonSerializable(typeof(StartupPlan))]
[JsonSerializable(typeof(Dictionary<string, Dictionary<string, int>>), TypeInfoPropertyName = "ControlValues")]
[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase, GenerationMode = JsonSourceGenerationMode.Metadata)]
internal sealed partial class StartupJsonContext : JsonSerializerContext
{
}

internal sealed class StartupMetrics
{
    public int ProtocolVersion { get; set; }
    public double HookMs { get; set; }
    public List<ModMetrics> Mods { get; set; } = null!;
}

internal sealed class ModMetrics
{
    public string Id { get; set; } = null!;
    public string Version { get; set; } = null!;
    public string Status { get; set; } = null!;
    public double AssemblyMs { get; set; }
    public double InitializeMs { get; set; }
    public string? Dependency { get; set; }
    public string? Error { get; set; }
}

internal sealed class ModLoadContext : AssemblyLoadContext
{
    private readonly AssemblyDependencyResolver resolver;
    private readonly bool compatibility;
    private readonly Assembly[] dependencies;

    public ModLoadContext(string id, string assembly, bool compatibility, Assembly[] dependencies) : base(id)
    {
        resolver = new AssemblyDependencyResolver(assembly);
        this.compatibility = compatibility;
        this.dependencies = dependencies;
    }

    protected override Assembly? Load(AssemblyName name)
    {
        if (compatibility && name.Name is "StardewModdingAPI" or "SMAPI.Toolkit" or "SMAPI.Toolkit.CoreInterfaces")
            throw new FileLoadException($"The Juniboot compatibility profile cannot load {name.Name}.");
        // The game and mods must share the same Stardew/MonoGame type identities.
        if (name.Name is "Stardew Valley" or "MonoGame.Framework" or "xTile"
            || compatibility && (name.Name is "Newtonsoft.Json" or "0Harmony"))
            return Default.LoadFromAssemblyName(name);
        if (name.Name == "Juniboot.Bridge")
            return typeof(ModSettings).Assembly;

        foreach (var dependency in dependencies)
        {
            var identity = dependency.GetName();
            if (AssemblyName.ReferenceMatchesDefinition(name, identity)
                && (name.Version == null || identity.Version >= name.Version)
                && (name.GetPublicKeyToken() ?? Array.Empty<byte>()).SequenceEqual(identity.GetPublicKeyToken() ?? Array.Empty<byte>()))
                return dependency;
        }

        var path = resolver.ResolveAssemblyToPath(name);
        return path == null ? null : LoadFromAssemblyPath(path);
    }

    protected override IntPtr LoadUnmanagedDll(string unmanagedDllName)
    {
        var path = resolver.ResolveUnmanagedDllToPath(unmanagedDllName);
        return path == null ? IntPtr.Zero : LoadUnmanagedDllFromPath(path);
    }
}
