using System.Buffers.Binary;
using System.Globalization;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Newtonsoft.Json;
using StardewValley.GameData.Crops;
using StardewValley.GameData.Objects;
using StardewValley.GameData.Weapons;
using StardewValley.GameData.Characters;
using StardewValley.GameData.Locations;
using StardewModdingAPI;
using StardewValley;

namespace Juniboot.Control;

internal sealed partial class NativeGame
{
    private readonly Dictionary<NativeMod, CompatibilityTranslations> translations = new();

    public void Subscribe(NativeMod mod, CompatibilitySession session, GameLoopEvents events, uint mask)
    {
        bool pressed = (mask & (1u << 14)) != 0;
        bool released = (mask & (1u << 15)) != 0;
        if (pressed || released)
            CompatibilityEvents.EnableNativeInput();
        if ((mask & ((1u << 16) | (1u << 17))) != 0)
            CompatibilityEvents.EnableNativeRendering(session.GameLoop);

        if ((mask & (1u << 22)) != 0)
            CompatibilityEvents.EnableNativeNetworking(session);

        if ((mask & (1u << 12)) != 0)
            events.Warped += (_, args) =>
            {
                if (args.IsLocalPlayer)
                    mod.EventText(12, args.OldLocation.NameOrUniqueName + "\0" + args.NewLocation.NameOrUniqueName);
            };
        if ((mask & (1u << 13)) != 0)
            events.MenuChanged += (_, args) =>
                mod.EventText(13, (args.OldMenu?.GetType().Name ?? "") + "\0" + (args.NewMenu?.GetType().Name ?? ""));
        if (pressed || released)
            session.NativeButtonsChanged += (button, down) =>
            {
                if (mod.Listening && (down ? pressed : released))
                    mod.EventText(down ? 14u : 15u, button.ToString());
            };
        if ((mask & (1u << 16)) != 0)
            events.RenderedWorld += (_, _) => mod.Event(16);
        if ((mask & (1u << 17)) != 0)
            events.RenderedActiveMenu += (_, _) => mod.Event(17);
    }

    public NativeReply Service(NativeMod mod, CompatibilitySession session, uint operation, string[] args)
    {
        switch (operation)
        {
            case 31 when args.Length == 0:
                return NativeMeters.ReadPerfection();
            case 32 when args.Length == 2:
                CompatibilityEvents.EnableNativeRendering(session.GameLoop);
                return NativeMeters.Set(mod, Integer(args[0]), args[1]);
            case 32 when args.Length == 0:
                NativeMeters.Remove(mod);
                return NativeReply.Ok;
            case 33 when args.Length == 1 && args[0] is "0" or "1":
                return ContinuousDay.Set(mod, args[0] == "1");
            case 34 when args.Length <= 1:
                return SeamlessWorld.Set(mod, args.Length == 1 ? args[0] : null);
            case 35 when args.Length == 1 && args[0] is "0" or "1":
                return HighRefresh.Set(mod, args[0] == "1");
            case 35 when args.Length == 0:
                return HighRefresh.Read();
            case 25 when args.Length == 0:
                return NativeReply.From(Context.IsWorldReady ? Game1.currentSeason : null);
            case 2 when args.Length == 0:
                return NativeReply.From(Context.IsWorldReady ? Game1.currentLocation?.NameOrUniqueName : null);
            case 3 when args.Length == 3:
                return Warp(args[0], args[1], args[2]);
            case 9 when args.Length == 1:
                if (!translations.TryGetValue(mod, out var table))
                    translations.Add(mod, table = new(mod.AssetRoot));
                var translation = table.Get(args[0]);
                return NativeReply.From(translation.HasValue() ? translation.ToString() : null);
            case 13 when args.Length == 2:
                return NativeReply.From(Game1.content.Load<Dictionary<string, string>>(args[0]).GetValueOrDefault(args[1]));
            case 14 or 19 when args.Length == 3:
                return RegisterAsset(mod, session, args, isMap: operation == 19);
            case 21 when args.Length == 0:
                return OnlinePlayers();
            case 24 when args.Length is 3 or 4 && args[1].Length > 0:
                return RegisterRecord(args);
            case 15 or 16 when args.Length == 1:
                if (!Enum.TryParse<SButton>(args[0], true, out var button) ||
                    button == SButton.None || !Enum.IsDefined(button))
                    return NativeReply.BadArgument;
                if (session.NativeButtonsChanged == null || CompatibilityInput.Current is not { } input)
                    return NativeReply.Unavailable;
                if (operation == 15)
                    return input.IsDown(button) ? NativeReply.Ok : NativeReply.Missing;
                input.Suppress(button);
                return NativeReply.Ok;
            case 17 when args.Length == 3 && mod.CallbackKind is 16 or 17:
                Game1.spriteBatch.DrawString(Game1.smallFont, args[2],
                    new Vector2(Integer(args[0]), Integer(args[1])), Color.White);
                return NativeReply.Ok;
            case 17:
                return NativeReply.Unavailable;
            default:
                return NativeReply.BadArgument;
        }
    }

    private static NativeReply RegisterAsset(NativeMod mod, CompatibilitySession session, string[] args, bool isMap)
    {
        string path = "assets/" + NativeMod.RelativeAsset(args[1]);
        string suffix = Path.GetExtension(path).ToLowerInvariant();
        if ((isMap ? suffix is not (".tmx" or ".tbin") : suffix != ".png")
            || PackageFiles.Find(mod.PackagePath, path) == null)
            return NativeReply.BadArgument;
        var assets = session.PackageAssets ?? throw new InvalidOperationException("The game content runtime is unavailable.");
        int priority = NativeMod.Priority(args[2]);
        if (isMap)
            ModAssets.Load<xTile.Map>(args[0], () => assets.LoadPackageAsset<xTile.Map>(mod.Id, mod.PackagePath, path), priority);
        else
            ModAssets.Load<Texture2D>(args[0], () => assets.LoadPackageAsset<Texture2D>(mod.Id, mod.PackagePath, path), priority);
        return NativeReply.Ok;
    }

    private static NativeReply OnlinePlayers()
    {
        if (!Context.IsWorldReady)
            return NativeReply.Missing;
        var farmers = Game1.getOnlineFarmers().ToArray();
        var bytes = new byte[farmers.Length * 8];
        for (int i = 0; i < farmers.Length; i++)
            BinaryPrimitives.WriteInt64LittleEndian(bytes.AsSpan(i * 8, 8), farmers[i].UniqueMultiplayerID);
        return new(1, Bytes: bytes);
    }

    private static NativeReply RegisterRecord(string[] args)
    {
        string key = args[1];
        string? json = args.Length == 4 ? args[3] : null;
        int priority = NativeMod.Priority(args[2]);
        switch (args[0].ToLowerInvariant())
        {
            case "data/objects": Edit<ObjectData>("Data/Objects"); break;
            case "data/crops": Edit<CropData>("Data/Crops"); break;
            case "data/weapons": Edit<WeaponData>("Data/Weapons"); break;
            case "data/characters": Edit<CharacterData>("Data/Characters"); break;
            case "data/locations": Edit<LocationData>("Data/Locations"); break;
            default: return NativeReply.BadArgument;
        }
        return NativeReply.Ok;

        void Edit<T>(string asset) where T : class
        {
            if (json != null && JsonConvert.DeserializeObject<T>(json, CompatibilityJson.Settings) == null)
                throw new FormatException("Expected a JSON record.");
            ModAssets.Edit<IDictionary<string, T>>(asset, data =>
            {
                if (json == null) data.Remove(key);
                else data[key] = JsonConvert.DeserializeObject<T>(json, CompatibilityJson.Settings)!;
            }, priority);
        }
    }

    public NativeFrame Snapshot()
    {
        bool ready = TryPlayer(out var player);
        uint flags = (uint)((ready ? 1 : 0)
            | (Context.IsPlayerFree ? 2 : 0)
            | (Context.IsMainPlayer ? 4 : 0)
            | (Context.IsMultiplayer ? 8 : 0)
            | (Context.IsSplitScreen ? 16 : 0));
        return new NativeFrame { Screen = Context.ScreenId, Flags = flags, Player = player };
    }

    private static NativeReply Warp(string name, string x, string y)
    {
        if (!Context.IsPlayerFree)
            return NativeReply.Unavailable;
        int tileX = Integer(x), tileY = Integer(y);
        if (tileX < 0 || tileY < 0 || Game1.getLocationFromName(name) is not { } location)
            return NativeReply.BadArgument;
        var layer = location.Map?.GetLayer("Back");
        if (layer == null || tileX >= layer.LayerWidth || tileY >= layer.LayerHeight)
            return NativeReply.BadArgument;
        Game1.warpFarmer(name, tileX, tileY, false);
        return NativeReply.Ok;
    }

    private static int Integer(string text) => int.Parse(text, NumberStyles.Integer, CultureInfo.InvariantCulture);
}
