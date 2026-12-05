using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using StardewModdingAPI;
using StardewModdingAPI.Enums;
using StardewModdingAPI.Events;
using StardewModdingAPI.Utilities;
using StardewValley;
using StardewValley.Menus;

public sealed partial class ModEntry : Mod
{
    private const string LocationName = "JunibootSmokeLocation";
    private const string LocationDataKey = "Juniboot.LifecycleProbe/marker";
    private readonly PerScreen<int> position = new(() => 4);
    private int phase;
    private bool reload;
    private bool gotTime;
    private bool sentCommand;
    private WorldProbe world;
    private uint firstDayTick;
    private int firstDay;

    public override void Entry(IModHelper helper)
    {
        if (Environment.GetEnvironmentVariable("JUNIBOOT_DEV_PROBE") == "1")
        {
            StartDevelopmentProbe(helper);
            return;
        }
        reload = Environment.GetEnvironmentVariable("JUNIBOOT_PROBE_RELOAD") == "1";
        if (!reload)
            world = new WorldProbe(helper.Events, LocationName, Mark);
        var assetName = helper.ModContent.GetInternalAssetName("probe-assets.json");
        var probeMap = helper.ModContent.GetInternalAssetName("probe-map.tmx");
        var loop = helper.Events.GameLoop;
        helper.Events.Specialized.LoadStageChanged += (_, e) =>
        {
            Mark($"load-stage={e.OldStage}->{e.NewStage}");
            if (e.NewStage is LoadStage.CreatedInitialLocations or LoadStage.SaveAddedLocations)
                Game1.locations.Add(new GameLocation(probeMap.Name, LocationName));
            if (e.NewStage == LoadStage.SaveParsed)
            {
                Mark("parsed-data=" + helper.Data.ReadSaveData<Sample>("seed")?.Value + " ready=" + Context.IsWorldReady);
                helper.Data.WriteSaveData("early", new Sample { Value = 73 });
            }
        };
        var commands = helper.ConsoleCommands;
        commands.Add("Juniboot_Probe", "Check command invocation in a test profile.", (name, args) =>
            Mark($"command={name} {string.Join("|", args)}"));
        bool rejectedDuplicate = false;
        try { commands.Add("juniboot_probe", "Duplicate test command.", (_, _) => { }); }
        catch (ArgumentException) { rejectedDuplicate = true; }
        loop.GameLaunched += (_, _) =>
        {
            Mark("launched=" + Context.IsGameLaunched + " upstream=" + AppDomain.CurrentDomain.GetAssemblies().Any(assembly =>
            {
                string name = assembly.GetName().Name ?? "";
                return name == "StardewModdingAPI" || name.StartsWith("SMAPI.Toolkit");
            }));
            bool platform = (OperatingSystem.IsMacOS() && Constants.TargetPlatform == GamePlatform.Mac)
                || (OperatingSystem.IsLinux() && Constants.TargetPlatform == GamePlatform.Linux);
            Mark("api=" + Constants.ApiVersion + " platform=" + platform +
                " game-path=" + File.Exists(Path.Combine(Constants.GamePath, "Stardew Valley.dll")));
            Mark("command-owner=" + commands.ModID + " duplicate=" + rejectedDuplicate);
            var data = helper.GameContent.Load<Dictionary<string, string>>(assetName);
            Mark("early-asset=" + data["value"]);
        };
        loop.SaveCreating += (_, _) =>
        {
            Mark("creating ready=" + Context.IsWorldReady);
            helper.Data.WriteSaveData("Seed", new Sample { Value = 17 });
            helper.Data.WriteSaveData("Discard", new Sample { Value = 99 });
            Game1.locations.Single(location => location.Name == LocationName).modData[LocationDataKey] = "created";
            Mark("create-data=" + helper.Data.ReadSaveData<Sample>("seed")?.Value);
        };
        loop.SaveCreated += (_, _) => Mark("created");
        loop.SaveLoaded += (_, _) =>
        {
            Mark("loaded ready=" + Context.IsWorldReady + " host=" + Context.IsMainPlayer +
                " screen=" + Context.ScreenId + " per-screen=" + position.Value +
                " data=" + helper.Data.ReadSaveData<Sample>("sEeD")?.Value +
                " deleted=" + (helper.Data.ReadSaveData<Sample>("discard") == null));
            var location = Game1.locations.Single(item => item.Name == LocationName);
            Mark("location-data=" + location.modData[LocationDataKey]);
            if (reload)
                Mark("early-data=" + helper.Data.ReadSaveData<Sample>("early")?.Value);
            string path = Constants.CurrentSavePath;
            Mark("save-path=" + (path != null && Directory.Exists(path) &&
                Path.GetFileName(path) == Constants.SaveFolderName &&
                Path.GetDirectoryName(path) == StardewValley.Program.GetSavesFolder()));
            firstDay = Game1.dayOfMonth;
        };
        loop.DayStarted += (_, _) => Mark("day-started=" + Game1.dayOfMonth);
        loop.TimeChanged += (_, e) =>
        {
            if (gotTime)
                return;
            gotTime = true;
            Mark($"clock={e.OldTime}->{e.NewTime}");
        };
        loop.DayEnding += OnNormalEnding;
        loop.DayEnding += OnHighEnding;
        loop.DayEnding += OnLowEnding;
        loop.Saving += (_, _) =>
        {
            Mark("saving=" + Game1.dayOfMonth);
            helper.Data.WriteSaveData("Seed", new Sample { Value = 42 });
            helper.Data.WriteSaveData<Sample>("Discard", null);
            Game1.locations.Single(location => location.Name == LocationName).modData[LocationDataKey] = "restored";
        };
        loop.Saved += (_, _) => Mark("saved=" + Game1.dayOfMonth);
        loop.ReturnedToTitle += (_, _) =>
        {
            Mark("title-save-cleared=" + (Constants.CurrentSavePath == null && Constants.SaveFolderName == null));
            Mark("returned=" + Context.IsWorldReady + " DONE");
            GameRunner.instance.Exit();
        };
        loop.UpdateTicking += (_, e) =>
        {
            if (e.Ticks == 0)
                Mark("tick-before=0");
        };
        loop.OneSecondUpdateTicking += (_, e) =>
        {
            if (e.Ticks == 60)
                Mark("second-before=True");
        };
        loop.OneSecondUpdateTicked += (_, e) =>
        {
            if (e.Ticks == 60)
                Mark("second=" + e.IsMultipleOf(60));
        };
        loop.UpdateTicked += Drive;
    }

    private void OnNormalEnding(object sender, DayEndingEventArgs e) => Mark("day-ending=normal");
    [EventPriority(EventPriority.High)]
    private void OnHighEnding(object sender, DayEndingEventArgs e) => Mark("day-ending=high");
    [EventPriority(EventPriority.Low)]
    private void OnLowEnding(object sender, DayEndingEventArgs e) => Mark("day-ending=low");

    private void Drive(object sender, UpdateTickedEventArgs e)
    {
        if (phase == 0 && e.Ticks > 75 && Game1.activeClickableMenu is TitleMenu title)
        {
            phase = 1;
            var saves = StardewValley.Program.GetSavesFolder();
            var profile = Environment.GetEnvironmentVariable("JUNIBOOT_PROBE_PROFILE")
                ?? throw new InvalidOperationException("The lifecycle probe requires a disposable profile.");
            string relative = Path.GetRelativePath(profile, saves);
            if (Path.IsPathRooted(relative) || relative == ".." || relative.StartsWith(".." + Path.DirectorySeparatorChar))
                throw new InvalidOperationException("The game's save directory is outside the disposable profile.");
            if (reload)
            {
                var path = Directory.GetDirectories(saves, "Lifecycle_*").Single();
                Mark("loading-existing=" + Path.GetFileName(path));
                title.skipToTitleButtons();
                return;
            }
            Game1.player.Name = "JunibootProbe";
            Game1.player.farmName.Value = "Lifecycle";
            Game1.player.favoriteThing.Value = "maps";
            Mark("creating-farm");
            title.createdNewCharacter(true);
            return;
        }
        if (!sentCommand && Context.IsWorldReady && Game1.chatBox is { } chat)
        {
            sentCommand = true;
            chat.textBoxEnter("/JUNIBOOT_PROBE alpha \"two words\"");
        }
        if (reload)
        {
            DriveReload();
            return;
        }
        if (!Context.IsWorldReady)
            return;
        if (phase == 1 && firstDay != 0 && Context.IsPlayerFree)
        {
            phase = 2;
            firstDayTick = e.Ticks;
            Game1.performTenMinuteClockUpdate();
        }
        else if (phase == 2 && e.Ticks - firstDayTick > 60 && world.Advance())
        {
            phase = 3;
            Mark("sleeping");
            Game1.saveOnNewDay = true;
            Game1.NewDay(0f);
        }
        else if (phase == 3 && Game1.dayOfMonth != firstDay && Context.IsPlayerFree)
        {
            phase = 4;
            Game1.exitToTitle = true;
        }
    }

    private void DriveReload()
    {
        if (phase == 1 && Game1.activeClickableMenu is TitleMenu title && title.titleInPosition &&
            !title.isTransitioningButtons && title.buttonsToShow > 0)
        {
            phase = 2;
            title.performButtonAction("Load");
        }
        else if (phase == 2 && TitleMenu.subMenu is LoadGameMenu menu && menu.MenuSlots.Count > 0)
        {
            phase = 3;
            Mark("activating-slot");
            menu.MenuSlots.Single().Activate();
        }
        else if (phase == 3 && Context.IsWorldReady)
        {
            phase = 4;
            Game1.exitToTitle = true;
        }
    }

    private void Mark(string value) => Monitor.Log("LIFECYCLE " + value, LogLevel.Info);
    public sealed class Sample { public int Value { get; set; } }
}
