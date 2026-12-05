using System.Reflection;
using StardewModdingAPI;
using StardewModdingAPI.Enums;
using StardewModdingAPI.Events;

namespace StardewModdingAPI.Enums
{
    public enum LoadStage
    {
        None = 0,
        CreatedBasicInfo = 1,
        CreatedLocations = 2,
        CreatedSaveFile = 3,
        SaveParsed = 4,
        SaveLoadedBasicInfo = 5,
        SaveLoadedLocations = 6,
        Preloaded = 7,
        Loaded = 8,
        Ready = 9,
        CreatedInitialLocations = 10,
        SaveAddedLocations = 11,
        ReturningToTitle = 12,
    }
}

namespace StardewModdingAPI.Events
{
    public interface IGameLoopEvents
    {
        event EventHandler<GameLaunchedEventArgs> GameLaunched;
        event EventHandler<SaveCreatingEventArgs> SaveCreating;
        event EventHandler<SaveCreatedEventArgs> SaveCreated;
        event EventHandler<SaveLoadedEventArgs> SaveLoaded;
        event EventHandler<DayEndingEventArgs> DayEnding;
        event EventHandler<SavingEventArgs> Saving;
        event EventHandler<SavedEventArgs> Saved;
        event EventHandler<DayStartedEventArgs> DayStarted;
        event EventHandler<TimeChangedEventArgs> TimeChanged;
        event EventHandler<ReturnedToTitleEventArgs> ReturnedToTitle;
        event EventHandler<UpdateTickingEventArgs> UpdateTicking;
        event EventHandler<UpdateTickedEventArgs> UpdateTicked;
        event EventHandler<OneSecondUpdateTickingEventArgs> OneSecondUpdateTicking;
        event EventHandler<OneSecondUpdateTickedEventArgs> OneSecondUpdateTicked;
    }

    public interface ISpecializedEvents
    {
        event EventHandler<LoadStageChangedEventArgs> LoadStageChanged;
    }

    public class LoadStageChangedEventArgs : EventArgs
    {
        public LoadStageChangedEventArgs(LoadStage old, LoadStage current) => (OldStage, NewStage) = (old, current);
        public LoadStage OldStage { get; }
        public LoadStage NewStage { get; }
    }

    public enum EventPriority { Low = -1000, Normal = 0, High = 1000 }

    [AttributeUsage(AttributeTargets.Method)]
    public sealed class EventPriorityAttribute : Attribute
    {
        public EventPriorityAttribute(EventPriority priority) => Priority = priority;
        public EventPriority Priority { get; }
    }

    public sealed class GameLaunchedEventArgs : EventArgs { }
    public sealed class SaveCreatingEventArgs : EventArgs { }
    public sealed class SaveCreatedEventArgs : EventArgs { }
    public sealed class SaveLoadedEventArgs : EventArgs { }
    public sealed class DayEndingEventArgs : EventArgs { }
    public sealed class SavingEventArgs : EventArgs { }
    public sealed class SavedEventArgs : EventArgs { }
    public sealed class DayStartedEventArgs : EventArgs { }
    public sealed class ReturnedToTitleEventArgs : EventArgs { }

    public sealed class TimeChangedEventArgs : EventArgs
    {
        internal TimeChangedEventArgs(int oldTime, int newTime) => (OldTime, NewTime) = (oldTime, newTime);
        public int OldTime { get; }
        public int NewTime { get; }
    }

    public sealed class UpdateTickingEventArgs : EventArgs
    {
        internal UpdateTickingEventArgs(uint ticks) => Ticks = ticks;
        public uint Ticks { get; }
        public bool IsOneSecond => IsMultipleOf(60);
        public bool IsMultipleOf(uint number) => Ticks % number == 0;
    }

    public sealed class UpdateTickedEventArgs : EventArgs
    {
        internal UpdateTickedEventArgs(uint ticks) => Ticks = ticks;
        public uint Ticks { get; }
        public bool IsOneSecond => IsMultipleOf(60);
        public bool IsMultipleOf(uint number) => Ticks % number == 0;
    }

    public sealed class OneSecondUpdateTickingEventArgs : EventArgs
    {
        internal OneSecondUpdateTickingEventArgs(uint ticks) => Ticks = ticks;
        public uint Ticks { get; }
        public bool IsMultipleOf(uint number) => Ticks % number == 0;
    }

    public sealed class OneSecondUpdateTickedEventArgs : EventArgs
    {
        internal OneSecondUpdateTickedEventArgs(uint ticks) => Ticks = ticks;
        public uint Ticks { get; }
        public bool IsMultipleOf(uint number) => Ticks % number == 0;
    }
}

namespace Juniboot
{
    internal sealed partial class GameLoopHub
    {
        internal readonly ModEvent<GameLaunchedEventArgs> GameLaunched = new();
        internal readonly ModEvent<SaveCreatingEventArgs> SaveCreating = new();
        internal readonly ModEvent<SaveCreatedEventArgs> SaveCreated = new();
        internal readonly ModEvent<SaveLoadedEventArgs> SaveLoaded = new();
        internal readonly ModEvent<DayEndingEventArgs> DayEnding = new();
        internal readonly ModEvent<SavingEventArgs> Saving = new();
        internal readonly ModEvent<SavedEventArgs> Saved = new();
        internal readonly ModEvent<DayStartedEventArgs> DayStarted = new();
        internal readonly ModEvent<TimeChangedEventArgs> TimeChanged = new();
        internal readonly ModEvent<ReturnedToTitleEventArgs> ReturnedToTitle = new();
        internal readonly ModEvent<UpdateTickingEventArgs> UpdateTicking = new();
        internal readonly ModEvent<UpdateTickedEventArgs> UpdateTicked = new();
        internal readonly ModEvent<OneSecondUpdateTickingEventArgs> OneSecondUpdateTicking = new();
        internal readonly ModEvent<OneSecondUpdateTickedEventArgs> OneSecondUpdateTicked = new();
        internal readonly ModEvent<LoadStageChangedEventArgs> LoadStageChanged = new();

        private uint ticks;
        private bool launched;

        internal void FinishFrame() => ticks++;

        internal void RaiseLaunched()
        {
            if (launched)
                return;
            launched = true;
            Context.IsGameLaunched = true;
            if (GameLaunched.HasListeners)
                GameLaunched.Raise(new());
        }

        internal void BeforeTick()
        {
            if (UpdateTicking.HasListeners)
                UpdateTicking.Raise(new(ticks));
            if (ticks % 60 == 0 && OneSecondUpdateTicking.HasListeners)
                OneSecondUpdateTicking.Raise(new(ticks));
        }

        internal void AfterTick()
        {
            if (UpdateTicked.HasListeners)
                UpdateTicked.Raise(new(ticks));
            if (ticks % 60 == 0 && OneSecondUpdateTicked.HasListeners)
                OneSecondUpdateTicked.Raise(new(ticks));
        }
    }

    internal sealed partial class GameLoopEvents : IGameLoopEvents, ISpecializedEvents
    {
        private readonly GameLoopHub hub;
        private readonly IMonitor monitor;
        internal string ModId { get; }

        internal GameLoopEvents(GameLoopHub hub, IMonitor monitor, string modId) =>
            (this.hub, this.monitor, ModId) = (hub, monitor, modId);

        internal bool Enabled { get; set; }
        internal IMonitor Monitor => monitor;

        public event EventHandler<LoadStageChangedEventArgs> LoadStageChanged
        {
            add => hub.LoadStageChanged.Add(this, value);
            remove => hub.LoadStageChanged.Remove(this, value);
        }

        public event EventHandler<GameLaunchedEventArgs> GameLaunched
        {
            add => hub.GameLaunched.Add(this, value);
            remove => hub.GameLaunched.Remove(this, value);
        }

        public event EventHandler<SaveCreatingEventArgs> SaveCreating
        {
            add => hub.SaveCreating.Add(this, value);
            remove => hub.SaveCreating.Remove(this, value);
        }

        public event EventHandler<SaveCreatedEventArgs> SaveCreated
        {
            add => hub.SaveCreated.Add(this, value);
            remove => hub.SaveCreated.Remove(this, value);
        }

        public event EventHandler<SaveLoadedEventArgs> SaveLoaded
        {
            add => hub.SaveLoaded.Add(this, value);
            remove => hub.SaveLoaded.Remove(this, value);
        }

        public event EventHandler<DayEndingEventArgs> DayEnding
        {
            add => hub.DayEnding.Add(this, value);
            remove => hub.DayEnding.Remove(this, value);
        }

        public event EventHandler<SavingEventArgs> Saving
        {
            add => hub.Saving.Add(this, value);
            remove => hub.Saving.Remove(this, value);
        }

        public event EventHandler<SavedEventArgs> Saved
        {
            add => hub.Saved.Add(this, value);
            remove => hub.Saved.Remove(this, value);
        }

        public event EventHandler<DayStartedEventArgs> DayStarted
        {
            add => hub.DayStarted.Add(this, value);
            remove => hub.DayStarted.Remove(this, value);
        }

        public event EventHandler<TimeChangedEventArgs> TimeChanged
        {
            add => hub.TimeChanged.Add(this, value);
            remove => hub.TimeChanged.Remove(this, value);
        }

        public event EventHandler<ReturnedToTitleEventArgs> ReturnedToTitle
        {
            add => hub.ReturnedToTitle.Add(this, value);
            remove => hub.ReturnedToTitle.Remove(this, value);
        }

        public event EventHandler<UpdateTickingEventArgs> UpdateTicking
        {
            add => hub.UpdateTicking.Add(this, value);
            remove => hub.UpdateTicking.Remove(this, value);
        }

        public event EventHandler<UpdateTickedEventArgs> UpdateTicked
        {
            add => hub.UpdateTicked.Add(this, value);
            remove => hub.UpdateTicked.Remove(this, value);
        }

        public event EventHandler<OneSecondUpdateTickingEventArgs> OneSecondUpdateTicking
        {
            add => hub.OneSecondUpdateTicking.Add(this, value);
            remove => hub.OneSecondUpdateTicking.Remove(this, value);
        }

        public event EventHandler<OneSecondUpdateTickedEventArgs> OneSecondUpdateTicked
        {
            add => hub.OneSecondUpdateTicked.Add(this, value);
            remove => hub.OneSecondUpdateTicked.Remove(this, value);
        }
    }

    internal sealed class ModEvent<T> where T : EventArgs
    {
        private readonly object gate = new();
        private readonly List<Listener> listeners = new();
        private Listener[] ordered = Array.Empty<Listener>();

        internal bool HasListeners => Volatile.Read(ref ordered).Length != 0;

        internal void Add(GameLoopEvents owner, EventHandler<T>? handler)
        {
            if (handler == null)
                return;
            lock (gate)
            {
                foreach (EventHandler<T> item in handler.GetInvocationList())
                {
                    var priority = item.Method.GetCustomAttribute<EventPriorityAttribute>()?.Priority ?? EventPriority.Normal;
                    listeners.Add(new Listener(owner, item, priority, $"{typeof(T).Name}: {item.Method.Name}"));
                }
                Reorder();
            }
        }

        internal void Remove(GameLoopEvents owner, EventHandler<T>? handler)
        {
            if (handler == null)
                return;
            lock (gate)
            {
                var group = handler.GetInvocationList();
                var matchingOwner = Enumerable.Range(0, listeners.Count)
                    .Where(index => ReferenceEquals(listeners[index].Owner, owner)).ToArray();
                for (int start = matchingOwner.Length - group.Length; start >= 0; start--)
                {
                    bool match = true;
                    for (int offset = 0; offset < group.Length; offset++)
                    {
                        var entry = listeners[matchingOwner[start + offset]];
                        if ((Delegate)entry.Handler != group[offset])
                        {
                            match = false;
                            break;
                        }
                    }
                    if (!match)
                        continue;
                    for (int offset = group.Length - 1; offset >= 0; offset--)
                        listeners.RemoveAt(matchingOwner[start + offset]);
                    Reorder();
                    break;
                }
            }
        }

        private void Reorder() => Volatile.Write(ref ordered, listeners.OrderByDescending(item => item.Priority).ToArray());

        internal void Raise(T args)
        {
            foreach (var listener in Volatile.Read(ref ordered))
            {
                if (!listener.Owner.Enabled)
                    continue;
                using var timing = RuntimeDiagnostics.Measure("mod event", listener.Owner.ModId, listener.Label);
                try { listener.Handler(null, args); }
                catch (Exception error) { listener.Owner.Monitor.Log(error.ToString(), LogLevel.Error); }
            }
        }

        private sealed record Listener(GameLoopEvents Owner, EventHandler<T> Handler, EventPriority Priority, string Label);
    }
}
