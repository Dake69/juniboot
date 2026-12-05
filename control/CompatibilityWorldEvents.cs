using System.Collections.Concurrent;
using StardewModdingAPI.Events;
using StardewValley;
using StardewValley.Locations;
using StardewValley.Menus;

namespace Juniboot.Control;

internal sealed class CompatibilityWorldEvents
{
    private GameLocation? playerLocation;
    private IClickableMenu? activeMenu;
    private NpcChanges? npcs;

    internal void Start(GameLoopHub hub)
    {
        playerLocation = Game1.player?.currentLocation;
        if (playerLocation != null)
            CompatibilityAssets.PrefetchNeighbors(playerLocation);
        if (hub.NpcListChanged.HasListeners)
            (npcs ??= new()).RefreshLocations();
    }

    internal void CheckMenu(GameLoopHub hub)
    {
        var old = activeMenu;
        activeMenu = Game1.activeClickableMenu;
        if (!ReferenceEquals(old, activeMenu) && hub.MenuChanged.HasListeners)
            hub.MenuChanged.Raise(new(old, activeMenu));
    }

    internal void CheckWorld(GameLoopHub hub)
    {
        var farmer = Game1.player;
        var old = playerLocation;
        var current = farmer?.currentLocation;
        playerLocation = current ?? old;

        if (hub.NpcListChanged.HasListeners)
        {
            (npcs ??= new()).RefreshLocations();
            npcs.Publish(hub.NpcListChanged);
        }
        else if (npcs != null)
        {
            npcs.Dispose();
            npcs = null;
        }

        if (farmer != null && old != null && current != null && !ReferenceEquals(old, current))
        {
            CompatibilityAssets.PrefetchNeighbors(current);
            if (hub.Warped.HasListeners)
                hub.Warped.Raise(new(farmer, old, current));
        }
    }

    internal void Stop()
    {
        playerLocation = null;
        npcs?.Dispose();
        npcs = null;
    }

    private sealed class NpcChanges : IDisposable
    {
        private readonly Dictionary<GameLocation, LocationChanges> locations = new(ReferenceEqualityComparer.Instance);
        private readonly HashSet<GameLocation> seen = new(ReferenceEqualityComparer.Instance);
        private readonly List<GameLocation> retired = new();
        private readonly ConcurrentQueue<LocationChanges> dirty = new();
        private readonly List<NpcListChangedEventArgs> pending = new();
        private readonly Func<GameLocation, bool> visit;

        internal NpcChanges() => visit = Visit;

        internal void RefreshLocations()
        {
            seen.Clear();
            var world = Game1.locations;
            for (int i = 0; i < world.Count; i++)
                Visit(world[i]);
            foreach (var mine in MineShaft.activeMines)
                Visit(mine);
            foreach (var level in VolcanoDungeon.activeLevels)
                Visit(level);
            if (Game1.currentLocation is { } current)
                Visit(current);

            foreach (var entry in locations)
            {
                if (!seen.Contains(entry.Key))
                    retired.Add(entry.Key);
            }
            foreach (var location in retired)
            {
                if (locations.Remove(location, out var changes))
                    changes.Dispose();
            }
            retired.Clear();
        }

        private bool Visit(GameLocation location)
        {
            if (!seen.Add(location))
                return true;
            if (!locations.ContainsKey(location))
                locations.Add(location, new(location, dirty));
            location.ForEachInstancedInterior(visit);
            return true;
        }

        internal void Publish(ModEvent<NpcListChangedEventArgs> listeners)
        {
            // Snapshot every change before invoking callbacks. Handler edits belong to the next tick.
            while (dirty.TryDequeue(out var location))
            {
                if (location.TakeChanges() is { } args)
                    pending.Add(args);
            }
            foreach (var args in pending)
                listeners.Raise(args);
            pending.Clear();
        }

        public void Dispose()
        {
            foreach (var changes in locations.Values)
                changes.Dispose();
            locations.Clear();
        }
    }

    private sealed class LocationChanges : IDisposable
    {
        private readonly GameLocation location;
        private readonly ConcurrentQueue<LocationChanges> dirty;
        private readonly Dictionary<NPC, bool> changes = new(ReferenceEqualityComparer.Instance);
        private bool queued;
        private bool disposed;

        internal LocationChanges(GameLocation location, ConcurrentQueue<LocationChanges> dirty)
        {
            this.location = location;
            this.dirty = dirty;
            location.characters.OnValueAdded += Added;
            location.characters.OnValueRemoved += Removed;
        }

        private void Added(NPC npc) => Record(npc, true);
        private void Removed(NPC npc) => Record(npc, false);

        private void Record(NPC npc, bool added)
        {
            lock (changes)
            {
                if (disposed)
                    return;
                if (changes.TryGetValue(npc, out bool previous) && previous != added)
                    changes.Remove(npc);
                else
                    changes[npc] = added;
                if (!queued && changes.Count != 0)
                {
                    queued = true;
                    dirty.Enqueue(this);
                }
            }
        }

        internal NpcListChangedEventArgs? TakeChanges()
        {
            lock (changes)
            {
                queued = false;
                if (disposed || changes.Count == 0)
                    return null;
                var args = new NpcListChangedEventArgs(location,
                    changes.Where(entry => entry.Value).Select(entry => entry.Key).ToArray(),
                    changes.Where(entry => !entry.Value).Select(entry => entry.Key).ToArray());
                changes.Clear();
                return args;
            }
        }

        public void Dispose()
        {
            location.characters.OnValueAdded -= Added;
            location.characters.OnValueRemoved -= Removed;
            lock (changes)
            {
                disposed = true;
                changes.Clear();
            }
        }
    }
}
