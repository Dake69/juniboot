using System.Text.Json;

namespace Juniboot;

public sealed class ModSetting<T>
{
    private readonly Func<T> getValue;

    internal ModSetting(Func<T> getValue) => this.getValue = getValue;

    public T Value => getValue();
}

public static class ModSettings
{
    [ThreadStatic]
    internal static ModSettingsRegistration? Registration;

    /// <summary>Register during Initialize and read Value when the mod uses the setting.</summary>
    public static ModSetting<bool> Toggle(string key, string label, bool defaultValue)
    {
        var option = Register(new(key, label, defaultValue ? 1 : 0, 0, 1, IsToggle: true));
        return new(() => option.Value == 1);
    }

    /// <summary>Register a whole number with inclusive bounds during Initialize.</summary>
    public static ModSetting<int> Integer(string key, string label, int defaultValue, int minimum, int maximum)
    {
        if (minimum > defaultValue || defaultValue > maximum)
            throw new ArgumentOutOfRangeException(nameof(defaultValue));

        var option = Register(new(key, label, defaultValue, minimum, maximum, IsToggle: false));
        return new(() => option.Value);
    }

    private static ControlOption Register(OptionDefinition definition)
    {
        if (string.IsNullOrWhiteSpace(definition.Key) || definition.Key.Length > 80)
            throw new ArgumentException("A setting key must contain 1–80 characters.", "key");
        if (string.IsNullOrWhiteSpace(definition.Label))
            throw new ArgumentException("A setting label is required.", "label");

        return (Registration ?? throw new InvalidOperationException("Register settings during Initialize()."))
            .Add(definition);
    }
}

internal sealed record OptionDefinition(string Key, string Label, int Default, int Minimum, int Maximum, bool IsToggle);

internal sealed class ControlOption
{
    private int value;
    internal OptionDefinition Definition { get; }
    internal int Value { get => Volatile.Read(ref value); set => Volatile.Write(ref this.value, value); }

    internal ControlOption(OptionDefinition definition, int initialValue)
    {
        Definition = definition;
        value = initialValue;
    }
}

internal sealed class ModSettingsRegistration
{
    private readonly ControlSession session;
    private readonly string modId;
    private readonly List<ControlOption> options = new();
    private readonly HashSet<string> keys = new(StringComparer.Ordinal);

    internal ModSettingsRegistration(ControlSession session, string modId)
    {
        this.session = session;
        this.modId = modId;
    }

    internal ControlOption Add(OptionDefinition definition)
    {
        if (!keys.Add(definition.Key))
            throw new InvalidOperationException($"Duplicate setting key {definition.Key} for {modId}.");

        var option = new ControlOption(definition, session.GetValue(modId, definition));
        options.Add(option);
        return option;
    }

    internal IReadOnlyList<ControlOption> Options => options;
    internal List<ModWindow> Windows { get; } = new();
    internal List<AssetRegistration> Assets { get; } = new();
}

internal sealed record ControlMod(string Id, string Name, string Version, string Status,
    IReadOnlyList<ControlOption> Options, IReadOnlyList<ModWindow> Windows);

internal sealed class ControlSession
{
    private readonly string? path;
    private readonly Dictionary<string, Dictionary<string, int>> values = new(StringComparer.OrdinalIgnoreCase);
    private readonly bool canSave;

    internal List<ControlMod> Mods { get; } = new();

    internal string DiagnosticsDirectory => path == null
        ? Path.Combine(AppContext.BaseDirectory, "Juniboot", "diagnostics")
        : Path.Combine(Path.GetDirectoryName(Path.GetFullPath(path))!, "diagnostics");

    internal ControlSession(string? path)
    {
        this.path = path;
        if (path == null)
            return;

        try
        {
            using var input = File.OpenRead(path);
            var stored = JsonSerializer.Deserialize(input, StartupJsonContext.Default.ControlValues)
                ?? throw new InvalidDataException("Empty settings file.");
            foreach (var (modId, settings) in stored)
            {
                if (settings == null || !values.TryAdd(modId, settings))
                    throw new InvalidDataException($"Invalid settings for {modId}.");
            }
            canSave = true;
        }
        catch (FileNotFoundException) { canSave = true; }
        catch (DirectoryNotFoundException) { canSave = true; }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or JsonException)
        {
            values.Clear();
            Console.Error.WriteLine($"[Juniboot Control] Could not read settings: {error.Message}");
        }
    }

    internal int GetValue(string modId, OptionDefinition definition)
    {
        if (values.TryGetValue(modId, out var settings) && settings.TryGetValue(definition.Key, out int saved))
            return Math.Clamp(saved, definition.Minimum, definition.Maximum);
        return definition.Default;
    }

    internal bool TrySet(ControlMod mod, ControlOption option, int value)
    {
        if (path == null || !canSave)
            return false;
        if (value == option.Value)
            return true;

        values.TryGetValue(mod.Id, out var previous);
        var settings = previous == null ? new Dictionary<string, int>(StringComparer.Ordinal)
            : new Dictionary<string, int>(previous, StringComparer.Ordinal);
        settings[option.Definition.Key] = value;
        values[mod.Id] = settings;

        string directory = Path.GetDirectoryName(path)!;
        string temporary = Path.Combine(directory, $".mod-settings-{Guid.NewGuid():N}.tmp");
        try
        {
            Directory.CreateDirectory(directory);
            using (var output = new FileStream(temporary, FileMode.CreateNew, FileAccess.Write))
                JsonSerializer.Serialize(output, values, StartupJsonContext.Default.ControlValues);
            File.Move(temporary, path, overwrite: true);
            option.Value = value;
            return true;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            if (previous == null)
                values.Remove(mod.Id);
            else
                values[mod.Id] = previous;
            Console.Error.WriteLine($"[Juniboot Control] Could not save settings: {error.Message}");
            return false;
        }
        finally
        {
            try { File.Delete(temporary); }
            catch (Exception error) when (error is IOException or UnauthorizedAccessException) { }
        }
    }
}
