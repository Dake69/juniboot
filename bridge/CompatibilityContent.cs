namespace StardewModdingAPI
{
    public interface IContentPackHelper
    {
        IEnumerable<IContentPack> GetOwned();
    }

    public partial interface IContentPack
    {
        string DirectoryPath { get; }
        IManifest Manifest { get; }
        IModContentHelper ModContent { get; }
        bool HasFile(string path);
        T? ReadJsonFile<T>(string path) where T : class;
        void WriteJsonFile<T>(string path, T? data) where T : class;
    }

    public interface IModContentHelper
    {
        T Load<T>(string relativePath) where T : notnull;
        IAssetName GetInternalAssetName(string relativePath);
        IAssetData GetPatchHelper<T>(T data, string? relativePath = null) where T : notnull;
    }
}

namespace Juniboot
{
    using StardewModdingAPI;

    internal interface IPackageAssetService
    {
        T LoadPackageAsset<T>(string packageId, string root, string relativePath) where T : notnull;
        void InvalidateBaseAssets(IEnumerable<string> names);
    }

    internal sealed class ModContentHelper : IModContentHelper
    {
        private readonly CompatibilitySession session;
        private readonly string id;
        private readonly string directory;

        internal ModContentHelper(CompatibilitySession session, string id, string directory) =>
            (this.session, this.id, this.directory) = (session, id, directory);

        private IPackageAssetService Runtime => session.PackageAssets
            ?? throw new InvalidOperationException("Package assets are unavailable before game initialization.");

        public T Load<T>(string relativePath) where T : notnull => Runtime.LoadPackageAsset<T>(id, directory, relativePath);
        public IAssetName GetInternalAssetName(string relativePath) => session.RegisterAsset(id, directory, relativePath);
        public IAssetData GetPatchHelper<T>(T data, string? relativePath = null) where T : notnull =>
            new AssetData(new AssetInfo(new AssetName(relativePath == null ? typeof(T).Name : PackageFiles.Normalize(relativePath)),
                typeof(T)), data);
    }

    internal sealed partial class OwnedContentPacks : IContentPackHelper
    {
        private readonly CompatibilitySession session;
        private readonly IEnumerable<PlannedMod> packs;
        private readonly string owner;
        private readonly HashSet<string> ready;

        internal OwnedContentPacks(CompatibilitySession session, IEnumerable<PlannedMod> packs, string owner, HashSet<string> ready)
        {
            this.session = session;
            this.packs = packs;
            this.owner = owner;
            this.ready = ready;
        }

        private IEnumerable<PlannedMod> AvailablePacks() => packs
            .Where(pack => pack.Requires.All(dependency =>
                string.Equals(dependency, owner, StringComparison.OrdinalIgnoreCase) || ready.Contains(dependency)));

        internal bool Owns(string id) =>
            AvailablePacks().Any(pack => string.Equals(pack.Id, id, StringComparison.OrdinalIgnoreCase));

        public IEnumerable<IContentPack> GetOwned() => AvailablePacks()
            .Select(pack => session.Registry.GetContentPack(pack.Id)!);

        internal sealed partial class ContentPack : IContentPack
        {
            private readonly CompatibilityData data;
            internal ContentPack(CompatibilitySession session, IManifest manifest, string directory)
            {
                string id = manifest.UniqueID;
                DirectoryPath = directory;
                ModContent = new ModContentHelper(session, id, directory);
                Manifest = manifest;
                data = new CompatibilityData(directory, session.ConfigPath(id, directory), id);
            }

            public string DirectoryPath { get; }
            public IManifest Manifest { get; }
            public IModContentHelper ModContent { get; }

            public bool HasFile(string path) => data.HasFile(path);
            public T? ReadJsonFile<T>(string path) where T : class => data.ReadJsonFile<T>(path);
            public void WriteJsonFile<T>(string path, T? value) where T : class => data.WriteJsonFile(path, value);
        }
    }

    internal static class PackageFiles
    {
        internal static string Normalize(string path)
        {
            var parts = path.Split(new[] { '/', '\\' });
            if (parts.Any(part => part is "" or "." or ".." || part.Contains(':')))
                throw new InvalidOperationException($"Expected a relative content-pack file path: {path}");
            return string.Join('/', parts);
        }

        internal static string? Find(string directory, string path)
        {
            string current = directory;
            foreach (string part in Normalize(path).Split('/'))
            {
                if (!Directory.Exists(current))
                    return null;
                var entries = Directory.EnumerateFileSystemEntries(current)
                    .Where(entry => string.Equals(Path.GetFileName(entry), part, StringComparison.OrdinalIgnoreCase))
                    .Take(2).ToArray();
                if (entries.Length == 0)
                    return null;
                if (entries.Length > 1)
                    throw new IOException($"Ambiguous content-pack file path: {path}");
                current = entries[0];
                if ((File.GetAttributes(current) & FileAttributes.ReparsePoint) != 0)
                    throw new IOException($"Content-pack paths cannot follow symbolic links: {path}");
            }
            return File.Exists(current) ? current : null;
        }
    }
}
