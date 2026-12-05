using System;
using System.IO;
using System.Diagnostics;
using System.Linq;
using Microsoft.Xna.Framework.Graphics;
using StardewModdingAPI;
using StardewModdingAPI.Events;
using StardewValley;
using StardewValley.Menus;

public sealed partial class ModEntry : Mod
{
    private int phase;
    private uint hold;
    private bool reload;
    private bool titleIntroSkipped;
    private const string Vineyard = "Custom_BlueMoonVineyard";

    public override void Entry(IModHelper helper)
    {
        benchmarkPath = Environment.GetEnvironmentVariable("JUNIBOOT_BENCHMARK_RESULT");
        reload = Environment.GetEnvironmentVariable("JUNIBOOT_EXPANDED_RELOAD") == "1";
        helper.Events.GameLoop.GameLaunched += (_, _) => Game1.options.pauseWhenOutOfFocus = false;
        helper.Events.GameLoop.UpdateTicked += Drive;
        helper.Events.GameLoop.ReturnedToTitle += (_, _) =>
        {
            Mark("done");
            GameRunner.instance.Exit();
        };
        helper.Events.GameLoop.Saved += (_, _) => Mark("save-completed");
        if (benchmarkPath != null)
            helper.Events.Display.RenderedWorld += OnBenchmarkFrame;
        helper.Events.GameLoop.SaveLoaded += (_, _) =>
        {
            if (frontier || benchmarkPath != null)
                Game1.options.pauseWhenOutOfFocus = false;
            bool upstream = AppDomain.CurrentDomain.GetAssemblies().Any(assembly =>
            {
                string name = assembly.GetName().Name ?? "";
                return name == "StardewModdingAPI" || name.StartsWith("SMAPI.Toolkit", StringComparison.Ordinal);
            });
            var sophia = Game1.getCharacterFromName("Sophia");
            var vineyard = Game1.getLocationFromName(Vineyard);
            var locations = Game1.locations.Count(location => location.Name.StartsWith("Custom_", StringComparison.Ordinal));
            Mark($"world mode={(reload ? "reload" : "create")} sophia={sophia?.Name} vineyard={vineyard?.Name} custom-locations={locations} upstream={upstream}");
            if (sophia == null || vineyard == null || (benchmarkPath == null && upstream))
                throw new InvalidOperationException("The original Expanded world failed verification.");

            const string spriteName = "Characters/Monsters/SwampFlowerCrab";
            if (!Game1.content.DoesAssetExist<Texture2D>(spriteName))
                throw new InvalidOperationException("The original Expanded monster sprite is unavailable.");
            var sprite = Game1.content.Load<Texture2D>(spriteName);
            Mark($"monster-sprite={sprite.Width}x{sprite.Height}");
            if (frontier)
                VerifyFrontierContent();
        };
        helper.Events.Player.Warped += (_, args) =>
        {
            if (args.IsLocalPlayer && args.NewLocation.Name == Vineyard)
                Mark($"in-vineyard layers={args.NewLocation.Map.Layers.Count} sheets={args.NewLocation.Map.TileSheets.Count}");
        };
    }

    private void Drive(object sender, UpdateTickedEventArgs e)
    {
        if (phase == 0 && e.Ticks > 90 && Game1.activeClickableMenu is TitleMenu intro)
        {
            if (!reload && (!intro.titleInPosition || intro.isTransitioningButtons || intro.buttonsToShow == 0))
            {
                if (!titleIntroSkipped)
                {
                    intro.skipToTitleButtons();
                    titleIntroSkipped = true;
                }
                return;
            }
            phase = 1;
            if (benchmarkPath != null)
            {
                titleStartupMs = (DateTime.Now - Process.GetCurrentProcess().StartTime).TotalMilliseconds;
                Game1.options.pauseWhenOutOfFocus = false;
            }
            var profile = Environment.GetEnvironmentVariable("JUNIBOOT_EXPANDED_PROFILE")
                ?? throw new InvalidOperationException("An isolated test profile is required.");
            string relative = Path.GetRelativePath(profile, StardewValley.Program.GetSavesFolder());
            if (Path.IsPathRooted(relative) || relative == ".." || relative.StartsWith("../", StringComparison.Ordinal))
                throw new InvalidOperationException("The game's save directory is outside this test profile.");
            if (reload)
            {
                intro.skipToTitleButtons();
                return;
            }
            Game1.player.Name = "Juniboot";
            Game1.player.farmName.Value = "Expanded QA";
            Game1.player.favoriteThing.Value = "Blue Moon";
            Mark("creating farm");
            intro.createdNewCharacter(true);
            Game1.options.pauseWhenOutOfFocus = false;
            return;
        }

        if (reload && phase == 1 && Game1.activeClickableMenu is TitleMenu title && title.titleInPosition
            && !title.isTransitioningButtons && title.buttonsToShow > 0)
        {
            phase = 2;
            title.performButtonAction("Load");
        }
        else if (reload && phase == 2 && TitleMenu.subMenu is LoadGameMenu menu && menu.MenuSlots.Count > 0)
        {
            phase = 3;
            saveStart = Stopwatch.GetTimestamp();
            menu.MenuSlots.Single().Activate();
        }
        else if (benchmarkPath != null)
        {
            if (phase is 3 or 10)
                ReportSlowBenchmarkLoad();
            if (phase == 3 && Game1.gameMode == Game1.playingGameMode)
                Game1.options.pauseWhenOutOfFocus = false;
            if (phase == 3 && Context.IsPlayerFree)
            {
                saveLoadMs = Milliseconds(Stopwatch.GetTimestamp() - saveStart);
                phase = 10;
                Mark("benchmark-save-ready");
            }
            else if (phase == 10 && warmupFrames >= SamplesPerLocation)
            {
                phase = 8;
                StartLeg();
            }
            else if (phase == 8 && legs.Count == Route.Length)
            {
                phase = 9;
                WriteBenchmark();
                Mark("done");
                GameRunner.instance.Exit();
            }
            else if (phase == 8 && legFinished)
                StartLeg();
        }
        else if (phase is 1 or 3 && Context.IsPlayerFree && Game1.getLocationFromName(Vineyard) != null)
        {
            phase = 4;
            hold = e.Ticks;
            Game1.warpFarmer(Vineyard, 38, 29, false);
        }
        else if (phase == 4 && Context.IsPlayerFree && Game1.currentLocation.Name == Vineyard && e.Ticks - hold > 120)
        {
            phase = 5;
            if (reload)
            {
                var path = Game1.game1.takeMapScreenshot(0.25f, "JunibootExpanded", null);
                Mark("screenshot=" + path);
            }
            if (frontier)
            {
                // Unlock Zic's content before the next location refresh and save this quest flag.
                Game1.player.hasMagicInk = true;
                phase = 11;
                Game1.warpFarmer(Grampleton, 2, 111, false);
            }
            else
                FinishRoute();
        }
        else if (phase == 11 && Context.IsPlayerFree && Game1.currentLocation.Name == Grampleton)
        {
            hold = e.Ticks;
            phase = 12;
        }
        else if (phase == 12 && Context.IsPlayerFree && e.Ticks - hold > 120)
        {
            var map = Game1.currentLocation.Map.Layers[0];
            Mark($"in-grampleton {map.LayerWidth}x{map.LayerHeight}");
            if (reload)
            {
                var path = Game1.game1.takeMapScreenshot(0.2f, "JunibootGrampleton", null);
                Mark("grampleton-screenshot=" + path);
            }
            phase = 13;
            Game1.warpFarmer(WitchSwamp, 20, 41, false);
        }
        else if (phase == 13 && Game1.currentLocation.Name == WitchSwamp)
        {
            if (reload && Game1.CurrentEvent is { id: "181091231", skippable: true })
            {
                phase = 15;
                VerifyWitchSwamp();
                Mark("distant-lands-introduction");
                Mark("done");
                GameRunner.instance.Exit();
                return;
            }
            if (!Context.IsPlayerFree)
                return;
            hold = e.Ticks;
            phase = 14;
        }
        else if (phase == 14 && Context.IsPlayerFree && e.Ticks - hold > 120)
        {
            phase = 15;
            VerifyWitchSwamp();
            FinishRoute();
        }
        else if (phase == 5 && !reload && Context.IsPlayerFree && Game1.currentLocation.Name == "FarmHouse")
        {
            phase = 6;
            Game1.saveOnNewDay = true;
            Game1.NewDay(0f);
        }
        else if (phase == 6 && Game1.dayOfMonth >= 2 && Context.IsPlayerFree)
        {
            Mark("day-two");
            phase = 7;
            Game1.exitToTitle = true;
        }
    }

    private void FinishRoute()
    {
        phase = 5;
        if (reload)
        {
            Mark("done");
            GameRunner.instance.Exit();
        }
        else
            Game1.warpFarmer("FarmHouse", 9, 8, false);
    }

    private void Mark(string message) => Monitor.Log("EXPANDED " + message, LogLevel.Info);
}
