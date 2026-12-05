using System.Text;
using HarmonyLib;
using Microsoft.Xna.Framework.Content;
using StardewValley;

namespace Juniboot.Control;

internal static class TextureBundle
{
    private const int MaxBytes = 128 * 1024 * 1024;
    private static readonly StringComparison PathComparison = OperatingSystem.IsWindows()
        ? StringComparison.OrdinalIgnoreCase : StringComparison.Ordinal;
    private static readonly string GameContent = Path.Combine(AppContext.BaseDirectory, "Content");
    private static readonly string MacContent = Path.GetFullPath("../Resources/Content", AppContext.BaseDirectory);
    private static byte[] data = Array.Empty<byte>();
    private static Dictionary<string, (int Offset, int Size)> assets = new(StringComparer.OrdinalIgnoreCase);

    public static void Install(string path, HashSet<string> activeMods)
    {
        using var file = File.OpenRead(path);
        if (file.Length < 8 || file.Length > MaxBytes)
            throw new InvalidDataException("Invalid length of compiled texture bundle.");
        var buffer = new byte[(int)file.Length];
        for (int offset = 0; offset < buffer.Length;)
        {
            int read = file.Read(buffer, offset, buffer.Length - offset);
            if (read == 0)
                throw new EndOfStreamException("Incomplete texture bundle.");
            offset += read;
        }
        using var input = new MemoryStream(buffer, writable: false);
        using var reader = new BinaryReader(input, Encoding.UTF8);
        if (Encoding.ASCII.GetString(reader.ReadBytes(8)) != "JNBX0001")
            throw new InvalidDataException("Unsupported texture bundle version.");

        var index = new Dictionary<string, (int Offset, int Size)>(StringComparer.OrdinalIgnoreCase);
        var owners = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        while (input.Position < input.Length)
        {
            int ownerSize = reader.ReadUInt16();
            int nameSize = reader.ReadUInt16();
            int size = reader.ReadInt32();
            if (ownerSize == 0 || nameSize is <= 0 or > 240 || size < 10
                || input.Position + ownerSize + nameSize + size > input.Length)
                throw new InvalidDataException("Invalid texture bundle entry.");
            string owner = Encoding.UTF8.GetString(reader.ReadBytes(ownerSize));
            string name = Encoding.UTF8.GetString(reader.ReadBytes(nameSize));
            if (activeMods.Contains(owner))
            {
                if (owners.TryGetValue(name, out string? previous))
                    Console.Error.WriteLine($"[Juniboot Assets] {name}: {owner} overrides {previous}.");
                owners[name] = owner;
                index[name] = ((int)input.Position, size);
            }
            input.Position += size;
        }

        if (index.Count == 0)
            return;

        var parameters = new[] { typeof(string) };
        var openStream = AccessTools.DeclaredMethod(typeof(LocalizedContentManager), "OpenStream", parameters)
            ?? AccessTools.DeclaredMethod(typeof(ContentManager), "OpenStream", parameters)
            ?? throw new MissingMethodException(typeof(ContentManager).FullName, "OpenStream(string)");
        new Harmony("juniboot.assets").Patch(openStream, prefix: new HarmonyMethod(typeof(TextureBundle), nameof(OpenFromMemory)));
        data = buffer;
        assets = index;
        Console.Error.WriteLine($"[Juniboot Assets] Mounted {assets.Count} textures from memory ({data.Length} bytes).");
    }

    private static bool OpenFromMemory(ContentManager __instance, string __0, ref Stream __result)
    {
        if (__instance is not LocalizedContentManager
            || !assets.TryGetValue(__0.Replace('\\', '/'), out var entry)
            || !IsGameContent(__instance.RootDirectory))
            return true;

        __result = new MemoryStream(data, entry.Offset, entry.Size, writable: false);
        return false;
    }

    internal static bool IsGameContent(string root) =>
        string.Equals(root, "Content", PathComparison)
        || string.Equals(root, "../Resources/Content", PathComparison)
        || string.Equals(root, GameContent, PathComparison)
        || string.Equals(root, MacContent, PathComparison);
}
