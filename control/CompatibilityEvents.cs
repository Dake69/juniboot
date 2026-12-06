using System.Runtime.CompilerServices;
using HarmonyLib;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Input;
using StardewModdingAPI;
using StardewModdingAPI.Enums;
using StardewValley;
using StardewValley.Menus;
using StardewValley.Mods;

namespace Juniboot.Control;

internal sealed class CompatibilityEvents : ICompatibilityWorld
{
    private static CompatibilityEvents runtime = null!;
    private readonly CompatibilitySession session;
    private Action? initialize;
    private readonly GameLoopHub hub;
    private readonly CompatibilityCommands commands;
    private readonly HashSet<string> publishedCommands = new(StringComparer.OrdinalIgnoreCase);
    private readonly int mainThread = Environment.CurrentManagedThreadId;
    private readonly ConditionalWeakTable<Game1, Screen> screens = new();
    private Screen? ActiveScreen => Game1.game1 is { } game ? screens.GetOrCreateValue(game) : null;

    private CompatibilityEvents(CompatibilitySession session) =>
        (this.session, hub, commands) = (session, session.GameLoop, session.Commands);

    public static void Install(CompatibilitySession session, Action initialize, bool fullCompatibility)
    {
        runtime = new CompatibilityEvents(session) { initialize = initialize };
        const string patchId = "juniboot.compatibility.events";
        var harmony = new Harmony(patchId);
        try
        {
            harmony.Patch(Required(typeof(GameRunner), "Update", typeof(GameTime)),
                postfix: Hook(nameof(FinishFrame)));
            harmony.Patch(Required(typeof(GameRunner), nameof(GameRunner.RemoveGameInstance), typeof(Game1)),
                postfix: Hook(nameof(RemoveScreen)));
            harmony.Patch(Required(typeof(Game1), "LoadContent"), postfix: Hook(nameof(InitializeMods)));
            harmony.Patch(Required(typeof(Game1), "Update", typeof(GameTime)),
                prefix: Hook(nameof(BeforeUpdate)), postfix: Hook(nameof(AfterUpdate)));
            harmony.Patch(Required(typeof(TitleMenu), nameof(TitleMenu.createdNewCharacter), typeof(bool)),
                prefix: Hook(nameof(BeforeNewCharacter)));
            harmony.Patch(Required(typeof(Game1), nameof(Game1.loadForNewGame), typeof(bool)),
                postfix: Hook(nameof(AfterInitializingLocations)));
            harmony.Patch(Required(typeof(ModHooks), nameof(ModHooks.CreatedInitialLocations)),
                prefix: Hook(nameof(BeforeInitializingLocations)));
            harmony.Patch(Required(typeof(ModHooks), nameof(ModHooks.SaveAddedLocations)),
                prefix: Hook(nameof(BeforeRestoringLocations)));
            harmony.Patch(Required(typeof(SaveGame), nameof(SaveGame.Load), typeof(string)),
                postfix: Hook(nameof(BeginLoadingSave)));
            harmony.Patch(Required(typeof(Game1), "UpdateTitleScreenDuringLoadingMode"),
                postfix: Hook(nameof(AfterLoadStep)));
            harmony.Patch(Required(typeof(Game1), "CleanupReturningToTitle"),
                prefix: Hook(nameof(BeforeTitleCleanup)));
            harmony.Patch(Required(typeof(ModHooks), nameof(ModHooks.OnGame1_NewDayAfterFade), typeof(Action)),
                prefix: Hook(nameof(BeforeNewDay)));
            harmony.Patch(Required(typeof(ModHooks), nameof(ModHooks.StartTask), typeof(Task), typeof(string)),
                prefix: Hook(nameof(StartLoadTask)));
            harmony.Patch(Required(typeof(SaveGameMenu), nameof(SaveGameMenu.update), typeof(GameTime)),
                prefix: Hook(nameof(BeforeSaveMenuUpdate)), postfix: Hook(nameof(AfterSaveMenuUpdate)));
            harmony.Patch(Required(typeof(ChatBox), "runCommand", typeof(string)),
                prefix: Hook(nameof(BeforeChatCommand)));
            FarmScene.Install(harmony);
            if (fullCompatibility)
            {
                InstallInput(harmony);
                CompatibilityNetworking.Install(harmony, session);
                CompatibilityRendering.Install(harmony, session.GameLoop);
                inputInstalled = renderingInstalled = networkInstalled = true;
            }
        }
        catch
        {
            harmony.UnpatchAll(patchId);
            throw;
        }
        Context.World = runtime;
    }

    private static bool inputInstalled;
    private static bool renderingInstalled;
    private static bool networkInstalled;

    internal static void EnableNativeNetworking(CompatibilitySession session)
    {
        if (networkInstalled)
            return;
        var harmony = new Harmony("juniboot.native.network");
        try { CompatibilityNetworking.Install(harmony, session); networkInstalled = true; }
        catch { harmony.UnpatchAll(harmony.Id); throw; }
    }

    private static void InstallInput(Harmony harmony)
    {
        harmony.Patch(Required(typeof(InputState), nameof(InputState.GetKeyboardState)),
            postfix: Hook(nameof(FilterKeyboard)));
        harmony.Patch(Required(typeof(InputState), nameof(InputState.GetMouseState)),
            postfix: Hook(nameof(FilterMouse)));
        harmony.Patch(Required(typeof(InputState), nameof(InputState.GetGamePadState)),
            postfix: Hook(nameof(FilterGamePad)));
    }

    internal static void EnableNativeInput()
    {
        if (inputInstalled)
            return;
        var harmony = new Harmony("juniboot.native.input");
        try { InstallInput(harmony); inputInstalled = true; }
        catch { harmony.UnpatchAll(harmony.Id); throw; }
    }

    internal static void EnableNativeRendering(GameLoopHub hub)
    {
        if (renderingInstalled)
            return;
        var harmony = new Harmony("juniboot.native.rendering");
        try { CompatibilityRendering.Install(harmony, hub); renderingInstalled = true; }
        catch { harmony.UnpatchAll(harmony.Id); throw; }
    }

    private static System.Reflection.MethodInfo Required(Type type, string name, params Type[] arguments) =>
        AccessTools.DeclaredMethod(type, name, arguments) ?? throw new MissingMethodException(type.FullName, name);

    private static HarmonyMethod Hook(string name) => new(typeof(CompatibilityEvents), name);

    private static void InitializeMods() => Interlocked.Exchange(ref runtime.initialize, null)?.Invoke();

    private static void FilterKeyboard(ref KeyboardState __result)
    {
        if (CompatibilityInput.Current is { } input)
            __result = input.Filter(__result);
    }

    private static void FilterMouse(ref MouseState __result)
    {
        if (CompatibilityInput.Current is { } input)
            __result = input.Filter(__result);
    }

    private static void FilterGamePad(ref GamePadState __result)
    {
        if (CompatibilityInput.Current is { } input)
            __result = input.Filter(__result);
    }

    private static void FinishFrame() => runtime.hub.FinishFrame();

    private static void RemoveScreen(Game1 __0)
    {
        if (runtime.screens.TryGetValue(__0, out var screen))
        {
            screen.Closing = true;
            screen.World.Stop();
        }
    }

    private static void BeforeUpdate(Game1 __instance, out bool __state)
    {
        var screen = runtime.screens.GetOrCreateValue(__instance);
        if (screen.Closing)
        {
            __state = false;
            return;
        }
        runtime.hub.RaiseLaunched();
        runtime.commands.Publish(RegisterCommand);
        runtime.session.PublishNativeMessages();
        runtime.ObserveWorld(screen);
        if (runtime.session.HasInputListeners)
            CompatibilityInput.For(__instance).Sample(__instance, runtime.session);
        __state = CanDispatchTicks(screen);
        if (__state)
        {
            screen.World.CheckMenu(runtime.hub);
            runtime.hub.BeforeTick();
        }
    }

    private static void AfterUpdate(Game1 __instance, bool __state)
    {
        var screen = runtime.screens.GetOrCreateValue(__instance);
        if (screen.Closing)
            return;
        FarmScene.CheckTitle();
        runtime.ObserveWorld(screen);
        if (!CanDispatchTicks(screen) || Game1.exitToTitle)
            return;
        screen.World.CheckMenu(runtime.hub);
        if (screen.Ready)
            screen.World.CheckWorld(runtime.hub);
        CompatibilityAssets.PollDevelopmentChanges();
        if (__state)
            runtime.hub.AfterTick();
    }

    private static bool IsSaving => Game1.game1?.IsSaving == true;

    private static bool BeforeChatCommand(ChatBox __instance, string __0)
    {
        string? command = ArgUtility.SplitBySpaceAndGet(__0, 0);
        if (command == null || !runtime.publishedCommands.Contains(command))
            return true;
        return !ChatCommands.TryHandle(ArgUtility.SplitBySpaceQuoteAware(__0), __instance);
    }

    private static void RegisterCommand(CompatibilityCommands.RegisteredCommand command)
    {
        ChatCommands.Register(command.Name, (tokens, chat) =>
        {
            try { command.Callback(command.Name, tokens[1..]); }
            catch (Exception error)
            {
                command.Monitor.Log(error.ToString(), LogLevel.Error);
                chat.addErrorMessage($"Juniboot command /{command.Name} failed. See the launcher log.");
            }
        }, _ => command.Documentation);
        runtime.publishedCommands.Add(command.Name);
    }

    private static bool IsTransitioning => Game1.gameMode == Game1.loadingMode || IsSaving || Game1.newDay ||
        Game1.activeClickableMenu is SaveGameMenu;

    private static bool CanDispatchTicks(Screen screen) => !IsTransitioning && !screen.Creating && !screen.WaitingForSave;

    private void ObserveWorld(Screen screen)
    {
        if (Game1.activeClickableMenu is TitleMenu)
        {
            if (!screen.Ready && screen.Stage != LoadStage.ReturningToTitle)
                return;
            bool wasReady = screen.Ready;
            screen.Reset();
            SetStage(screen, LoadStage.None);
            if (wasReady && hub.ReturnedToTitle.HasListeners)
                hub.ReturnedToTitle.Raise(new());
            return;
        }
        if (IsTransitioning || Game1.exitToTitle || Game1.gameMode != Game1.playingGameMode || !Game1.hasLoadedGame ||
            Game1.currentLocation == null || Game1.dayOfMonth < 1)
            return;

        if ((screen.Creating || screen.WaitingForSave) && screen.CompletedSave == null)
            return;

        int time = Game1.timeOfDay;
        bool justLoaded = !screen.Ready;
        bool justSaved = screen.CompletedSave.HasValue;
        if (screen.CompletedSave is bool created)
        {
            screen.CompletedSave = null;
            screen.Creating = false;
            screen.WaitingForSave = false;
            if (created)
            {
                SetStage(screen, LoadStage.CreatedSaveFile);
                if (hub.SaveCreated.HasListeners)
                    hub.SaveCreated.Raise(new());
            }
            if (!created && hub.Saved.HasListeners)
                hub.Saved.Raise(new());
        }
        if (justLoaded)
        {
            screen.Time = time;
            screen.LoadingSave = false;
            SetStage(screen, LoadStage.Loaded);
            screen.Ready = true;
            screen.World.Start(hub);
            SetStage(screen, LoadStage.Ready);
            if (hub.SaveLoaded.HasListeners)
                hub.SaveLoaded.Raise(new());
            if (hub.DayStarted.HasListeners)
                hub.DayStarted.Raise(new());
        }
        else if (screen.EndingDay is int endingDay)
        {
            if (endingDay == Game1.Date.TotalDays)
                return;
            screen.EndingDay = null;
            screen.Time = time;
            if (hub.DayStarted.HasListeners)
                hub.DayStarted.Raise(new());
        }
        else if (screen.Time != time)
        {
            int previous = screen.Time;
            screen.Time = time;
            if (hub.TimeChanged.HasListeners)
                hub.TimeChanged.Raise(new(previous, time));
        }
        if (justLoaded || justSaved)
            FarmScene.AfterSave(GetSaveFolder());
    }

    private static void BeforeNewCharacter()
    {
        if (runtime.ActiveScreen is { } screen)
        {
            screen.Creating = true;
            runtime.SetStage(screen, LoadStage.CreatedBasicInfo);
        }
    }

    private static void BeforeInitializingLocations() => runtime.SetActiveStage(LoadStage.CreatedInitialLocations);

    private static void AfterInitializingLocations(bool __0)
    {
        if (!__0)
            runtime.SetActiveStage(LoadStage.CreatedLocations);
    }

    private static void BeforeRestoringLocations() => runtime.SetActiveStage(LoadStage.SaveAddedLocations);

    private static void BeginLoadingSave(string __0)
    {
        if (runtime.ActiveScreen is { } screen)
        {
            screen.LoadingSave = true;
            screen.SaveSlot = Path.GetFileName(__0);
        }
    }

    private static void AfterLoadStep()
    {
        if (runtime.ActiveScreen is not { LoadingSave: true } screen || SaveGame.CancelToTitle)
            return;

        // These are the checkpoints yielded by Stardew's local save loader.
        switch (Game1.currentLoader?.Current)
        {
            case 20 when SaveGame.loaded != null:
                runtime.SetStage(screen, LoadStage.SaveParsed);
                break;
            case 36:
                runtime.SetStage(screen, LoadStage.SaveLoadedBasicInfo);
                break;
            case 50:
                runtime.SetStage(screen, LoadStage.SaveLoadedLocations);
                break;
            case 100 when Game1.gameMode == Game1.playingGameMode:
                runtime.SetStage(screen, LoadStage.Preloaded);
                break;
        }
    }

    private static void BeforeTitleCleanup()
    {
        if (runtime.ActiveScreen is { Stage: not LoadStage.None } screen)
        {
            screen.World.Stop();
            runtime.SetStage(screen, LoadStage.ReturningToTitle);
        }
    }

    private void SetActiveStage(LoadStage stage)
    {
        if (Environment.CurrentManagedThreadId == mainThread && ActiveScreen is { } screen)
            SetStage(screen, stage);
    }

    private void SetStage(Screen screen, LoadStage stage)
    {
        var old = screen.Stage;
        if (old == stage)
            return;
        screen.Stage = stage;
        if (hub.LoadStageChanged.HasListeners)
            hub.LoadStageChanged.Raise(new(old, stage));
    }

    private static void BeforeNewDay()
    {
        if (runtime.ActiveScreen is not { Ready: true, EndingDay: null } screen)
            return;
        screen.EndingDay = Game1.Date.TotalDays;
        if (runtime.hub.DayEnding.HasListeners)
            runtime.hub.DayEnding.Raise(new());
        screen.WaitingForSave = Game1.IsMasterGame && Game1.saveOnNewDay;
    }

    private static bool StartLoadTask(Task __0, string __1, ref Task __result)
    {
        if (Environment.CurrentManagedThreadId != runtime.mainThread ||
            __1 is not ("Load_ReadSave" or "Load_LoadForNewGame" or "Load_Farmer" or "Load_Locations"))
            return true;

        // Save loading can enter the modded content manager and request graphics on the game thread.
        // Running these jobs on that thread avoids waiting on a worker that needs it to draw.
        __0.RunSynchronously(TaskScheduler.Default);
        __result = __0;
        return false;
    }

    private static void BeforeSaveMenuUpdate(IEnumerator<int>? ___loader, out bool __state) => __state = ___loader != null;

    private static void AfterSaveMenuUpdate(IEnumerator<int>? ___loader, bool __state)
    {
        if (__state == (___loader != null) || runtime.ActiveScreen is not { } screen)
            return;
        if (!__state)
        {
            // The menu has created its save iterator and will first advance it on the next update.
            bool creating = !screen.Ready;
            screen.PendingSave = creating;
            if (creating)
            {
                if (runtime.hub.SaveCreating.HasListeners)
                    runtime.hub.SaveCreating.Raise(new());
            }
            else if (runtime.hub.Saving.HasListeners)
                runtime.hub.Saving.Raise(new());
        }
        else
        {
            screen.CompletedSave = screen.PendingSave;
            screen.PendingSave = null;
        }
    }

    public bool IsWorldReady => ActiveScreen?.Ready == true;
    public bool IsPlayerFree => IsWorldReady && Game1.currentLocation != null && Game1.activeClickableMenu == null &&
        !Game1.dialogueUp && (!Game1.eventUp || Game1.isFestival());
    public bool CanPlayerMove => IsPlayerFree && Game1.player.CanMove;
    public int ScreenId => Game1.game1?.instanceId ?? 0;
    public bool IsMainPlayer => Game1.IsMasterGame && ScreenId == 0 && TitleMenu.subMenu is not FarmhandMenu;
    public bool IsSplitScreen => LocalMultiplayer.IsLocalMultiplayer();
    public bool IsMultiplayer => IsSplitScreen || IsWorldReady && Game1.IsMultiplayer;
    public bool HasRemotePlayers => IsMultiplayer && !Game1.hasLocalClientsOnly && Game1.getOnlineFarmers().Count > 1;
    public bool IsOnHostComputer => IsMainPlayer || IsSplitScreen;
    public bool HasScreenId(int id) => GameRunner.instance?.gameInstances.Exists(game => game.instanceId == id) ?? id == 0;

    public DirectoryInfo? GetSaveFolder()
    {
        if (ActiveScreen is not { Stage: not LoadStage.None } screen || !IsOnHostComputer)
            return null;

        string saves = StardewValley.Program.GetSavesFolder();
        if (screen.SaveSlot is { Length: > 0 } slot && slot is not ("." or ".."))
            return new DirectoryInfo(Path.Combine(saves, slot));

        string name = Game1.GetSaveGameName(set_value: false);
        var folder = new DirectoryInfo(Path.Combine(saves, $"{SaveGame.FilterFileName(name)}_{Game1.uniqueIDForThisGame}"));
        return folder;
    }

    public string? ReadSaveValue(string key)
    {
        var screen = RequireSave();
        var loaded = screen.Creating ? null : SaveGame.loaded?.CustomData;
        if (screen.LoadingSave && loaded != null)
            return loaded.GetValueOrDefault(key);
        return Game1.CustomData.TryGetValue(key, out string? value) ? value : loaded?.GetValueOrDefault(key);
    }

    public void WriteSaveValue(string key, string? value)
    {
        var screen = RequireSave();
        Write(Game1.CustomData);
        if (!screen.Creating && SaveGame.loaded?.CustomData is { } loaded && !ReferenceEquals(loaded, Game1.CustomData))
            Write(loaded);

        void Write(IDictionary<string, string> data)
        {
            if (value is null)
                data.Remove(key);
            else
                data[key] = value;
        }
    }

    private Screen RequireSave()
    {
        if (Environment.CurrentManagedThreadId != mainThread || !IsOnHostComputer ||
            ActiveScreen is not { Stage: not LoadStage.None } screen)
            throw new InvalidOperationException("Save data requires an active save on the host's game thread.");
        return screen;
    }

    private sealed class Screen
    {
        internal readonly CompatibilityWorldEvents World = new();
        internal bool Ready;
        internal bool Closing;
        internal bool Creating;
        internal bool LoadingSave;
        internal string? SaveSlot;
        internal LoadStage Stage;
        internal bool WaitingForSave;
        internal bool? PendingSave;
        internal bool? CompletedSave;
        internal int? EndingDay;
        internal int Time;

        internal void Reset()
        {
            World.Stop();
            Ready = false;
            Creating = false;
            LoadingSave = false;
            SaveSlot = null;
            WaitingForSave = false;
            PendingSave = null;
            CompletedSave = null;
            EndingDay = null;
            Time = 0;
        }
    }
}
