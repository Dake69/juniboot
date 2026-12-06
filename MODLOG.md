# Juniboot verification history

## Initial runtime

- The first environment used macOS arm64, Rust 1.96.0, and .NET SDK 10.0.103. Earlier local logs identified Stardew 1.6.15 build 24356, MonoGame, .NET 6.0.32 for macOS x64, and SMAPI 4.5.2.
- The Universal Modder knowledge base had no Stardew or MonoGame match. The initial local Steam library lacked the game, and the shortcut targeted `steam://run/413150`. The first implementation used the original apphost with a separate startup hook, a per-process load plan, and a distinct assembly load context for each mod. [SMAPI release](https://github.com/Pathoschild/SMAPI/releases/tag/4.5.2) · [SMAPI installer](https://github.com/Pathoschild/SMAPI/blob/develop/src/SMAPI.Installer/assets/README.txt) · [.NET startup hooks](https://github.com/dotnet/runtime/blob/main/docs/design/features/host-startup-hook.md)
- The Rust and `net6.0` projects built successfully. Tests covered dependency ordering and versions, cycles, duplicate IDs, blocked dependents, SMAPI package detection, and entry paths outside a package. Clippy passed with `-D warnings`.
- On a disposable x64 .NET 6.0.36 apphost through Rosetta, Hello and an independent mod ran before Main. A failing mod was reported and its dependent was skipped. The independent mod received the shared host type from the default load context. Arguments with spaces and Unicode, isolated XDG paths, environment cleanup, and vanilla exit-code forwarding were checked.
- With 1,000 synthetic packages and 999 dependencies, the median scan was 24.37 ms and the median dependency resolution was 0.62 ms across ten runs after the first. Empty DLL files exercised package discovery only.
- On a one-mod test apphost, median hook time was 93.60 ms with reflection-based JSON metadata and 62.37 ms with source-generated metadata. Each measurement used twelve warm runs and included plan parsing and mod initialization.
- Game startup, time to the title menu, and gameplay frame timings were still pending at this stage. Windows and Linux execution were outside this test run.

## Launcher 0.2.0

- The Tauri launcher used an HTML/CSS/JS interface. Rust managed the catalog, imported and exported ZIPs, and staged enabled packages. macOS Apple Silicon was the first platform target. [Tauri configuration](https://v2.tauri.app/reference/config/)
- Juniboot profiles used the embedded .NET bridge. SMAPI profiles passed enabled packages to installed SMAPI using `SMAPI_MODS_PATH`. Both the game and SMAPI were missing from the test Steam library at the time. [SMAPI launch settings](https://github.com/Pathoschild/SMAPI/blob/develop/docs/technical/smapi.md)
- Five desktop Rust tests and Clippy passed. Coverage included ZIP export and reimport, retained config on disabling a mod, and archive traversal rejection.
- The native window launched an x64 .NET 6 process through Rosetta. Checks covered Hello running before Main, toggling a mod, relaunching with it disabled, isolated XDG directories, and logs. Chromium testing covered navigation, search, the modpack dialog, selecting an unmodded launch, and the log view with test IPC.
- `ui/assets/valley.jpg` was generated using ImageGen. The original prompt follows.

> Original panoramic pixel-art landscape illustration for the hero banner of a cozy farming game desktop launcher called Juniboot. Wide 3:1 composition, visibly crisp 16/32-bit illustrated pixels, memorable hand-composed scene. Twilight in a lush farming valley with a small warmly lit red wooden farmhouse with blue slate roof and a single attached greenhouse on the RIGHT half, fields of golden crops, winding stone path, small lake reflecting the sunset, layered pine-covered hills and distant coral-purple sunset. The left third is darker and low detail with silhouetted pine trees and deep indigo terrain for light title text to be placed over it later in the app. Colors: dark eggplant and navy foreground, muted teal greens, saturated lavender sunset, golden amber windows, terracotta ground. Atmospheric but clearly readable even in a shallow banner. Create an original scene with no resemblance to a particular game screenshot or asset. Art only, no lettering, logos, interface elements, decorative frames, symbols or watermarks.

## Launcher 0.2.1

- A monochrome interface added shared navigation, a modpack list, and a compact launch panel. Mods, modpacks, Settings, and the log were exercised in Chromium.
- Discovery checked the standard Steam path, additional libraries, app ID 413150, and the presence of the native launch files. Empty or invalid saved paths triggered a fresh search. [steamlocate](https://docs.rs/steamlocate/2.1.1/steamlocate/) · [Steam installation structure](https://partner.steamgames.com/doc/features/cloud?language=english)
- Seven Rust tests passed, including a standard library without metadata and an alternate library containing a nested macOS bundle. The signed `dist/Juniboot.app` opened on Apple Silicon and launched a .NET 6 fixture. The real local Steam library still lacked the game.

## Launcher 0.2.2

- Black and white became the primary interface and icon colors. At narrow widths the navigation moved above the content, and fields and buttons wrapped.
- Tauri launch events drove status updates. The visible log refreshed on state changes and polled while the game was running. Navigation remained responsive during imports and other asynchronous work.
- Seven Rust tests passed. Chromium checks covered every page at widths from 320 to 1,440 px, keyboard interaction, and navigation during an import. The native macOS window was checked at 380 × 420, with a .NET 6 fixture and its logged exit code.

## Launcher 0.2.3

- Light, dark, and system themes applied to pages, inputs, and notifications. The app saved the theme choice locally and respected the OS reduced-motion setting for transitions.
- Chromium checks covered theme switching, persistence, the system theme, reduced motion, and widths from 320 to 1,440 px. The native window's theme toggle worked. Seven Rust tests passed and the signed macOS app was verified.

## Core 0.3.0

- The planner classified missing and incompatible dependencies, cycles, and blocked dependents. `scan --json` returned the plan and structured diagnostics. An independent reachability implementation checked order across 24 test graphs.
- The .NET bridge reported separate times for assembly loading and `Initialize()`. Tests covered a successful mod, a failing mod, skipped dependents, an independent mod continuing, a legacy bridge, and unmodded launch.
- With 1,600 synthetic manifests and 1,599 dependencies, median resolution improved from 0.90 to 0.58 ms. Package discovery was 42.66 and 45.53 ms, respectively. Ten alternating runs per variant followed warmup. These figures describe the planner.
- Eight desktop Rust tests passed. The native macOS launcher ran the .NET 6 fixture twice and atomically updated `logs/latest-startup.json`. The locally installed game was still unavailable for that test.

## Juniboot Control 0.4.0

- After Steam installed the game, Juniboot added its own in-game mod settings panel. The design used MonoGame's UI loop and profile-specific settings. [Generic Mod Config Menu](https://spacechase0.com/mods/stardew-valley/generic-mod-config-menu/)
- On the macOS Steam release, the title button and F8 opened the panel. An isolated session verified a toggle, an integer, and using the saved value after a restart. Moving the F8 hook from `Game1._update` to `Game1.Update` reduced hook work. Observed one-mod hook times after the change ranged from 0.93 to 1.96 seconds. [Harmony](https://github.com/pardeike/Harmony)
- Eight Rust tests and Clippy passed. The signed launcher detected Steam and successfully started the game with the panel in an isolated profile containing no mods.

## Juniboot Control 0.4.1

- The panel and title button adopted Stardew's frame and fonts, a pixel sprout emblem, status labels, and styled toggles. The panel height adapted to the row count.
- Visual checks in the macOS Steam release covered the title button, package list, settings, and empty profile. The isolated test also exercised mod selection, the toggle, integer adjustment, and closing the panel. Eight Rust tests passed.

## Juniboot 0.5.0

- `ModMenu` added text, buttons, toggles, and integer fields. It reused the F8 renderer. The Steam test opened Hello's registered window, opened another window through `TryShow`, changed values, and invoked a button callback.
- Stardew on macOS stored game content under `Contents/Resources/Content`. `Portraits/Abigail` was a 128 × 320 LZX-compressed XNB v5 texture. Rust parsed the header, validated the PNG size, and compiled a color texture with premultiplied alpha. [MonoGame XNB loading](https://github.com/MonoGame/MonoGame/blob/develop/MonoGame.Framework/Content/ContentManager.cs) · [Texture2D reader](https://github.com/MonoGame/MonoGame/blob/develop/MonoGame.Framework/Content/ContentReaders/Texture2DReader.cs)
- The compiled test resource and its index used 163,994 bytes. After the original PNG was moved and the mounted bundle file was deleted, Stardew still loaded the 128 × 320 texture with the expected color. A second request returned the same texture object. Incorrect dimensions failed preparation, and a second compilation hit the cache.
- Twelve Rust tests and Clippy passed. The signed launcher started an isolated profile with a texture-only package and mounted its compiled resource.

## Juniboot 0.6.0

- The local baker uses Stardew's bundled .NET runtime and rewrites the managed entry point in a staged game copy. The resulting assembly embeds Juniboot, its launch plan, and compatible mod entry DLLs. A package that requires `Assembly.Location` can use its copied entry file. Rust compiles replacements into native XNBs in the copy's `Content` directory. [Mono.Cecil](https://github.com/jbevain/cecil) · [AssemblyLoadContext](https://learn.microsoft.com/en-us/dotnet/fundamentals/runtime-libraries/system-runtime-loader-assemblyloadcontext)
- A copied macOS Steam game launched independently of Juniboot with the source packages temporarily moved and no startup-hook environment variable. A separate probe confirmed the embedded assembly's empty location and the disk-backed mod's private path. Stardew loaded the baked 128 × 320 portrait through its native content manager, and Juniboot Control opened at the title screen.
- The signed desktop launcher built and launched a profile with one DLL mod and one texture package in 11.40 seconds of bake time. The second launch reused the same build. Both mods initialized on each launch. The original managed game image and portrait retained the same SHA-256 digests before and after the test. Fourteen Rust tests and Clippy passed.

## Juniboot 0.6.1

- The launcher, Juniboot Control, dialog titles, and launcher reports use English. The catalog translates the previous built-in starter name and description on load while preserving the profile key and selection.
- Chromium checks at 380, 640, and 1,200 px covered navigation, appearance, search, launch status, and translated labels. The README contains screenshots of the home screen and modpack editor with a sample catalog, plus an in-game screenshot captured from Stardew on macOS. Fifteen Rust tests and Clippy passed.
- The signed macOS launcher found the Steam installation, displayed the converted My Farm profile, and built and started an isolated two-mod profile through the English Play button. The launch log showed the English profile and exit messages.

## Juniboot 0.6.2

- Juniboot renders an original pixel seed, planter, and sprout during Stardew's developer-logo slot. The opening lasts up to 2.7 seconds and displays a ConcernedApe credit. It uses point sampling and releases its textures and batch once the opening ends. The title menu retains its native transition and Escape handling. [MonoGame texture sampling](https://docs.monogame.net/articles/tutorials/building_2d_games/18_texture_sampling/index.html)
- The Steam macOS build displayed the seed, growing sprout, and final wordmark. A natural run reached the title buttons. A second run skipped the opening by clicking, which sent the logo timer to zero and reached the title buttons again.
- The CLI smoke test displayed the opening with the Juniboot runtime installed and no Control settings file. A vanilla launch reached Steam initialization without the Juniboot opening. Fifteen Rust tests and Clippy passed.

## Bundled SMAPI runtime

- Reviewed the SMAPI release, platform installer payloads, and launcher source for Steam Stardew Valley 1.6.15. Juniboot verifies the official SMAPI 4.5.2 archive and embeds the runtime for the target OS. It prepares a cached local game copy and starts SMAPI with the selected profile's package and save paths. [SMAPI release](https://github.com/Pathoschild/SMAPI/releases/tag/4.5.2) · [SMAPI startup](https://github.com/Pathoschild/SMAPI/blob/4.5.2/src/SMAPI/Program.cs)
- On Apple Silicon with Rosetta, Juniboot imported and launched an isolated profile with Console Commands 4.5.2, Content Patcher 2.9.1 built from source, a portrait content pack, and a C# probe. The probe read the replacement color from the loaded portrait on both runs. The second launch reused the game copy. The original installation still had no SMAPI executable, and its game DLL and portrait hashes matched their starting values. [Content Patcher source](https://github.com/Pathoschild/StardewMods/tree/f804f71/ContentPatcher)

## Nexus Mods import and Stardew Valley Expanded

- Added Nexus file downloads through the REST API and required-file imports for Collections revisions through GraphQL. Checked URL and collection rules in Rust and exercised the dialog with mocked Tauri IPC in Chromium at 380 and 1200 px. The real Nexus API returned HTTP 401 without a personal key, so authenticated downloads were outside this verification. [Nexus Mods API client documentation](https://github.com/Nexus-Mods/node-nexus-api) · [Nexus Mods GraphQL schema](https://graphql.nexusmods.com/)
- Built Stardew Valley Expanded 1.15.11 from FlashShifter's source and imported all three base packages from a 7z archive. The isolated Juniboot profile launched the bundled SMAPI with Content Patcher 2.9.1 and Farm Type Manager 1.26.1. Expanded's installation check passed. A game-side probe read the Blue Moon Vineyard map with nine layers and found Sophia in `Data/Characters`. The original game DLL and Town map hashes matched their starting values. [Stardew Valley Expanded source](https://github.com/FlashShifter/StardewValleyExpanded/tree/7481ed586043802876d047d09aeaa3a6b7834858) · [Farm Type Manager release](https://github.com/Esca-MMC/FarmTypeManager/releases/tag/1.26.1)

## Native save lifecycle

- Juniboot dispatches events from `Game1.Update`, `TitleMenu.createdNewCharacter`, the game's new-day hook, and `SaveGameMenu.update`. The save menu creates its iterator before advancing it on the next update, which gives mods a game-thread callback before the write begins. Completion events wait for the game's save transition to finish. [Juniboot lifecycle hooks](control/CompatibilityEvents.cs) · [Original game-loop API](https://github.com/Pathoschild/SMAPI/blob/4.5.2/src/SMAPI/Events/IGameLoopEvents.cs)
- Reopening a save originally stalled during the load job while the game thread waited on a managed lock. Juniboot runs Stardew's four named save-load jobs on the game thread so they can use the modded content manager and graphics without waiting on the same thread. [Juniboot lifecycle hooks](control/CompatibilityEvents.cs)
- The save helper uses Stardew's `CustomData` and the existing mod-data key format. The Steam 1.6.15 test on macOS verified game-loop timing, priority order, initial creation, writes and deletion on the second day, return to title, and persistence after a restart. The original-API test mod reported zero original loader or toolkit assemblies. At this stage, the full Expanded package reported 196 unsupported contracts. [Expanded verification status](docs/MIGRATION_STATUS.md)

## Save-load stages and earlier DLL checks

- Stardew 1.6.15 calls the game hooks `CreatedInitialLocations` and `SaveAddedLocations` before it finishes preparing locations. Its existing-save iterator yields 20 after parsing the file, 36 after applying basic info, 50 after restoring locations, and 100 when leaving the load screen. Juniboot exposes these transitions so mods can add locations and read save data before the world is ready. [Game load-stage API](https://github.com/Pathoschild/SMAPI/blob/4.5.2/src/SMAPI/Enums/LoadStage.cs) · [Juniboot events](control/CompatibilityEvents.cs)
- The live Steam test added a location, saved its data, and restored it after a restart. It checked the save path and sent a mixed-case mod command with a quoted argument through Stardew's `ChatBox`. Juniboot publishes mod commands to the game's command registry on the game thread. [Lifecycle smoke test](tests/game-lifecycle/smoke.py)
- Rust stages the required game runtime and DLLs first, then copies content after the managed bake succeeds. The median for rejecting the full Expanded package fell from 10.79 to 2.63 seconds in three runs of each build. The gate reported 167 unsupported contracts at this stage. [Rust staging](src/bake.rs) · [Expanded verification status](docs/MIGRATION_STATUS.md)

## Native warp, NPC, and display events

- Juniboot reads the local farmer's actual location after each eligible game update and observes NPC changes through Stardew's `NetCollection` notifications. Changes are queued by location and reported as snapshots. Adding and removing the same NPC before dispatch cancels the change. Observers detach when leaving the farm or discarding a screen. [World event implementation](control/CompatibilityWorldEvents.cs) · [Original warp event contract](https://github.com/Pathoschild/SMAPI/blob/4.5.2/src/SMAPI/Events/WarpedEventArgs.cs)
- The game calls `ModHooks.OnRendering` and `OnRendered` around each draw step. Juniboot uses the actual sprite batch and opens a temporary batch when Stardew has left it closed. The live test drew from the world and menu callbacks and checked the open and close event arguments. [Render hooks](control/CompatibilityRendering.cs)
- A disposable farm warped into Blue Moon Vineyard using the original nine-layer TMX and three original Expanded tilesheets. Registering the map alias during mod entry now works before graphics initialization. Shared vanilla tilesheets resolve under `Maps/` when they live there. The in-game map screenshot showed the player and the vineyard with resolved textures. The probe returned home and reopened the save. [Package asset loader](control/CompatibilityAssets.cs) · [Expanded verification status](docs/MIGRATION_STATUS.md)

## Expanded through Juniboot

- The baker resolved the 128 outstanding contracts across Expanded, Content Patcher, and Farm Type Manager. Juniboot uses its own game services, loads declared dependencies into the relevant mod contexts, and starts compatible mods after Stardew initializes its audio and content. [Managed startup](bridge/StartupHook.cs)
- Content Patcher can apply texture and map edits, read compiled XNB assets from packages, and refresh Stardew's data tables after invalidation. The game's asset existence checks recognize Content Patcher's custom monster sprites, which Farm Type Manager validates before spawning. [Content manager](control/CompatibilityAssets.cs)
- Rust prepared all 139 TMX maps and 1,163 PNGs in the tested Expanded packages during the local bake. The running game loaded Sophia and 128 custom locations, visited Blue Moon Vineyard, saved, and advanced to the second day. An in-game probe counted zero upstream SMAPI and toolkit assemblies. [Expanded verification](docs/MIGRATION_STATUS.md)

## Runtime profiling and development

- The F8 tools display frame intervals, managed allocation and GC counts, per-mod timings, asset operations, tile properties, and Harmony patch ownership. A Steam-game probe opened the developer panel, verified a native `ModAssets` provider and edit, and confirmed both in the exported capture.
- The Rust development command preflights package resources and prepares PNG and TMX updates. A game probe rejected malformed JSON and reloaded a BOM-prefixed JSON file, PNG, and TMX through existing cached aliases. The five original Expanded packages passed the no-window resource check. The save lifecycle and Expanded smoke tests both passed creation and reload. [Developer tools guide](docs/development.md)
- On the macOS Steam build, two runs per mode used the same cloned Expanded save and 1,710 × 1,112 viewport. Juniboot and bundled SMAPI reached the title in median times of 13.67 and 27.39 seconds and opened the save in 6.31 and 15.97 seconds. Median p95 frame intervals across the three stops ranged from 18.36 to 19.16 ms for Juniboot and 27.14 to 32.48 ms for SMAPI. Individual runs varied. The experimental schedule queue preserved the tested paths and remained opt-in. [Benchmark procedure](docs/development.md#compare-juniboot-and-smapi)

## Nexus Mods catalog

- The Stardew Valley catalog uses the public Nexus search API and navigates with server cursors. A live test found Stardew Valley Expanded and fetched the next results page. [Nexus Mods API schema](https://github.com/Nexus-Mods/Vortex/blob/master/packages/nexus-api-v3/schema/openapi.yaml)
- Chromium checks at 1,200 and 380 px exercised search, sorting, session key validation, file selection, import, saving the original file, and the approval handoff with mocked account and download responses. Rust tests checked matching a manager link to a selected file and rejecting a truncated download.

## Nexus Mods updates

- Juniboot remembers the Nexus file for new downloads and recognizes manifest update keys in existing packages. The live public API detected a simulated old version of Expanded without an account. Local checks verified main file selection, following an optional file's update chain, keeping the previous version and other profiles, and carrying a SMAPI profile's configuration forward.
- Chromium exercised the Russian download prompts, automatic selection of the recommended main file, and updating the chosen modpack through a simulated browser approval. [Nexus Mods instructions](README.md#browse-and-download-from-nexus-mods)

## Direct Nexus API downloads

- A direct denial from the legacy API now checks the official v3 download-link endpoint for the verified file. HTTP fixtures covered a publisher-enabled direct download, a required approval, a quarantined file, and rate limiting. Browser approval sits behind a separate action in the download dialog. [Nexus Mods API schema](https://github.com/Nexus-Mods/Vortex/blob/master/packages/nexus-api-v3/schema/openapi.yaml)

## Valley Frontier

- The desktop launcher imported an isolated Juniboot profile and loaded all 18 packages. The Rust baker prepared 162 TMX maps and 1,219 textures. TMX conversion now preserves unequal animation durations and applies aligned TileData rectangles. Compatible mods honor available optional dependencies when their load order permits it. The importer accepts nested manifest fields with trailing commas.
- On the macOS Steam release, the probe verified fish, quests, mail, 131 custom locations, and the absence of upstream loader assemblies. It visited Blue Moon Vineyard, Grampleton Fields, and the Witch's Swamp, saved on day two, and reopened the same farm in a second process. That run reached Distant Lands' introductory scene. [Package versions and smoke test](docs/development.md#smoke-test-valley-frontier)

## Native showcase mods

The reference game is Steam Stardew Valley 1.6.15 on macOS, with its x64 apphost running on Apple Silicon. The Rust packages target the existing Juniboot ABI. Their mod code owns preferences and presentation. The game host supplies native clock policy, reads Stardew's own perfection counters, and draws cached HUD meters at the game's HUD stage. Verify with a disposable XDG save and local game copy. The clock implementation uses the game's own day rollover and save path so game systems can still advance. The mods ship no Stardew binaries, code, or art.

## Outdoor seams and high refresh

- Seamless Valley defines each join in tile coordinates in Rust. The control runtime uses the existing walking exit and completes the location change in the same tick, rebases the camera, and draws the adjoining xTile layers. Stardew still owns each location's saved state. [Rust routes](examples/SeamlessValley/src/lib.rs) · [Host seams](control/SeamlessWorld.cs)
- Valley 120 renders at the shorter interval and passes the original timestep to every other MonoGame update. Stardew reapplies saved VSync on resize, so the mod overrides the presentation interval at graphics preparation and leaves the saved preference available for restoration. [Host timing](control/HighRefresh.cs)
- Seamless Valley 0.2.0 composes a cached ground texture at the source art's pixel scale. A shared, bidirectional outline follows breaks in the scenery. Tiles belonging to one canopy travel together, and matching local game tiles can complete a canopy cropped by its original map boundary. A clipped preview batch draws the neighboring scenery while preserving the player's map state. [Terrain composition](control/SeamTerrain.cs)
- Seamless Valley 0.3.0 uses a single bounded camera target for a connected outdoor location. Both ends of the Bus Stop can be drawn together. The terrain compositor extends the actual edge texels into a wider overlap, filters reflected water on dry land, and feathers painted scenery that ends where the base maps do. [Camera and viewport composition](control/SeamlessWorld.cs) · [Terrain composition](control/SeamTerrain.cs)

## Launcher farm portrait

The Stardew Valley 1.6 save-selection portrait uses the front-facing crop of a farmer base sprite with the saved skin and eye palette and a tinted hairstyle layer. The launcher reads the local XNB textures and the hairstyle lookup table on demand and keeps the rendered face in memory. The portrait uses the farmer from the save with the highest lifetime earnings. [Farmer sprite layers](https://stardewvalleywiki.com/Modding:Farmer_sprite) · [HairData format](https://stardewvalleywiki.com/Modding:Migrate_to_Stardew_Valley_1.5#Custom_hairstyles)
