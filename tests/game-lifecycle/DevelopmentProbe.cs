using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using StardewModdingAPI;
using StardewModdingAPI.Events;
using StardewValley;
using StardewValley.Menus;
using xTile;

public sealed partial class ModEntry
{
    private void StartDevelopmentProbe(IModHelper helper)
    {
        const string dataKey = "Data/JunibootDevProbe";
        const string mapKey = "Maps/JunibootDevProbe";
        const string textureKey = "LooseSprites/JunibootDevProbe";
        helper.Events.GameLoop.GameLaunched += (_, _) => Game1.options.pauseWhenOutOfFocus = false;
        helper.Events.Content.AssetRequested += (_, args) =>
        {
            if (args.Name.IsEquivalentTo(dataKey))
                args.LoadFrom(() => helper.ModContent.Load<Dictionary<string, string>>("probe-assets.json"), AssetLoadPriority.Exclusive);
            else if (args.Name.IsEquivalentTo(mapKey))
                args.LoadFrom(() => helper.ModContent.Load<Map>("probe-map.tmx"), AssetLoadPriority.Exclusive);
            else if (args.Name.IsEquivalentTo(textureKey))
                args.LoadFrom(() => helper.ModContent.Load<Texture2D>("probe.png"), AssetLoadPriority.Exclusive);
        };

        bool skippedIntro = false, opened = false;
        int settled = 0;
        var pixels = new Color[1];
        helper.Events.GameLoop.UpdateTicked += (_, args) =>
        {
            if (args.Ticks < 90 || Game1.activeClickableMenu is not TitleMenu title)
                return;
            if (!skippedIntro)
            {
                title.skipToTitleButtons();
                skippedIntro = true;
            }
            if (!title.titleInPosition || title.isTransitioningButtons || title.buttonsToShow == 0)
                return;
            if (!opened)
            {
                var control = AppDomain.CurrentDomain.GetAssemblies().Single(assembly => assembly.GetName().Name == "Juniboot.Control");
                const BindingFlags flags = BindingFlags.Static | BindingFlags.NonPublic;
                control.GetType("Juniboot.Control.ControlEntry").GetMethod("Open", flags).Invoke(null, new object[] { true, null });
                TitleMenu.subMenu.receiveKeyPress(Microsoft.Xna.Framework.Input.Keys.Enter);
                const BindingFlags instance = BindingFlags.Instance | BindingFlags.NonPublic;
                var menu = TitleMenu.subMenu;
                var page = menu?.GetType().GetField("page", instance)?.GetValue(menu);
                var window = page?.GetType().GetProperty("Window", instance)?.GetValue(page);
                if (!Equals(window?.GetType().GetProperty("Title")?.GetValue(window), "Developer tools"))
                    throw new InvalidOperationException("Developer tools failed to open.");
                opened = true;
            }

            var data = helper.GameContent.Load<Dictionary<string, string>>(dataKey);
            var map = helper.GameContent.Load<Map>(mapKey);
            var texture = helper.GameContent.Load<Texture2D>(textureKey);
            texture.GetData(pixels);
            if (settled == 0)
            {
                var native = helper.GameContent.Load<Dictionary<string, string>>("Data/JunibootSdkProbe");
                if (native["registered"] != "edited")
                    throw new InvalidOperationException("The native asset SDK did not apply its registered edit.");
                Mark($"dev-ready data={data["value"]} map={map.Properties["Outdoors"]} red={pixels[0].R}");
                settled = 1;
            }
            if (data["value"] == "updated" && map.Properties["Outdoors"].ToString() == "F" && pixels[0].R == 209)
            {
                Mark("dev-updated data=updated map=F red=209");
                Environment.Exit(0);
            }
        };
    }
}
