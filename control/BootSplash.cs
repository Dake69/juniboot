using HarmonyLib;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Microsoft.Xna.Framework.Input;
using StardewValley;
using StardewValley.Menus;

namespace Juniboot.Control;

internal static class BootSplash
{
    private const int Duration = 2700;
    private static readonly Color Night = new(18, 30, 26);
    private static readonly Color Meadow = new(25, 43, 35);
    private static readonly Color Soil = new(11, 23, 19);
    private static readonly Color Pollen = new(241, 197, 116);
    private static readonly Color Credit = new(166, 189, 168);
    private static readonly string[] Pot =
    {
        "...#################...",
        "..#yyyyyyyyyyyyyyyyy#..",
        ".#yoooooooooooooooooy#.",
        ".#ooooooooooooooooooo#.",
        "..###################..",
        "...#rooooooooooddd#...",
        "...#rooooooooooddd#...",
        "...#rooeooooeooddd#...",
        "....#ropoeeopoddd#....",
        "....#rooooooodddd#....",
        ".....#rooooodddd#.....",
        ".....#rddddddddd#.....",
        "......###########......",
    };
    private static readonly string[] Seed =
    {
        "...###.",
        "..#yy#.",
        ".#yyo#.",
        "#yood#.",
        "#ood#..",
        ".###...",
    };
    private static readonly string[] Sprout =
    {
        ".................gggg.",
        "...............ggvsvg.",
        ".............ggvvsvg..",
        "............gvvvvvg...",
        "...........gvvvggg....",
        ".gggg......gvgg.......",
        "gvssvgg....gvg........",
        ".gvvsvvg...gvg........",
        "..ggvvvvg..gvg........",
        "....ggvvgggvg.........",
        "......gggvvg..........",
        ".........gvg..........",
        ".........gvg..........",
        ".........gvg..........",
        ".........ggg..........",
    };

    private static AccessTools.FieldRef<TitleMenu, int>? publisherTimer;
    private static TitleMenu? activeTitle;
    private static SplashArt? art;
    private static bool finished;

    public static void Install()
    {
        var harmony = new Harmony("juniboot.splash");
        try
        {
            var draw = AccessTools.DeclaredMethod(typeof(GameRunner), "Draw", new[] { typeof(GameTime) })
                ?? throw new MissingMethodException(typeof(GameRunner).FullName, "Draw(GameTime)");
            var click = AccessTools.DeclaredMethod(typeof(TitleMenu), nameof(TitleMenu.receiveLeftClick))
                ?? throw new MissingMethodException(typeof(TitleMenu).FullName, nameof(TitleMenu.receiveLeftClick));
            publisherTimer = AccessTools.FieldRefAccess<TitleMenu, int>("amuzioTimer");
            harmony.Patch(draw, postfix: new HarmonyMethod(typeof(BootSplash), nameof(AfterDraw)));
            harmony.Patch(click, prefix: new HarmonyMethod(typeof(BootSplash), nameof(BeforeTitleClick)));
        }
        catch (Exception error)
        {
            finished = true;
            harmony.UnpatchAll(harmony.Id);
            Console.Error.WriteLine($"[Juniboot Splash] Could not install the opening: {error.Message}");
        }
    }

    private static bool BeforeTitleClick(TitleMenu __instance)
    {
        if (finished || activeTitle != __instance || __instance.logoFadeTimer <= 0)
            return true;

        __instance.receiveKeyPress(Keys.Escape);
        return false;
    }

    private static void AfterDraw(GameRunner __instance)
    {
        if (finished)
            return;

        if (Game1.activeClickableMenu is not TitleMenu title)
        {
            if (activeTitle != null)
                Finish();
            return;
        }

        if (title.logoFadeTimer <= 0 || (activeTitle != null && activeTitle != title))
        {
            Finish();
            return;
        }
        if (publisherTimer!(title) > 0 || Game1.smallFont == null || Game1.dialogueFont == null
            || Game1.staminaRect == null || TitleMenu.subMenu != null)
            return;

        try
        {
            var device = __instance.GraphicsDevice;
            if (activeTitle == null)
            {
                art = new SplashArt(device);
                activeTitle = title;
                title.logoFadeTimer = Math.Min(title.logoFadeTimer, Duration);
                Console.Error.WriteLine("[Juniboot Splash] Playing the Juniboot opening.");
            }
            Paint(art!, device.Viewport.Bounds, title.logoFadeTimer);
        }
        catch (Exception error)
        {
            Finish();
            Console.Error.WriteLine($"[Juniboot Splash] Could not draw the opening: {error.Message}");
        }
    }

    private static void Finish()
    {
        finished = true;
        activeTitle = null;
        art?.Dispose();
        art = null;
    }

    private static void Paint(SplashArt sprites, Rectangle viewport, int remaining)
    {
        int elapsed = Math.Clamp(Duration - remaining, 0, Duration);
        float fade = 1 - Ease(remaining / 330f);
        float opacity = 1 - fade;
        int pixel = Math.Clamp(Math.Min(viewport.Width / 250, viewport.Height / 135), 1, 7);
        var center = viewport.Center;
        int groundY = center.Y + pixel * 7;
        var batch = sprites.Batch;

        batch.Begin(samplerState: SamplerState.PointClamp);
        try
        {
            ControlSkin.Fill(batch, viewport, Color.Lerp(Night, Color.White, fade));
            ControlSkin.Fill(batch, new Rectangle(viewport.X, groundY + pixel * 14, viewport.Width,
                viewport.Bottom - groundY - pixel * 14), Color.Lerp(Meadow, Color.White, fade));
            ControlSkin.Fill(batch, new Rectangle(center.X - pixel * 24, groundY, pixel * 48, pixel * 4), Soil * opacity);
            ControlSkin.Fill(batch, new Rectangle(center.X - pixel * 18, groundY - pixel, pixel * 36, pixel * 6), Soil * opacity);

            int hop = elapsed >= 650 && elapsed < 1010
                ? (int)Math.Round(Math.Sin((elapsed - 650) * Math.PI / 360) * pixel * 2)
                : 0;
            int potTop = groundY - sprites.Pot.Height * pixel - hop;
            DrawCentered(batch, sprites.Pot, center.X, potTop, pixel, opacity);

            if (elapsed < 770)
            {
                float drop = Math.Clamp(elapsed / 660f, 0, 1);
                int lift = (int)Math.Round((38 * (1 - drop * drop)) * pixel);
                int seedTop = potTop - sprites.Seed.Height * pixel - lift;
                DrawCentered(batch, sprites.Seed, center.X, seedTop, pixel, opacity * (1 - Ease((elapsed - 660) / 110f)));
            }
            else
            {
                int growth = (int)Math.Round(sprites.Sprout.Height * Ease((elapsed - 770) / 550f));
                if (growth > 0)
                {
                    var source = new Rectangle(0, sprites.Sprout.Height - growth, sprites.Sprout.Width, growth);
                    var bounds = new Rectangle(center.X - sprites.Sprout.Width * pixel / 2,
                        potTop - (growth - 1) * pixel, sprites.Sprout.Width * pixel, growth * pixel);
                    batch.Draw(sprites.Sprout, bounds, source, Color.White * opacity);
                }
            }

            DrawGlints(batch, center.X, potTop, pixel, elapsed, opacity);
            float labelScale = Math.Clamp(pixel / 4f, 0.65f, 1.65f);
            DrawLabel(batch, Game1.dialogueFont, "Juniboot", center.X, groundY + pixel * 23,
                labelScale, ControlSkin.Cream * opacity);
            DrawLabel(batch, Game1.smallFont, "Stardew Valley by ConcernedApe", center.X,
                groundY + pixel * 31 + (int)(Game1.dialogueFont.LineSpacing * labelScale / 2f),
                Math.Min(labelScale, (viewport.Width - 24f) / ControlSkin.Width("Stardew Valley by ConcernedApe", Game1.smallFont)),
                Credit * opacity);
        }
        finally
        {
            batch.End();
        }
    }

    private static float Ease(float value)
    {
        float t = Math.Clamp(value, 0f, 1f);
        return t * t * (3 - 2 * t);
    }

    private static void DrawCentered(SpriteBatch batch, Texture2D texture, int x, int y, int pixel, float opacity)
    {
        batch.Draw(texture, new Rectangle(x - texture.Width * pixel / 2, y,
            texture.Width * pixel, texture.Height * pixel), Color.White * opacity);
    }

    private static void DrawGlints(SpriteBatch batch, int x, int y, int pixel, int elapsed, float opacity)
    {
        float time = Math.Clamp((elapsed - 1000) / 720f, 0, 1);
        float light = MathF.Sin(time * MathF.PI) * opacity;
        if (light <= 0)
            return;

        int rise = (int)Math.Round(time * 10) * pixel;
        Glint(x - 15 * pixel, y - 10 * pixel - rise);
        Glint(x + 16 * pixel, y - 15 * pixel - rise);
        ControlSkin.Fill(batch, new Rectangle(x + 10 * pixel, y - 5 * pixel - rise, pixel, pixel), Pollen * light);

        void Glint(int left, int top)
        {
            ControlSkin.Fill(batch, new Rectangle(left - pixel, top, 3 * pixel, pixel), Pollen * light);
            ControlSkin.Fill(batch, new Rectangle(left, top - pixel, pixel, 3 * pixel), Pollen * light);
        }
    }

    private static void DrawLabel(SpriteBatch batch, SpriteFont font, string text, int x, int y, float scale, Color color)
    {
        var size = font.MeasureString(text) * scale;
        batch.DrawString(font, text, new Vector2((int)(x - size.X / 2), (int)(y - size.Y / 2)),
            color, 0, Vector2.Zero, scale, SpriteEffects.None, 0);
    }

    private sealed class SplashArt : IDisposable
    {
        internal SpriteBatch Batch { get; }
        internal Texture2D Pot { get; }
        internal Texture2D Seed { get; }
        internal Texture2D Sprout { get; }

        internal SplashArt(GraphicsDevice device)
        {
            Batch = new SpriteBatch(device);
            Pot = Sprite(device, BootSplash.Pot);
            Seed = Sprite(device, BootSplash.Seed);
            Sprout = Sprite(device, BootSplash.Sprout);
        }

        public void Dispose()
        {
            Sprout.Dispose();
            Seed.Dispose();
            Pot.Dispose();
            Batch.Dispose();
        }
    }

    private static Texture2D Sprite(GraphicsDevice device, string[] rows)
    {
        int width = rows.Max(row => row.Length);
        var pixels = new Color[width * rows.Length];
        for (int y = 0; y < rows.Length; y++)
        {
            int indent = (width - rows[y].Length) / 2;
            for (int x = 0; x < rows[y].Length; x++)
            {
                pixels[y * width + indent + x] = rows[y][x] switch
                {
                    '#' => new Color(65, 38, 31),
                    'y' => new Color(255, 195, 133),
                    'r' => new Color(239, 146, 97),
                    'o' => new Color(201, 111, 73),
                    'd' => new Color(150, 73, 58),
                    'e' => new Color(63, 39, 32),
                    'p' => new Color(238, 153, 125),
                    'g' => new Color(61, 119, 74),
                    'v' => new Color(129, 185, 105),
                    's' => new Color(198, 226, 138),
                    _ => Color.Transparent,
                };
            }
        }
        var texture = new Texture2D(device, width, rows.Length);
        texture.SetData(pixels);
        return texture;
    }
}
