using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using StardewValley;
using StardewValley.Menus;

namespace Juniboot.Control;

internal static class ControlSkin
{
    internal static readonly Color Ink = new(77, 42, 24);
    internal static readonly Color Muted = new(110, 67, 37);
    internal static readonly Color Green = new(50, 77, 38);
    internal static readonly Color Red = new(138, 52, 35);
    internal static readonly Color Rule = new(169, 104, 57);
    internal static readonly Color Paper = new(255, 236, 190);
    internal static readonly Color Parchment = new(255, 244, 208);
    internal static readonly Color Gold = new(255, 222, 148);
    internal static readonly Color ButtonEdge = new(148, 83, 39);
    internal static readonly Color Cream = new(255, 249, 218);
    internal static readonly Color Shadow = new(64, 32, 24);

    private static readonly string[] Sprout =
    {
        "........555",
        ".......5445",
        "......5445.",
        "555..5445..",
        "5445.545...",
        ".544555....",
        "..5555.....",
        ".....5.....",
        ".....5.....",
    };

    internal static void Frame(SpriteBatch batch, Rectangle bounds, float scale = 1f)
    {
        IClickableMenu.drawTextureBox(batch, Game1.menuTexture, new Rectangle(0, 256, 60, 60),
            bounds.X, bounds.Y, bounds.Width, bounds.Height, Color.White, scale, drawShadow: true);
    }

    internal static void PixelBox(SpriteBatch batch, Rectangle bounds, Color edge, Color face, Color light)
    {
        if (bounds.Width < 8 || bounds.Height < 8)
            return;

        Fill(batch, new(bounds.X + 2, bounds.Y, bounds.Width - 4, bounds.Height), edge);
        Fill(batch, new(bounds.X, bounds.Y + 2, bounds.Width, bounds.Height - 4), edge);
        var faceBounds = new Rectangle(bounds.X + 2, bounds.Y + 2, bounds.Width - 4, bounds.Height - 5);
        Fill(batch, faceBounds, face);
        Fill(batch, new(faceBounds.X + 2, faceBounds.Y, faceBounds.Width - 4, 1), light);
    }

    internal static void DrawSprout(SpriteBatch batch, Point center, int pixel)
    {
        int x = center.X - Sprout[0].Length * pixel / 2;
        int y = center.Y - Sprout.Length * pixel / 2;
        for (int row = 0; row < Sprout.Length; row++)
        {
            for (int column = 0; column < Sprout[row].Length; column++)
            {
                char shade = Sprout[row][column];
                if (shade != '.')
                    Fill(batch, new(x + column * pixel, y + row * pixel, pixel, pixel),
                        shade == '5' ? Green : new Color(131, 167, 66));
            }
        }
    }

    internal static void Fill(SpriteBatch batch, Rectangle bounds, Color color)
    {
        if (bounds.Width > 0 && bounds.Height > 0)
            batch.Draw(Game1.staminaRect, bounds, color);
    }

    internal static int Width(string text, SpriteFont? font = null) =>
        (int)Math.Ceiling((font ?? Game1.smallFont).MeasureString(text).X);

    internal static void Text(SpriteBatch batch, string text, Rectangle bounds, Color color, bool centered = false, SpriteFont? font = null)
    {
        if (bounds.Width <= 0 || bounds.Height <= 0)
            return;

        font ??= Game1.smallFont;
        if (Width(text, font) > bounds.Width)
        {
            const string dots = "...";
            if (Width(dots, font) > bounds.Width)
                return;

            var prefix = new System.Text.StringBuilder(text.Length);
            prefix.Append(text);
            int dotsWidth = Width(dots, font);
            while (prefix.Length > 0 && font.MeasureString(prefix).X > bounds.Width - dotsWidth)
            {
                prefix.Length -= prefix.Length > 1 && char.IsSurrogatePair(prefix[^2], prefix[^1]) ? 2 : 1;
            }
            text = prefix.Append(dots).ToString();
        }

        Vector2 size = font.MeasureString(text);
        int x = centered ? bounds.X + (bounds.Width - (int)size.X) / 2 : bounds.X;
        int y = bounds.Y + (bounds.Height - (int)size.Y) / 2;
        batch.DrawString(font, text, new Vector2(x, y), color);
    }

    internal static void Button(SpriteBatch batch, Rectangle bounds, string label, Point pointer, bool enabled = true)
    {
        bool hovered = enabled && bounds.Contains(pointer);
        PixelBox(batch, bounds, enabled ? ButtonEdge : Rule, hovered ? Gold : Paper, Cream);
        Text(batch, label, bounds, enabled ? Ink : Muted, centered: true);
    }

    internal static void DrawArrow(SpriteBatch batch, Point center, int direction, Color color)
    {
        for (int row = -3; row <= 3; row++)
        {
            int x = center.X + direction * (1 - Math.Abs(row)) * 2;
            Fill(batch, new(x, center.Y + row * 2, 3, 2), color);
        }
    }

    internal static void ArrowButton(SpriteBatch batch, Rectangle bounds, int direction, Point pointer, bool enabled = true)
    {
        bool hovered = enabled && bounds.Contains(pointer);
        PixelBox(batch, bounds, enabled ? ButtonEdge : Rule, hovered ? Gold : Paper, Cream);
        DrawArrow(batch, bounds.Center, direction, enabled ? Ink : Rule);
    }
}
