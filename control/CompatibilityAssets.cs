using System.Buffers.Binary;
using System.Globalization;
using System.IO.Compression;
using System.Reflection;
using System.Runtime.InteropServices;
using HarmonyLib;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Content;
using Microsoft.Xna.Framework.Graphics;
using StardewModdingAPI;
using StardewModdingAPI.Framework.ContentManagers;
using StardewValley;
using xTile;
using xTile.Format;
using Language = StardewValley.LocalizedContentManager.LanguageCode;

namespace Juniboot.Control;

internal sealed class CompatibilityAssets : IGameContentHelper, IPackageAssetService
{
    private static CompatibilityAssets installed = null!;
    private readonly CompatibilitySession session;
    private readonly List<WeakReference<Manager>> managers = new();
    private readonly object gate = new();
    private readonly Dictionary<string, Language> locales = new(StringComparer.OrdinalIgnoreCase);
    private string locale;
    private readonly DevelopmentAssets? development =
        Environment.GetEnvironmentVariable("JUNIBOOT_DEV_QUEUE") is { Length: > 0 } directory ? new(directory) : null;
    private readonly TexturePrefetch? prefetch = Environment.GetEnvironmentVariable("JUNIBOOT_PREFETCH") == "0" ? null : new();
    private readonly Dictionary<string, string[]> mapTilesheets = new(StringComparer.OrdinalIgnoreCase);

    private CompatibilityAssets(CompatibilitySession session)
    {
        this.session = session;
        locale = LocalizedContentManager.CurrentLanguageString;
        foreach (var language in Enum.GetValues<Language>())
        {
            if (language != Language.mod)
                locales[LocalizedContentManager.LanguageCodeString(language)] = language;
        }
    }

    public static void Install(CompatibilitySession session)
    {
        var factory = AccessTools.DeclaredMethod(typeof(Game1), "CreateContentManager",
            new[] { typeof(IServiceProvider), typeof(string) })
            ?? throw new MissingMethodException(typeof(Game1).FullName, "CreateContentManager");
        installed = new CompatibilityAssets(session);
        var harmony = new Harmony("juniboot.compatibility.content");
        harmony.Patch(factory, prefix: new HarmonyMethod(typeof(CompatibilityAssets), nameof(CreateGameManager)));
        // The XNB writer serializes members in declaration order. Earlier .NET 6 token
        // resolution by a mod can reorder the reflection results used by MonoGame.
        var contentExtensions = typeof(ContentManager).Assembly.GetType(
            "Microsoft.Xna.Framework.Content.ContentExtensions", throwOnError: true)!;
        harmony.Patch(AccessTools.DeclaredMethod(contentExtensions, "GetAllFields"),
            postfix: new HarmonyMethod(typeof(CompatibilityAssets), nameof(SortFields)));
        harmony.Patch(AccessTools.DeclaredMethod(contentExtensions, "GetAllProperties"),
            postfix: new HarmonyMethod(typeof(CompatibilityAssets), nameof(SortProperties)));
        TiledDisplay.Install(harmony);
        LocalizedContentManager.OnLanguageChange += installed.OnLocaleChanged;
        session.GameContent = installed;
        session.PackageAssets = installed;
        ModAssets.RequestInvalidation = installed.InvalidateCache;
    }

    private static void SortFields(FieldInfo[] __result) =>
        Array.Sort(__result, static (a, b) => a.MetadataToken.CompareTo(b.MetadataToken));

    private static void SortProperties(PropertyInfo[] __result) =>
        Array.Sort(__result, static (a, b) => a.MetadataToken.CompareTo(b.MetadataToken));

    private static bool CreateGameManager(IServiceProvider __0, string __1, ref LocalizedContentManager __result)
    {
        if (!TextureBundle.IsGameContent(__1))
            return true;
        __result = installed.CreateManager(__0, __1, CultureInfo.CurrentCulture);
        return false;
    }

    private Manager CreateManager(IServiceProvider services, string root, CultureInfo culture)
    {
        lock (gate)
        {
            var manager = new Manager(this, services, root, culture);
            managers.RemoveAll(reference => !reference.TryGetTarget(out _));
            managers.Add(new(manager));
            return manager;
        }
    }

    public Language CurrentLocaleConstant => LocalizedContentManager.CurrentLanguageCode;

    public string CurrentLocale => LocalizedContentManager.CurrentLanguageString;

    public IAssetName ParseAssetName(string rawName)
    {
        ArgumentNullException.ThrowIfNull(rawName);
        string normalized = AssetName.Normalize(rawName);
        if (normalized.Length == 0 || rawName.TrimStart().StartsWith('/') || rawName.TrimStart().StartsWith('\\')
            || normalized.Contains(':') || normalized.Split('/').Any(part => part is "." or ".."))
            throw new ArgumentException($"Expected an asset name relative to the game Content folder: {rawName}", nameof(rawName));
        return ParseResolvedName(normalized);
    }

    private AssetName ParseResolvedName(string name)
    {
        if (name.StartsWith("Mods/", StringComparison.OrdinalIgnoreCase))
            return new AssetName(name);
        int dot = name.LastIndexOf('.');
        string? ending = dot > name.LastIndexOf('/') ? name[(dot + 1)..] : null;
        if (ending != null && locales.TryGetValue(ending, out var language))
            return new AssetName(name, ending, language);
        return ending != null && string.Equals(ending, CurrentLocale, StringComparison.OrdinalIgnoreCase)
            ? new AssetName(name, ending, CurrentLocaleConstant) : new AssetName(name);
    }

    public T Load<T>(string assetName) where T : notnull => Load<T>(ParseAssetName(assetName));

    public T Load<T>(IAssetName assetName) where T : notnull
    {
        var name = ParseAssetName(assetName.Name);
        var content = Game1.content ?? throw new InvalidOperationException("Stardew content is not initialized.");
        return name.LocaleCode == null
            ? content.Load<T>(name.Name)
            : content.LoadImpl<T>(name.BaseName, name.Name, name.LanguageCode ?? CurrentLocaleConstant);
    }

    public T LoadPackageAsset<T>(string packageId, string root, string relativePath) where T : notnull
    {
        lock (gate)
        {
            var name = session.RegisterAsset(packageId, root, relativePath);
            var asset = ResolvePackageAsset(name.Name)
                ?? throw new ContentLoadException($"Asset '{relativePath}' was not found in '{packageId}'.");
            return (T)ReadPackageAsset<T>(asset);
        }
    }

    private PackageAsset? ResolvePackageAsset(string name)
    {
        if (!name.StartsWith("Mods/", StringComparison.OrdinalIgnoreCase))
            return null;
        var parts = name.Split('/', 3);
        if (parts.Length != 3 || !string.Equals(parts[0], "Mods", StringComparison.OrdinalIgnoreCase)
            || session.GetPackageAssetRoot(parts[1]) is not { } root)
            return null;
        if (development?.TryGet(name, out var payload) == true)
        {
            if (payload == null)
                return null;
            string relative = PackageFiles.Normalize(parts[2]);
            return new PackageAsset(parts[1], root, Path.Combine(root, relative), payload);
        }
        var file = PackageFiles.Find(root, parts[2]) ?? PackageFiles.Find(root, parts[2] + ".xnb");
        return file == null ? null : new PackageAsset(parts[1], root, file);
    }

    private object ReadPackageAsset<T>(PackageAsset asset) where T : notnull
    {
        var type = typeof(T);
        string path = asset.Payload?.File ?? asset.File;
        development?.Observe($"Mods/{asset.PackageId}/{Path.GetRelativePath(asset.Root, asset.File).Replace('\\', '/')}");
        using var timing = RuntimeDiagnostics.IsRecording
            ? RuntimeDiagnostics.Measure("package read", asset.PackageId, Path.GetRelativePath(asset.Root, asset.File))
            : default;
        switch (Path.GetExtension(path).ToLowerInvariant())
        {
            case ".json":
                return CompatibilityJson.ReadFile(path, type)
                    ?? throw new InvalidDataException($"Empty asset: '{path}'.");
            case ".png" when type == typeof(IRawTextureData):
                if (ReadPreparedTexture(asset) is { } raw)
                    return raw;
                using (var texture = LoadPng(path))
                {
                    var pixels = new Color[checked(texture.Width * texture.Height)];
                    texture.GetData(pixels);
                    for (int i = 0; i < pixels.Length; i++)
                    {
                        var pixel = pixels[i];
                        pixels[i] = Color.FromNonPremultiplied(pixel.R, pixel.G, pixel.B, pixel.A);
                    }
                    return new RawTexture(texture.Width, texture.Height, pixels);
                }
            case ".png" when type.IsAssignableFrom(typeof(Texture2D)):
                if (ReadPreparedTexture(asset) is { } prepared)
                {
                    var texture = new Texture2D(Game1.graphics.GraphicsDevice, prepared.Width, prepared.Height);
                    try
                    {
                        texture.SetData(prepared.Data);
                        return texture;
                    }
                    catch
                    {
                        texture.Dispose();
                        throw;
                    }
                }
                return LoadPng(path);
            case ".tmx" when type.IsAssignableFrom(typeof(Map)):
                if (asset.Payload?.Prepared is { } developmentMap)
                    return BindMapTextures(asset, FormatManager.Instance.LoadMap(developmentMap));
                string transformed = Path.Combine(AppContext.BaseDirectory, "Juniboot", "Tiled",
                    Path.GetFileName(asset.Root), Path.GetRelativePath(asset.Root, asset.File));
                if (File.Exists(transformed + ".error"))
                    throw new ContentLoadException($"Unable to compile '{path}': {File.ReadAllText(transformed + ".error")}");
                return BindMapTextures(asset, FormatManager.Instance.LoadMap(transformed + ".tbin"));
            case ".tbin" when type.IsAssignableFrom(typeof(Map)):
                return BindMapTextures(asset, FormatManager.Instance.LoadMap(path));
            case ".xnb" when Game1.content is Manager game:
                var name = session.RegisterAsset(asset.PackageId, asset.Root, Path.GetRelativePath(asset.Root, asset.File));
                var loaded = game.ReadXnb<T>(name.Name);
                return loaded is Map map ? BindMapTextures(asset, map) : loaded;
            default:
                throw new ContentLoadException($"Unsupported package asset '{path}' for {type.Name}.");
        }
    }

    private static Texture2D LoadPng(string path)
    {
        using var stream = File.OpenRead(path);
        if (stream.Length > 64L * 1024 * 1024)
            throw new InvalidDataException($"PNG exceeds 64 MiB: '{path}'.");
        Span<byte> header = stackalloc byte[24];
        ReadFully(stream, header);
        uint width = BinaryPrimitives.ReadUInt32BigEndian(header[16..20]);
        uint height = BinaryPrimitives.ReadUInt32BigEndian(header[20..24]);
        if (BinaryPrimitives.ReadUInt64BigEndian(header) != 0x89504E470D0A1A0A
            || BinaryPrimitives.ReadUInt32BigEndian(header[8..12]) != 13
            || BinaryPrimitives.ReadUInt32BigEndian(header[12..16]) != 0x49484452
            || width == 0 || height == 0 || (ulong)width * height > 4096UL * 4096)
            throw new InvalidDataException($"Invalid PNG header or dimensions: '{path}'.");
        stream.Position = 0;
        return Texture2D.FromStream(Game1.graphics.GraphicsDevice, stream);
    }

    private RawTexture? ReadPreparedTexture(PackageAsset asset)
    {
        if (GetPreparedFile(asset) is not { } file)
            return null;
        if (prefetch?.Take(file) is { } ready)
        {
            using var hit = RuntimeDiagnostics.Measure("prefetch hit", asset.PackageId, asset.File);
            return ready;
        }
        using var timing = RuntimeDiagnostics.Measure("texture decode", asset.PackageId, asset.File);
        return DecodePreparedTexture(file);
    }

    private static string? GetPreparedFile(PackageAsset asset)
    {
        if (asset.Payload != null)
            return asset.Payload.Prepared;
        string relative = Path.GetRelativePath(asset.Root, asset.File);
        string file = Path.Combine(AppContext.BaseDirectory, "Juniboot", "Textures", Path.GetFileName(asset.Root),
            relative + ".rgba.deflate");
        return File.Exists(file) && File.GetLastWriteTimeUtc(file) >= File.GetLastWriteTimeUtc(asset.File) ? file : null;
    }

    internal static RawTexture DecodePreparedTexture(string file)
    {
        using var stream = File.OpenRead(file);
        Span<byte> header = stackalloc byte[12];
        ReadFully(stream, header);
        int width = BinaryPrimitives.ReadInt32LittleEndian(header[4..8]);
        int height = BinaryPrimitives.ReadInt32LittleEndian(header[8..]);
        if (header[0] != 'J' || header[1] != 'B' || header[2] != 'R' || header[3] != 'G'
            || width <= 0 || height <= 0 || (long)width * height > 4096L * 4096)
            throw new InvalidDataException($"Invalid prepared texture '{file}'.");

        var pixels = new Color[width * height];
        using var compressed = new DeflateStream(stream, CompressionMode.Decompress);
        ReadFully(compressed, MemoryMarshal.AsBytes(pixels.AsSpan()));
        if (compressed.ReadByte() != -1)
            throw new InvalidDataException($"Unexpected trailing texture data in '{file}'.");
        return new RawTexture(width, height, pixels);
    }

    private static void ReadFully(Stream input, Span<byte> bytes)
    {
        while (!bytes.IsEmpty)
        {
            int count = input.Read(bytes);
            if (count == 0)
                throw new EndOfStreamException("Incomplete texture.");
            bytes = bytes[count..];
        }
    }

    private Map BindMapTextures(PackageAsset asset, Map map)
    {
        foreach (var sheet in map.TileSheets)
            sheet.ImageSource = GetMapTexture(asset, sheet.ImageSource);
        return map;
    }

    private string GetMapTexture(PackageAsset map, string source)
    {
        string normalized = source.Replace('\\', '/');
        string fullPath = Path.GetFullPath(normalized, Path.GetDirectoryName(map.File)!);
        string relative = Path.GetRelativePath(map.Root, fullPath);
        if (relative != ".." && !relative.StartsWith($"..{Path.DirectorySeparatorChar}", StringComparison.Ordinal)
            && !Path.IsPathRooted(relative))
        {
            if (Path.GetExtension(relative).Length == 0)
                relative += ".png";
            var assetName = session.RegisterAsset(map.PackageId, map.Root, relative);
            if (ResolvePackageAsset(assetName.Name) != null)
                return assetName.Name;
        }
        string name = normalized.EndsWith(".png", StringComparison.OrdinalIgnoreCase) ? normalized[..^4] : normalized;
        if (Path.IsPathRooted(name) || name.Split('/').Any(part => part is "." or ".."))
            name = Path.GetFileName(name);
        string mapped = name.StartsWith("Maps/", StringComparison.OrdinalIgnoreCase) ? name : $"Maps/{name}";
        if (Game1.content is { } content)
        {
            string root = Path.Combine(AppContext.BaseDirectory, content.RootDirectory);
            if (File.Exists(Path.Combine(root, mapped + ".xnb")))
                return mapped;
            if (File.Exists(Path.Combine(root, name + ".xnb")))
                return name;
        }
        return mapped;
    }

    internal static void PrefetchNeighbors(GameLocation current)
    {
        if (installed?.prefetch == null)
            return;
        try
        {
            lock (installed.gate)
            {
                var neighbors = current.warps.Select(warp => warp.TargetName).ToHashSet(StringComparer.OrdinalIgnoreCase);
                foreach (var location in Game1.locations)
                    if (neighbors.Contains(location.NameOrUniqueName))
                        installed.EnqueueMap(location.mapPath.Value);
            }
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or InvalidOperationException)
        {
            Console.Error.WriteLine($"[Juniboot] Texture prefetch skipped: {error.Message}");
        }
    }

    internal static void PollDevelopmentChanges()
    {
        if (installed?.development == null)
            return;
        try
        {
            lock (installed.gate)
            {
                if (installed.development.Poll() is not { Count: > 0 } dirty)
                    return;
                installed.InvalidateAssets(dirty.Select(installed.ParseResolvedName).ToArray());
                if (Context.IsWorldReady && Game1.currentLocation is { } location
                    && dirty.Contains(AssetName.Normalize(location.mapPath.Value)))
                    location.reloadMap();
                Console.Error.WriteLine($"[Juniboot Dev] Refreshed {dirty.Count} resource keys.");
            }
        }
        catch (Exception error)
        {
            Console.Error.WriteLine($"[Juniboot Dev] Resource refresh failed: {error}");
        }
    }

    private void RememberMap(string name, Map map)
    {
        if (prefetch == null && development == null)
            return;
        var sheets = map.TileSheets.Select(sheet => sheet.ImageSource)
            .Where(source => source.StartsWith("Mods/", StringComparison.OrdinalIgnoreCase)).Distinct().ToArray();
        if (development != null)
            foreach (var sheet in sheets)
                development.Link(name, sheet);
        if (prefetch != null)
            mapTilesheets[name] = sheets;
    }

    private void EnqueueMap(string? name)
    {
        if (name == null || !mapTilesheets.TryGetValue(AssetName.Normalize(name), out var sheets))
            return;
        foreach (string sheet in sheets)
            if (ResolvePackageAsset(sheet) is { } package && GetPreparedFile(package) is { } file)
                prefetch!.Enqueue(file);
    }

    public IAssetData GetPatchHelper<T>(T data, string? assetName) where T : notnull =>
        new AssetData(new AssetInfo(assetName == null ? new AssetName(data.GetType().Name) : ParseAssetName(assetName),
            typeof(T)), data);

    public bool InvalidateCache(string assetName) => InvalidateCache(ParseAssetName(assetName));

    public bool InvalidateCache(IAssetName assetName) => InvalidateAssets(new[] { assetName });

    public void InvalidateBaseAssets(IEnumerable<string> names) =>
        InvalidateAssets(names.Select(name => (IAssetName)new AssetName(name)).ToArray());

    public bool InvalidateCache<T>() where T : notnull => InvalidateCache(info => typeof(T).IsAssignableFrom(info.DataType));

    public bool InvalidateCache(Func<IAssetInfo, bool> predicate)
    {
        ArgumentNullException.ThrowIfNull(predicate);
        lock (gate)
        {
            var removed = new HashSet<IAssetName>();
            foreach (var reference in managers.ToArray())
                if (reference.TryGetTarget(out var manager))
                    manager.Invalidate(predicate, removed);
            return RefreshInvalidated(removed);
        }
    }

    private bool InvalidateAssets(IReadOnlyList<IAssetName> names)
    {
        lock (gate)
        {
            var removed = new HashSet<IAssetName>();
            foreach (var reference in managers.ToArray())
                if (reference.TryGetTarget(out var manager))
                    foreach (var name in names)
                        manager.Invalidate(name, removed);
            return RefreshInvalidated(removed);
        }
    }

    private static bool RefreshInvalidated(HashSet<IAssetName> removed)
    {
        if (Game1.content is { } content)
            RefreshGameData(content, removed);
        return removed.Count > 0;
    }

    private static void RefreshGameData(LocalizedContentManager content, HashSet<IAssetName> removed)
    {
        bool resetItems = false;
        foreach (var name in removed)
        {
            switch (name.BaseName.ToLowerInvariant())
            {
                case "data/achievements": Game1.achievements = DataLoader.Achievements(content); break;
                case "data/buildings": Game1.buildingData = DataLoader.Buildings(content); break;
                case "data/characters": Game1.characterData = DataLoader.Characters(content); break;
                case "data/cookingrecipes": CraftingRecipe.cookingRecipes = DataLoader.CookingRecipes(content); break;
                case "data/craftingrecipes": CraftingRecipe.craftingRecipes = DataLoader.CraftingRecipes(content); break;
                case "data/crops": Game1.cropData = DataLoader.Crops(content); break;
                case "data/farmanimals": Game1.farmAnimalData = DataLoader.FarmAnimals(content); break;
                case "data/floorsandpaths": Game1.floorPathData = DataLoader.FloorsAndPaths(content); break;
                case "data/fruittrees": Game1.fruitTreeData = DataLoader.FruitTrees(content); break;
                case "data/jukeboxtracks": Game1.jukeboxTrackData = DataLoader.JukeboxTracks(content); break;
                case "data/locations": Game1.locationData = DataLoader.Locations(content); break;
                case "data/locationcontexts": Game1.locationContextData = DataLoader.LocationContexts(content); break;
                case "data/npcgifttastes": Game1.NPCGiftTastes = DataLoader.NpcGiftTastes(content); break;
                case "data/bigcraftables": Game1.bigCraftableData = DataLoader.BigCraftables(content); resetItems = true; break;
                case "data/objects": Game1.objectData = DataLoader.Objects(content); resetItems = true; break;
                case "data/pants": Game1.pantsData = DataLoader.Pants(content); resetItems = true; break;
                case "data/pets": Game1.petData = DataLoader.Pets(content); resetItems = true; break;
                case "data/shirts": Game1.shirtData = DataLoader.Shirts(content); resetItems = true; break;
                case "data/tools": Game1.toolData = DataLoader.Tools(content); resetItems = true; break;
                case "data/weapons": Game1.weaponData = DataLoader.Weapons(content); resetItems = true; break;
                case "data/boots":
                case "data/furniture":
                case "data/hats": resetItems = true; break;
                case "data/triggeractions": StardewValley.Triggers.TriggerActionManager.ResetDataCache(); break;
            }
        }
        if (resetItems)
            ItemRegistry.ResetCache();
    }

    private void OnLocaleChanged(Language _)
    {
        string current = CurrentLocale;
        string previous = locale;
        locale = current;
        if (!string.Equals(previous, current, StringComparison.OrdinalIgnoreCase))
        {
            InvalidateCache(info => info.Locale != null);
            session.ChangeLocale(previous, current);
        }
    }

    private sealed class Manager : LocalizedContentManager, IContentManager
    {
        private readonly CompatibilityAssets assets;
        private readonly CultureInfo culture;
        private readonly Dictionary<string, AssetInfo> entries = new(StringComparer.OrdinalIgnoreCase);
        private readonly Dictionary<string, HashSet<string>> localized = new(StringComparer.OrdinalIgnoreCase);
        private readonly HashSet<string> loading = new(StringComparer.OrdinalIgnoreCase);
        private readonly HashSet<IDisposable> owned = new(ReferenceEqualityComparer.Instance);

        internal Manager(CompatibilityAssets assets, IServiceProvider services, string root, CultureInfo culture)
            : base(services, root, culture)
        {
            this.assets = assets;
            this.culture = culture;
        }

        public override LocalizedContentManager CreateTemporary() =>
            assets.CreateManager(ServiceProvider, RootDirectory, culture);

        public override bool DoesAssetExist<T>(string? assetName)
        {
            if (string.IsNullOrWhiteSpace(assetName))
                return false;
            lock (assets.gate)
            {
                var name = assets.ParseAssetName(assetName);
                if (LoadedAssets.TryGetValue(name.Name, out var item) && item is T)
                    return true;
                if (base.DoesAssetExist<T>(name.Name) || assets.ResolvePackageAsset(name.Name) != null)
                    return true;
                if (loading.Contains(name.Name))
                    return false;

                loading.Add(name.Name);
                try
                {
                    var request = new AssetRequest(new AssetInfo(name, typeof(T)));
                    assets.session.RequestAsset(request);
                    return request.Loads.Count != 0
                        && request.Loads.Count(load => load.Priority == StardewModdingAPI.Events.AssetLoadPriority.Exclusive) < 2;
                }
                finally
                {
                    loading.Remove(name.Name);
                }
            }
        }

        public override T LoadImpl<T>(string baseAssetName, string localizedAssetName, Language languageCode)
        {
            lock (assets.gate)
            {
                string key = localizedAssetName.Replace('\\', '/');
                if (LoadedAssets.TryGetValue(key, out object? cached) && cached is T ready)
                {
                    assets.development?.Observe(key);
                    return ready;
                }
                if (!loading.Add(key))
                    throw new InvalidOperationException($"Asset '{key}' was requested from its own loader.");
                assets.development?.Begin(key);
                try
                {
                    var request = new AssetRequest(new AssetInfo(assets.ParseResolvedName(key), typeof(T)));
                    assets.session.RequestAsset(request);
                    var result = (T)request.Resolve(ReadOriginal, Track);
                    if (result is Map map)
                        assets.RememberMap(request.Info.Name.BaseName, map);
                    LoadedAssets[key] = result!;
                    entries[key] = request.Info;
                    if (request.Info.Name.LocaleCode != null)
                    {
                        if (!localized.TryGetValue(request.Info.Name.BaseName, out var variants))
                            localized.Add(request.Info.Name.BaseName, variants = new(StringComparer.OrdinalIgnoreCase));
                        variants.Add(key);
                    }
                    return result;

                    object ReadOriginal()
                    {
                        if (assets.ResolvePackageAsset(key) is not { } package)
                            return base.LoadImpl<T>(baseAssetName, localizedAssetName, languageCode)!;
                        var data = assets.ReadPackageAsset<T>(package);
                        Track(data);
                        return data;
                    }
                }
                finally
                {
                    assets.development?.End();
                    loading.Remove(key);
                }
            }
        }

        internal T ReadXnb<T>(string name) where T : notnull => ReadAsset<T>(name, _ => { });

        protected override Stream OpenStream(string assetName)
        {
            if (assets.ResolvePackageAsset(AssetName.Normalize(assetName)) is { } package
                && Path.GetExtension(package.File).Equals(".xnb", StringComparison.OrdinalIgnoreCase))
                return File.OpenRead(package.File);
            return base.OpenStream(assetName);
        }

        public bool IsLoaded(IAssetName name)
        {
            lock (assets.gate)
                return LoadedAssets.ContainsKey(name.Name);
        }

        private void Track(object value)
        {
            if (value is IDisposable resource)
                owned.Add(resource);
        }

        internal void Invalidate(Func<IAssetInfo, bool> predicate, HashSet<IAssetName> removed)
        {
            foreach (var (key, info) in entries.ToArray())
                if (predicate(info))
                    RemoveEntry(key, removed);
        }

        internal void Invalidate(IAssetName name, HashSet<IAssetName> removed)
        {
            RemoveEntry(name.Name, removed);
            if (name.LocaleCode == null && localized.TryGetValue(name.BaseName, out var variants))
                foreach (string key in variants.ToArray())
                    RemoveEntry(key, removed);
        }

        private void RemoveEntry(string key, HashSet<IAssetName> removed)
        {
            if (!entries.Remove(key, out var info))
                return;
            LoadedAssets.Remove(key);
            removed.Add(info.NameWithoutLocale);
            if (info.Name.LocaleCode != null && localized.TryGetValue(info.Name.BaseName, out var variants)
                && variants.Remove(key) && variants.Count == 0)
                localized.Remove(info.Name.BaseName);
            RuntimeDiagnostics.Asset(info.Name.Name, "Juniboot", "invalidated");
        }

        public override void Unload()
        {
            lock (assets.gate)
            {
                base.Unload();
                entries.Clear();
                localized.Clear();
                foreach (var resource in owned)
                    resource.Dispose();
                owned.Clear();
            }
        }
    }

    private sealed record PackageAsset(string PackageId, string Root, string File,
        DevelopmentAssets.Payload? Payload = null);
}
