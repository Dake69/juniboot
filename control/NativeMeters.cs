using System.Buffers.Binary;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using StardewModdingAPI;
using StardewValley;

namespace Juniboot.Control;

internal static class NativeMeters
{
    private sealed record Meter(int Progress, string Label, int TextWidth);
    private static readonly Dictionary<(NativeMod Owner, int Screen), Meter> meters = new();
    private static readonly Color Border = new(111, 84, 66);
    private static readonly Color Panel = new(35, 29, 34, 239);
    private static readonly Color Track = new(58, 46, 52);
    private static readonly Color Accent = new(242, 188, 92);
    private static readonly Color Text = new(254, 241, 218);

    internal static bool HasMeters => meters.Count != 0;

    internal static NativeReply Set(NativeMod mod, int progress, string label)
    {
        if (progress is < 0 or > 10000 || label.Length is < 1 or > 72 || label.Any(char.IsControl))
            return NativeReply.BadArgument;
        meters[(mod, Context.ScreenId)] = new(progress, label, (int)Game1.smallFont.MeasureString(label).X);
        return NativeReply.Ok;
    }

    internal static void Remove(NativeMod mod) => meters.Remove((mod, Context.ScreenId));

    internal static void Draw(SpriteBatch batch)
    {
        if (!Game1.IsHudDrawn || Game1.eventUp || Game1.activeClickableMenu != null
            || !Context.IsWorldReady || Game1.staminaRect is not { IsDisposed: false } pixel)
            return;

        var safe = Utility.getSafeArea();
        int left = safe.Left + 18;
        // Leave room for the top edge of borderless windows on macOS.
        int top = Math.Max(54, safe.Top + 16);
        int screen = Context.ScreenId;
        foreach (var (key, meter) in meters)
        {
            if (key.Screen != screen || !key.Owner.Listening)
                continue;
            int width = Math.Min(safe.Width - 36, Math.Max(240, meter.TextWidth + 32));
            if (width < 96 || top + 60 > safe.Bottom || meter.TextWidth > width - 18)
                continue;

            batch.Draw(pixel, new Rectangle(left, top, width, 54), Border);
            batch.Draw(pixel, new Rectangle(left + 2, top + 2, width - 4, 50), Panel);
            batch.DrawString(Game1.smallFont, meter.Label, new Vector2(left + 11, top + 5), Text);
            int trackWidth = width - 22;
            batch.Draw(pixel, new Rectangle(left + 11, top + 39, trackWidth, 6), Track);
            int fill = trackWidth * meter.Progress / 10000;
            if (fill > 0)
                batch.Draw(pixel, new Rectangle(left + 11, top + 39, fill, 6), Accent);
            top += 61;
        }
    }

    internal static NativeReply ReadPerfection()
    {
        if (!Context.IsWorldReady)
            return NativeReply.Missing;
        float score = Utility.percentGameComplete();
        int waivers = Game1.netWorldState.Value.PerfectionWaivers;
        bool achieved = score + waivers * 0.01f >= 1f;
        Span<ushort> values = stackalloc ushort[] {
            Percent(score + waivers * 0.01f),
            Percent(score),
            (ushort)Math.Clamp(waivers, 0, ushort.MaxValue),
            Percent(Utility.GetFarmCompletion(Utility.getFarmerItemsShippedPercent).Value),
            Percent(Utility.GetObeliskTypesBuilt() / 4f),
            (ushort)(Game1.IsBuildingConstructed("Gold Clock") ? 10000 : 0),
            (ushort)(Utility.GetFarmCompletion(farmer => farmer.hasCompletedAllMonsterSlayerQuests.Value).Value ? 10000 : 0),
            Percent(Utility.GetFarmCompletion(Utility.getMaxedFriendshipPercent).Value),
            Percent(Utility.GetFarmCompletion(farmer => farmer.Level / 25f).Value),
            (ushort)(Utility.GetFarmCompletion(Utility.foundAllStardrops).Value ? 10000 : 0),
            Percent(Utility.GetFarmCompletion(Utility.getCookedRecipesPercent).Value),
            Percent(Utility.GetFarmCompletion(Utility.getCraftedRecipesPercent).Value),
            Percent(Utility.GetFarmCompletion(Utility.getFishCaughtPercent).Value),
            Percent(Game1.netWorldState.Value.GoldenWalnutsFound / 130f),
            (ushort)(achieved ? 1 : 0),
        };
        var bytes = new byte[values.Length * sizeof(ushort)];
        for (int i = 0; i < values.Length; i++)
            BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(i * sizeof(ushort)), values[i]);
        return new(1, Bytes: bytes);
    }

    private static ushort Percent(float value) =>
        (ushort)Math.Clamp((int)(value * 10000f), 0, 10000);
}
