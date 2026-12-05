using System.Diagnostics;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Microsoft.Xna.Framework.Input;
using StardewValley;
using StardewValley.Menus;
using static Juniboot.Control.ControlSkin;

namespace Juniboot.Control;

internal sealed class ControlMenu : IClickableMenu
{
    private const int Padding = 24;
    private const int RowHeight = 48;
    private const int HeaderHeight = 82;
    private const int FooterHeight = 62;
    private readonly ControlSession session;
    private readonly bool atTitle;
    private readonly DeveloperTools.TileSelection? selectedTile;
    private readonly int developerRows = DeveloperTools.Available ? 1 : 0;
    private readonly int profileRows;
    private readonly Stopwatch opening = Stopwatch.StartNew();
    private Page? page;
    private readonly Stack<(Page? Page, int Selected, int FirstRow)> parents = new();
    private int selected;
    private int firstRow;
    private string? actionError;
    private readonly Dictionary<SpriteFont, (HashSet<char> Glyphs, Dictionary<string, string> Text)> displayText = new();

    internal ControlMenu(ControlSession session, bool atTitle, ModWindow? window = null)
    {
        this.session = session;
        this.atTitle = atTitle;
        selectedTile = developerRows == 0 ? null : DeveloperTools.SelectTile();
        int optionCount = session.Mods.Select(item => item.Options.Count + item.Windows.Count).DefaultIfEmpty().Max();
        profileRows = Math.Max(session.Mods.Count + developerRows, optionCount);
        if (window != null)
            page = new(window);
    }

    private Layout GetLayout()
    {
        int width = Math.Max(1, Math.Min(634, Game1.uiViewport.Width - 24));
        int rows = Math.Clamp(Math.Max(profileRows, Count), 3, 5);
        int preferredHeight = HeaderHeight + FooterHeight + rows * RowHeight + 4;
        int height = Math.Max(1, Math.Min(preferredHeight, Game1.uiViewport.Height - 24));
        return new Layout(new((Game1.uiViewport.Width - width) / 2, (Game1.uiViewport.Height - height) / 2, width, height));
    }

    private int Count => page?.Window.Items.Count ?? (session.Mods.Count + developerRows);

    public override void draw(SpriteBatch b)
    {
        var layout = GetLayout();
        var panel = layout.Panel;
        var pointer = new Point(Game1.getMouseX(), Game1.getMouseY());
        float progress = Math.Min(1f, (float)opening.Elapsed.TotalMilliseconds / 160f);
        Fill(b, new(0, 0, Game1.uiViewport.Width, Game1.uiViewport.Height), Shadow * (0.32f * progress * (2f - progress)));

        if (layout.CanDraw)
        {
            Frame(b, panel);
            DrawHeader(b, layout, pointer);
            if (Count == 0)
                DrawEmpty(b, layout);
            for (int index = firstRow; index < Math.Min(Count, firstRow + layout.VisibleRows); index++)
                DrawRow(b, layout.Row(index - firstRow), index, pointer);
            DrawFooter(b, layout, pointer);
        }

        drawMouse(b);
    }

    private void DrawHeader(SpriteBatch b, Layout layout, Point pointer)
    {
        var panel = layout.Panel;
        int left = panel.X + Padding;
        var emblem = new Rectangle(left, panel.Y + 19, 42, 42);
        PixelBox(b, emblem, Rule, Parchment, Cream);
        DrawSprout(b, emblem.Center, 2);

        int titleX = emblem.Right + 12;
        int width = layout.BackButton.Left - titleX - 10;
        var titleFont = panel.Width >= 420 ? Game1.dialogueFont : Game1.smallFont;
        Text(b, page == null ? "Juniboot Control" : DisplayText(page.Window.Title, titleFont),
            new(titleX, panel.Y + 18, width, 33), Ink, font: titleFont);
        var version = page == null ? "Mods in this profile" : DisplayText(page.Window.Subtitle ?? "");
        Text(b, version, new(titleX, panel.Y + 48, width, 23), Muted);
        if (parents.Count == 0)
            Button(b, layout.BackButton, "X", pointer);
        else
            ArrowButton(b, layout.BackButton, -1, pointer);
        Fill(b, new(left, panel.Y + 74, panel.Width - 2 * Padding, 1), Rule);
    }

    private void DrawEmpty(SpriteBatch b, Layout layout)
    {
        var panel = layout.Panel;
        int bodyCenter = (panel.Y + HeaderHeight + panel.Bottom - FooterHeight) / 2;
        bool roomy = layout.VisibleRows >= 3;
        if (roomy)
        {
            var emblem = new Rectangle(panel.Center.X - 24, bodyCenter - 52, 48, 48);
            PixelBox(b, emblem, Rule, Parchment, Cream);
            DrawSprout(b, emblem.Center, 3);
        }
        string title = page == null ? "No mods in this profile"
            : "No options in this window";
        var titleBounds = new Rectangle(panel.X + Padding, bodyCenter + (roomy ? 2 : -15), panel.Width - 2 * Padding, 30);
        Text(b, title, titleBounds, Ink, centered: true);
        if (page == null && roomy)
            Text(b, "Add mods in the Juniboot launcher.",
                new(panel.X + Padding, bodyCenter + 33, panel.Width - 2 * Padding, 24), Muted, centered: true);
    }

    private void DrawRow(SpriteBatch b, Rectangle row, int index, Point pointer)
    {
        bool focused = index == selected;
        bool hovered = row.Contains(pointer);
        PixelBox(b, row, focused ? ButtonEdge : Rule, hovered || focused ? Gold : Parchment, Cream);
        if (focused)
            Fill(b, new(row.X + 4, row.Y + 8, 3, row.Height - 16), ButtonEdge);

        if (page == null)
        {
            if (index < developerRows)
            {
                Text(b, "Developer tools", new(row.X + 13, row.Y, row.Width - 46, row.Height), Ink);
                DrawArrow(b, new(row.Right - 19, row.Center.Y), 1, Ink);
                return;
            }
            var package = session.Mods[index - developerRows];
            var (status, color, background) = package.Status switch
            {
                "loaded" => ("Loaded", Green, new Color(232, 241, 185)),
                "dependencyFailed" => ("Skipped", Muted, Paper),
                _ => ("Failed", Red, new Color(255, 215, 187)),
            };
            const int chevronWidth = 19;
            int statusWidth = Width(status) + 18;
            var badge = new Rectangle(row.Right - statusWidth - chevronWidth - 12, row.Y + 9, statusWidth, 24);
            PixelBox(b, badge, color, background, Cream);
            Text(b, status, badge, color, centered: true);
            Text(b, DisplayText(package.Name), new(row.X + 13, row.Y, badge.X - row.X - 23, row.Height), Ink);
            DrawArrow(b, new(badge.Right + 12, row.Center.Y), 1, Muted);
            return;
        }

        var item = page.Window.Items[index];
        if (item.Kind is MenuItemKind.Text or MenuItemKind.Button)
        {
            Text(b, DisplayText(item.Label), new(row.X + 13, row.Y, row.Width - 46, row.Height), Ink);
            if (item.Kind == MenuItemKind.Button)
                DrawArrow(b, new(row.Right - 19, row.Center.Y), 1, Ink);
            return;
        }

        int value = page.Values[index];
        var controls = GetOptionControls(row, item.Kind, value);
        Text(b, DisplayText(item.Label), new(row.X + 13, row.Y, controls.Track.Left - row.X - 23, row.Height), Ink);
        if (item.Kind == MenuItemKind.Toggle)
        {
            bool on = value == 1;
            Color track = controls.Track.Contains(pointer) ? Gold : Paper;
            PixelBox(b, controls.Track, ButtonEdge, track, Cream);
            var switchBounds = new Rectangle(controls.Track.X + 8, controls.Track.Y + 8, 32, 16);
            PixelBox(b, switchBounds, on ? Green : Rule, on ? new Color(122, 151, 66) : new Color(190, 139, 94), Cream);
            Fill(b, new Rectangle(on ? switchBounds.Right - 14 : switchBounds.Left + 4, switchBounds.Y + 3, 10, 9), Cream);
            Text(b, on ? "On" : "Off",
                new(controls.Track.X + 45, controls.Track.Y, controls.Track.Width - 49, controls.Track.Height), on ? Green : Ink);
            return;
        }

        PixelBox(b, controls.Track, Rule, Paper, Cream);
        Button(b, controls.Minus, "-", pointer, value > item.Minimum);
        Button(b, controls.Plus, "+", pointer, value < item.Maximum);
        Text(b, value.ToString(), new(controls.Minus.Right + 2, controls.Track.Y,
            controls.Plus.Left - controls.Minus.Right - 4, controls.Track.Height), Ink, centered: true);
    }

    private void DrawFooter(SpriteBatch b, Layout layout, Point pointer)
    {
        var panel = layout.Panel;
        int left = panel.X + Padding;
        int top = panel.Bottom - FooterHeight + 5;
        Fill(b, new(left, top, panel.Width - 2 * Padding, 1), Rule);
        bool pages = layout.VisibleRows > 0 && Count > layout.VisibleRows;
        string hint = actionError ?? (page == null && Count > 0 ? "Enter to open   /   Esc to close"
            : Count > 0 ? "Enter to select   /   Arrows to change"
            : parents.Count > 0 ? "Esc to go back" : "Esc to close");
        int right = pages ? layout.PreviousPage.Left - 10 : panel.Right - Padding;
        Text(b, hint, new(left, top + 8, right - left, 32), actionError == null ? Muted : Red);
        if (!pages)
            return;

        ArrowButton(b, layout.PreviousPage, -1, pointer, firstRow > 0);
        ArrowButton(b, layout.NextPage, 1, pointer, firstRow + layout.VisibleRows < Count);
    }

    public override void receiveKeyPress(Keys key)
    {
        switch (key)
        {
            case Keys.Escape: Back(); break;
            case Keys.Up: Select(selected - 1); break;
            case Keys.Down: Select(selected + 1); break;
            case Keys.Left: Change(-1); break;
            case Keys.Right: Change(1); break;
            case Keys.Enter:
            case Keys.Space:
                Activate();
                break;
        }
    }

    public override void receiveGamePadButton(Buttons button)
    {
        switch (button)
        {
            case Buttons.B: Back(); break;
            case Buttons.A: receiveKeyPress(Keys.Enter); break;
            case Buttons.DPadUp: Select(selected - 1); break;
            case Buttons.DPadDown: Select(selected + 1); break;
            case Buttons.DPadLeft: Change(-1); break;
            case Buttons.DPadRight: Change(1); break;
        }
    }

    public override void receiveScrollWheelAction(int direction) => Select(selected - Math.Sign(direction));

    public override void receiveLeftClick(int x, int y, bool playSound = true)
    {
        var layout = GetLayout();
        if (!layout.CanDraw)
            return;

        if (layout.BackButton.Contains(x, y))
        {
            Back();
            return;
        }

        if (layout.VisibleRows > 0 && Count > layout.VisibleRows)
        {
            if (layout.PreviousPage.Contains(x, y))
            {
                if (firstRow > 0)
                    Select(firstRow - layout.VisibleRows);
                return;
            }
            if (layout.NextPage.Contains(x, y))
            {
                if (firstRow + layout.VisibleRows < Count)
                    Select(firstRow + layout.VisibleRows);
                return;
            }
        }

        for (int index = firstRow; index < Math.Min(Count, firstRow + layout.VisibleRows); index++)
        {
            var row = layout.Row(index - firstRow);
            if (!row.Contains(x, y))
                continue;

            Select(index);
            if (page == null || page.Window.Items[index].Kind == MenuItemKind.Button)
                Activate();
            else
            {
                var item = page.Window.Items[index];
                var controls = GetOptionControls(row, item.Kind, page.Values[index]);
                if (item.Kind == MenuItemKind.Toggle && controls.Track.Contains(x, y))
                    Change(1);
                else if (controls.Minus.Contains(x, y))
                    Change(-1);
                else if (controls.Plus.Contains(x, y))
                    Change(1);
            }
            return;
        }
    }

    public override void gameWindowSizeChanged(Rectangle oldBounds, Rectangle newBounds) => Select(selected);

    internal void Close()
    {
        if (atTitle)
            TitleMenu.ReturnToMainTitleScreen();
        else
            exitThisMenu();
    }

    private void Back()
    {
        if (!parents.TryPop(out var previous))
        {
            Close();
            return;
        }

        page = previous.Page;
        firstRow = previous.FirstRow;
        actionError = null;
        Select(previous.Selected);
        Refresh();
    }

    private void OpenMod()
    {
        if (selected < developerRows)
        {
            OpenWindow(DeveloperTools.Menu(OpenWindow, selectedTile));
            return;
        }
        var mod = session.Mods[selected - developerRows];
        var items = mod.Options.Select(option =>
        {
            var definition = option.Definition;
            return new MenuItem(definition.IsToggle ? MenuItemKind.Toggle : MenuItemKind.Integer,
                definition.Label, definition.Minimum, definition.Maximum, () => option.Value,
                value => session.TrySet(mod, option, value));
        }).Concat(mod.Windows.Select(window => new MenuItem(MenuItemKind.Button, window.Title, Clicked: () => OpenWindow(window))));
        OpenWindow(new ModWindow(mod.Name, $"{mod.Id} / {mod.Version}", items.ToArray()));
    }

    internal void OpenWindow(ModWindow window)
    {
        parents.Push((page, selected, firstRow));
        page = new(window);
        firstRow = 0;
        actionError = null;
        Select(0);
        Refresh();
    }

    private void Activate()
    {
        if (Count == 0)
            return;
        if (page == null)
            OpenMod();
        else
        {
            var item = page.Window.Items[selected];
            if (item.Kind == MenuItemKind.Toggle)
                Change(1);
            else if (item.Clicked is { } clicked)
                RunAction(clicked);
        }
    }

    private void Select(int index)
    {
        selected = Math.Clamp(index, 0, Math.Max(0, Count - 1));
        int capacity = Math.Max(1, GetLayout().VisibleRows);
        firstRow = Math.Clamp(firstRow, Math.Max(0, selected - capacity + 1),
            Math.Min(selected, Math.Max(0, Count - capacity)));
    }

    private void Change(int step)
    {
        if (page == null || Count == 0)
            return;
        var item = page.Window.Items[selected];
        if (item.Write is not { } write)
            return;

        int current = page.Values[selected];
        int value = item.Kind == MenuItemKind.Toggle ? 1 - current
            : (int)Math.Clamp((long)current + step, item.Minimum, item.Maximum);
        if (value != current)
        {
            RunAction(() =>
            {
                if (!write(value))
                    actionError = "Settings could not be saved";
            });
        }
    }

    private void Refresh()
    {
        if (page == null)
            return;
        for (int i = 0; i < page.Window.Items.Count; i++)
        {
            var item = page.Window.Items[i];
            if (item.Read is not { } read)
                continue;
            try { page.Values[i] = Math.Clamp(read(), item.Minimum, item.Maximum); }
            catch (Exception error) { ReportActionError(error); }
        }
    }

    private void RunAction(Action action)
    {
        actionError = null;
        try { action(); }
        catch (Exception error) { ReportActionError(error); }
        Refresh();
        if (actionError == null)
            Game1.playSound("drumkit6");
    }

    private void ReportActionError(Exception error)
    {
        actionError = "This mod's action failed";
        Console.Error.WriteLine($"[Juniboot Control] {page?.Window.Title}: {error}");
    }

    internal void RefreshWindow() => Refresh();

    private sealed class Page
    {
        internal ModWindow Window { get; }
        internal int[] Values { get; }

        internal Page(ModWindow window)
        {
            Window = window;
            Values = new int[window.Items.Count];
        }
    }

    private readonly record struct Layout(Rectangle Panel)
    {
        internal bool CanDraw => Panel.Width >= 194 && Panel.Height >= HeaderHeight + FooterHeight + RowHeight;
        internal int VisibleRows => Math.Max(0, (Panel.Height - HeaderHeight - FooterHeight) / RowHeight);
        internal Rectangle BackButton => new(Panel.Right - Padding - 38, Panel.Y + 19, 38, 38);
        internal Rectangle PreviousPage => new(Panel.Right - Padding - 74, Panel.Bottom - 49, 34, 32);
        internal Rectangle NextPage => new(Panel.Right - Padding - 34, Panel.Bottom - 49, 34, 32);
        internal Rectangle Row(int offset) => new(Panel.X + Padding,
            Panel.Y + HeaderHeight + offset * RowHeight, Panel.Width - 2 * Padding, RowHeight - 5);
    }

    private static (Rectangle Track, Rectangle Minus, Rectangle Plus) GetOptionControls(Rectangle row, MenuItemKind kind, int value)
    {
        if (kind == MenuItemKind.Toggle)
            return (new(row.Right - 104, row.Y + 6, 96, 32), Rectangle.Empty, Rectangle.Empty);

        int digitsWidth = Width(value.ToString());
        int width = Math.Min(Math.Max(110, digitsWidth + 76), row.Width - 24);
        var track = new Rectangle(row.Right - width - 8, row.Y + 6, width, 32);
        return (track, new(track.X, track.Y, 30, 32), new(track.Right - 30, track.Y, 30, 32));
    }

    private string DisplayText(string text, SpriteFont? font = null)
    {
        font ??= Game1.smallFont;
        if (!displayText.TryGetValue(font, out var cache))
        {
            cache = (font.Characters.ToHashSet(), new Dictionary<string, string>(StringComparer.Ordinal));
            displayText.Add(font, cache);
        }
        if (cache.Text.TryGetValue(text, out string? cached))
            return cached;

        var bounded = text.AsSpan(0, Math.Min(text.Length, 120));
        int index = bounded.IndexOfAny('\r', '\n');
        if (index >= 0)
            bounded = bounded[..index];
        string result = bounded.ToString();
        if (font.DefaultCharacter == null)
        {
            var characters = bounded.ToArray();
            for (int i = 0; i < characters.Length; i++)
            {
                if (!cache.Glyphs.Contains(characters[i]))
                    characters[i] = '?';
            }
            result = new string(characters);
        }
        cache.Text[text] = result;
        return result;
    }
}
