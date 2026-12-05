using HarmonyLib;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Microsoft.Xna.Framework.Input;
using StardewValley;
using StardewValley.Menus;

namespace Juniboot.Control;

internal static class ControlEntry
{
    private const string PatchId = "juniboot.control";
    private const string TitleLabel = "Juniboot Control";
    private static ControlSession session = null!;
    private static bool keyWasDown;
    private static ModWindow? pendingWindow;

    public static void Install(ControlSession control)
    {
        session = control;
        var harmony = new Harmony(PatchId);
        try
        {
            harmony.Patch(
                AccessTools.DeclaredMethod(typeof(Game1), "Update", new[] { typeof(GameTime) }),
                postfix: new HarmonyMethod(typeof(ControlEntry), nameof(AfterUpdate)));
            harmony.Patch(
                AccessTools.DeclaredMethod(typeof(IClickableMenu), "drawMouse", new[] { typeof(SpriteBatch), typeof(bool), typeof(int) }),
                prefix: new HarmonyMethod(typeof(ControlEntry), nameof(DrawTitleButton)));
            harmony.Patch(
                AccessTools.DeclaredMethod(typeof(TitleMenu), nameof(TitleMenu.receiveLeftClick)),
                prefix: new HarmonyMethod(typeof(ControlEntry), nameof(ClickTitleButton)));
        }
        catch
        {
            harmony.UnpatchAll(PatchId);
            throw;
        }
        Volatile.Write(ref ModMenu.RequestWindow,
            window => Interlocked.CompareExchange(ref pendingWindow, window, null) == null);
        Console.Error.WriteLine("[Juniboot Control] Ready. Open with F8.");
    }

    private static void AfterUpdate(Game1 __instance)
    {
        if (__instance != Game1.game1 || !__instance.IsActive)
        {
            if (__instance == Game1.game1)
                keyWasDown = false;
            return;
        }

        var menu = Game1.activeClickableMenu;
        bool isDown = Game1.input.GetKeyboardState().IsKeyDown(Keys.F8);
        bool pressed = isDown && !keyWasDown;
        keyWasDown = isDown;
        if (Volatile.Read(ref pendingWindow) != null && Interlocked.Exchange(ref pendingWindow, null) is { } window)
        {
            if (menu is ControlMenu activePanel)
                activePanel.OpenWindow(window);
            else if (menu is TitleMenu && TitleMenu.subMenu is ControlMenu titlePanel)
                titlePanel.OpenWindow(window);
            else if (menu is TitleMenu titleMenu && TitleReady(titleMenu))
                Open(atTitle: true, window);
            else if (CanOpenOnFarm(menu))
                Open(atTitle: false, window);
            else
                Console.Error.WriteLine($"[Juniboot Control] Window '{window.Title}' could not open while another menu or event is active.");
            return;
        }
        if (!pressed)
            return;

        if (menu is ControlMenu panel)
            panel.Close();
        else if (menu is TitleMenu title)
        {
            if (TitleMenu.subMenu is ControlMenu titlePanel)
                titlePanel.Close();
            else if (TitleReady(title))
                Open(atTitle: true);
        }
        else if (CanOpenOnFarm(menu))
        {
            Open(atTitle: false);
        }
    }

    private static bool CanOpenOnFarm(IClickableMenu? menu) => menu == null
        && Game1.gameMode == Game1.playingGameMode && Game1.currentMinigame == null && !Game1.eventUp;

    private static bool TitleReady(TitleMenu title) =>
        TitleMenu.subMenu == null && title.titleInPosition && !title.isTransitioningButtons && title.buttonsToShow > 0;

    private static Rectangle TitleButton() =>
        new(20, 54, Math.Min(ControlSkin.Width(TitleLabel) + 108, Game1.uiViewport.Width - 40), 48);

    private static void DrawTitleButton(IClickableMenu __instance, SpriteBatch __0)
    {
        if (__instance is not TitleMenu title || !TitleReady(title) || Game1.smallFont == null)
            return;

        var bounds = TitleButton();
        if (!TitleButtonVisible(bounds))
            return;

        bool hovered = bounds.Contains(Game1.getMouseX(), Game1.getMouseY());
        ControlSkin.Frame(__0, bounds, scale: 0.55f);
        if (hovered)
            ControlSkin.Fill(__0, new(bounds.X + 12, bounds.Y + 12, bounds.Width - 24, bounds.Height - 24), ControlSkin.Gold * 0.65f);
        ControlSkin.DrawSprout(__0, new(bounds.X + 27, bounds.Center.Y), 2);
        ControlSkin.Text(__0, TitleLabel, new(bounds.X + 46, bounds.Y, bounds.Width - 104, bounds.Height), ControlSkin.Ink);
        var key = new Rectangle(bounds.Right - 48, bounds.Y + 11, 34, 26);
        ControlSkin.PixelBox(__0, key, ControlSkin.Rule, ControlSkin.Paper, ControlSkin.Cream);
        ControlSkin.Text(__0, "F8", key, ControlSkin.Ink, centered: true);
    }

    private static bool TitleButtonVisible(Rectangle bounds) =>
        Game1.menuTexture != null && Game1.staminaRect != null && bounds.Width >= 194 && bounds.Bottom <= Game1.uiViewport.Height;

    private static bool ClickTitleButton(TitleMenu __instance, int x, int y)
    {
        if (!TitleReady(__instance) || Game1.smallFont == null)
            return true;

        var bounds = TitleButton();
        if (!TitleButtonVisible(bounds) || !bounds.Contains(x, y))
            return true;

        Open(atTitle: true);
        return false;
    }

    private static void Open(bool atTitle, ModWindow? window = null)
    {
        if (Game1.menuTexture == null || Game1.staminaRect == null || Game1.smallFont == null)
            return;

        var panel = new ControlMenu(session, atTitle, window);
        if (atTitle)
            TitleMenu.subMenu = panel;
        else
            Game1.activeClickableMenu = panel;
        panel.RefreshWindow();
        Game1.playSound("bigSelect");
        Console.Error.WriteLine($"[Juniboot Control] Opened ({(atTitle ? "title" : "game")}).");
    }
}
