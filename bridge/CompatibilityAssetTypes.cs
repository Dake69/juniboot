using System.Buffers;
using System.Reflection;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using StardewValley;
using xTile;
using xTile.Layers;
using xTile.Tiles;
using Language = StardewValley.LocalizedContentManager.LanguageCode;
using TileSize = xTile.Dimensions.Size;

namespace StardewModdingAPI
{
    public partial interface IAssetName
    {
        Language? LanguageCode { get; }
    }

    public partial interface IGameContentHelper
    {
        Language CurrentLocaleConstant { get; }
    }

    public partial interface IAssetData
    {
        IAssetDataForImage AsImage();
        IAssetDataForMap AsMap();
    }

    public enum PatchMode { Replace, Overlay, Mask }
    public enum PatchMapMode { Overlay, ReplaceByLayer, Replace }

    public interface IRawTextureData
    {
        int Width { get; }
        int Height { get; }
        Color[] Data { get; }
    }

    public interface IAssetDataForImage : IAssetData<Texture2D>
    {
        bool ExtendImage(int minWidth, int minHeight);
        void PatchImage(IRawTextureData source, Rectangle? sourceArea = null, Rectangle? targetArea = null,
            PatchMode patchMode = PatchMode.Replace);
        void PatchImage(Texture2D source, Rectangle? sourceArea = null, Rectangle? targetArea = null,
            PatchMode patchMode = PatchMode.Replace);
    }

    public interface IAssetDataForMap : IAssetData<Map>
    {
        bool ExtendMap(int minWidth = 0, int minHeight = 0);
        void PatchMap(Map source, Rectangle? sourceArea = null, Rectangle? targetArea = null,
            PatchMapMode patchMode = PatchMapMode.Overlay);
    }
}

namespace StardewModdingAPI.Framework.Content
{
    internal sealed class AssetName : Juniboot.AssetName
    {
        public AssetName(string baseName, string? localeCode, Language? languageCode)
            : base(string.IsNullOrWhiteSpace(localeCode) ? baseName : $"{baseName}.{localeCode}",
                string.IsNullOrWhiteSpace(localeCode) ? null : localeCode, languageCode) { }
    }
}

namespace StardewModdingAPI.Framework.ContentManagers
{
    public interface IContentManager
    {
        bool IsLoaded(IAssetName assetName);
    }
}

namespace Juniboot
{
    using StardewModdingAPI;

    internal partial class AssetName
    {
        internal AssetName(string name, string? locale, Language? language) : this(name, locale) => LanguageCode = language;
        public Language? LanguageCode { get; }
    }

    internal sealed record RawTexture(int Width, int Height, Color[] Data) : IRawTextureData;

    internal sealed partial class AssetData
    {
        public IAssetDataForImage AsImage() => Data is Texture2D ? new ImageEditor(this)
            : throw new InvalidOperationException($"Asset '{Name}' is not an image.");
        public IAssetDataForMap AsMap() => Data is Map ? new MapEditor(this)
            : throw new InvalidOperationException($"Asset '{Name}' is not a map.");

        private abstract class TypedAsset<T> : IAssetData<T> where T : notnull
        {
            private readonly AssetData asset;

            protected TypedAsset(AssetData asset) => this.asset = asset;
            public T Data => asset.GetData<T>();
            public string? Locale => asset.Locale;
            public IAssetName Name => asset.Name;
            public IAssetName NameWithoutLocale => asset.NameWithoutLocale;
            public Type DataType => asset.DataType;
            public void ReplaceWith(T value) => asset.ReplaceWith(value);
        }

        private sealed class ImageEditor : TypedAsset<Texture2D>, IAssetDataForImage
        {
            private const byte MinOpacity = 5;

            internal ImageEditor(AssetData asset) : base(asset) { }

            public bool ExtendImage(int minWidth, int minHeight)
            {
                Texture2D original = Data;
                int width = Math.Max(minWidth, original.Width), height = Math.Max(minHeight, original.Height);
                if (width == original.Width && height == original.Height)
                    return false;
                var replacement = new Texture2D(original.GraphicsDevice, width, height) { Name = original.Name };
                var pixels = ArrayPool<Color>.Shared.Rent(checked(width * height));
                try
                {
                    Array.Clear(pixels, 0, width * height);
                    replacement.SetData(pixels, 0, width * height);
                    int count = original.Width * original.Height;
                    original.GetData(0, original.Bounds, pixels, 0, count);
                    replacement.SetData(0, original.Bounds, pixels, 0, count);
                    ReplaceWith(replacement);
                }
                catch
                {
                    replacement.Dispose();
                    throw;
                }
                finally
                {
                    ArrayPool<Color>.Shared.Return(pixels);
                }
                return true;
            }

            public void PatchImage(IRawTextureData source, Rectangle? sourceArea = null, Rectangle? targetArea = null,
                PatchMode patchMode = PatchMode.Replace)
            {
                var (from, to) = Regions(source.Width, source.Height, Data.Width, Data.Height, sourceArea, targetArea);
                if (from.Width == 0 || from.Height == 0)
                    return;
                if (from.X == 0 && from.Width == source.Width)
                {
                    Apply(source.Data, from.Y * source.Width, to, patchMode);
                    return;
                }
                var pixels = ArrayPool<Color>.Shared.Rent(checked(from.Width * from.Height));
                try
                {
                    for (int row = 0; row < from.Height; row++)
                        Array.Copy(source.Data, (from.Y + row) * source.Width + from.X, pixels, row * from.Width, from.Width);
                    Apply(pixels, 0, to, patchMode);
                }
                finally { ArrayPool<Color>.Shared.Return(pixels); }
            }

            public void PatchImage(Texture2D source, Rectangle? sourceArea = null, Rectangle? targetArea = null,
                PatchMode patchMode = PatchMode.Replace)
            {
                var (from, to) = Regions(source.Width, source.Height, Data.Width, Data.Height, sourceArea, targetArea);
                int count = checked(from.Width * from.Height);
                if (count == 0)
                    return;
                var pixels = ArrayPool<Color>.Shared.Rent(count);
                try
                {
                    source.GetData(0, from, pixels, 0, count);
                    Apply(pixels, 0, to, patchMode);
                }
                finally { ArrayPool<Color>.Shared.Return(pixels); }
            }

            private void Apply(Color[] source, int offset, Rectangle to, PatchMode mode)
            {
                int count = checked(to.Width * to.Height);
                if (mode == PatchMode.Replace)
                {
                    Data.SetData(0, to, source, offset, count);
                    return;
                }
                int first = 0, last = count - 1;
                while (first <= last && source[offset + first].A < MinOpacity)
                    first++;
                if (first > last)
                    return;
                while (source[offset + last].A < MinOpacity)
                    last--;
                int top = first / to.Width;
                to.Y += top;
                to.Height = last / to.Width - top + 1;
                offset += top * to.Width;
                count = to.Height * to.Width;
                var pixels = ArrayPool<Color>.Shared.Rent(count);
                try
                {
                    Data.GetData(0, to, pixels, 0, count);
                    for (int i = first - top * to.Width, end = last - top * to.Width; i <= end; i++)
                    {
                        Color above = source[offset + i], below = pixels[i];
                        if (above.A < MinOpacity)
                            continue;
                        if (mode == PatchMode.Overlay)
                        {
                            float keep = (255 - above.A) / 255f;
                            pixels[i] = below.A < MinOpacity || above.A == 255 ? above
                                : new Color((int)(above.R + below.R * keep), (int)(above.G + below.G * keep),
                                    (int)(above.B + below.B * keep), Math.Max(above.A, below.A));
                        }
                        else if (mode == PatchMode.Mask)
                        {
                            int alpha = below.A - above.A;
                            float keep = alpha > 0 ? (float)alpha / below.A : 0;
                            pixels[i] = alpha <= 0 ? Color.Transparent
                                : new Color((int)Math.Round(below.R * keep), (int)Math.Round(below.G * keep),
                                    (int)Math.Round(below.B * keep), alpha);
                        }
                        else
                            throw new ArgumentOutOfRangeException(nameof(mode));
                    }
                    Data.SetData(0, to, pixels, 0, count);
                }
                finally { ArrayPool<Color>.Shared.Return(pixels); }
            }
        }

        private sealed class MapEditor : TypedAsset<Map>, IAssetDataForMap
        {
            private const BindingFlags InstanceFields = BindingFlags.Instance | BindingFlags.NonPublic;
            private static readonly FieldInfo Tiles = typeof(Layer).GetField("m_tiles", InstanceFields)!;
            private static readonly FieldInfo TileArrayField = typeof(Layer).GetField("m_tileArray", InstanceFields)!;
            private static readonly FieldInfo LayerSize = typeof(Layer).GetField("m_layerSize", InstanceFields)!;
            private static readonly MethodInfo UpdateDisplay = typeof(Map).GetMethod("UpdateDisplaySize", InstanceFields)!;

            internal MapEditor(AssetData asset) : base(asset) { }

            public bool ExtendMap(int minWidth = 0, int minHeight = 0)
            {
                bool changed = false;
                foreach (var layer in Data.Layers)
                {
                    int width = Math.Max(minWidth, layer.LayerWidth), height = Math.Max(minHeight, layer.LayerHeight);
                    if (width == layer.LayerWidth && height == layer.LayerHeight)
                        continue;
                    var tiles = new Tile[width, height];
                    for (int x = 0; x < layer.LayerWidth; x++)
                        for (int y = 0; y < layer.LayerHeight; y++)
                            tiles[x, y] = layer.Tiles[x, y];
                    Tiles.SetValue(layer, tiles);
                    TileArrayField.SetValue(layer, new TileArray(layer, tiles));
                    LayerSize.SetValue(layer, new TileSize(width, height));
                    changed = true;
                }
                if (changed)
                    UpdateDisplay.Invoke(Data, null);
                return changed;
            }

            public void PatchMap(Map source, Rectangle? sourceArea = null, Rectangle? targetArea = null,
                PatchMapMode patchMode = PatchMapMode.Overlay)
            {
                var target = Data;
                var (sourceWidth, sourceHeight) = Size(source);
                var (targetWidth, targetHeight) = Size(target);
                var (from, to) = Regions(sourceWidth, sourceHeight, targetWidth, targetHeight, sourceArea, targetArea);

                var sheets = source.TileSheets.ToDictionary(sheet => sheet, sheet => MergeSheet(target, sheet));
                if (patchMode == PatchMapMode.Replace)
                    foreach (var layer in target.Layers.Where(layer => source.GetLayer(layer.Id) == null))
                        for (int x = to.Left; x < Math.Min(to.Right, layer.LayerWidth); x++)
                            for (int y = to.Top; y < Math.Min(to.Bottom, layer.LayerHeight); y++)
                                layer.Tiles[x, y] = null;

                foreach (var layer in source.Layers)
                {
                    var destination = target.GetLayer(layer.Id);
                    if (destination == null)
                    {
                        destination = new Layer(layer.Id, target, new TileSize(targetWidth, targetHeight), layer.TileSize);
                        target.AddLayer(destination);
                    }
                    destination.Properties.CopyFrom(layer.Properties);
                    int width = Math.Min(from.Width, destination.LayerWidth - to.X);
                    int height = Math.Min(from.Height, destination.LayerHeight - to.Y);
                    for (int x = 0; x < width; x++)
                    {
                        for (int y = 0; y < height; y++)
                        {
                            Tile? original = from.X + x < layer.LayerWidth && from.Y + y < layer.LayerHeight
                                ? layer.Tiles[from.X + x, from.Y + y] : null;
                            if (original != null || patchMode != PatchMapMode.Overlay)
                                destination.Tiles[to.X + x, to.Y + y] = original == null ? null : Clone(original, destination, sheets);
                        }
                    }
                }
            }

            private static (int Width, int Height) Size(Map map) => map.Layers.Count == 0
                ? (0, 0) : (map.Layers.Max(layer => layer.LayerWidth), map.Layers.Max(layer => layer.LayerHeight));

            private static string SheetKey(string path)
            {
                string key = AssetName.Normalize(path);
                if (key.StartsWith("Maps/", StringComparison.OrdinalIgnoreCase))
                    key = key[5..];
                return key.EndsWith(".png", StringComparison.OrdinalIgnoreCase) ? key[..^4] : key;
            }

            private static TileSheet MergeSheet(Map target, TileSheet sheet)
            {
                string id = sheet.Id.StartsWith("z_", StringComparison.OrdinalIgnoreCase) ? sheet.Id : "z_" + sheet.Id;
                string image = SheetKey(sheet.ImageSource);
                var exact = target.GetTileSheet(sheet.Id);
                if (Matches(exact))
                    return exact!;
                var previous = target.GetTileSheet(id);
                if (Matches(previous))
                    return previous!;
                string available = id;
                for (int i = 2; target.GetTileSheet(available) != null; i++)
                {
                    available = $"{id}_{i}";
                    if (target.GetTileSheet(available) is { } existing && Matches(existing))
                        return existing;
                }
                var merged = new TileSheet(available, target, sheet.ImageSource, sheet.SheetSize, sheet.TileSize);
                merged.Properties.CopyFrom(sheet.Properties);
                for (int index = 0; index < sheet.SheetWidth * sheet.SheetHeight; index++)
                {
                    var properties = sheet.TileIndexProperties[index];
                    if (properties.Count > 0)
                        merged.TileIndexProperties[index].CopyFrom(properties);
                }
                target.AddTileSheet(merged);
                return merged;

                bool Matches(TileSheet? candidate) => candidate != null
                    && SheetKey(candidate.ImageSource).Equals(image, StringComparison.OrdinalIgnoreCase);
            }

            private static Tile Clone(Tile tile, Layer layer, Dictionary<TileSheet, TileSheet> sheets)
            {
                if (tile is StaticTile source)
                {
                    var clone = new StaticTile(layer, sheets[source.TileSheet], source.BlendMode, source.TileIndex);
                    clone.Properties.CopyFrom(source.Properties);
                    return clone;
                }
                if (tile is AnimatedTile animated)
                {
                    var frames = Array.ConvertAll(animated.TileFrames, frame => (StaticTile)Clone(frame, layer, sheets));
                    var clone = new AnimatedTile(layer, frames, animated.FrameInterval);
                    clone.Properties.CopyFrom(animated.Properties);
                    return clone;
                }
                throw new InvalidDataException($"Unsupported map tile type '{tile.GetType()}'.");
            }
        }

        private static (Rectangle Source, Rectangle Target) Regions(int width, int height, int targetWidth, int targetHeight,
            Rectangle? sourceArea, Rectangle? targetArea)
        {
            Rectangle from = sourceArea ?? new Rectangle(0, 0, width, height);
            Rectangle to = targetArea ?? new Rectangle(0, 0, Math.Min(from.Width, targetWidth), Math.Min(from.Height, targetHeight));
            if (!Contains(width, height, from))
                throw new ArgumentOutOfRangeException(nameof(sourceArea));
            if (!Contains(targetWidth, targetHeight, to))
                throw new ArgumentOutOfRangeException(nameof(targetArea));
            if (from.Width != to.Width || from.Height != to.Height)
                throw new ArgumentException("Source and destination rectangles must be the same size.");
            return (from, to);

            static bool Contains(int width, int height, Rectangle area) => area.X >= 0 && area.Y >= 0 && area.Width >= 0
                && area.Height >= 0 && area.Width <= width - area.X && area.Height <= height - area.Y;
        }
    }
}
