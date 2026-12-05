using System.Collections;
using System.Collections.Concurrent;
using System.Reflection;
using System.Text.RegularExpressions;
using StardewValley;

namespace StardewModdingAPI
{
    public partial interface IModHelper
    {
        ITranslationHelper Translation { get; }
    }

    public partial interface IContentPack
    {
        ITranslationHelper Translation { get; }
    }

    public interface ITranslationHelper
    {
        LocalizedContentManager.LanguageCode LocaleEnum { get; }
        string Locale { get; }
        Translation Get(string key);
        Translation Get(string key, object? tokens);
    }

    public sealed class Translation
    {
        private static readonly Regex TokenPattern = new(@"{{([ \w.\-]+)}}", RegexOptions.CultureInvariant);
        private readonly string key;
        private readonly string? text;
        private readonly IReadOnlyDictionary<string, string?>? tokens;
        private readonly string? fallback;
        private readonly bool placeholder;
        private readonly bool genderSwitch;

        internal Translation(string key, string? text, IReadOnlyDictionary<string, string?>? tokens = null,
            string? fallback = null, bool placeholder = true, bool genderSwitch = true)
        {
            (this.key, this.text, this.tokens, this.fallback) = (key, text, tokens, fallback);
            (this.placeholder, this.genderSwitch) = (placeholder, genderSwitch);
        }

        public bool HasValue() => !string.IsNullOrEmpty(text);
        public Translation Default(string? value) => new(key, text, tokens, value, placeholder, genderSwitch);
        public Translation UsePlaceholder(bool use) => new(key, text, tokens, fallback, use, genderSwitch);
        public Translation ApplyGenderSwitchBlocks(bool apply) => new(key, text, tokens, fallback, placeholder, apply);

        public override string ToString()
        {
            string? result = HasValue() ? text : fallback ?? (placeholder ? $"(no translation:{key})" : text);
            if (string.IsNullOrEmpty(result))
                return result!;
            if (tokens != null)
                result = TokenPattern.Replace(result, match => tokens.TryGetValue(match.Groups[1].Value.Trim(), out var value)
                    ? value ?? "" : match.Value);
            return genderSwitch ? Dialogue.applyGenderSwitchBlocks(Game1.player?.Gender ?? default, result) : result;
        }

        public static implicit operator string(Translation value) => value?.ToString()!;
    }
}

namespace Juniboot
{
    using StardewModdingAPI;

    internal sealed class CompatibilityTranslations : ITranslationHelper
    {
        private readonly string root;
        private readonly ConcurrentDictionary<string, Dictionary<string, string?>> locales = new(StringComparer.OrdinalIgnoreCase);

        internal CompatibilityTranslations(string root) => this.root = root;

        public string Locale => LocalizedContentManager.CurrentLanguageString;
        public LocalizedContentManager.LanguageCode LocaleEnum => LocalizedContentManager.CurrentLanguageCode;
        public Translation Get(string key) => Get(key, null);

        public Translation Get(string key, object? tokens)
        {
            ArgumentNullException.ThrowIfNull(key);
            string locale = Locale;
            string? text = ForLocale(locale, key);
            int separator = locale.IndexOf('-');
            if (string.IsNullOrEmpty(text) && separator >= 0)
                text = ForLocale(locale[..separator], key);
            if (string.IsNullOrEmpty(text))
                text = ForLocale("default", key);
            return new Translation(key, text, tokens == null ? null : ReadTokens(tokens));
        }

        private string? ForLocale(string locale, string key) => locales.GetOrAdd(locale, ReadLocale).GetValueOrDefault(key);

        private Dictionary<string, string?> ReadLocale(string locale)
        {
            var entries = CompatibilityData.Read<Dictionary<string, string?>>(PackageFiles.Find(root, $"i18n/{locale}.json"));
            var result = new Dictionary<string, string?>(StringComparer.OrdinalIgnoreCase);
            if (entries != null)
                foreach (var (key, value) in entries)
                    result[key.Trim()] = value;
            return result;
        }

        private static Dictionary<string, string?> ReadTokens(object source)
        {
            var result = new Dictionary<string, string?>(StringComparer.OrdinalIgnoreCase);
            if (source is IDictionary dictionary)
            {
                foreach (DictionaryEntry item in dictionary)
                    if (item.Key.ToString() is { } key)
                        result[key.Trim()] = item.Value?.ToString();
                return result;
            }

            const BindingFlags flags = BindingFlags.Public | BindingFlags.Instance;
            var type = source.GetType();
            foreach (var property in type.GetProperties(flags))
                if (property.CanRead && property.GetIndexParameters().Length == 0)
                    result[property.Name] = property.GetValue(source)?.ToString();
            foreach (var field in type.GetFields(flags))
                result[field.Name] = field.GetValue(source)?.ToString();
            return result;
        }
    }

    internal sealed partial class CompatibilitySession
    {
        private sealed partial class Helper
        {
            private ITranslationHelper? translation;
            public ITranslationHelper Translation => translation ??= new CompatibilityTranslations(DirectoryPath);
        }
    }

    internal sealed partial class OwnedContentPacks
    {
        internal sealed partial class ContentPack
        {
            private ITranslationHelper? translation;
            public ITranslationHelper Translation => translation ??= new CompatibilityTranslations(DirectoryPath);
        }
    }
}
