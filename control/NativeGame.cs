using StardewModdingAPI;
using StardewValley;

namespace Juniboot.Control;

internal sealed partial class NativeGame : INativeGame
{
    public static void Install() => NativeMod.Game = new NativeGame();

    public bool Hud(string text)
    {
        if (!Context.IsWorldReady) return false;
        Game1.addHUDMessage(new HUDMessage(text));
        return true;
    }

    public bool TryPlayer(out NativePlayer player)
    {
        player = default;
        if (!Context.IsWorldReady || Game1.player is not { } farmer)
            return false;
        var tile = farmer.TilePoint;
        player = new NativePlayer
        {
            Day = Game1.dayOfMonth, Year = Game1.year, Time = Game1.timeOfDay,
            Money = farmer.Money, TileX = tile.X, TileY = tile.Y,
        };
        return true;
    }

    public bool GiveItem(string id, int count)
    {
        if (!Context.IsWorldReady || Game1.player is not { } farmer)
            return false;
        var item = ItemRegistry.Create(id, count, allowNull: true);
        return item != null && item.Stack == count && farmer.couldInventoryAcceptThisItem(item)
            && farmer.addItemToInventoryBool(item);
    }
}
