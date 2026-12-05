using System;
using System.Collections.Generic;
using Microsoft.Xna.Framework.Graphics;
using StardewValley;
using StardewValley.GameData.Characters;
using StardewValley.GameData.Objects;
using xTile.Tiles;

public sealed partial class ModEntry
{
    private const string Grampleton = "Custom_GrampletonFields";
    private const string WitchSwamp = "WitchSwamp";
    private readonly bool frontier = Environment.GetEnvironmentVariable("JUNIBOOT_EXPANDED_FRONTIER") == "1";

    private void VerifyFrontierContent()
    {
        if (Game1.getLocationFromName("Custom_MinecartCave") == null)
            throw new InvalidOperationException("Immersive Farm 2's minecart cave is missing.");

        var farmMap = Game1.content.Load<Texture2D>("Mods/FlashShifter.StardewValleyExpandedCP/Spring_IF2R_WorldMap");
        if (farmMap.Width == 0)
            throw new InvalidOperationException("Immersive Farm 2's world map is empty.");
        if (Game1.getLocationFromName(Grampleton) == null)
            throw new InvalidOperationException("Grampleton Fields is missing.");

        const string turtle = "LucyTheDove.ASF_SeaTurtle";
        if (!Game1.content.Load<Dictionary<string, ObjectData>>("Data/Objects").ContainsKey(turtle)
            || !Game1.content.Load<Dictionary<string, string>>("Data/Fish").ContainsKey(turtle))
            throw new InvalidOperationException("Aquatic Sea Fish's sea turtle is missing.");

        RequireEntries("Data/Quests",
            "LucyTheDove.ASF_Compat_SVE_QuestSophiaCosplayInspiration",
            "LucyTheDove.EvelynExpansion_EvelynTulipQuest",
            "LucyTheDove.LinusExpansion_LinusSalmonberryQuest",
            "LucyTheDove.PennyExpansion_PennyMelonQuest",
            "LucyTheDove.WillyExpansion_WillyInkQuest");
        RequireEntries("Data/Mail", "LucyTheDove.LettersOfEphemera_CarolineGreenRainTeaLetter");
        Mark("frontier content loaded");
    }

    private void VerifyWitchSwamp()
    {
        var swamp = Game1.currentLocation;
        const string goblin = "Aimon111.WitchSwampOverhaulCP_GoblinZic";
        var characters = Game1.content.Load<Dictionary<string, CharacterData>>("Data/Characters");
        if (!characters.ContainsKey(goblin) || (reload && Game1.getCharacterFromName(goblin) == null))
            throw new InvalidOperationException("Distant Lands' goblin did not unlock after obtaining Magic Ink.");

        var back = swamp.Map.GetLayer("Back");
        if (back.LayerWidth != 40 || back.LayerHeight != 57
            || back.Tiles[5, 29]?.Properties["Type"]?.ToString() != "Dirt"
            || back.Tiles[5, 31]?.Properties["Type"]?.ToString() != "Dirt"
            || swamp.Map.GetLayer("Buildings").Tiles[16, 20] is not AnimatedTile)
            throw new InvalidOperationException("Distant Lands' swamp map or tile properties are missing.");
        Mark($"in-witch-swamp {back.LayerWidth}x{back.LayerHeight}");
    }

    private static void RequireEntries(string asset, params string[] keys)
    {
        var values = Game1.content.Load<Dictionary<string, string>>(asset);
        foreach (var key in keys)
        {
            if (!values.TryGetValue(key, out string value) || string.IsNullOrWhiteSpace(value))
                throw new InvalidOperationException($"{asset} is missing {key}.");
        }
    }
}
