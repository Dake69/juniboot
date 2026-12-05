using System.Runtime.InteropServices;
using System.Text;
using StardewModdingAPI;
using StardewModdingAPI.Framework.Logging;

namespace Juniboot;

internal interface INativeGame
{
    bool Hud(string text);
    bool TryPlayer(out NativePlayer player);
    NativeFrame Snapshot();
    bool GiveItem(string id, int count);
    void Subscribe(NativeMod mod, CompatibilitySession session, GameLoopEvents events, uint mask);
    NativeReply Service(NativeMod mod, CompatibilitySession session, uint operation, string[] args);
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativePlayer
{
    public int Day, Year, Time, Money, TileX, TileY;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeFrame
{
    public int Screen;
    public uint Flags;
    public NativePlayer Player;
}

internal sealed class NativeManifest
{
    public uint Abi { get; set; }
    public Dictionary<string, string> Libraries { get; set; } = null!;
}

internal sealed partial class NativeMod : IMonitor
{
    internal static INativeGame? Game { get; set; }
    private const uint LatestAbi = 2;

    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate uint Query();
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate int Dispatch(in Host host, uint kind, uint value, IntPtr text, UIntPtr length);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate int MessageFn(IntPtr context, int kind, IntPtr text, UIntPtr length);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate int PlayerFn(IntPtr context, out NativePlayer player);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate uint DefineFn(IntPtr context, IntPtr key, UIntPtr keyLength, IntPtr label, UIntPtr labelLength,
        int value, int min, int max, int toggle);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate int ReadFn(IntPtr context, uint id, out int value);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate int CommandFn(IntPtr context, IntPtr name, UIntPtr nameLength, IntPtr help, UIntPtr helpLength);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate int GiveFn(IntPtr context, IntPtr id, UIntPtr length, int count);

    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate IntPtr SaveFn(IntPtr context, IntPtr key, UIntPtr keyLength, IntPtr bytes, UIntPtr length, int mode);

    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private delegate int SnapshotFn(IntPtr context, out NativeFrame frame);

    [StructLayout(LayoutKind.Sequential)]
    private struct Host
    {
        public uint Version, Size;
        public IntPtr Context, Message, Player, Define, Read, Command, Give, Save, Service, Snapshot;
    }

    private static readonly MessageFn MessageCallback = OnMessage;
    private static readonly PlayerFn PlayerCallback = OnPlayer;
    private static readonly DefineFn DefineCallback = OnDefine;
    private static readonly ReadFn ReadCallback = OnRead;
    private static readonly CommandFn CommandCallback = OnCommand;
    private static readonly GiveFn GiveCallback = OnGive;
    private static readonly SaveFn SaveCallback = OnSave;
    private static readonly SnapshotFn SnapshotCallback = OnSnapshot;

    private readonly string id;
    private readonly CompatibilitySession session;
    private readonly Dispatch dispatch;
    private readonly GameLoopEvents events;
    private readonly List<Func<int>> settings = new();
    private readonly HashSet<(string, LogLevel)> logged = new();
    private readonly int mainThread = Environment.CurrentManagedThreadId;
    private readonly Host host;
    private bool initializing;
    internal uint CallbackKind { get; private set; }
    internal string Id => id;
    internal string PackagePath { get; }

    private NativeMod(PlannedMod mod, CompatibilitySession session, Dispatch dispatch, GCHandle handle)
    {
        id = mod.Id;
        PackagePath = mod.PackagePath ?? throw new InvalidDataException("A native package needs a directory.");
        this.session = session;
        this.dispatch = dispatch;
        events = new GameLoopEvents(session.GameLoop, this, id);
        host = new Host
        {
            Version = mod.Native!.Abi,
            Size = (uint)Marshal.SizeOf<Host>(),
            Context = GCHandle.ToIntPtr(handle),
            Message = Marshal.GetFunctionPointerForDelegate(MessageCallback),
            Player = Marshal.GetFunctionPointerForDelegate(PlayerCallback),
            Define = Marshal.GetFunctionPointerForDelegate(DefineCallback),
            Read = Marshal.GetFunctionPointerForDelegate(ReadCallback),
            Command = Marshal.GetFunctionPointerForDelegate(CommandCallback),
            Give = Marshal.GetFunctionPointerForDelegate(GiveCallback),
            Save = Marshal.GetFunctionPointerForDelegate(SaveCallback),
            Service = Marshal.GetFunctionPointerForDelegate(ServiceCallback),
            Snapshot = Marshal.GetFunctionPointerForDelegate(SnapshotCallback),
        };
    }

    internal static void Initialize(PlannedMod mod, CompatibilitySession session)
    {
        if (Game == null)
            throw new InvalidOperationException("The Juniboot native game host did not start.");
        string arch = RuntimeInformation.ProcessArchitecture switch
        {
            Architecture.X64 => "x86_64",
            Architecture.Arm64 => "aarch64",
            _ => throw new PlatformNotSupportedException("Unsupported native mod architecture."),
        };
        string platform = OperatingSystem.IsMacOS() ? "apple-darwin"
            : OperatingSystem.IsWindows() ? "pc-windows-msvc" : "unknown-linux-gnu";
        var manifest = mod.Native!;
        if (manifest.Abi is < 1 or > LatestAbi || !manifest.Libraries.TryGetValue($"{arch}-{platform}", out var path))
            throw new InvalidDataException($"No native mod library for ABI {manifest.Abi}, {arch}-{platform}.");

        var library = NativeLibrary.Load(path);
        var handle = GCHandle.Alloc(null);
        try
        {
            if (Export<Query>(library, "juniboot_abi_version")() != manifest.Abi)
                throw new InvalidDataException("The native library exports a different Juniboot ABI.");
            uint mask = Export<Query>(library, "juniboot_subscriptions")();
            uint allowed = manifest.Abi == 1 ? 0x7Eu : 0x007FFF7Eu;
            if ((mask & ~allowed) != 0)
                throw new InvalidDataException("The native library requests unsupported event subscriptions.");

            var plugin = new NativeMod(mod, session, Export<Dispatch>(library, "juniboot_dispatch"), handle);
            handle.Target = plugin;
            plugin.initializing = true;
            int result = plugin.Invoke(0);
            plugin.initializing = false;
            if (result != 0)
                throw new InvalidOperationException($"Rust initialize failed ({result}).");
            plugin.Subscribe(mask);
            if (manifest.Abi >= 2 && (mask & (1u << 21)) != 0)
                session.NativeReceivers.Add(mod.Id, plugin);
            if (manifest.Abi >= 2 && (mask & (1u << 22)) != 0)
                session.NativeNetworkReceivers.Add(mod.Id, plugin);
        }
        catch
        {
            session.Commands.Discard(mod.Id);
            handle.Free();
            throw;
        }
        // Keep the library mapped for Rust thread-local destructors and mod threads.
        // A successful mod keeps its GCHandle for the same process lifetime.
    }

    private static T Export<T>(IntPtr library, string name) where T : Delegate =>
        Marshal.GetDelegateForFunctionPointer<T>(NativeLibrary.GetExport(library, name));

    private void Subscribe(uint mask)
    {
        if ((mask & (1u << 1)) != 0) events.GameLaunched += (_, _) => Event(1);
        if ((mask & (1u << 2)) != 0) events.SaveLoaded += (_, _) => Event(2);
        if ((mask & (1u << 3)) != 0) events.DayStarted += (_, _) => Event(3);
        if ((mask & (1u << 4)) != 0) events.Saving += (_, _) => Event(4);
        if ((mask & (1u << 5)) != 0) events.UpdateTicked += (_, args) => Event(5, args.Ticks);
        if ((mask & (1u << 6)) != 0) events.ReturnedToTitle += (_, _) => Event(6);
        if ((mask & (1u << 8)) != 0) events.Saved += (_, _) => Event(8);
        if ((mask & (1u << 9)) != 0) events.DayEnding += (_, _) => Event(9);
        if ((mask & (1u << 10)) != 0) events.TimeChanged += (_, args) =>
            Event(10, ((uint)args.OldTime << 16) | (uint)args.NewTime);
        if ((mask & (1u << 11)) != 0) events.OneSecondUpdateTicked += (_, args) => Event(11, args.Ticks);
        if ((mask & (1u << 18)) != 0) events.SaveCreating += (_, _) => Event(18);
        if ((mask & (1u << 19)) != 0) events.SaveCreated += (_, _) => Event(19);
        if ((mask & (1u << 20)) != 0) events.UpdateTicking += (_, args) => Event(20, args.Ticks);
        if (host.Version >= 2)
            Game!.Subscribe(this, session, events, mask);
        events.Enabled = true;
    }

    private int Invoke(uint kind, uint value = 0, IntPtr text = default, UIntPtr length = default) =>
        dispatch(in host, kind, value, text, length);

    internal void Event(uint kind, uint value = 0, IntPtr text = default, UIntPtr length = default)
    {
        if (!events.Enabled || mainThread != Environment.CurrentManagedThreadId)
            return;
        uint previous = CallbackKind;
        CallbackKind = kind;
        int result;
        try { result = Invoke(kind, value, text, length); }
        finally { CallbackKind = previous; }
        if (result == 0)
            return;
        events.Enabled = false;
        Log($"Stopped Rust callbacks after event {kind} failed ({result}).", LogLevel.Error);
    }

    private void Command(string name, string[] arguments)
    {
        if (!events.Enabled)
            return;
        EventText(7, name + "\0" + string.Join(" ", arguments));
    }

    internal unsafe void EventText(uint kind, string text)
    {
        if (!events.Enabled)
            return;
        int length = Encoding.UTF8.GetByteCount(text);
        if (length > 1024 * 1024)
            return;
        if (length <= 512)
        {
            Span<byte> bytes = stackalloc byte[512];
            Encoding.UTF8.GetBytes(text, bytes);
            fixed (byte* pointer = bytes)
                Event(kind, text: (IntPtr)pointer, length: (UIntPtr)length);
        }
        else
        {
            byte[] bytes = Encoding.UTF8.GetBytes(text);
            fixed (byte* pointer = bytes)
                Event(kind, text: (IntPtr)pointer, length: (UIntPtr)length);
        }
    }

    private static NativeMod Owner(IntPtr context)
    {
        var owner = (NativeMod)GCHandle.FromIntPtr(context).Target!;
        if (owner.mainThread != Environment.CurrentManagedThreadId)
            throw new InvalidOperationException("Native game calls require the game thread.");
        return owner;
    }

    private static string Text(IntPtr text, UIntPtr length) =>
        length.ToUInt64() <= 65536 && text != IntPtr.Zero
            ? Marshal.PtrToStringUTF8(text, (int)length)! : throw new ArgumentException("Invalid UTF-8 argument.");

    private static int OnMessage(IntPtr context, int kind, IntPtr text, UIntPtr length)
    {
        try
        {
            var owner = Owner(context);
            string message = Text(text, length);
            if (kind == 4)
                return Game!.Hud(message) ? 1 : 0;
            if (kind < 0 || kind > 3)
                return 0;
            owner.Log(message, (LogLevel)(kind + 1));
            return 1;
        }
        catch { return 0; }
    }

    private static int OnPlayer(IntPtr context, out NativePlayer player)
    {
        player = default;
        try { Owner(context); return Game!.TryPlayer(out player) ? 1 : 0; }
        catch { return 0; }
    }

    private static int OnSnapshot(IntPtr context, out NativeFrame frame)
    {
        frame = default;
        try { Owner(context); frame = Game!.Snapshot(); return 1; }
        catch { return 0; }
    }

    private static uint OnDefine(IntPtr context, IntPtr key, UIntPtr keyLength, IntPtr label, UIntPtr labelLength,
        int value, int min, int max, int toggle)
    {
        try
        {
            var owner = Owner(context);
            if (!owner.initializing)
                return 0;
            string name = Text(key, keyLength), title = Text(label, labelLength);
            if (toggle == 1)
            {
                var setting = ModSettings.Toggle(name, title, value == 1);
                owner.settings.Add(() => setting.Value ? 1 : 0);
            }
            else
            {
                var setting = ModSettings.Integer(name, title, value, min, max);
                owner.settings.Add(() => setting.Value);
            }
            return (uint)owner.settings.Count;
        }
        catch { return 0; }
    }

    private static int OnRead(IntPtr context, uint id, out int value)
    {
        value = 0;
        try
        {
            var owner = Owner(context);
            if (id == 0 || id > owner.settings.Count)
                return 0;
            value = owner.settings[(int)id - 1]();
            return 1;
        }
        catch { return 0; }
    }

    private static int OnCommand(IntPtr context, IntPtr name, UIntPtr nameLength, IntPtr help, UIntPtr helpLength)
    {
        try
        {
            var owner = Owner(context);
            if (!owner.initializing)
                return 0;
            owner.session.Commands.ForMod(owner.id, owner).Add(Text(name, nameLength), Text(help, helpLength), owner.Command);
            return 1;
        }
        catch { return 0; }
    }

    private static int OnGive(IntPtr context, IntPtr id, UIntPtr length, int count)
    {
        try { Owner(context); return count > 0 && Game!.GiveItem(Text(id, length), count) ? 1 : 0; }
        catch { return 0; }
    }

    private static IntPtr OnSave(IntPtr context, IntPtr key, UIntPtr keyLength, IntPtr buffer, UIntPtr length, int mode)
    {
        const int limit = 1024 * 1024;
        try
        {
            var owner = Owner(context);
            string name = Text(key, keyLength);
            if (name.Length is < 1 or > 80 || name.Any(ch =>
                ch is not (>= 'a' and <= 'z' or >= 'A' and <= 'Z' or >= '0' and <= '9' or '.' or '-' or '_')))
                return new(-2);
            string scoped = $"juniboot/mod-data/{owner.id.ToLowerInvariant()}/{name}";
            var world = Context.World!;
            if (mode == 0)
            {
                var value = world.ReadSaveValue(scoped);
                if (value == null)
                    return new(-1);
                int size = Encoding.UTF8.GetByteCount(value);
                if (size > limit || (buffer != IntPtr.Zero && length.ToUInt64() < (ulong)size))
                    return new(-2);
                if (buffer != IntPtr.Zero && size != 0)
                    Marshal.Copy(Encoding.UTF8.GetBytes(value), 0, buffer, size);
                return new(size);
            }

            if (mode == 1 && buffer != IntPtr.Zero && length.ToUInt64() <= limit)
                world.WriteSaveValue(scoped, Marshal.PtrToStringUTF8(buffer, (int)length)!);
            else if (mode == 2)
                world.WriteSaveValue(scoped, null);
            else
                return new(-2);
            return IntPtr.Zero;
        }
        catch { return new(-2); }
    }

    public bool IsVerbose { get; } = Environment.GetEnvironmentVariable("JUNIBOOT_VERBOSE") == "1";
    public void Log(string message, LogLevel level = LogLevel.Trace) =>
        Console.Error.WriteLine($"[Juniboot Rust] [{id}] [{level}] {message}");
    public void LogOnce(string message, LogLevel level = LogLevel.Trace)
    {
        if (logged.Add((message, level))) Log(message, level);
    }
    public void VerboseLog(string message) { if (IsVerbose) Log(message); }
    public void VerboseLog(ref VerboseLogStringHandler message) { if (IsVerbose) Log(message.GetFormattedText()); }
}
