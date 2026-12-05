using HarmonyLib;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Content;
using Microsoft.Xna.Framework.Graphics;
using StardewValley;
using xTile.Dimensions;
using xTile.Display;
using xTile.Layers;
using xTile.Tiles;
using Rectangle = Microsoft.Xna.Framework.Rectangle;

namespace Juniboot.Control;

internal sealed class TiledDisplay : XnaDisplayDevice
{
    private TiledDisplay(ContentManager content, GraphicsDevice graphics) : base(content, graphics) { }

    internal Texture2D GetTileTexture(TileSheet sheet)
    {
        if (!m_tileSheetTextures.TryGetValue(sheet, out var texture) || texture.IsDisposed)
        {
            LoadTileSheet(sheet);
            texture = m_tileSheetTextures[sheet];
        }
        return texture;
    }

    internal static void Install(Harmony harmony)
    {
        var factory = AccessTools.DeclaredMethod(typeof(Game1), "CreateDisplayDevice",
            new[] { typeof(ContentManager), typeof(GraphicsDevice) })
            ?? throw new MissingMethodException(typeof(Game1).FullName, "CreateDisplayDevice");
        harmony.Patch(factory, prefix: new HarmonyMethod(typeof(TiledDisplay), nameof(Create)));
    }

    private static bool Create(ContentManager __0, GraphicsDevice __1, ref IDisplayDevice __result)
    {
        __result = new TiledDisplay(__0, __1);
        return false;
    }

    protected override void DrawImpl(Tile tile, Location location, float layerDepth, Texture2D tileSheetTexture)
    {
        bool rotates = tile.Properties.TryGetValue("@Rotation", out var degrees);
        bool flips = tile.Properties.TryGetValue("@Flip", out var axes);
        if (!rotates && !flips)
        {
            base.DrawImpl(tile, location, layerDepth, tileSheetTexture);
            return;
        }

        var bounds = tile.TileSheet.GetTileImageBounds(tile.TileIndex);
        var source = new Rectangle(bounds.X, bounds.Y, bounds.Width, bounds.Height);
        var origin = new Vector2(bounds.Width / 2f, bounds.Height / 2f);
        var position = new Vector2(location.X, location.Y) + origin * Layer.zoom;
        var rotation = rotates ? MathHelper.ToRadians((int)degrees!) : 0f;
        var effects = flips ? (SpriteEffects)((int)axes! & 3) : SpriteEffects.None;
        SpriteBatchAlpha.Draw(tileSheetTexture, position, source, ModulationColour, rotation, origin,
            Layer.zoom, effects, layerDepth);
    }
}
