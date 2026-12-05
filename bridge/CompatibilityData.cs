using System.Security.Cryptography;
using System.Text;
using Newtonsoft.Json;

namespace StardewModdingAPI
{
    public interface IDataHelper
    {
        T? ReadJsonFile<T>(string path) where T : class;
        void WriteJsonFile<T>(string path, T? data) where T : class;
        T? ReadGlobalData<T>(string key) where T : class;
        void WriteGlobalData<T>(string key, T? data) where T : class;
        T? ReadSaveData<T>(string key) where T : class;
        void WriteSaveData<T>(string key, T? data) where T : class;
    }
}

namespace Juniboot
{
    using StardewModdingAPI;

    internal sealed class CompatibilityData : IDataHelper
    {
        private readonly string package;
        private readonly string files;
        private readonly string global;
        private readonly string config;
        private readonly string modId;

        internal CompatibilityData(string package, string config, string modId)
        {
            this.package = package;
            this.config = config;
            this.modId = modId;
            string directory = Path.GetDirectoryName(config)!;
            files = Path.Combine(directory, "files");
            global = Path.Combine(directory, "global");
        }

        public T? ReadSaveData<T>(string key) where T : class
        {
            var json = SaveWorld.ReadSaveValue(SaveKey(key));
            return json == null ? null : JsonConvert.DeserializeObject<T>(json, CompatibilityJson.Settings);
        }

        public void WriteSaveData<T>(string key, T? data) where T : class =>
            SaveWorld.WriteSaveValue(SaveKey(key), data == null ? null : JsonConvert.SerializeObject(data,
                Formatting.None, CompatibilityJson.Settings));

        private static ICompatibilityWorld SaveWorld => Context.World ??
            throw new InvalidOperationException("The game has no active save.");

        private string SaveKey(string key)
        {
            ArgumentNullException.ThrowIfNull(key);
            if (key.Length == 0 || key.Any(ch =>
                !(ch is >= 'a' and <= 'z' or >= 'A' and <= 'Z' or >= '0' and <= '9' or '.' or '-' or '_')))
                throw new ArgumentException("Save data keys must use letters, numbers, '.', '-' or '_'.", nameof(key));
            // The save's public custom-data field uses this namespace for existing mod saves.
            return $"smapi/mod-data/{modId}/{key}".ToLowerInvariant();
        }

        public T? ReadJsonFile<T>(string path) where T : class
        {
            string relative = PackageFiles.Normalize(path);
            string staged = WritableFile(relative);
            return File.Exists(staged) ? Read<T>(staged) : Read<T>(PackageFiles.Find(package, relative));
        }

        public void WriteJsonFile<T>(string path, T? data) where T : class
        {
            string destination = WritableFile(PackageFiles.Normalize(path));
            // A null overlay also hides shipped defaults on later launches.
            Write(destination, data);
        }

        public T? ReadGlobalData<T>(string key) where T : class => Read<T>(GlobalFile(key));

        public void WriteGlobalData<T>(string key, T? data) where T : class
        {
            string path = GlobalFile(key);
            if (data == null)
            {
                if (File.Exists(path))
                    File.Delete(path);
            }
            else
                Write(path, data);
        }

        internal bool HasFile(string path) => File.Exists(WritableFile(PackageFiles.Normalize(path)))
            || PackageFiles.Find(package, path) != null;

        private string WritableFile(string relative) => relative.Equals("config.json", StringComparison.OrdinalIgnoreCase)
            ? config : Path.Combine(files, relative.ToLowerInvariant());

        private string GlobalFile(string key)
        {
            ArgumentNullException.ThrowIfNull(key);
            return Path.Combine(global, Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(key))) + ".json");
        }

        internal static T? Read<T>(string? file) where T : class
        {
            if (file == null || !File.Exists(file))
                return null;
            string json = File.ReadAllText(file);
            return string.IsNullOrWhiteSpace(json) ? null : JsonConvert.DeserializeObject<T>(json, CompatibilityJson.Settings);
        }

        internal static void Write<T>(string path, T? data) where T : class
        {
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            string temporary = path + "." + Guid.NewGuid().ToString("N") + ".tmp";
            try
            {
                File.WriteAllText(temporary, JsonConvert.SerializeObject(data, CompatibilityJson.Settings));
                File.Move(temporary, path, overwrite: true);
            }
            finally
            {
                File.Delete(temporary);
            }
        }
    }
}
