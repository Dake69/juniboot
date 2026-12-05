namespace StardewModdingAPI
{
    public partial interface IAssetName : IEquatable<IAssetName>
    {
        string Name { get; }
        string BaseName { get; }
        string? LocaleCode { get; }
        bool IsEquivalentTo(string? assetName, bool useBaseName = false);
        bool IsEquivalentTo(IAssetName? assetName, bool useBaseName = false);
        bool StartsWith(string? prefix, bool allowPartialWord = true, bool allowSubfolder = true);
        bool IsDirectlyUnderPath(string? assetFolder);
        IAssetName GetBaseAssetName();
    }

    public interface IAssetInfo
    {
        string? Locale { get; }
        IAssetName Name { get; }
        IAssetName NameWithoutLocale { get; }
        Type DataType { get; }
    }

    public interface IAssetData<T> : IAssetInfo where T : notnull
    {
        T Data { get; }
        void ReplaceWith(T value);
    }

    public partial interface IAssetData : IAssetData<object>
    {
        T GetData<T>();
        IAssetDataForDictionary<TKey, TValue> AsDictionary<TKey, TValue>();
    }

    public interface IAssetDataForDictionary<TKey, TValue> : IAssetData<IDictionary<TKey, TValue>> { }

    public partial interface IGameContentHelper
    {
        string CurrentLocale { get; }
        IAssetName ParseAssetName(string rawName);
        T Load<T>(string assetName) where T : notnull;
        T Load<T>(IAssetName assetName) where T : notnull;
        bool InvalidateCache(string assetName);
        bool InvalidateCache(IAssetName assetName);
        bool InvalidateCache<T>() where T : notnull;
        bool InvalidateCache(Func<IAssetInfo, bool> predicate);
        IAssetData GetPatchHelper<T>(T data, string? assetName = null) where T : notnull;
    }
}

namespace StardewModdingAPI.Events
{
    using Juniboot;

    public enum AssetLoadPriority { Low = -1000, Medium = 0, High = 1000, Exclusive = int.MaxValue }
    public enum AssetEditPriority { Early = -1000, Default = 0, Late = 1000 }

    public interface IContentEvents
    {
        event EventHandler<AssetRequestedEventArgs> AssetRequested;
        event EventHandler<LocaleChangedEventArgs> LocaleChanged;
    }

    public sealed class LocaleChangedEventArgs : EventArgs
    {
        internal LocaleChangedEventArgs(string oldLocale, string newLocale) =>
            (OldLocale, NewLocale) = (oldLocale, newLocale);
        public string OldLocale { get; }
        public string NewLocale { get; }
    }

    public sealed class AssetRequestedEventArgs : EventArgs
    {
        private readonly AssetRequest request;
        private readonly IMonitor monitor;
        private readonly Func<string, bool> ownsPack;
        private readonly string modId;

        internal AssetRequestedEventArgs(AssetRequest request, IMonitor monitor, string modId, Func<string, bool> ownsPack) =>
            (this.request, this.monitor, this.modId, this.ownsPack) = (request, monitor, modId, ownsPack);

        public IAssetName Name => request.Info.Name;
        public IAssetName NameWithoutLocale => request.Info.NameWithoutLocale;
        public Type DataType => request.Info.DataType;

        public void LoadFrom(Func<object> load, AssetLoadPriority priority, string? onBehalfOf = null)
        {
            ArgumentNullException.ThrowIfNull(load);
            CheckOwner(onBehalfOf);
            request.Loads.Add((load, priority, monitor, onBehalfOf ?? modId));
        }

        public void Edit(Action<IAssetData> apply, AssetEditPriority priority = AssetEditPriority.Default, string? onBehalfOf = null)
        {
            ArgumentNullException.ThrowIfNull(apply);
            CheckOwner(onBehalfOf);
            request.Edits.Add((apply, priority, monitor, onBehalfOf ?? modId));
        }

        private void CheckOwner(string? id)
        {
            if (id != null && !ownsPack(id))
                throw new ArgumentException($"The mod does not own content pack '{id}'.", nameof(id));
        }
    }
}

namespace Juniboot
{
    using StardewModdingAPI;
    using StardewModdingAPI.Events;

    internal partial class AssetName : IAssetName
    {
        internal static string Normalize(string name) =>
            string.Join('/', name.Replace('\\', '/').Trim().Split('/', StringSplitOptions.RemoveEmptyEntries));

        internal AssetName(string name, string? locale = null)
        {
            Name = Normalize(name);
            LocaleCode = locale;
            BaseName = locale == null ? Name : Name[..^(locale.Length + 1)];
        }

        public string Name { get; }
        public string BaseName { get; }
        public string? LocaleCode { get; }
        public IAssetName GetBaseAssetName() => LocaleCode == null ? this : new AssetName(BaseName);
        public bool IsEquivalentTo(string? name, bool useBaseName = false) => name != null
            && string.Equals(useBaseName ? BaseName : Name, Normalize(name), StringComparison.OrdinalIgnoreCase);
        public bool IsEquivalentTo(IAssetName? name, bool useBaseName = false) =>
            IsEquivalentTo(useBaseName ? name?.BaseName : name?.Name, useBaseName);

        public bool StartsWith(string? prefix, bool allowPartialWord = true, bool allowSubfolder = true)
        {
            if (prefix == null)
                return false;
            string normalized = Normalize(prefix);
            if (prefix.TrimEnd().EndsWith('/') || prefix.TrimEnd().EndsWith('\\'))
                normalized += "/";
            if (!Name.StartsWith(normalized, StringComparison.OrdinalIgnoreCase))
                return false;
            var suffix = Name.AsSpan(normalized.Length);
            return (allowSubfolder || suffix.IndexOf('/') < 0)
                && (allowPartialWord || normalized.EndsWith('/') || suffix.IsEmpty || !char.IsLetterOrDigit(suffix[0]));
        }

        public bool IsDirectlyUnderPath(string? folder)
        {
            int slash = Name.LastIndexOf('/');
            return folder != null && slash >= 0
                && string.Equals(Normalize(folder), Name[..slash], StringComparison.OrdinalIgnoreCase);
        }

        public bool Equals(IAssetName? other) => IsEquivalentTo(other);
        public override bool Equals(object? other) => other is IAssetName asset && Equals(asset);
        public override int GetHashCode() => StringComparer.OrdinalIgnoreCase.GetHashCode(Name);
        public override string ToString() => Name;
    }

    internal sealed record AssetInfo(IAssetName Name, Type DataType) : IAssetInfo
    {
        public IAssetName NameWithoutLocale => Name is AssetName local ? local.GetBaseAssetName() : new AssetName(Name.BaseName);
        public string? Locale => Name.LocaleCode;
    }

    internal sealed partial class AssetData : IAssetData
    {
        private readonly AssetInfo info;
        internal AssetData(AssetInfo info, object data) => (this.info, Data) = (info, data);
        public object Data { get; private set; }
        public IAssetName Name => info.Name;
        public IAssetName NameWithoutLocale => info.NameWithoutLocale;
        public Type DataType => info.DataType;
        public string? Locale => info.Locale;
        public T GetData<T>() => (T)Data;

        public void ReplaceWith(object value)
        {
            ArgumentNullException.ThrowIfNull(value);
            if (!DataType.IsInstanceOfType(value))
                throw new InvalidCastException($"Asset '{Name}' requires {DataType.FullName}.");
            Data = value;
        }

        public IAssetDataForDictionary<TKey, TValue> AsDictionary<TKey, TValue>()
        {
            if (Data is not IDictionary<TKey, TValue>)
                throw new InvalidOperationException($"Asset '{Name}' is not a dictionary of the requested type.");
            return new DictionaryData<TKey, TValue>(this);
        }

        private sealed record DictionaryData<TKey, TValue>(AssetData Asset) : IAssetDataForDictionary<TKey, TValue>
        {
            public IDictionary<TKey, TValue> Data => Asset.GetData<IDictionary<TKey, TValue>>();
            public string? Locale => Asset.Locale;
            public IAssetName Name => Asset.Name;
            public IAssetName NameWithoutLocale => Asset.NameWithoutLocale;
            public Type DataType => Asset.DataType;
            public void ReplaceWith(IDictionary<TKey, TValue> value) => Asset.ReplaceWith(value);
        }
    }

    internal sealed class AssetRequest
    {
        internal AssetRequest(AssetInfo info) => Info = info;
        internal AssetInfo Info { get; }
        internal List<(Func<object> Apply, AssetLoadPriority Priority, IMonitor Monitor, string Owner)> Loads { get; } = new();
        internal List<(Action<IAssetData> Apply, AssetEditPriority Priority, IMonitor Monitor, string Owner)> Edits { get; } = new();

        internal object Resolve(Func<object> loadOriginal, Action<object> own)
        {
            object? value = null;
            if (Loads.Count > 0)
            {
                int selected = 0, exclusive = 0;
                for (int i = 0; i < Loads.Count; i++)
                {
                    if (Loads[i].Priority > Loads[selected].Priority)
                        selected = i;
                    if (Loads[i].Priority == AssetLoadPriority.Exclusive)
                        exclusive++;
                }
                for (int i = 0; i < Loads.Count; i++)
                {
                    var load = Loads[i];
                    if (exclusive > 1 || i != selected)
                    {
                        bool conflict = exclusive > 1 && load.Priority == AssetLoadPriority.Exclusive;
                        if (conflict)
                            load.Monitor.Log($"Conflicting exclusive loads for '{Info.Name}'.", LogLevel.Error);
                        RuntimeDiagnostics.Asset(Info.Name.Name, load.Owner, conflict ? "conflict" : "skipped load",
                            priority: (int)load.Priority);
                        continue;
                    }
                    using var timing = RuntimeDiagnostics.Measure("asset load", load.Owner, Info.Name.Name);
                    try
                    {
                        value = load.Apply();
                        if (!Info.DataType.IsInstanceOfType(value))
                            throw new InvalidCastException($"Asset '{Info.Name}' requires {Info.DataType.FullName}.");
                        RuntimeDiagnostics.Asset(Info.Name.Name, load.Owner, "loaded", priority: (int)load.Priority);
                    }
                    catch (Exception error)
                    {
                        value = null;
                        RuntimeDiagnostics.Asset(Info.Name.Name, load.Owner, "load failed", error.Message, (int)load.Priority);
                        load.Monitor.Log(error.ToString(), LogLevel.Error);
                    }
                }
            }

            if (value != null)
                own(value);
            else if (Loads.Count > 0 || Edits.Count > 0)
                RuntimeDiagnostics.Asset(Info.Name.Name, "Stardew Valley", "base asset");
            object initial = value ?? loadOriginal();
            if (Edits.Count == 0)
                return initial;

            var asset = new AssetData(Info, initial);
            foreach (var edit in Edits.OrderBy(edit => edit.Priority))
            {
                object previous = asset.Data;
                using var timing = RuntimeDiagnostics.Measure("asset edit", edit.Owner, Info.Name.Name);
                try
                {
                    edit.Apply(asset);
                    RuntimeDiagnostics.Asset(Info.Name.Name, edit.Owner, "edited", priority: (int)edit.Priority);
                }
                catch (Exception error)
                {
                    RuntimeDiagnostics.Asset(Info.Name.Name, edit.Owner, "edit failed", error.Message, (int)edit.Priority);
                    edit.Monitor.Log(error.ToString(), LogLevel.Error);
                }
                if (!ReferenceEquals(asset.Data, previous))
                    own(asset.Data);
            }
            return asset.Data;
        }
    }
}
