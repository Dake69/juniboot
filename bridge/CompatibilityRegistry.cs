using System.Collections.Concurrent;
using System.Reflection;
using System.Runtime.ExceptionServices;
using System.Text.Json;

namespace StardewModdingAPI
{
    public interface IManifest
    {
        string Name { get; }
        string Description { get; }
        string Author { get; }
        ISemanticVersion Version { get; }
        ISemanticVersion? MinimumApiVersion { get; }
        ISemanticVersion? MinimumGameVersion { get; }
        string UniqueID { get; }
        string? EntryDll { get; }
        IManifestContentPackFor? ContentPackFor { get; }
        IManifestDependency[] Dependencies { get; }
        string[] UpdateKeys { get; }
        IDictionary<string, object> ExtraFields { get; }
    }

    public interface IManifestDependency
    {
        string UniqueID { get; }
        ISemanticVersion? MinimumVersion { get; }
        bool IsRequired { get; }
    }

    public interface IManifestContentPackFor
    {
        string UniqueID { get; }
        ISemanticVersion? MinimumVersion { get; }
    }

    public interface IModInfo
    {
        IManifest Manifest { get; }
        bool IsContentPack { get; }
    }

    public interface IModRegistry : IModLinked
    {
        IEnumerable<IModInfo> GetAll();
        IModInfo? Get(string uniqueID);
        IModInfo? GetFromNamespacedId(string? namespacedId, bool requirePrefix = false);
        bool IsLoaded(string uniqueID);
        object? GetApi(string uniqueID);
        TInterface? GetApi<TInterface>(string uniqueID) where TInterface : class;
    }

    public interface IMod
    {
        IModHelper Helper { get; }
        IMonitor Monitor { get; }
        IManifest ModManifest { get; }
        void Entry(IModHelper helper);
        object? GetApi();
        object? GetApi(IModInfo mod);
    }
}

namespace Juniboot
{
    using StardewModdingAPI;

    internal sealed class ApiManifestData
    {
        public string Author { get; set; } = "";
        public string Description { get; set; } = "";
        public string? EntryDll { get; set; }
        public string? MinimumApiVersion { get; set; }
        public string? MinimumGameVersion { get; set; }
        public string[] UpdateKeys { get; set; } = Array.Empty<string>();
        public ApiDependencyData? ContentPackFor { get; set; }
        public ApiDependencyData[] Dependencies { get; set; } = Array.Empty<ApiDependencyData>();
        public Dictionary<string, JsonElement> ExtraFields { get; set; } = new();
    }

    internal sealed class ApiDependencyData
    {
        public string UniqueId { get; set; } = null!;
        public string? MinimumVersion { get; set; }
        public bool IsRequired { get; set; }
    }

    internal sealed class CompatibilityRegistry
    {
        private readonly Dictionary<string, RegistryEntry> entries;
        private readonly HashSet<string> failed = new(StringComparer.OrdinalIgnoreCase);

        internal CompatibilityRegistry(CompatibilitySession session, PlannedMod[] mods)
        {
            entries = mods.ToDictionary(mod => mod.Id, mod => new RegistryEntry(mod), StringComparer.OrdinalIgnoreCase);
            foreach (var mod in mods)
                if (mod.ContentPackFor != null && mod.PackagePath != null)
                    entries[mod.Id].ContentPack = new OwnedContentPacks.ContentPack(session, entries[mod.Id].Manifest, mod.PackagePath);
        }

        internal void MarkFailed(string id) => failed.Add(id);
        internal IContentPack? GetContentPack(string id) => entries[id].ContentPack;
        internal IManifest GetManifest(string id) => entries[id].Manifest;
        internal IModRegistry ForMod(string id) => new RegistryView(this, entries[id]);
        internal void SetProvider(string id, Mod instance) => entries[id].Provider = new ApiProvider(instance);

        private sealed class RegistryView : IModRegistry
        {
            private readonly CompatibilityRegistry registry;
            private readonly RegistryEntry caller;
            private readonly ConcurrentDictionary<(RegistryEntry, Type), Lazy<object?>> proxies = new();

            internal RegistryView(CompatibilityRegistry registry, RegistryEntry caller) =>
                (this.registry, this.caller) = (registry, caller);

            public IEnumerable<IModInfo> GetAll() => registry.entries.Values
                .Where(entry => IsLoaded(entry.Manifest.UniqueID)).ToArray();

            public IModInfo? Get(string uniqueID) => Find(uniqueID);

            public string ModID => caller.Manifest.UniqueID;
            public bool IsLoaded(string uniqueID) => registry.entries.ContainsKey(uniqueID) && !registry.failed.Contains(uniqueID);

            private RegistryEntry? Find(string id) => IsLoaded(id) ? registry.entries.GetValueOrDefault(id) : null;

            public IModInfo? GetFromNamespacedId(string? namespacedId, bool requirePrefix = false)
            {
                if (string.IsNullOrEmpty(namespacedId))
                    return null;
                if (!requirePrefix && Find(namespacedId) is { } exact)
                    return exact;
                for (int end = namespacedId.LastIndexOf('_'); end > 0; end = namespacedId.LastIndexOf('_', end - 1))
                {
                    if (Find(namespacedId[..end]) is { } match)
                        return match;
                }
                return null;
            }

            public object? GetApi(string uniqueID) => Find(uniqueID)?.Provider?.For(caller);

            public TInterface? GetApi<TInterface>(string uniqueID) where TInterface : class
            {
                var entry = Find(uniqueID);
                var api = entry?.Provider?.For(caller);
                if (api == null || api is TInterface)
                    return (TInterface?)api;
                return (TInterface?)proxies.GetOrAdd((entry!, typeof(TInterface)), _ =>
                    new Lazy<object?>(() => ModApiProxy.Project(typeof(TInterface), api))).Value;
            }
        }

        private sealed class RegistryEntry : IModInfo
        {
            internal RegistryEntry(PlannedMod plan)
            {
                IsContentPack = plan.ContentPackFor != null;
                Manifest = new Manifest(plan, plan.ApiManifest ?? new ApiManifestData());
            }
            public IManifest Manifest { get; }
            public bool IsContentPack { get; }
            public IContentPack? ContentPack { get; set; }
            internal ApiProvider? Provider { get; set; }
        }

        private sealed class ApiProvider
        {
            private readonly Mod instance;
            private readonly Lazy<object?> shared;
            private readonly bool hasPerModApi;
            private readonly ConcurrentDictionary<RegistryEntry, Lazy<object?>> perMod = new();

            internal ApiProvider(Mod instance)
            {
                this.instance = instance;
                shared = new Lazy<object?>(() => Fetch(instance.GetApi));
                hasPerModApi = instance.GetType().GetMethod(nameof(Mod.GetApi), new[] { typeof(IModInfo) })
                    ?.DeclaringType != typeof(Mod);
            }

            internal object? For(RegistryEntry caller) => hasPerModApi
                ? perMod.GetOrAdd(caller, mod => new Lazy<object?>(() => Fetch(() => instance.GetApi(mod)))).Value
                : shared.Value;

            private object? Fetch(Func<object?> read)
            {
                try { return read(); }
                catch (Exception error)
                {
                    instance.Monitor.Log($"Could not create the mod API: {error}", LogLevel.Error);
                    return null;
                }
            }
        }

        private sealed class Manifest : IManifest
        {
            internal Manifest(PlannedMod plan, ApiManifestData data)
            {
                UniqueID = plan.Id;
                Name = plan.DisplayName;
                Version = new SemanticVersion(plan.Version);
                Author = data.Author;
                Description = data.Description;
                EntryDll = data.EntryDll;
                MinimumApiVersion = SemanticVersion.ParseOptional(data.MinimumApiVersion);
                MinimumGameVersion = ReadMinimumGameVersion(data.MinimumGameVersion);
                Dependencies = data.Dependencies.Select(dependency => new Dependency(dependency)).ToArray();
                ContentPackFor = data.ContentPackFor == null ? null : new Dependency(data.ContentPackFor);
                UpdateKeys = data.UpdateKeys;
                ExtraFields = data.ExtraFields.ToDictionary(pair => pair.Key, pair => Unbox(pair.Value)!);
            }
            public string UniqueID { get; }
            public string Name { get; }
            public string Author { get; }
            public string Description { get; }
            public ISemanticVersion Version { get; }
            public ISemanticVersion? MinimumApiVersion { get; }
            public ISemanticVersion? MinimumGameVersion { get; }
            public string? EntryDll { get; }
            public IManifestContentPackFor? ContentPackFor { get; }
            public IManifestDependency[] Dependencies { get; }
            public string[] UpdateKeys { get; }
            public IDictionary<string, object> ExtraFields { get; }

            private static ISemanticVersion? ReadMinimumGameVersion(string? value)
            {
                try { return SemanticVersion.ParseOptional(value); }
                catch (Exception error) when (error is FormatException or OverflowException) { return null; }
            }

            private static object? Unbox(JsonElement value) => value.ValueKind switch
            {
                JsonValueKind.Null => null,
                JsonValueKind.True => true,
                JsonValueKind.False => false,
                JsonValueKind.String => value.GetString(),
                JsonValueKind.Number => value.TryGetInt64(out long number) ? (object)number : value.GetDouble(),
                JsonValueKind.Object => value.EnumerateObject().ToDictionary(item => item.Name, item => Unbox(item.Value)),
                JsonValueKind.Array => value.EnumerateArray().Select(Unbox).ToArray(),
                _ => value,
            };
        }

        private sealed class Dependency : IManifestDependency, IManifestContentPackFor
        {
            internal Dependency(ApiDependencyData data) =>
                (UniqueID, IsRequired, MinimumVersion) =
                    (data.UniqueId, data.IsRequired, SemanticVersion.ParseOptional(data.MinimumVersion));
            public string UniqueID { get; }
            public bool IsRequired { get; }
            public ISemanticVersion? MinimumVersion { get; }
        }
    }

    public class ModApiProxy : DispatchProxy
    {
        private static readonly MethodInfo Factory = typeof(ModApiProxy)
            .GetMethod(nameof(CreateProxy), BindingFlags.Static | BindingFlags.NonPublic)!;
        private static readonly ConcurrentDictionary<Type, Func<ModApiProxy>> Factories = new();
        private object instance = null!;
        private Dictionary<MethodInfo, MethodInfo> methods = null!;

        internal static object? Project(Type contract, object target)
        {
            if (contract.IsInstanceOfType(target))
                return target;
            if (!contract.IsInterface || Bind(contract, target.GetType(), new()) is not { } methods)
                return null;
            var proxy = Factories.GetOrAdd(contract, static type =>
                Factory.MakeGenericMethod(type).CreateDelegate<Func<ModApiProxy>>())();
            proxy.instance = target;
            proxy.methods = methods;
            return proxy;
        }

        private static ModApiProxy CreateProxy<TInterface>() where TInterface : class =>
            (ModApiProxy)(object)Create<TInterface, ModApiProxy>();

        protected override object? Invoke(MethodInfo? method, object?[]? args)
        {
            var requested = method ?? throw new InvalidOperationException("Missing API method.");
            var key = requested.IsGenericMethod ? requested.GetGenericMethodDefinition() : requested;
            var provider = methods[key];
            if (requested.IsGenericMethod)
                provider = provider.MakeGenericMethod(requested.GetGenericArguments());
            try
            {
                var value = provider.Invoke(instance, args);
                if (value == null || requested.ReturnType.IsInstanceOfType(value))
                    return value;
                return Project(requested.ReturnType, value) ??
                    throw new InvalidCastException($"The API returned an incompatible value for {requested.Name}.");
            }
            catch (TargetInvocationException error) when (error.InnerException != null)
            {
                ExceptionDispatchInfo.Capture(error.InnerException).Throw();
                throw;
            }
        }

        private static Dictionary<MethodInfo, MethodInfo>? Bind(Type contract, Type implementation,
            HashSet<(Type, Type)> visited)
        {
            var pair = (contract, implementation);
            var result = new Dictionary<MethodInfo, MethodInfo>();
            if (!visited.Add(pair))
                return result;
            try
            {
                var available = implementation.GetMethods(BindingFlags.Instance | BindingFlags.Public)
                    .ToLookup(method => method.Name, StringComparer.Ordinal);
                foreach (var requested in contract.GetInterfaces().Append(contract).SelectMany(type => type.GetMethods()).Distinct())
                {
                    var parameters = requested.GetParameters();
                    var candidates = available[requested.Name].Where(method =>
                        method.GetGenericArguments().Length == requested.GetGenericArguments().Length
                        && method.GetParameters().Length == parameters.Length
                        && method.GetParameters().Zip(parameters).All(pair => SameType(pair.First.ParameterType, pair.Second.ParameterType))
                        && CanReturn(requested.ReturnType, method.ReturnType, visited)).Take(2).ToArray();
                    if (candidates.Length != 1)
                        return null;
                    result.Add(requested, candidates[0]);
                }
                return result;
            }
            finally
            {
                visited.Remove(pair);
            }
        }

        private static bool CanReturn(Type contract, Type actual, HashSet<(Type, Type)> visited) =>
            SameType(contract, actual) || contract.IsAssignableFrom(actual)
            || (contract.IsInterface && Bind(contract, actual, visited) != null);

        private static bool SameType(Type left, Type right)
        {
            if (left == right)
                return true;
            if (left.IsGenericParameter && right.IsGenericParameter)
                return left.GenericParameterPosition == right.GenericParameterPosition
                    && (left.DeclaringMethod == null) == (right.DeclaringMethod == null);
            if (left.IsByRef && right.IsByRef)
                return SameType(left.GetElementType()!, right.GetElementType()!);
            return left.IsGenericType && right.IsGenericType && left.GetGenericTypeDefinition() == right.GetGenericTypeDefinition()
                && left.GetGenericArguments().Zip(right.GetGenericArguments()).All(pair => SameType(pair.First, pair.Second));
        }
    }
}
