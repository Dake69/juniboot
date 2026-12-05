namespace Juniboot;

public static class ModMenu
{
    internal static Func<ModWindow, bool>? RequestWindow;

    public static ModWindowBuilder Create(string title, string? subtitle = null) => new(title, subtitle);

    /// <summary>Add a window to the owning mod's page in Juniboot Control. Call in Initialize().</summary>
    public static void Register(ModWindow window)
    {
        ArgumentNullException.ThrowIfNull(window);
        var registration = ModSettings.Registration
            ?? throw new InvalidOperationException("Register windows during Initialize().");
        registration.Windows.Add(window);
    }
}

public sealed class ModWindow
{
    public string Title { get; }
    public string? Subtitle { get; }
    internal IReadOnlyList<MenuItem> Items { get; }

    internal ModWindow(string title, string? subtitle, IReadOnlyList<MenuItem> items)
    {
        Title = title;
        Subtitle = subtitle;
        Items = items;
    }

    /// <summary>Queue this window on the game's UI thread. Use while the title menu or the farm is available.</summary>
    public bool TryShow() => Volatile.Read(ref ModMenu.RequestWindow)?.Invoke(this) ?? false;
}

public sealed class ModWindowBuilder
{
    private readonly string title;
    private readonly string? subtitle;
    private readonly List<MenuItem> items = new();

    internal ModWindowBuilder(string title, string? subtitle)
    {
        if (string.IsNullOrWhiteSpace(title))
            throw new ArgumentException("A window title is required.", nameof(title));
        this.title = title;
        this.subtitle = subtitle;
    }

    public ModWindowBuilder Text(string text) => Add(new(MenuItemKind.Text, text));

    public ModWindowBuilder Button(string label, Action clicked)
    {
        ArgumentNullException.ThrowIfNull(clicked);
        return Add(new(MenuItemKind.Button, label, Clicked: clicked));
    }

    public ModWindowBuilder Toggle(string label, Func<bool> read, Action<bool> write)
    {
        ArgumentNullException.ThrowIfNull(read);
        ArgumentNullException.ThrowIfNull(write);
        return Add(new(MenuItemKind.Toggle, label, 0, 1, () => read() ? 1 : 0, value => { write(value == 1); return true; }));
    }

    public ModWindowBuilder Integer(string label, int minimum, int maximum, Func<int> read, Action<int> write)
    {
        ArgumentNullException.ThrowIfNull(read);
        ArgumentNullException.ThrowIfNull(write);
        if (minimum > maximum)
            throw new ArgumentOutOfRangeException(nameof(minimum));
        return Add(new(MenuItemKind.Integer, label, minimum, maximum, read, value => { write(value); return true; }));
    }

    public ModWindow Build() => new(title, subtitle, items.ToArray());

    private ModWindowBuilder Add(MenuItem item)
    {
        if (string.IsNullOrWhiteSpace(item.Label))
            throw new ArgumentException("An item label is required.");
        items.Add(item);
        return this;
    }
}

internal enum MenuItemKind { Text, Button, Toggle, Integer }

internal sealed record MenuItem(MenuItemKind Kind, string Label, int Minimum = 0, int Maximum = 0,
    Func<int>? Read = null, Func<int, bool>? Write = null, Action? Clicked = null);
