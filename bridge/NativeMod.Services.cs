using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using StardewModdingAPI;

namespace Juniboot;

internal readonly record struct NativeReply(int Status, string? Text = null, byte[]? Bytes = null)
{
    internal static readonly NativeReply Missing = new(0);
    internal static readonly NativeReply Ok = new(1);
    internal static readonly NativeReply BadArgument = new(-1);
    internal static readonly NativeReply Unavailable = new(-2);
    internal static readonly NativeReply Failed = new(-3);

    internal static NativeReply From(string? value) => value == null ? Missing : new(1, value);
}

internal sealed partial class NativeMod
{
    private const int DataLimit = 1024 * 1024;
    private static readonly UTF8Encoding Utf8 = new(false, true);
    private readonly Dictionary<string, ModWindow> windows = new(StringComparer.Ordinal);

    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    private unsafe delegate int ServiceFn(IntPtr context, uint operation, byte* input, nuint length,
        delegate* unmanaged[Cdecl]<IntPtr, byte*, nuint, int> output, IntPtr destination);

    private static unsafe readonly ServiceFn ServiceCallback = OnService;

    private static unsafe int OnService(IntPtr context, uint operation, byte* input, nuint length,
        delegate* unmanaged[Cdecl]<IntPtr, byte*, nuint, int> output, IntPtr destination)
    {
        NativeMod? owner = null;
        try
        {
            if (length > DataLimit || (length != 0 && input == null) || output == null)
                return NativeReply.BadArgument.Status;
            owner = Owner(context);
            string[] args = length == 0 ? Array.Empty<string>() : Utf8.GetString(input, (int)length).Split('\0');
            NativeReply reply = owner.Service(operation, args);
            if (reply.Status != 1)
                return reply.Status;
            byte[]? bytes = reply.Bytes ?? (reply.Text == null ? null : Utf8.GetBytes(reply.Text));
            if (bytes == null)
                return 1;
            if (bytes.Length > DataLimit)
                return NativeReply.Failed.Status;
            fixed (byte* address = bytes)
                return output(destination, address, (nuint)bytes.Length) == 1 ? 1 : NativeReply.Failed.Status;
        }
        catch (Exception error) when (error is ArgumentException or JsonException or FormatException or OverflowException)
        {
            return NativeReply.BadArgument.Status;
        }
        catch (Exception error)
        {
            owner?.LogOnce($"Native service {operation}: {error.Message}", LogLevel.Error);
            return NativeReply.Failed.Status;
        }
    }

    internal string AssetRoot => Path.Combine(PackagePath, "assets");

    private NativeReply Service(uint operation, string[] args)
    {
        switch (operation)
        {
            case 4 when args.Length == 1:
                return NativeReply.From(ReadFile(FindAsset(AssetRoot, args[0])));
            case 5 when args.Length == 0:
                return NativeReply.From(ReadFile(ProfilePath("config.json"))
                    ?? ReadFile(PackageFiles.Find(AssetRoot, "config.json")));
            case 6 when args.Length == 1:
                using (var json = JsonDocument.Parse(args[0]))
                    if (json.RootElement.ValueKind != JsonValueKind.Object)
                        return NativeReply.BadArgument;
                WriteFile(ProfilePath("config.json"), args[0]);
                return NativeReply.Ok;
            case 7 when args.Length == 1 && ValidKey(args[0]):
                return NativeReply.From(ReadFile(GlobalPath(args[0])));
            case 8 when args.Length is 1 or 2 && ValidKey(args[0]):
                var path = GlobalPath(args[0]);
                if (args.Length == 1) File.Delete(path);
                else WriteFile(path, args[1]);
                return NativeReply.Ok;
            case 10 when args.Length == 1:
                return session.IsLoaded(args[0]) ? NativeReply.Ok : NativeReply.Missing;
            case 11 when args.Length == 1:
                return ModAssets.Invalidate(args[0]) ? NativeReply.Ok : NativeReply.Missing;
            case 12 when args.Length is 3 or 4 && args[1].Length > 0:
                if (!initializing)
                    return NativeReply.Unavailable;
                var key = args[1];
                var value = args.Length == 4 ? args[3] : null;
                ModAssets.Edit<IDictionary<string, string>>(args[0], data =>
                {
                    if (value == null) data.Remove(key);
                    else data[key] = value;
                }, Priority(args[2]));
                return NativeReply.Ok;
            case 14 or 19 or 24 when !initializing:
                return NativeReply.Unavailable;
            case 18 when args.Length == 3 && ValidKey(args[1]):
                return initializing ? NativeReply.Unavailable :
                    session.QueueNativeMessage(id, args[0], args[1], args[2]);
            case 20 when args.Length == 3 && ValidKey(args[0]):
                return session.SendNativeNetwork(id, args[0], args[1], args[2]);
            case 23 when args.Length == 1:
                return ReadBytes(FindAsset(AssetRoot, args[0])) is { } bytes
                    ? new(1, Bytes: bytes) : NativeReply.Missing;
            case 26 when args.Length == 0:
                return NativeReply.From(string.Join("\0", session.NativePacks(id).SelectMany(pack => new[] { pack.Id, pack.Version })));
            case 27 when args.Length == 2:
                var pack = session.NativePacks(id).FirstOrDefault(candidate => candidate.Id.Equals(args[0], StringComparison.OrdinalIgnoreCase));
                return pack?.PackagePath is { } folder && ReadBytes(FindAsset(Path.Combine(folder, "assets"), args[1])) is { } content
                    ? new(1, Bytes: content) : NativeReply.Missing;
            case 28 when args.Length >= 3 && (args.Length - 3) % 3 == 0:
                return RegisterWindow(args);
            case 29 when args.Length == 1:
                return windows.TryGetValue(args[0], out var window) && window.TryShow()
                    ? NativeReply.Ok : NativeReply.Unavailable;
            case 30 when args.Length == 2 && ValidKey(args[0]) && ValidKey(args[1]):
                if (!Context.IsWorldReady || !Context.IsOnHostComputer || Context.World is not { } world)
                    return NativeReply.Unavailable;
                return NativeReply.From(world.ReadSaveValue($"smapi/mod-data/{args[0]}/{args[1]}".ToLowerInvariant()));
            default:
                return Game!.Service(this, session, operation, args);
        }
    }

    private NativeReply RegisterWindow(string[] args)
    {
        if (!initializing)
            return NativeReply.Unavailable;
        string menu = args[0];
        if (!ValidKey(menu) || args.Length > 99 || windows.ContainsKey(menu) || windows.Count >= 16)
            return NativeReply.BadArgument;
        var builder = ModMenu.Create(args[1], args[2].Length == 0 ? null : args[2]);
        for (int i = 3; i < args.Length; i += 3)
        {
            string action = args[i + 1], label = args[i + 2];
            if (args[i] == "text")
                builder.Text(label);
            else if (args[i] == "button" && ValidKey(action))
                builder.Button(label, () => session.QueueNativeEvent(this, 23, menu + "\0" + action));
            else
                return NativeReply.BadArgument;
        }
        var window = builder.Build();
        ModMenu.Register(window);
        windows.Add(menu, window);
        return NativeReply.Ok;
    }

    internal static string RelativeAsset(string path)
    {
        try { return PackageFiles.Normalize(path); }
        catch (InvalidOperationException error) { throw new ArgumentException(error.Message, nameof(path), error); }
    }

    private static string? FindAsset(string root, string path) => PackageFiles.Find(root, RelativeAsset(path));

    internal static int Priority(string value) =>
        int.Parse(value, System.Globalization.CultureInfo.InvariantCulture);

    private string ProfilePath(string relative) => session.NativeDataPath(id, relative);
    private string GlobalPath(string key) => ProfilePath(Path.Combine("global", key.ToLowerInvariant() + ".txt"));

    private static bool ValidKey(string key) => key.Length is > 0 and <= 80 && key.All(ch =>
        ch is >= 'a' and <= 'z' or >= 'A' and <= 'Z' or >= '0' and <= '9' or '.' or '-' or '_');

    private static string? ReadFile(string? path)
    {
        if (ReadBytes(path) is not { } bytes)
            return null;
        int start = bytes.Length >= 3 && bytes[0] == 0xef && bytes[1] == 0xbb && bytes[2] == 0xbf ? 3 : 0;
        return Utf8.GetString(bytes, start, bytes.Length - start);
    }

    private static byte[]? ReadBytes(string? path)
    {
        if (path == null)
            return null;
        try
        {
            using var stream = File.OpenRead(path);
            int length = checked((int)stream.Length);
            if (length > DataLimit)
                throw new IOException("Native mod data exceeds 1 MiB.");
            var bytes = new byte[length];
            int offset = 0;
            while (offset < bytes.Length)
            {
                int read = stream.Read(bytes, offset, bytes.Length - offset);
                if (read == 0) break;
                offset += read;
            }
            if (stream.ReadByte() != -1)
                throw new IOException("Native mod data changed while being read.");
            return offset == bytes.Length ? bytes : bytes[..offset];
        }
        catch (FileNotFoundException) { return null; }
        catch (DirectoryNotFoundException) { return null; }
    }

    private static void WriteFile(string path, string content)
    {
        var directory = Path.GetDirectoryName(path)!;
        Directory.CreateDirectory(directory);
        string temporary = Path.Combine(directory, "." + Guid.NewGuid().ToString("N"));
        try
        {
            File.WriteAllText(temporary, content, Utf8);
            File.Move(temporary, path, overwrite: true);
        }
        finally { File.Delete(temporary); }
    }

    internal bool Listening => events.Enabled;
}

internal sealed partial class CompatibilitySession
{
    internal Dictionary<string, NativeMod> NativeReceivers { get; } = new(StringComparer.OrdinalIgnoreCase);
    private readonly Queue<(NativeMod Mod, uint Kind, string Payload)> nativeMessages = new();
    private int nativeMessageSize;

    internal string NativeDataPath(string id, string relative)
    {
        string profile = settingsPath == null ? Path.Combine(AppContext.BaseDirectory, "Juniboot")
            : Path.GetDirectoryName(Path.GetFullPath(settingsPath))!;
        return Path.Combine(profile, "native-data", id.ToLowerInvariant(), relative);
    }

    internal bool IsLoaded(string id) => ready.Contains(id);

    internal IEnumerable<PlannedMod> NativePacks(string owner) =>
        contentPacks[owner].Where(pack => !pack.Compatibility && ready.Contains(pack.Id));

    internal NativeReply QueueNativeMessage(string sender, string recipient, string topic, string text)
    {
        if (!NativeReceivers.TryGetValue(recipient, out var mod) || !mod.Listening)
            return NativeReply.Unavailable;
        return QueueNativeEvent(mod, 21, sender + "\0" + topic + "\0" + text);
    }

    internal NativeReply QueueNativeEvent(NativeMod mod, uint kind, string payload)
    {
        if (nativeMessages.Count >= 128 || payload.Length > 1024 * 1024 - nativeMessageSize)
            return NativeReply.Unavailable;
        nativeMessageSize += payload.Length;
        nativeMessages.Enqueue((mod, kind, payload));
        return NativeReply.Ok;
    }

    internal void PublishNativeMessages()
    {
        if (nativeMessages.Count == 0)
            return;
        int count = nativeMessages.Count;
        for (int i = 0; i < count; i++)
        {
            var (mod, kind, payload) = nativeMessages.Dequeue();
            nativeMessageSize -= payload.Length;
            mod.EventText(kind, payload);
        }
    }
}
