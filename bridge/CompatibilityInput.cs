using System.Runtime.CompilerServices;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Input;
using Newtonsoft.Json;
using StardewValley;

namespace StardewModdingAPI
{
    // Match the values stored in existing mod IL and user keybinds.
    public enum SButton
    {
        None = 0,
        MouseLeft = 1000,
        MouseRight = 1001,
        MouseMiddle = 1002,
        MouseX1 = 1003,
        MouseX2 = 1004,
        ControllerA = SButtonExtensions.ControllerOffset + Buttons.A,
        ControllerB = SButtonExtensions.ControllerOffset + Buttons.B,
        ControllerX = SButtonExtensions.ControllerOffset + Buttons.X,
        ControllerY = SButtonExtensions.ControllerOffset + Buttons.Y,
        ControllerBack = SButtonExtensions.ControllerOffset + Buttons.Back,
        ControllerStart = SButtonExtensions.ControllerOffset + Buttons.Start,
        DPadUp = SButtonExtensions.ControllerOffset + Buttons.DPadUp,
        DPadDown = SButtonExtensions.ControllerOffset + Buttons.DPadDown,
        DPadLeft = SButtonExtensions.ControllerOffset + Buttons.DPadLeft,
        DPadRight = SButtonExtensions.ControllerOffset + Buttons.DPadRight,
        LeftShoulder = SButtonExtensions.ControllerOffset + Buttons.LeftShoulder,
        RightShoulder = SButtonExtensions.ControllerOffset + Buttons.RightShoulder,
        LeftTrigger = SButtonExtensions.ControllerOffset + Buttons.LeftTrigger,
        RightTrigger = SButtonExtensions.ControllerOffset + Buttons.RightTrigger,
        LeftStick = SButtonExtensions.ControllerOffset + Buttons.LeftStick,
        RightStick = SButtonExtensions.ControllerOffset + Buttons.RightStick,
        BigButton = SButtonExtensions.ControllerOffset + Buttons.BigButton,
        LeftThumbstickLeft = SButtonExtensions.ControllerOffset + Buttons.LeftThumbstickLeft,
        LeftThumbstickRight = SButtonExtensions.ControllerOffset + Buttons.LeftThumbstickRight,
        LeftThumbstickDown = SButtonExtensions.ControllerOffset + Buttons.LeftThumbstickDown,
        LeftThumbstickUp = SButtonExtensions.ControllerOffset + Buttons.LeftThumbstickUp,
        RightThumbstickLeft = SButtonExtensions.ControllerOffset + Buttons.RightThumbstickLeft,
        RightThumbstickRight = SButtonExtensions.ControllerOffset + Buttons.RightThumbstickRight,
        RightThumbstickDown = SButtonExtensions.ControllerOffset + Buttons.RightThumbstickDown,
        RightThumbstickUp = SButtonExtensions.ControllerOffset + Buttons.RightThumbstickUp,
        A = Keys.A,
        Add = Keys.Add,
        Apps = Keys.Apps,
        Attn = Keys.Attn,
        B = Keys.B,
        Back = Keys.Back,
        BrowserBack = Keys.BrowserBack,
        BrowserFavorites = Keys.BrowserFavorites,
        BrowserForward = Keys.BrowserForward,
        BrowserHome = Keys.BrowserHome,
        BrowserRefresh = Keys.BrowserRefresh,
        BrowserSearch = Keys.BrowserSearch,
        BrowserStop = Keys.BrowserStop,
        C = Keys.C,
        CapsLock = Keys.CapsLock,
        ChatPadGreen = Keys.ChatPadGreen,
        ChatPadOrange = Keys.ChatPadOrange,
        Crsel = Keys.Crsel,
        D = Keys.D,
        D0 = Keys.D0,
        D1 = Keys.D1,
        D2 = Keys.D2,
        D3 = Keys.D3,
        D4 = Keys.D4,
        D5 = Keys.D5,
        D6 = Keys.D6,
        D7 = Keys.D7,
        D8 = Keys.D8,
        D9 = Keys.D9,
        Decimal = Keys.Decimal,
        Delete = Keys.Delete,
        Divide = Keys.Divide,
        Down = Keys.Down,
        E = Keys.E,
        End = Keys.End,
        Enter = Keys.Enter,
        EraseEof = Keys.EraseEof,
        Escape = Keys.Escape,
        Execute = Keys.Execute,
        Exsel = Keys.Exsel,
        F = Keys.F,
        F1 = Keys.F1,
        F10 = Keys.F10,
        F11 = Keys.F11,
        F12 = Keys.F12,
        F13 = Keys.F13,
        F14 = Keys.F14,
        F15 = Keys.F15,
        F16 = Keys.F16,
        F17 = Keys.F17,
        F18 = Keys.F18,
        F19 = Keys.F19,
        F2 = Keys.F2,
        F20 = Keys.F20,
        F21 = Keys.F21,
        F22 = Keys.F22,
        F23 = Keys.F23,
        F24 = Keys.F24,
        F3 = Keys.F3,
        F4 = Keys.F4,
        F5 = Keys.F5,
        F6 = Keys.F6,
        F7 = Keys.F7,
        F8 = Keys.F8,
        F9 = Keys.F9,
        G = Keys.G,
        H = Keys.H,
        Help = Keys.Help,
        Home = Keys.Home,
        I = Keys.I,
        ImeConvert = Keys.ImeConvert,
        ImeNoConvert = Keys.ImeNoConvert,
        Insert = Keys.Insert,
        J = Keys.J,
        K = Keys.K,
        Kana = Keys.Kana,
        Kanji = Keys.Kanji,
        L = Keys.L,
        LaunchApplication1 = Keys.LaunchApplication1,
        LaunchApplication2 = Keys.LaunchApplication2,
        LaunchMail = Keys.LaunchMail,
        Left = Keys.Left,
        LeftAlt = Keys.LeftAlt,
        LeftControl = Keys.LeftControl,
        LeftShift = Keys.LeftShift,
        LeftWindows = Keys.LeftWindows,
        M = Keys.M,
        MediaNextTrack = Keys.MediaNextTrack,
        MediaPlayPause = Keys.MediaPlayPause,
        MediaPreviousTrack = Keys.MediaPreviousTrack,
        MediaStop = Keys.MediaStop,
        Multiply = Keys.Multiply,
        N = Keys.N,
        NumLock = Keys.NumLock,
        NumPad0 = Keys.NumPad0,
        NumPad1 = Keys.NumPad1,
        NumPad2 = Keys.NumPad2,
        NumPad3 = Keys.NumPad3,
        NumPad4 = Keys.NumPad4,
        NumPad5 = Keys.NumPad5,
        NumPad6 = Keys.NumPad6,
        NumPad7 = Keys.NumPad7,
        NumPad8 = Keys.NumPad8,
        NumPad9 = Keys.NumPad9,
        O = Keys.O,
        Oem8 = Keys.Oem8,
        OemAuto = Keys.OemAuto,
        OemBackslash = Keys.OemBackslash,
        OemClear = Keys.OemClear,
        OemCloseBrackets = Keys.OemCloseBrackets,
        OemComma = Keys.OemComma,
        OemCopy = Keys.OemCopy,
        OemEnlW = Keys.OemEnlW,
        OemMinus = Keys.OemMinus,
        OemOpenBrackets = Keys.OemOpenBrackets,
        OemPeriod = Keys.OemPeriod,
        OemPipe = Keys.OemPipe,
        OemPlus = Keys.OemPlus,
        OemQuestion = Keys.OemQuestion,
        OemQuotes = Keys.OemQuotes,
        OemSemicolon = Keys.OemSemicolon,
        OemTilde = Keys.OemTilde,
        P = Keys.P,
        Pa1 = Keys.Pa1,
        PageDown = Keys.PageDown,
        PageUp = Keys.PageUp,
        Pause = Keys.Pause,
        Play = Keys.Play,
        Print = Keys.Print,
        PrintScreen = Keys.PrintScreen,
        ProcessKey = Keys.ProcessKey,
        Q = Keys.Q,
        R = Keys.R,
        Right = Keys.Right,
        RightAlt = Keys.RightAlt,
        RightControl = Keys.RightControl,
        RightShift = Keys.RightShift,
        RightWindows = Keys.RightWindows,
        S = Keys.S,
        Scroll = Keys.Scroll,
        Select = Keys.Select,
        SelectMedia = Keys.SelectMedia,
        Separator = Keys.Separator,
        Sleep = Keys.Sleep,
        Space = Keys.Space,
        Subtract = Keys.Subtract,
        T = Keys.T,
        Tab = Keys.Tab,
        U = Keys.U,
        Up = Keys.Up,
        V = Keys.V,
        VolumeDown = Keys.VolumeDown,
        VolumeMute = Keys.VolumeMute,
        VolumeUp = Keys.VolumeUp,
        W = Keys.W,
        X = Keys.X,
        Y = Keys.Y,
        Z = Keys.Z,
        Zoom = Keys.Zoom,
    }

    public static class SButtonExtensions
    {
        internal const int ControllerOffset = 2000;
        internal static readonly Dictionary<SButton, Buttons> ControllerButtons = Enum.GetValues<Buttons>()
            .Where(button => Enum.IsDefined(typeof(SButton), (int)button + ControllerOffset))
            .ToDictionary(button => (SButton)((int)button + ControllerOffset));

        public static bool IsUseToolButton(this SButton button) => button == SButton.ControllerX
            || Game1.options?.useToolButton.Any(binding => (binding.mouseLeft ? SButton.MouseLeft
                : binding.mouseRight ? SButton.MouseRight : (SButton)binding.key) == button) == true;
    }

    public partial interface IModHelper
    {
        IInputHelper Input { get; }
    }

    public interface IInputHelper
    {
        bool IsDown(SButton button);
        bool IsSuppressed(SButton button);
        void Suppress(SButton button);
    }

    public interface ICursorPosition
    {
        Vector2 ScreenPixels { get; }
        Vector2 AbsolutePixels { get; }
        Vector2 Tile { get; }
        Vector2 GrabTile { get; }
    }
}

namespace StardewModdingAPI.Events
{
    public partial interface IModEvents
    {
        IInputEvents Input { get; }
    }

    public interface IInputEvents
    {
        event EventHandler<ButtonPressedEventArgs> ButtonPressed;
        event EventHandler<ButtonsChangedEventArgs> ButtonsChanged;
        event EventHandler<CursorMovedEventArgs> CursorMoved;
        event EventHandler<MouseWheelScrolledEventArgs> MouseWheelScrolled;
    }

    public sealed class ButtonPressedEventArgs : EventArgs
    {
        private readonly IInputHelper input;
        internal ButtonPressedEventArgs(SButton button, ICursorPosition cursor, IInputHelper input) =>
            (Button, Cursor, this.input) = (button, cursor, input);
        public SButton Button { get; }
        public ICursorPosition Cursor { get; }
        public bool IsSuppressed() => IsSuppressed(Button);
        public bool IsSuppressed(SButton button) => input.IsSuppressed(button);
        public bool IsDown(SButton button) => input.IsDown(button);
    }

    public sealed class ButtonsChangedEventArgs : EventArgs
    {
        internal ButtonsChangedEventArgs(SButton[] pressed, SButton[] released, SButton[] held, ICursorPosition cursor) =>
            (Pressed, Released, Held, Cursor) = (pressed, released, held, cursor);
        public IEnumerable<SButton> Pressed { get; }
        public IEnumerable<SButton> Released { get; }
        public IEnumerable<SButton> Held { get; }
        public ICursorPosition Cursor { get; }
    }

    public sealed class CursorMovedEventArgs : EventArgs
    {
        internal CursorMovedEventArgs(ICursorPosition oldPosition, ICursorPosition newPosition) =>
            (OldPosition, NewPosition) = (oldPosition, newPosition);
        public ICursorPosition OldPosition { get; }
        public ICursorPosition NewPosition { get; }
    }

    public sealed class MouseWheelScrolledEventArgs : EventArgs
    {
        internal MouseWheelScrolledEventArgs(int oldValue, int newValue, ICursorPosition position) =>
            (OldValue, NewValue, Position) = (oldValue, newValue, position);
        public ICursorPosition Position { get; }
        public int OldValue { get; }
        public int NewValue { get; }
        public int Delta => NewValue - OldValue;
    }
}

namespace StardewModdingAPI.Utilities
{
    public sealed class Keybind
    {
        public SButton[] Buttons { get; }
        public bool IsBound => Buttons.Length != 0;
        public Keybind(params SButton[] buttons) => Buttons = buttons.Where(button => button != SButton.None).Distinct().ToArray();
        public bool JustPressed() => IsBound && Juniboot.CompatibilityInput.Current is { } input
            && Buttons.All(input.IsDown) && Buttons.Any(input.JustPressed);
        public override string ToString() => IsBound ? string.Join(" + ", Buttons) : "None";

        public static Keybind Parse(string? value) => new((value ?? "").Split('+', StringSplitOptions.RemoveEmptyEntries
            | StringSplitOptions.TrimEntries).Select(name => Enum.TryParse<SButton>(name, true, out var button)
                && Enum.IsDefined(typeof(SButton), button) ? button : throw new FormatException($"Unknown button '{name}'."))
            .ToArray());
    }

    public sealed class KeybindList
    {
        public Keybind[] Keybinds { get; }
        public bool IsBound => Keybinds.Length != 0;
        public KeybindList(params Keybind[] keybinds) => Keybinds = keybinds.Where(keybind => keybind.IsBound).ToArray();
        public KeybindList(SButton button) : this(new Keybind(button)) { }
        public bool JustPressed() => Keybinds.Any(keybind => keybind.JustPressed());
        public override string ToString() => IsBound ? string.Join(", ", Keybinds.AsEnumerable()) : "None";
        public static KeybindList Parse(string? value) => new((value ?? "").Split(',').Select(Keybind.Parse).ToArray());
    }
}

namespace Juniboot
{
    using StardewModdingAPI;
    using StardewModdingAPI.Events;
    using StardewModdingAPI.Utilities;

    internal static partial class CompatibilityJson
    {
        static partial void AddGameConverters(JsonSerializerSettings settings) => settings.Converters.Add(new KeybindConverter());

        private sealed class KeybindConverter : JsonConverter
        {
            public override bool CanConvert(Type type) => type == typeof(KeybindList) || type == typeof(Keybind);

            public override object ReadJson(JsonReader reader, Type type, object? previous, JsonSerializer serializer)
            {
                if (reader.TokenType is not (JsonToken.String or JsonToken.Null))
                    throw new JsonSerializationException($"Expected a keybind string at '{reader.Path}'.");
                string? value = (string?)reader.Value;
                return type == typeof(KeybindList) ? KeybindList.Parse(value) : Keybind.Parse(value);
            }

            public override void WriteJson(JsonWriter writer, object? value, JsonSerializer serializer) =>
                writer.WriteValue(value?.ToString());
        }
    }

    internal sealed class CompatibilityInput
    {
        private static readonly ConditionalWeakTable<Game1, CompatibilityInput> Screens = new();
        private HashSet<SButton> held = new();
        private HashSet<SButton> previous = new();
        private readonly HashSet<SButton> suppressed = new();
        private MouseState mouse;
        private ICursorPosition? cursor;
        private bool sampled;

        internal static CompatibilityInput For(Game1 game) => Screens.GetOrCreateValue(game);
        internal static CompatibilityInput? Current => Game1.game1 is { } game && Screens.TryGetValue(game, out var input)
            ? input : null;

        internal bool IsDown(SButton button) => held.Contains(button);
        internal bool JustPressed(SButton button) => held.Contains(button) && !previous.Contains(button);
        internal bool IsSuppressed(SButton button) => suppressed.Contains(button);
        internal void Suppress(SButton button)
        {
            if (button != SButton.None)
                suppressed.Add(button);
        }

        internal void Sample(Game1 game, CompatibilitySession session)
        {
            (held, previous) = (previous, held);
            held.Clear();
            suppressed.RemoveWhere(button => !previous.Contains(button));
            MouseState currentMouse = Mouse.GetState();
            if (game.IsActive)
            {
                foreach (var key in Keyboard.GetState().GetPressedKeys())
                    held.Add((SButton)key);
                var controller = GamePad.GetState(Game1.playerOneIndex);
                if (controller.IsConnected)
                    foreach (var (key, button) in SButtonExtensions.ControllerButtons)
                        if (controller.IsButtonDown(button))
                            held.Add(key);
                AddMouse(SButton.MouseLeft, currentMouse.LeftButton);
                AddMouse(SButton.MouseRight, currentMouse.RightButton);
                AddMouse(SButton.MouseMiddle, currentMouse.MiddleButton);
                AddMouse(SButton.MouseX1, currentMouse.XButton1);
                AddMouse(SButton.MouseX2, currentMouse.XButton2);
            }
            suppressed.RemoveWhere(button => !held.Contains(button));

            if (session.NativeButtonsChanged is { } listener)
            {
                foreach (var button in held)
                    if (!previous.Contains(button))
                        listener(button, true);
                foreach (var button in previous)
                    if (!held.Contains(button))
                        listener(button, false);
            }
            if (!session.HasManagedInputListeners)
                return;

            bool moved = !sampled || mouse.Position != currentMouse.Position;
            var oldCursor = cursor;
            var screen = new Vector2(currentMouse.X, currentMouse.Y);
            var position = new Cursor(screen, new Vector2(Game1.viewport.X, Game1.viewport.Y) + screen);
            cursor = position;
            if (sampled && moved && oldCursor != null)
                session.RaiseInput(new CursorMovedEventArgs(oldCursor, position));
            if (sampled && currentMouse.ScrollWheelValue != mouse.ScrollWheelValue)
                session.RaiseInput(new MouseWheelScrolledEventArgs(mouse.ScrollWheelValue, currentMouse.ScrollWheelValue, position));
            mouse = currentMouse;
            sampled = true;

            if (!held.SetEquals(previous))
            {
                var pressed = held.Where(button => !previous.Contains(button)).ToArray();
                var released = previous.Where(button => !held.Contains(button)).ToArray();
                var stillHeld = held.Where(previous.Contains).ToArray();
                session.RaiseInput(new ButtonsChangedEventArgs(pressed, released, stillHeld, position));
                foreach (var button in pressed)
                    session.RaiseInput(new ButtonPressedEventArgs(button, position, session.Input));
            }
        }

        internal KeyboardState Filter(KeyboardState state)
        {
            if (suppressed.Count == 0)
                return state;
            return new KeyboardState(state.GetPressedKeys().Where(key => !IsSuppressed((SButton)key)).ToArray());
        }

        internal MouseState Filter(MouseState state)
        {
            if (suppressed.Count == 0)
                return state;
            return new MouseState(state.X, state.Y, state.ScrollWheelValue,
                FilterMouse(SButton.MouseLeft, state.LeftButton), FilterMouse(SButton.MouseMiddle, state.MiddleButton),
                FilterMouse(SButton.MouseRight, state.RightButton), FilterMouse(SButton.MouseX1, state.XButton1),
                FilterMouse(SButton.MouseX2, state.XButton2));
        }

        internal GamePadState Filter(GamePadState state)
        {
            if (suppressed.Count == 0 || !state.IsConnected)
                return state;
            bool changed = false;
            Buttons buttons = 0;
            foreach (var (key, button) in SButtonExtensions.ControllerButtons)
            {
                if (!state.IsButtonDown(button))
                    continue;
                if (IsSuppressed(key))
                    changed = true;
                else
                    buttons |= button;
            }
            if (!changed)
                return state;
            Vector2 left = state.ThumbSticks.Left, right = state.ThumbSticks.Right;
            if (IsSuppressed(left.X < 0 ? SButton.LeftThumbstickLeft : SButton.LeftThumbstickRight))
                left.X = 0;
            if (IsSuppressed(left.Y < 0 ? SButton.LeftThumbstickDown : SButton.LeftThumbstickUp))
                left.Y = 0;
            if (IsSuppressed(right.X < 0 ? SButton.RightThumbstickLeft : SButton.RightThumbstickRight))
                right.X = 0;
            if (IsSuppressed(right.Y < 0 ? SButton.RightThumbstickDown : SButton.RightThumbstickUp))
                right.Y = 0;
            return new GamePadState(left, right, IsSuppressed(SButton.LeftTrigger) ? 0 : state.Triggers.Left,
                IsSuppressed(SButton.RightTrigger) ? 0 : state.Triggers.Right, buttons);
        }

        private void AddMouse(SButton button, ButtonState state)
        {
            if (state == ButtonState.Pressed)
                held.Add(button);
        }

        private ButtonState FilterMouse(SButton button, ButtonState state) => IsSuppressed(button) ? ButtonState.Released : state;

        private sealed record Cursor(Vector2 ScreenPixels, Vector2 AbsolutePixels) : ICursorPosition
        {
            public Vector2 Tile => new((float)Math.Floor(AbsolutePixels.X / Game1.tileSize),
                (float)Math.Floor(AbsolutePixels.Y / Game1.tileSize));
            public Vector2 GrabTile => Tile;
        }
    }

    internal sealed partial class CompatibilitySession
    {
        internal IInputHelper Input { get; } = new InputHelper();
        internal Action<SButton, bool>? NativeButtonsChanged { get; set; }
        internal bool HasManagedInputListeners => active.Exists(helper => helper.HasInputListeners);
        internal bool HasInputListeners => NativeButtonsChanged != null || HasManagedInputListeners;

        internal void RaiseInput<T>(T args) where T : EventArgs
        {
            foreach (var helper in active)
                helper.RaiseInput(args);
        }

        private sealed class InputHelper : IInputHelper
        {
            public bool IsDown(SButton button) => CompatibilityInput.Current?.IsDown(button) == true;
            public bool IsSuppressed(SButton button) => CompatibilityInput.Current?.IsSuppressed(button) == true;
            public void Suppress(SButton button) => CompatibilityInput.Current?.Suppress(button);
        }

        private sealed partial class Helper : IInputEvents
        {
            IInputHelper IModHelper.Input => session.Input;
            IInputEvents IModEvents.Input => this;
            public event EventHandler<ButtonPressedEventArgs>? ButtonPressed;
            public event EventHandler<ButtonsChangedEventArgs>? ButtonsChanged;
            public event EventHandler<CursorMovedEventArgs>? CursorMoved;
            public event EventHandler<MouseWheelScrolledEventArgs>? MouseWheelScrolled;

            internal bool HasInputListeners => ButtonPressed != null || ButtonsChanged != null
                || CursorMoved != null || MouseWheelScrolled != null;

            internal void RaiseInput(EventArgs args)
            {
                switch (args)
                {
                    case ButtonPressedEventArgs value: Raise(ButtonPressed, value); break;
                    case ButtonsChangedEventArgs value: Raise(ButtonsChanged, value); break;
                    case CursorMovedEventArgs value: Raise(CursorMoved, value); break;
                    case MouseWheelScrolledEventArgs value: Raise(MouseWheelScrolled, value); break;
                }
            }
        }
    }
}
