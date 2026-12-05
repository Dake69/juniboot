# Native compatibility for Stardew Valley Expanded

Juniboot's compatibility profile launches the Stardew apphost directly and uses its embedded compatibility code to run Expanded. The bundled-SMAPI profile provides a separate reference run. [Reference launch](../MODLOG.md#nexus-mods-import-and-stardew-valley-expanded)

## Reference versions

| Component | Reference | License in reference repository |
|---|---|---|
| Stardew Valley | Steam 1.6.15, build 24356 on macOS | Installed game |
| Stardew Valley Expanded | 1.15.11, commit `7481ed586043802876d047d09aeaa3a6b7834858` | [MIT](https://raw.githubusercontent.com/FlashShifter/StardewValleyExpanded/7481ed586043802876d047d09aeaa3a6b7834858/LICENSE) |
| Content Patcher | 2.9.1, commit `f804f71` | [MIT](https://raw.githubusercontent.com/Pathoschild/StardewMods/f804f71/LICENSE) |
| Farm Type Manager | 1.26.1 official release | [All rights reserved](https://raw.githubusercontent.com/Esca-MMC/FarmTypeManager/1.26.1/LICENSE) |

Use the installed archives as local inputs. Keep the mod files and game copy outside the Juniboot distribution. In particular, keep the Farm Type Manager release binary as an independently supplied package.

## Native verification

- All five Expanded and dependency manifests resolve. The baker adapts the three managed DLLs with zero unsupported signatures. The original backlog contained 86 references in Content Patcher, 26 in Expanded, and 16 in Farm Type Manager. The same check still reports unsupported signatures for other mods.
- A local Steam 1.6.15 game created an Expanded farm in Juniboot. Sophia and 128 named custom locations were present. The player warped to Blue Moon Vineyard, which loaded nine layers and eleven tilesheets. Farm Type Manager spawned objects from Expanded's pack. The game saved, advanced to day two, reopened the save after restart, and rendered the vineyard again. The probe loaded the custom Swamp Flower Crab sprite at 64 × 144 pixels. Both runs reported zero upstream SMAPI and toolkit assemblies. [Expanded smoke test](../tests/game-expanded/smoke.py)
- The test pack uses Expanded's source release. It includes `StardewValleyExpanded/assets/ja-legacy.txt` from the pinned commit, which the managed mod reads during save loading.
- Separate game runs loaded a test DLL built against the original API, its owned pack, and the Juniboot Hello mod. The test read JSON under a case-insensitive path, checked that a parent-directory path was rejected, and observed `GameLaunched` and `UpdateTicked`. Two launches reused the same build and preserved the per-profile configuration. The running game and the published build contained no upstream SMAPI or toolkit assemblies. The original game and mod DLL checksums matched after the runs.
- The signed macOS launcher loaded a test DLL from a nested package directory and seeded its profile configuration from the package root. The final in-game check used `ALSOFT_DRIVERS=null` and `SDL_AUDIODRIVER=dummy` after two launches stalled during startup with the normal audio environment. The launcher leaves the audio environment as configured by the user.
- The Rust baker compiles all 139 TMX files in the installed Expanded content pack to `tBIN10`. A standalone optimized run on the test Mac took 147–207 ms to read and convert the maps to about 16.6 MB of binary data in memory. It excludes signing and writing the copied game. The baker caches the result with the profile build. Stardew uses its own xTile reader for the generated files. [Rust map compiler](../src/tiled.rs) · [Tiled map format](https://doc.mapeditor.org/en/stable/reference/tmx-map-format/)
- An offline comparison loaded all 139 generated files with Stardew's xTile reader and checked them against the stock TMX reader from the reference setup. Layer dimensions and visibility, tile placement, tile sheet sources, animation frames, rotation, and flip flags matched across the pack. The reference reader treats TMX visibility as an editor setting. Duplicate tileset names are disambiguated in tBIN so both sheets remain addressable.
- The live game loaded the original nine-layer Blue Moon Vineyard map through a test DLL compiled against the original API. The asset test checked map geometry and a tile's `TouchAction`, a package asset alias, prioritized asset edits, cache invalidation, private-member reflection, and horizontal flips and rotation using graphics-device pixel readback. The game reported no upstream SMAPI or toolkit assemblies.
- Two original-API test DLLs exchanged APIs through the Juniboot registry. Checks covered package ownership, original manifest metadata, versions, nested API interfaces, generic calls, and reuse of the same API object. Two rebuilt game copies reused the same profile settings and preserved JSON values, global data, and deletion of a packaged default through the API.
- The live lifecycle test created a farm, advanced to day two, returned to the title, then loaded the same save after restarting Stardew. It verified handler priorities, clock and day events, a value updated from 17 to 42, and deletion of another value. The original-API test DLL found no upstream loader or toolkit assemblies. This run covered single-player Steam Stardew on macOS. [Lifecycle smoke test](../tests/game-lifecycle/smoke.py)
- The extended test added a location during the game's location initialization and registered it again before the existing save restored its location data. The location's saved data survived the restart. The test read and wrote mod data at `SaveParsed`, checked the save path, and invoked a registered command through the game's chat with a quoted argument. [Lifecycle smoke test](../tests/game-lifecycle/smoke.py)
- A disposable farm visited the original Blue Moon Vineyard from Expanded 1.15.11 through a test content pack. Stardew rendered the map and its tilesheets, and the player's warp events reported the departure and destination. The probe moved Abigail in and out, drew from both world and menu callbacks, then returned to the farmhouse and reopened the save after a restart. The game reported no upstream SMAPI or toolkit assemblies. [World event smoke test](../tests/game-lifecycle/WorldProbe.cs)

## Compatibility inventory

Read-only Mono.Cecil inspection of the three locally tested DLLs counted the following metadata references scoped to SMAPI or its toolkit. Counts describe references within each assembly and can overlap across assemblies.

| Assembly | Type references | Member references | Main requirements |
|---|---:|---:|---|
| Stardew Valley Expanded | 47 | 102 | Package registry, save and day lifecycle, player warps, mod configuration |
| Content Patcher | 73 | 183 | Content-pack ownership, asset loading/editing and cache invalidation, game events, selected internal content and serialization contracts |
| Farm Type Manager | 40 | 72 | World and day lifecycle, data persistence, bindings to other mods |

Juniboot provides the content manager and Json.NET contracts referenced by Content Patcher. Shared dependencies resolve to the already loaded package assembly when the dependent mod declares it. The game uses Juniboot's map and image editors, data-cache invalidation, input, translations, and mod messages. Rust decodes package PNGs and prepares premultiplied color data alongside compiled maps. [Native asset pipeline](../control/CompatibilityAssets.cs) · [Rust texture preparation](../src/assets.rs)

## Verification milestones

- [x] Parse original manifests, track content-pack ownership, and report unsupported assembly contracts before publishing a build.
- [x] Load a DLL compiled against the original API and verify supported services in the live game.
- [x] Load the original Blue Moon Vineyard asset through the compatibility API and check tile transforms in the live renderer.
- [x] Create and reopen a disposable single-player save with lifecycle and data callbacks from an original-API test DLL.
- [x] Register a test location during world load and restore its save data after restarting Stardew.
- [x] Visit and render Blue Moon Vineyard on a single-player farm using Juniboot's test content pack.
- [x] Verify that Content Patcher loads Expanded and that Farm Type Manager populates the world on a disposable save.
- [x] Verify all Expanded packages, load Blue Moon Vineyard, confirm Sophia’s character data, and exercise a save/load and day transition. Inspect the live process and local build for upstream SMAPI assemblies.
