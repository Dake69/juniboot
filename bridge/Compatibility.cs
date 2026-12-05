using System.Collections.Concurrent;
using System.Runtime.CompilerServices;
using StardewModdingAPI.Framework.Logging;
using StardewModdingAPI;
using StardewModdingAPI.Events;

namespace StardewModdingAPI
{
    public enum LogLevel { Trace, Debug, Info, Warn, Error, Alert }

    public interface IMonitor
    {
        bool IsVerbose { get; }
        void Log(string message, LogLevel level = LogLevel.Trace);
        void LogOnce(string message, LogLevel level = LogLevel.Trace);
        void VerboseLog(string message);
        void VerboseLog([InterpolatedStringHandlerArgument("")] ref VerboseLogStringHandler message);
    }

    public partial interface IModHelper
    {
        string DirectoryPath { get; }
        IContentPackHelper ContentPacks { get; }
        IModContentHelper ModContent { get; }
        IGameContentHelper GameContent { get; }
        IReflectionHelper Reflection { get; }
        IModRegistry ModRegistry { get; }
        ICommandHelper ConsoleCommands { get; }
        IDataHelper Data { get; }
        IModEvents Events { get; }
        T ReadConfig<T>() where T : class, new();
        void WriteConfig<T>(T config) where T : class, new();
    }

    public abstract class Mod : IMod, IDisposable
    {
        public IModHelper Helper { get; internal set; } = null!;
        public IMonitor Monitor { get; internal set; } = null!;
        public IManifest ModManifest { get; internal set; } = null!;
        public abstract void Entry(IModHelper helper);
        public virtual object? GetApi() => null;
        public virtual object? GetApi(IModInfo mod) => GetApi();
        public void Dispose()
        {
            Dispose(true);
            GC.SuppressFinalize(this);
        }
        protected virtual void Dispose(bool disposing) { }
    }
}

namespace StardewModdingAPI.Events
{
    public partial interface IModEvents
    {
        IGameLoopEvents GameLoop { get; }
        IContentEvents Content { get; }
        ISpecializedEvents Specialized { get; }
    }

}

namespace Juniboot
{
    using StardewModdingAPI;

    internal sealed partial class CompatibilitySession
    {
        private readonly List<Helper> active = new();
        private readonly ConcurrentDictionary<string, string> packageAssetRoots = new(StringComparer.OrdinalIgnoreCase);
        private readonly ILookup<string, PlannedMod> contentPacks;
        private readonly HashSet<string> ready;
        private readonly string? settingsPath;

        internal CompatibilitySession(string? settingsPath, PlannedMod[] mods, HashSet<string> ready)
        {
            this.settingsPath = settingsPath;
            this.ready = ready;
            if (mods.Any(mod => mod.Compatibility))
                Registry = new CompatibilityRegistry(this, mods);
            contentPacks = mods.Where(mod => mod.ContentPackFor != null && mod.PackagePath != null)
                .ToLookup(mod => mod.ContentPackFor!, StringComparer.OrdinalIgnoreCase);
        }
        internal GameLoopHub GameLoop { get; } = new();
        internal CompatibilityCommands Commands { get; } = new();
        internal CompatibilityRegistry Registry { get; } = null!;
        internal IGameContentHelper? GameContent { private get; set; }
        internal IPackageAssetService? PackageAssets { get; set; }

        internal IAssetName RegisterAsset(string packageId, string root, string relativePath)
        {
            var name = new AssetName($"Mods/{packageId}/{PackageFiles.Normalize(relativePath)}");
            packageAssetRoots[packageId] = root;
            return name;
        }

        internal string? GetPackageAssetRoot(string packageId) => packageAssetRoots.GetValueOrDefault(packageId);

        internal void Initialize(Type entry, PlannedMod mod)
        {
            var monitor = new Monitor(mod.Id);
            var root = mod.PackagePath ?? throw new InvalidDataException($"Missing package path for {mod.Id}.");
            var config = ConfigPath(mod.Id, root);
            var packs = new OwnedContentPacks(this, contentPacks[mod.Id], mod.Id, ready);
            var helper = new Helper(this, mod.Id, root, config, monitor, packs, new ModContentHelper(this, mod.Id, root),
                Registry.ForMod(mod.Id));
            var instance = (Mod)Activator.CreateInstance(entry, nonPublic: true)!;
            instance.Helper = helper;
            instance.Monitor = monitor;
            instance.ModManifest = Registry.GetManifest(mod.Id);
            try { instance.Entry(helper); }
            catch
            {
                Commands.Discard(mod.Id);
                throw;
            }
            Registry.SetProvider(mod.Id, instance);
            helper.Activate();
            active.Add(helper);
        }

        internal void RequestAsset(AssetRequest request)
        {
            AddRegisteredAssets(request);
            foreach (var mod in active)
                mod.RaiseAssetRequested(request);
        }

        internal void ChangeLocale(string oldLocale, string newLocale)
        {
            var args = new LocaleChangedEventArgs(oldLocale, newLocale);
            foreach (var mod in active)
                mod.RaiseLocaleChanged(args);
        }

        internal string ConfigPath(string id, string root) => settingsPath == null
            ? Path.Combine(root, "config.json")
            : Path.Combine(Path.GetDirectoryName(settingsPath)!, "compatibility", id.ToLowerInvariant(), "config.json");

        private sealed partial class Helper : IModHelper, IModEvents, IContentEvents
        {
            private readonly CompatibilitySession session;
            private readonly string config;
            private readonly Monitor monitor;
            private readonly OwnedContentPacks packs;
            private readonly GameLoopEvents gameLoop;

            internal Helper(CompatibilitySession session, string id, string root, string config, Monitor monitor,
                OwnedContentPacks packs, IModContentHelper modContent, IModRegistry registry)
            {
                this.session = session;
                this.packs = packs;
                ModId = id;
                ModContent = modContent;
                ModRegistry = registry;
                Data = new CompatibilityData(root, config, id);
                ConsoleCommands = session.Commands.ForMod(id, monitor);
                gameLoop = new GameLoopEvents(session.GameLoop, monitor, id);
                DirectoryPath = root;
                this.config = config;
                this.monitor = monitor;
            }

            public string DirectoryPath { get; }
            public IContentPackHelper ContentPacks => packs;
            public IModContentHelper ModContent { get; }
            public IGameContentHelper GameContent => session.GameContent
                ?? throw new InvalidOperationException("Game content is unavailable before game initialization.");
            public IReflectionHelper Reflection => CompatibilityReflection.Instance;
            public IModRegistry ModRegistry { get; }
            public ICommandHelper ConsoleCommands { get; }
            public IDataHelper Data { get; }
            public IModEvents Events => this;
            public IGameLoopEvents GameLoop => gameLoop;
            public IContentEvents Content => this;
            public ISpecializedEvents Specialized => gameLoop;
            public event EventHandler<AssetRequestedEventArgs>? AssetRequested;
            public event EventHandler<LocaleChangedEventArgs>? LocaleChanged;

            internal void Activate() => gameLoop.Enabled = true;

            public T ReadConfig<T>() where T : class, new()
            {
                var existing = Data.ReadJsonFile<T>("config.json");
                if (existing != null && File.Exists(config))
                    return existing;
                var initial = existing ?? new T();
                WriteConfig(initial);
                return initial;
            }

            public void WriteConfig<T>(T value) where T : class, new() => CompatibilityData.Write(config, value);

            internal void RaiseLocaleChanged(LocaleChangedEventArgs args) => Raise(LocaleChanged, args);
            internal void RaiseAssetRequested(AssetRequest request)
            {
                if (AssetRequested is { } handlers)
                {
                    using var timing = RuntimeDiagnostics.Measure("asset listener", ModId, request.Info.Name.Name);
                    Raise(handlers, new AssetRequestedEventArgs(request, monitor, ModId, packs.Owns));
                }
            }

            private void Raise<T>(EventHandler<T>? handlers, T args) where T : EventArgs
            {
                if (handlers == null)
                    return;
                foreach (EventHandler<T> handler in handlers.GetInvocationList())
                {
                    try { handler(this, args); }
                    catch (Exception error) { monitor.Log(error.ToString(), LogLevel.Error); }
                }
            }
        }

        private sealed class Monitor : IMonitor
        {
            private readonly string id;
            private readonly HashSet<(string, LogLevel)> logged = new();
            internal Monitor(string id) => this.id = id;
            public bool IsVerbose { get; } = Environment.GetEnvironmentVariable("JUNIBOOT_VERBOSE") == "1";
            public void Log(string message, LogLevel level = LogLevel.Trace) =>
                Console.Error.WriteLine($"[Juniboot compatibility] [{id}] [{level}] {message}");
            public void LogOnce(string message, LogLevel level = LogLevel.Trace)
            {
                lock (logged)
                    if (logged.Add((message, level)))
                        Log(message, level);
            }
            public void VerboseLog(string message)
            {
                if (IsVerbose)
                    Log(message);
            }
            public void VerboseLog(ref VerboseLogStringHandler message)
            {
                if (IsVerbose)
                    Log(message.GetFormattedText());
            }
        }
    }
}
