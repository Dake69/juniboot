# Seamless Valley and Valley 120

Both mods are written in Rust and use version 2 of the Juniboot ABI. They require a Juniboot build with the new map and rendering services. Import the ZIPs through **Mods → Import archive**, enable the mods in a **Juniboot** profile, and load a farm. Each mod has its own toggle in **F8**.

## Seamless Valley

On supported walking routes, you can see adjoining maps before crossing the boundary. Version 0.3.0 draws visible neighbors on all sides at once. The ground extends beyond the source map edges, grass shades blend, and foliage and rocks soften where the source maps cut them off. You can see water, characters, and objects in the adjoining location on approach.

The camera uses one calculation across each outdoor area, including both Bus Stop exits. Stardew switches the active location in the same game tick. Collision and saving continue to use the original maps.

The mod is designed for single-player. Routes are configured for the original Stardew 1.6.15 maps, including the Standard Farm and parts of Ginger Island. Doors, blocked routes, transport, story transitions, and horseback travel use the regular game behavior. Redesigned maps need their own connection coordinates. [Mod source](../examples/SeamlessValley/src/lib.rs) · [SDK and map integration](../control/SeamlessWorld.cs) · [Stardew map and warp coordinates](https://stardewvalleywiki.com/Modding:Maps)

## Valley 120

The mod raises the rendering cap to 120 FPS and keeps the simulation at 60 updates per second. During regular single-player gameplay, it interpolates the camera and farmer positions between updates. The `/fps` command shows the measured render and simulation rates. A display needs a refresh rate of at least 120 Hz to show every rendered frame. Demanding scenes can reduce the measured frame rate.

The mod disables VSync while it is active and restores the game setting when you turn it off in **F8**. [Mod source](../examples/Valley120/src/lib.rs) · [Game loop integration](../control/HighRefresh.cs)

## In-game verification

Both mods ran together through Juniboot on an Apple M4 with Stardew Valley 1.6.15. The test measured 120 draws and 60 simulation updates per second. It crossed 11 routes between the farm, bus stop, town, beach, forest, backwoods, and mountains. The camera kept its position relative to the connection at each crossing. Entering the farmhouse still used the normal fade. Turning off Valley 120 restored the standard frame step and VSync.

In a separate 0.3.0 run, the farmer walked near both Bus Stop exits and changed direction while moving. With a four-pixel test step, the camera moved at most four pixels per simulation tick.

## Build from source

```sh
juniboot studio build examples/SeamlessValley --game-dir "$GAME"
juniboot studio build examples/Valley120 --game-dir "$GAME"
```
