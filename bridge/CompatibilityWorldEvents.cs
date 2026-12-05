using Microsoft.Xna.Framework.Graphics;
using StardewModdingAPI.Events;
using StardewValley;
using StardewValley.Menus;
using StardewValley.Mods;

namespace StardewModdingAPI.Events
{
    public partial interface IModEvents
    {
        IPlayerEvents Player { get; }
        IWorldEvents World { get; }
        IDisplayEvents Display { get; }
    }

    public interface IPlayerEvents
    {
        event EventHandler<WarpedEventArgs> Warped;
    }

    public interface IWorldEvents
    {
        event EventHandler<NpcListChangedEventArgs> NpcListChanged;
    }

    public interface IDisplayEvents
    {
        event EventHandler<MenuChangedEventArgs> MenuChanged;
        event EventHandler<RenderingStepEventArgs> RenderingStep;
        event EventHandler<RenderedWorldEventArgs> RenderedWorld;
        event EventHandler<RenderedActiveMenuEventArgs> RenderedActiveMenu;
    }

    public class WarpedEventArgs : EventArgs
    {
        internal WarpedEventArgs(Farmer player, GameLocation oldLocation, GameLocation newLocation) =>
            (Player, OldLocation, NewLocation) = (player, oldLocation, newLocation);

        public Farmer Player { get; }
        public GameLocation OldLocation { get; }
        public GameLocation NewLocation { get; }
        public bool IsLocalPlayer => Player.IsLocalPlayer;
    }

    public class NpcListChangedEventArgs : EventArgs
    {
        internal NpcListChangedEventArgs(GameLocation location, NPC[] added, NPC[] removed) =>
            (Location, Added, Removed) = (location, added, removed);

        public GameLocation Location { get; }
        public IEnumerable<NPC> Added { get; }
        public IEnumerable<NPC> Removed { get; }
        public bool IsCurrentLocation => ReferenceEquals(Location, Game1.player?.currentLocation);
    }

    public class MenuChangedEventArgs : EventArgs
    {
        internal MenuChangedEventArgs(IClickableMenu? oldMenu, IClickableMenu? newMenu) =>
            (OldMenu, NewMenu) = (oldMenu, newMenu);

        public IClickableMenu? OldMenu { get; }
        public IClickableMenu? NewMenu { get; }
    }

    public class RenderingStepEventArgs : EventArgs
    {
        public RenderingStepEventArgs(RenderSteps step) => Step = step;
        public RenderSteps Step { get; }
        public SpriteBatch SpriteBatch => Game1.spriteBatch;
    }

    public class RenderedWorldEventArgs : EventArgs
    {
        public SpriteBatch SpriteBatch => Game1.spriteBatch;
    }

    public class RenderedActiveMenuEventArgs : EventArgs
    {
        public SpriteBatch SpriteBatch => Game1.spriteBatch;
    }
}

namespace Juniboot
{
    internal sealed partial class CompatibilitySession
    {
        private sealed partial class Helper
        {
            public IPlayerEvents Player => gameLoop;
            public IWorldEvents World => gameLoop;
            public IDisplayEvents Display => gameLoop;
        }
    }

    internal sealed partial class GameLoopHub
    {
        internal readonly ModEvent<WarpedEventArgs> Warped = new();
        internal readonly ModEvent<NpcListChangedEventArgs> NpcListChanged = new();
        internal readonly ModEvent<MenuChangedEventArgs> MenuChanged = new();
        internal readonly ModEvent<RenderingStepEventArgs> RenderingStep = new();
        internal readonly ModEvent<RenderedWorldEventArgs> RenderedWorld = new();
        internal readonly ModEvent<RenderedActiveMenuEventArgs> RenderedActiveMenu = new();
    }

    internal sealed partial class GameLoopEvents : IPlayerEvents, IWorldEvents, IDisplayEvents
    {
        public event EventHandler<WarpedEventArgs> Warped
        {
            add => hub.Warped.Add(this, value);
            remove => hub.Warped.Remove(this, value);
        }

        public event EventHandler<NpcListChangedEventArgs> NpcListChanged
        {
            add => hub.NpcListChanged.Add(this, value);
            remove => hub.NpcListChanged.Remove(this, value);
        }

        public event EventHandler<MenuChangedEventArgs> MenuChanged
        {
            add => hub.MenuChanged.Add(this, value);
            remove => hub.MenuChanged.Remove(this, value);
        }

        public event EventHandler<RenderingStepEventArgs> RenderingStep
        {
            add => hub.RenderingStep.Add(this, value);
            remove => hub.RenderingStep.Remove(this, value);
        }

        public event EventHandler<RenderedWorldEventArgs> RenderedWorld
        {
            add => hub.RenderedWorld.Add(this, value);
            remove => hub.RenderedWorld.Remove(this, value);
        }

        public event EventHandler<RenderedActiveMenuEventArgs> RenderedActiveMenu
        {
            add => hub.RenderedActiveMenu.Add(this, value);
            remove => hub.RenderedActiveMenu.Remove(this, value);
        }
    }
}
