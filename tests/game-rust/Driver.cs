using HarmonyLib;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using StardewValley;
using StardewValley.Menus;

public static class Driver
{
    private static int frame, phase, hold;
    private static bool reload;

    public static void Initialize()
    {
        if (Environment.GetEnvironmentVariable("JUNIBOOT_NEXUS_API_KEY") != null)
            throw new InvalidOperationException("The game inherited the launcher's Nexus API key.");
        reload = Environment.GetEnvironmentVariable("JUNIBOOT_RUST_RELOAD") == "1";
        new Harmony("juniboot.rust.test").Patch(AccessTools.DeclaredMethod(typeof(GameRunner), "Update", new[] { typeof(GameTime) }),
            postfix: new HarmonyMethod(typeof(Driver), nameof(Update)));
    }

    private static void Update()
    {
        if (Game1.options != null)
            Game1.options.pauseWhenOutOfFocus = false;
        if (phase == 4 && frame % 120 == 0)
            Console.WriteLine($"NATIVE-SDK overnight phase day={Game1.dayOfMonth} mode={Game1.gameMode} saving={Game1.game1?.IsSaving} newDay={Game1.newDay} menu={Game1.activeClickableMenu?.GetType().Name} move={Game1.player?.canMove}");
        if (++frame > 120 && phase == 0 && Game1.activeClickableMenu is TitleMenu intro)
        {
            string root = Environment.GetEnvironmentVariable("JUNIBOOT_RUST_PROFILE")!;
            string relative = Path.GetRelativePath(root, StardewValley.Program.GetSavesFolder());
            if (Path.IsPathRooted(relative) || relative.StartsWith("..", StringComparison.Ordinal))
                throw new InvalidOperationException("The Rust smoke test requires an isolated save folder.");
            if (AppDomain.CurrentDomain.GetAssemblies().Any(assembly =>
                assembly.GetName().Name is "StardewModdingAPI" or "SMAPI.Toolkit"))
                throw new InvalidOperationException("Expected a Juniboot-only game.");
            Console.WriteLine("NATIVE-SDK reached title");
            phase = reload ? 10 : 9;
            intro.skipToTitleButtons();
            return;
        }

        if (phase == 9 && Game1.activeClickableMenu is TitleMenu introMenu
            && introMenu.titleInPosition && !introMenu.isTransitioningButtons && introMenu.buttonsToShow > 0)
        {
            phase = 1;
            Game1.player.Name = "Rust";
            Game1.player.farmName.Value = "Native SDK QA";
            Game1.player.favoriteThing.Value = "Wood";
            introMenu.createdNewCharacter(true);
            Console.WriteLine("NATIVE-SDK creating farm");
            return;
        }

        if (phase == 10 && Game1.activeClickableMenu is TitleMenu title
            && title.titleInPosition && !title.isTransitioningButtons && title.buttonsToShow > 0)
        {
            phase = 11;
            title.performButtonAction("Load");
        }
        else if (phase == 11 && TitleMenu.subMenu is LoadGameMenu menu && menu.MenuSlots.Count == 1)
        {
            phase = 12;
            menu.MenuSlots.Single().Activate();
        }
        else if (phase == 12 && Playing && Game1.dayOfMonth >= 2 && Game1.CustomData.ContainsKey(Ready)
            && ++hold == 90)
        {
            if (Game1.CustomData["juniboot/mod-data/test.native-probe/persisted"] != "Oak 🌳")
                throw new InvalidOperationException("The Rust save data did not survive reloading.");
            phase = 13;
            hold = 0;
            Game1.CustomData.Remove("juniboot/mod-data/test.native-probe/warped");
            AccessTools.Method(typeof(ChatBox), "runCommand").Invoke(Game1.chatBox, new object[] { "juniboot_native_probe" });
        }
        else if (phase == 13 && Playing && Game1.currentLocation?.Name == "Town"
            && Game1.CustomData.ContainsKey("juniboot/mod-data/test.native-probe/warped") && ++hold == 60)
        {
            Finish();
        }

        if (phase == 1 && Playing && Game1.CustomData.ContainsKey(Ready))
        {
            phase = 2;
            var texture = Game1.content.Load<Texture2D>("LooseSprites/JunibootNativeProbe");
            var map = Game1.content.Load<xTile.Map>("Maps/JunibootNativeProbe");
            if (texture.Width != 16 || texture.Height != 16 || map.GetLayer("Back").LayerWidth != 16
                || StardewValley.DataLoader.Objects(Game1.content)["Juniboot.NativeProbe"].Name != "Rust Probe")
                throw new InvalidOperationException("The Rust SDK assets did not load correctly.");
            Console.WriteLine("NATIVE-SDK texture, map, and data record verified");
        }
        else if (phase == 2 && Playing && ++hold == 120)
        {
            phase = 4;
            hold = 0;
            Console.WriteLine("NATIVE-SDK sleeping at " + Game1.currentLocation?.Name);
            Game1.saveOnNewDay = true;
            Game1.NewDay(0f);
        }
        else if (phase == 4 && Playing && Game1.dayOfMonth >= 2 && ++hold == 90)
        {
            Finish();
        }
    }

    private const string Ready = "juniboot/mod-data/test.native-probe/ready";
    private static bool Playing => Game1.gameMode == Game1.playingGameMode && !Game1.newDay
        && !Game1.eventUp && !Game1.dialogueUp && Game1.activeClickableMenu == null
        && Game1.player.canMove && Game1.chatBox != null;

    private static void Finish()
    {
        phase = 20;
        if (Game1.CustomData["juniboot/mod-data/juniboot.farm-ledger/documented_days"] != "2")
            throw new InvalidOperationException("Farm Ledger did not record two unique days.");
        Console.WriteLine("NATIVE-SDK DONE");
        GameRunner.instance.Exit();
    }
}
