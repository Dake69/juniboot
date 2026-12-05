using System.Runtime.CompilerServices;
using Newtonsoft.Json;
using Newtonsoft.Json.Converters;
using StardewModdingAPI;
using StardewModdingAPI.Toolkit.Serialization;

namespace Juniboot
{
    internal static partial class CompatibilityJson
    {
        internal static JsonSerializerSettings Settings { get; } = CreateSettings();

        internal static object? ReadFile(string path, Type type)
        {
            using var stream = File.OpenRead(path);
            if (stream.Length > 64L * 1024 * 1024)
                throw new InvalidDataException($"JSON file exceeds 64 MiB: '{path}'.");
            using var text = new StreamReader(stream);
            using var reader = new JsonTextReader(text) { MaxDepth = 128 };
            var serializer = JsonSerializer.Create(Settings);
            serializer.CheckAdditionalContent = true;
            return serializer.Deserialize(reader, type);
        }

        private static JsonSerializerSettings CreateSettings()
        {
            var settings = JsonHelper.CreateDefaultSettings();
            AddGameConverters(settings);
            return settings;
        }

        static partial void AddGameConverters(JsonSerializerSettings settings);
    }
}

namespace StardewModdingAPI.Framework.Logging
{
    [InterpolatedStringHandler]
    public ref struct VerboseLogStringHandler
    {
        private DefaultInterpolatedStringHandler builder;

        public VerboseLogStringHandler(int literalLength, int formattedCount, IMonitor monitor, out bool enabled)
        {
            enabled = monitor.IsVerbose;
            builder = enabled ? new(literalLength, formattedCount) : default;
        }

        public void AppendLiteral(string text) => builder.AppendLiteral(text);
        public void AppendFormatted<T>(T value) => builder.AppendFormatted(value);
        public void AppendFormatted<T>(T value, string? format) => builder.AppendFormatted(value, format);
        public void AppendFormatted<T>(T value, int alignment) => builder.AppendFormatted(value, alignment);
        public void AppendFormatted<T>(T value, int alignment, string? format) => builder.AppendFormatted(value, alignment, format);
        internal string GetFormattedText() => builder.ToStringAndClear();
    }
}

namespace StardewModdingAPI.Framework
{
    public sealed class SCore
    {
        public static SCore Instance { get; } = new();

        // Released Content Patcher versions look this field up by name.
        private readonly Toolkit.ModToolkit Toolkit = new();
        private SCore() { }
    }
}

namespace StardewModdingAPI.Toolkit
{
    public sealed class ModToolkit
    {
        public JsonHelper JsonHelper { get; } = new();
    }
}

namespace StardewModdingAPI.Toolkit.Serialization
{
    public sealed class JsonHelper
    {
        public static JsonSerializerSettings CreateDefaultSettings() => new()
        {
            Formatting = Formatting.Indented,
            ObjectCreationHandling = ObjectCreationHandling.Replace,
            Converters = { new SemanticVersionConverter(), new StringEnumConverter() },
        };

        public JsonSerializer GetSerializer() => JsonSerializer.Create(Juniboot.CompatibilityJson.Settings);

        private sealed class SemanticVersionConverter : JsonConverter<ISemanticVersion>
        {
            public override ISemanticVersion? ReadJson(JsonReader reader, Type objectType, ISemanticVersion? existingValue,
                bool hasExistingValue, JsonSerializer serializer) => reader.TokenType switch
                {
                    JsonToken.String => new SemanticVersion((string)reader.Value!, allowNonStandard: true),
                    JsonToken.Null => null,
                    _ => throw new JsonSerializationException($"Expected a semantic version string at '{reader.Path}'."),
                };

            public override void WriteJson(JsonWriter writer, ISemanticVersion? value, JsonSerializer serializer) =>
                writer.WriteValue(value?.ToString());
        }
    }
}

namespace StardewModdingAPI.Internal
{
    public static class ExceptionHelper
    {
        public static string GetLogSummary(Exception exception) => exception.ToString();
    }
}

namespace StardewModdingAPI.Utilities
{
    public static class PathUtilities
    {
        private static readonly char[] Separators = { '/', '\\' };
        public static char PreferredAssetSeparator => '/';

        public static string[] GetSegments(string? path, int? limit = null) =>
            path?.Split(Separators, limit ?? int.MaxValue, StringSplitOptions.RemoveEmptyEntries) ?? Array.Empty<string>();

        public static string? NormalizeAssetName(string? name) => name == null ? null : Juniboot.AssetName.Normalize(name);

        public static string? NormalizePath(string? path)
        {
            path = path?.Trim();
            if (string.IsNullOrEmpty(path))
                return path;
            var parts = GetSegments(path);
            char separator = Path.DirectorySeparatorChar;
            string root = path.StartsWith(@"\\", StringComparison.Ordinal) ? @"\\"
                : IsSeparator(path[0]) ? separator.ToString() : "";
            string ending = parts.Length > 0 && IsSeparator(path[^1]) ? separator.ToString() : "";
            return root + string.Join(separator, parts) + ending;
        }

        public static bool IsSafeRelativePath(string? path)
        {
            path = path?.Trim();
            return string.IsNullOrEmpty(path) || (!IsSeparator(path[0]) && !Path.IsPathRooted(path)
                && GetSegments(path).All(segment => segment.Trim() != ".." && !segment.Contains(':')));
        }

        private static bool IsSeparator(char value) => value is '/' or '\\';
    }
}
