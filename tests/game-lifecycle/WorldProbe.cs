using System;
using System.Linq;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using StardewModdingAPI;
using StardewModdingAPI.Events;
using StardewValley;
using StardewValley.Menus;
using StardewValley.Mods;

internal sealed class WorldProbe
{
    private readonly string locationName;
    private readonly Action<string> mark;
    private int step;
    private GameLocation home;
    private Vector2 homeTile;
    private NPC npc;
    private GameLocation npcHome;
    private Vector2 npcHomeTile;
    private bool warpedOut;
    private bool warpedHome;
    private bool added;
    private bool removed;
    private bool drawingWorld;
    private bool drewWorld;
    private bool openedMenu;
    private bool drewMenu;
    private bool closedMenu;

    internal WorldProbe(IModEvents events, string locationName, Action<string> mark)
    {
        this.locationName = locationName;
        this.mark = mark;
        events.Player.Warped += OnWarped;
        events.World.NpcListChanged += OnNpcListChanged;
        events.Display.MenuChanged += OnMenuChanged;
        events.Display.RenderingStep += (_, args) =>
        {
            if (warpedOut && !drawingWorld && args.Step == RenderSteps.World)
            {
                DrawPixel(args.SpriteBatch);
                drawingWorld = true;
                mark("rendering-world");
            }
        };
        events.Display.RenderedWorld += (_, args) =>
        {
            if (drawingWorld && !drewWorld)
            {
                DrawPixel(args.SpriteBatch);
                drewWorld = true;
                mark("rendered-world");
            }
        };
        events.Display.RenderedActiveMenu += (_, args) =>
        {
            if (openedMenu && !drewMenu)
            {
                DrawPixel(args.SpriteBatch);
                drewMenu = true;
                mark("rendered-menu");
            }
        };
    }

    internal bool Advance()
    {
        switch (step)
        {
            case 0 when Context.IsPlayerFree:
                home = Game1.currentLocation;
                homeTile = Game1.player.Tile;
                step++;
                Game1.warpFarmer(locationName, 8, 10, false);
                break;
            case 1 when warpedOut && drewWorld && Context.IsPlayerFree:
                npc = Game1.getCharacterFromName("Abigail") ?? throw new InvalidOperationException("Abigail is unavailable.");
                npcHome = npc.currentLocation;
                npcHomeTile = npc.Tile;
                step++;
                Game1.warpCharacter(npc, Game1.currentLocation, new Vector2(9, 10));
                break;
            case 2 when added:
                step++;
                Game1.warpCharacter(npc, npcHome, npcHomeTile);
                break;
            case 3 when removed:
                step++;
                Game1.activeClickableMenu = new GameMenu();
                break;
            case 4 when drewMenu:
                step++;
                Game1.exitActiveMenu();
                break;
            case 5 when closedMenu && Context.IsPlayerFree:
                step++;
                Game1.warpFarmer(home.NameOrUniqueName, (int)homeTile.X, (int)homeTile.Y, false);
                break;
            case 6 when warpedHome && Context.IsPlayerFree:
                return true;
        }
        return false;
    }

    private void OnWarped(object sender, WarpedEventArgs args)
    {
        if (!args.IsLocalPlayer || !ReferenceEquals(args.Player, Game1.player))
            return;
        if (step == 1 && ReferenceEquals(args.OldLocation, home) && args.NewLocation.Name == locationName)
        {
            warpedOut = true;
            mark($"warp-out layers={args.NewLocation.Map.Layers.Count}");
        }
        else if (step == 6 && args.OldLocation.Name == locationName && ReferenceEquals(args.NewLocation, home))
        {
            warpedHome = true;
            mark("warp-home");
        }
    }

    private void OnNpcListChanged(object sender, NpcListChangedEventArgs args)
    {
        if (args.Location.Name != locationName || !args.IsCurrentLocation)
            return;
        if (step == 2 && args.Added.Contains(npc) && !args.Removed.Contains(npc))
        {
            added = true;
            mark("npc-added=Abigail");
        }
        else if (step == 3 && args.Removed.Contains(npc) && !args.Added.Contains(npc))
        {
            removed = true;
            mark("npc-removed=Abigail");
        }
    }

    private void OnMenuChanged(object sender, MenuChangedEventArgs args)
    {
        if (step == 4 && args.OldMenu == null && args.NewMenu is GameMenu)
        {
            openedMenu = true;
            mark("opened-menu");
        }
        else if (step == 5 && args.OldMenu is GameMenu && args.NewMenu == null)
        {
            closedMenu = true;
            mark("closed-menu");
        }
    }

    private static void DrawPixel(SpriteBatch batch) =>
        batch.Draw(Game1.staminaRect, new Rectangle(2, 2, 1, 1), Color.White);
}
