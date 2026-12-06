# Juniboot

Juniboot is a desktop launcher and experimental mod loader for Stardew Valley 1.6. Install mods and modpacks, then use launch profiles to choose what each playthrough loads. Start with an installed copy of Stardew Valley.

![Juniboot Home in the light theme with the My Farm launch profile selected](docs/screenshots/launcher-home.png)

## Play with mods

1. Sign in with Discord, Twitch, or Google from the animated startup screen. Select **Remember this account on this device** to stay signed in across launches. **Settings → Account** shows your active session and optional Steam library checks.
2. To install a group of mods together, open **Mods → Modpacks**. Download a Nexus collection by link or import a modpack archive. Juniboot selects the launch profile created for the pack and enables the included mods.
3. To assemble your own setup, add packages through **Mods → Library** or **Mods → Browse mods**. In **Profiles → New profile**, choose a loader, enable the mods you want, and click **Save profile**. On macOS and Linux, **Separate saves** gives the profile its own save directory.
4. On **Home**, choose the setup under **Launch profile** and click **Play**. If Juniboot can't find the game in Steam, select its installation folder in **Settings → Stardew Valley**. The first Juniboot launch prepares the local build. Open **Log** to follow progress or diagnose a launch failure.

![Launch profile editor in the dark theme with two mods and Separate saves enabled](docs/screenshots/modpack-editor.png)

The launcher screenshots show a sample catalog. In **Settings**, choose the theme and motion level, set the opening page, and control startup animation and support reminders. **Mods & profiles** has the automatic Nexus update switch and defaults for new profiles. Use **Data & support** to open logs or save a support request with a copyable ID.

## Launch modes

| Mode | What the launcher starts | Packages |
| --- | --- | --- |
| **Juniboot** | A local Stardew build prepared for the selected profile | Native Rust mods, Juniboot DLL mods, and texture packages |
| **Juniboot compatibility (experimental)** | A local Stardew build with Juniboot's compatibility services | Juniboot packages and original mods that use supported contracts |
| **SMAPI (bundled)** | A local game copy using the SMAPI runtime bundled with Juniboot | SMAPI DLL mods and content packs |
| **Vanilla** | Your original Stardew installation | Base game |

Existing **SMAPI (bundled)** profiles use the included SMAPI 4.5.2 runtime. Import and enable any dependencies, such as Content Patcher, in the same profile. Export a **modpack ZIP** to share package files and profile selection. [SMAPI release](https://github.com/Pathoschild/SMAPI/releases/tag/4.5.2)

**Juniboot compatibility (experimental)** reads original `manifest.json` files and checks the compiled mods against the API implemented by Juniboot. Check **Log** for unsupported contracts reported during the build. Stardew Valley Expanded 1.15.11, Content Patcher 2.9.1, and Farm Type Manager 1.26.1 run in this mode on Steam Stardew Valley 1.6.15. [Build guide](docs/builds.md#launch-a-juniboot-compatibility-profile)

## Browse and download from Nexus Mods

Open **Mods → Browse mods** to browse the public Stardew Valley catalog from Nexus Mods. Search by mod name, choose a sort order, and page through the results. Open **Files** to choose a main, optional, or older file. **Download and add** adds a compatible ZIP or 7z package to the library. **Save file** keeps the original download in a folder you choose.

**Download** picks the newest stable main file when Nexus supplies comparable versions. In **Mods**, Juniboot checks linked packages when the launcher starts and periodically while it is open. **Check for updates** refreshes the check on demand. A linked package comes from a Juniboot Nexus download or declares a single `Nexus:<id>` update key in its manifest. The public catalog can flag a newer mod release before you connect. Connecting lets Juniboot check for a suitable file for your installed variant.

Select **Update** and confirm the update. Juniboot switches the selected launch profile if it uses that version. It keeps older versions and other profiles available. For a newly staged SMAPI version, Juniboot carries over the previous `config.json` for that profile. Restart Stardew to load the updated version.

Connect with a personal key from your [Nexus Mods API settings](https://www.nexusmods.com/users/myaccount?tab=api) to list files and download inside Juniboot. The connection lasts until you disconnect or quit. If you start Juniboot with `JUNIBOOT_NEXUS_API_KEY` set, leave the key field blank when connecting.

- Juniboot requests a signed link through the official Nexus API. If the legacy endpoint declines direct access, Juniboot checks the newer endpoint for author-enabled direct downloads. Premium accounts and eligible files can download within the launcher. If Nexus requires approval, expand **Approve download on Nexus** and choose **Mod Manager Download**. The macOS app accepts Stardew Valley `nxm://` links when Juniboot is the browser's handler. [Nexus Mods API schema](https://github.com/Nexus-Mods/Vortex/blob/master/packages/nexus-api-v3/schema/openapi.yaml)
- **Mods → Modpacks → Download collection** installs the required Nexus-hosted files from a collection revision together. Automatic collection downloads require Premium. Add optional files and apply Vortex-specific settings manually. Collections with required external files or bundled assets report that requirement before importing. **Import from link** under **Browse mods** accepts mod pages, file URLs, manager links, and collection links.
- Juniboot imports ZIP and 7z packages. Add any dependencies of standalone mods to the same profile.

## Local game builds

A Juniboot profile produces a playable copy of your installed game. The baker writes texture replacements as XNB files in the copy's `Content` folder. The generated `Stardew Valley.dll` embeds the Juniboot runtime, startup plan, and compatible mod entry DLLs. Juniboot reuses that copy while the game files, selected packages, and loader build match.

Juniboot profiles show a short pixel-art opening with a seed and sprout. Click or press **Esc** to skip it.

To find a build, select **Settings → Data & support → Open data folder**, then look under `profiles/<id>/builds/`. You can open the generated game on its own. Launcher-managed sessions apply your profile's settings and save isolation when available. Builds contain files from your installed game and are intended for local use. [Build and launch guide](docs/builds.md)

## In-game controls

Choose **Juniboot Control** on Stardew's title screen or press **F8**. On the farm, open the panel with F8 when other menus are closed. The panel shows mod status and settings for the current launch. The launcher stores these settings per profile. Mods can register their own windows with the same game-themed controls. [Mod author guide](docs/modding.md)

![Juniboot Control inside Stardew Valley, showing the Hello mod's options and custom window](docs/screenshots/in-game-control.png)

## Build a native Rust mod

Open **Mod Studio → New Rust mod** and choose a working template. Edit Rust in the Studio or open the Cargo project in your editor. **Check** shows Cargo diagnostics. **Build & play** builds and runs your mod with a separate development save on macOS and Linux. **Export ZIP** creates a package you can share and import into a Juniboot modpack.

Juniboot loads the compiled Rust library in the Stardew process without a SMAPI runtime. The Rust SDK includes lifecycle and input events, player snapshots, HUD and drawing, chat commands, F8 settings, data, translations, content packs, maps and textures, and mod messages. Choose **Farm Ledger** for a working mod that combines warps, localized messages, and save data. [Step-by-step guide](docs/rust-mods-guide.md) · [Rust SDK reference](docs/rust-mods.md) · [SMAPI migration map](docs/rust-migration.md)

## Native Rust showcase mods

**Round the Clock** extends the single-player clock through dawn and runs Stardew's normal day rollover without a forced bedtime. **Perfection Meter** shows the game's real progress, including waivers, on the HUD. Build the examples or import the ZIPs from `dist/`. [Install and build guide](docs/native-showcase.md)

**Seamless Valley** joins selected outdoor routes with blended ground and a continuous camera. Nearby water, characters, and objects appear on both sides before the farmer crosses. **Valley 120** renders up to 120 FPS with a 60 Hz simulation. [Install and build guide](docs/seamless-valley-and-120.md)

## Try the managed Hello example

Build the included Hello example with a .NET SDK that can target `net6.0`.

```sh
dotnet build examples/Hello/Hello.csproj -c Release
```

In the launcher, import `examples/Hello/bin/Release/net6.0` using **Mods → Folder**. Enable **Hello** in a Juniboot modpack and start the game. Open **F8 → Hello** to see a persistent toggle, a number field, and the custom **Hello workshop** window. The launch log also records Hello's startup message. [Example source](examples/Hello/Entry.cs)

## Build the launcher from source

Install Rust, a .NET SDK that can target `net6.0`, and Tauri's OS prerequisites. On the first build, `curl` downloads pinned Stardew 1.6.15 reference assemblies. Set `JUNIBOOT_GAME_DIR` to use an installed game's assemblies during compilation. [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) · [Stardew reference assemblies](https://github.com/StardewModders/mod-reference-assemblies)

Desktop builds also download and verify the official SMAPI installer ZIP, then embed the platform runtime. Set `JUNIBOOT_SMAPI_ARCHIVE` to a local copy of that ZIP to supply it offline. The packaged launcher includes attribution and licenses. [Bundled SMAPI runtime](smapi/NOTICE.txt)

Set `JUNIBOOT_AUTH_URL` to the Juniboot service's HTTPS base URL before building a launcher that uses account sign-in.

```sh
cargo run --release --features desktop,custom-protocol
```

For a local guest preview, leave `JUNIBOOT_AUTH_URL` unset and run `cargo run --release --features account-preview,custom-protocol`.

To package the macOS launcher, run the following command:

```sh
npm exec --yes --package @tauri-apps/cli@2 -- tauri build --bundles app
```

The packaged launcher includes the baker. It uses Stardew's bundled .NET runtime when preparing a game build.

## Tests and verification

The live game checks below covered single-player Steam Stardew Valley **1.6.15, build 24356** on macOS Apple Silicon, with the x64 game process running through Rosetta. The SMAPI reference loader was **4.5.2**. [Test environment and history](MODLOG.md) · [Compatibility reference versions](docs/MIGRATION_STATUS.md#reference-versions)

### Automated checks

Run these commands from the repository root. The core suite passed **14 tests**. The desktop suite passed **32 tests** and skips the two public Nexus API checks by default. Rust formatting and Clippy also passed.

```sh
cargo test --locked
cargo test --locked --features desktop,custom-protocol
cargo fmt -- --check
cargo clippy --locked --features desktop,custom-protocol -- -D warnings

# Public Nexus API checks with network access
cargo test --locked --features desktop,custom-protocol -- --ignored
```

| Area | Verified cases |
| --- | --- |
| CLI planning | Dependency order and minimum versions, missing dependencies and downstream failures, cycles and self-dependencies, structured scan diagnostics, duplicate IDs, legacy packages, invalid entry paths, texture-only packages, original code and content packs, and ordering installed optional dependencies without introducing cycles. [CLI tests](tests/scan.rs) |
| Native Rust Mod Studio | Checks the library architecture, scans a generated package, verifies the ZIP content, and prevents an external edit from being overwritten by a stale revision. [Studio tests](src/studio.rs) |
| Game bake and assets | Package changes invalidate the build fingerprint, output symlinks are checked against the original installation, XNB dimensions and premultiplied alpha are preserved, and the texture cache tracks both the replacement and original asset. [Baker tests](src/bake.rs) · [Texture tests](src/assets.rs) |
| TMX compiler | Unscaled layer sizes, row-local empty tile runs, bounds on decompressed layer data, unequal animation durations, and aligned TileData rectangles with overlap and empty cells. [TMX tests](src/tiled.rs) |
| Steam discovery and catalog | Standard Steam library without metadata, alternate library by app ID with a nested macOS bundle, and starter-profile translation with the profile identity and selection preserved. [Discovery tests](src/desktop/game.rs) · [Catalog tests](src/desktop/catalog.rs) |
| Packages and profiles | ZIP round trip and version reuse, original manifests with comments and trailing commas including nested fields, archive paths outside the extraction directory, staging a texture-only package, configuration retention when disabling a package, and updating only the selected profile with its configuration carried forward. [Package tests](src/desktop/packages.rs) |
| Bundled SMAPI | Prepares the pinned runtime in a separate game copy and reuses the prepared copy. [Runtime test](src/desktop/smapi.rs) |
| Nexus URLs and collections | Official mod-page, file, manager, and collection links, game and CDN-host validation, manager approval tied to the selected mod and file, version pins, and collection rules for required Nexus, external, and bundled files. [Nexus tests](src/desktop/nexus.rs) |
| Nexus downloads | Legacy direct links, v3 publisher-enabled links, browser approval, quarantined files, rate limiting, streamed byte counts and progress, and truncated or size-mismatched responses. [HTTP fixture tests](src/desktop/nexus.rs) |
| Nexus catalog and updates | Cursor and filters kept on the same query, newest stable main file selection, and following the installed file variant. The live public checks found Expanded, opened the next catalog page, and detected a simulated older installed version without account credentials. [Catalog tests](src/desktop/nexus/browse.rs) · [Update tests](src/desktop/nexus/updates.rs) |

Earlier snapshots recorded 5 passing Rust checks for launcher 0.2.0, 7 through 0.2.3, 8 from Core 0.3.0 through Control 0.4.1, 12 for 0.5.0, 14 for 0.6.0, 15 for 0.6.1 and 0.6.2, and 28 at the direct Nexus API milestone. Counts refer to their respective snapshots and test commands. [Verification history](MODLOG.md)

### Live game smoke tests

Round the Clock and Perfection Meter ran together through Juniboot on macOS with Stardew 1.6.15. The farmer stayed active at 04:00 and reached day two in town with the same position, health, and stamina. The farm reopened on day two, and the HUD matched Stardew's 7.0% score with seven waivers. The smoke test checked that upstream SMAPI and toolkit assemblies were absent. [Showcase verification](docs/native-showcase.md#in-game-verification)

Seamless Valley and Valley 120 ran together on the same game version on an Apple M4 Mac. A gameplay sample measured 120 draws and 60 simulation updates per second. Eleven directed outdoor crossings completed in the walking tick with the same camera position across the join. The farmhouse retained its regular fade, and switching off high refresh restored the standard frame step and VSync. [Seamless Valley and Valley 120](docs/seamless-valley-and-120.md)

The Farm Notes tutorial was checked on macOS with Intel Stardew 1.6.15. Both complete listings compiled, the release package passed the scanner with its language files, and the tutorial mod recorded two visits to town in a disposable farm. The saved count was present after reopening the farm. [Farm Notes tutorial](docs/rust-mods-guide.md)

The ABI 2 native smoke test creates and reopens an isolated Stardew 1.6.15 farm. It checks read/write configuration, translations, an owned content pack, compiled PNG and TMX assets, mail edits, a typed object record, deferred messaging, a world overlay, input state, a warp, and save data. Farm Ledger records two distinct days and keeps the count on reload. The process checks for upstream SMAPI and toolkit assemblies. [Native smoke test](tests/game-rust/smoke.py)

The native Rust templates built for Intel Stardew on Apple Silicon. In an isolated Stardew 1.6.15 farm, the command template gave seven Wood using the saved setting, the morning template ran on days one and two, and a Rust callback stored UTF-8 data that another launch read back. The game used Juniboot with no SMAPI assemblies loaded. [Rust mod author guide](docs/rust-mods.md)

Build the desktop-enabled CLI. Set `GAME` to the directory containing `Stardew Valley.dll` and `SMAPI_REFERENCE_DLL` to the original API DLL from a local SMAPI installation. The compiler uses the reference DLL and the interfaces in its sibling `smapi-internal/` directory. The Juniboot smoke tests run the probes in isolated profiles through Juniboot's compatibility runtime. Set `EXPANDED_MODS` and `FRONTIER_MODS` to directories containing the respective package sets. [Build guide](docs/builds.md#launch-a-juniboot-compatibility-profile) · [Valley Frontier package versions](docs/development.md#smoke-test-valley-frontier)

```sh
cargo build --locked --release --features desktop,custom-protocol

python3 tests/game-lifecycle/smoke.py --juniboot target/release/juniboot \
  --game "$GAME" --api "$SMAPI_REFERENCE_DLL"
python3 tests/game-lifecycle/dev.py --juniboot target/release/juniboot \
  --game "$GAME" --api "$SMAPI_REFERENCE_DLL"
python3 tests/game-expanded/smoke.py --juniboot target/release/juniboot \
  --game "$GAME" --api "$SMAPI_REFERENCE_DLL" --mods "$EXPANDED_MODS"
python3 tests/game-expanded/smoke.py --frontier --juniboot target/release/juniboot \
  --game "$GAME" --api "$SMAPI_REFERENCE_DLL" --mods "$FRONTIER_MODS"
```

| Test | Verified in game |
| --- | --- |
| Save lifecycle | Creates a farm, observes startup ticks, load stages, clock, day, save, and return-to-title events, verifies handler priorities, and reopens the same farm after a restart. Checks the active save path, host and screen context, a value updated from 17 to 42, deletion of another value, and a read and write at `SaveParsed`. [Lifecycle probe](tests/game-lifecycle/ModEntry.cs) |
| World, NPCs, and rendering | Adds a location before world restore, verifies persisted location data, and exercises player warp endpoints, Abigail's addition and removal, world and menu draws, and menu open and close events. The game chat dispatched a mixed-case command with a quoted argument and the registry rejected a duplicate registration. A separate run rendered the original Blue Moon Vineyard with its tilesheets. [World probe](tests/game-lifecycle/WorldProbe.cs) · [Live compatibility checks](docs/MIGRATION_STATUS.md#native-verification) |
| Developer workflow and profiling | Starts Hello, opens F8 Developer tools, registers a native asset provider and editor, rejects malformed JSON during preflight and reload, and hot-reloads BOM-prefixed JSON, PNG and TMX through existing aliases. The profiler export identifies the loading and editing mods and records development reloads. [Developer smoke test](tests/game-lifecycle/dev.py) |
| Stardew Valley Expanded | Loads all five packages, including Expanded 1.15.11, Content Patcher 2.9.1, and Farm Type Manager 1.26.1. Verifies Sophia, 128 custom locations, Blue Moon Vineyard's nine layers and eleven tilesheets, Farm Type Manager spawns, and the 64 × 144 Swamp Flower Crab sprite. The probe saves on day two, reopens the farm, and renders the vineyard again. [Expanded probe](tests/game-expanded/ModEntry.cs) |
| Valley Frontier | The signed launcher imported and loaded all 18 packages in a profile with separate saves. The probe verified 131 custom locations, Immersive Farm 2's minecart cave and world map, Aquatic Sea Fish data, a cross-mod Sophia quest, four NPC quest packs, and mail. It visited Blue Moon Vineyard, the 194 × 156 Grampleton Fields, and the 40 × 57 Witch's Swamp, checking its animation and tile properties. It saved and reloaded the farm on day two and reached Distant Lands' introductory scene with the test farmer's Magic Ink flag set. [Frontier probe](tests/game-expanded/Frontier.cs) · [Verification history](MODLOG.md#valley-frontier) |

The lifecycle, Expanded, and Valley Frontier probes reported zero upstream SMAPI and toolkit assemblies in Juniboot. The checked standalone compatibility builds also contained zero upstream loader or toolkit files. Expanded's source-build fixture includes the original `assets/ja-legacy.txt` read during save loading. [Compatibility verification](docs/MIGRATION_STATUS.md#native-verification)

### Desktop, packaging, and earlier game checks

| Area | Recorded verification |
| --- | --- |
| Startup hook and launcher fixtures | A disposable x64 .NET apphost under Rosetta ran Hello and an independent mod before `Main`, reported a failing mod, and skipped its dependent. The checks covered a shared host type across load contexts, legacy acknowledgement, vanilla exit-code forwarding, Unicode and spaced arguments, isolated XDG paths, and environment cleanup. The signed launcher toggled Hello across launches and atomically updated `latest-startup.json`. [Initial runtime](MODLOG.md#initial-runtime) · [Core 0.3.0](MODLOG.md#core-030) |
| Desktop UI | Chromium covered navigation, search, modpack editing, unmodded launch, the live log, keyboard use, responsive layouts from 320 to 1,440 px, background imports, theme persistence, system theme, and reduced motion. The signed macOS window was also checked at 380 × 420 with a fixture and its logged exit code. The English UI was checked at 380, 640, and 1,200 px and through **Play** with an isolated two-mod profile. [Launcher 0.2.2](MODLOG.md#launcher-022) · [Launcher 0.2.3](MODLOG.md#launcher-023) · [Juniboot 0.6.1](MODLOG.md#juniboot-061) |
| Juniboot Control and Hello | The title button and F8 worked in the Steam game. The checks covered mod selection, an empty profile, closing the panel, persistent toggle and integer settings, the Hello custom window, `TryShow`, and button callbacks. [Control 0.4.0](MODLOG.md#juniboot-control-040) · [Control 0.4.1](MODLOG.md#juniboot-control-041) · [Juniboot 0.5.0](MODLOG.md#juniboot-050) |
| Opening and vanilla mode | A natural run displayed the seed, sprout, and wordmark and reached the title buttons. A click skipped the opening and reached the same buttons. CLI launch displayed the opening with the runtime alone. Vanilla launch reached Steam initialization through Stardew's original entry point. [Juniboot 0.6.2](MODLOG.md#juniboot-062) |
| Standalone bake and native textures | A copied game launched directly with its source packages moved and the startup-hook variable unset. A probe verified assembly locations for embedded and disk-backed packages. Stardew loaded a baked 128 × 320 portrait after the source PNG and mounted bundle were removed. The test checked LZX XNB reading, the expected color, texture reuse, wrong-size rejection, and a texture cache hit. The original game DLL and portrait retained their hashes through a two-mod bake and repeat launch. [Juniboot 0.5.0](MODLOG.md#juniboot-050) · [Juniboot 0.6.0](MODLOG.md#juniboot-060) |
| Bundled SMAPI reference launches | An isolated macOS profile loaded Console Commands, Content Patcher, a portrait pack, and a C# probe. The game read the replacement color twice and reused its copy. A second profile imported Expanded's three packages from 7z, passed the installation check, loaded Sophia, and read Blue Moon Vineyard's nine layers. Hash checks covered the Steam game DLL, portrait, and Town map. [Bundled SMAPI run](MODLOG.md#bundled-smapi-runtime) · [Expanded reference run](MODLOG.md#nexus-mods-import-and-stardew-valley-expanded) |
| Original-API DLLs and assets | The game loaded a nested test DLL and its owned pack alongside Hello. Checks covered case-insensitive JSON paths, rejection of parent-directory paths, configuration seeding and reuse, manifest metadata, versions, nested and generic mod APIs, cached API identity, private-member reflection, JSON and global-data persistence, and removal of a packaged default. Asset checks covered alias registration, prioritized edits, cache invalidation, map geometry and `TouchAction`, and flip and rotation via graphics-device pixel readback. The original game and mod DLL hashes matched. The signed-launcher fixture used dummy SDL and OpenAL audio after two normal-audio starts stalled. [Native compatibility checks](docs/MIGRATION_STATUS.md#native-verification) |
| Nexus browser UI | Mocked Tauri IPC in Chromium exercised catalog navigation, search, sort, cursor paging, key validation, file versions, original archive save, import, latest-file selection, guest update notices, selected-profile updates, download approval prompts, incoming `nxm://`, and the dark layout at 380 px. Catalog and file screens were also checked at 1,200 px. Authenticated flows used fixtures. Live checks covered the public catalog, and an unauthenticated REST request returned HTTP 401. [Initial Nexus verification](MODLOG.md#nexus-mods-import-and-stardew-valley-expanded) · [Catalog](MODLOG.md#nexus-mods-catalog) · [Updates](MODLOG.md#nexus-mods-updates) · [Direct downloads](MODLOG.md#direct-nexus-api-downloads) |

### Compatibility and diagnostics

- The Expanded DLL audit counted SMAPI-scoped type and member references of **47 and 102** in Expanded, **73 and 183** in Content Patcher, and **40 and 72** in Farm Type Manager. The tested compatibility gate went from 196 unsupported contracts to 167, then to a final backlog of 128 and zero for those three pinned DLLs. Reference counts can overlap across DLLs. Other packages are evaluated by the same gate. [Audit inventory](docs/MIGRATION_STATUS.md#compatibility-inventory) · [Milestones](MODLOG.md#native-save-lifecycle)
- A Valley Frontier candidate preflight reported 26 unsupported contracts for UI Info Suite 2 2.3.7, 30 for Automate 2.6.1, 7 for Chests Anywhere 1.30.1, and 17 for Lookup Anything 1.55.0 in the tested build. Distant Lands 2.2.3 passed in the final pack. The inspected 2.2.9 and 2.3.0 manifests required SpaceCore. Candidate output is in the local `local-builds/valley-frontier/candidate-bake.log`.
- An independent implementation checked dependency ordering across 24 graphs. During the map audit, an initial reader passed 106 of 139 files, and an intermediate tBIN comparison matched 116. The final comparison loaded and matched all 139 Expanded maps through the stock TMX reader and Stardew's xTile reader for Juniboot's tBINs. It checked layer dimensions and visibility, tile placement, tilesheet sources, animation frames, rotation, and flips. [Planner verification](MODLOG.md#core-030) · [Map parity](docs/MIGRATION_STATUS.md#native-verification)
- Use **Log → Open folder** to inspect `latest.log` and `latest-startup.json`. The latter records dependency order, mod results, and assembly and initialization timings. `juniboot scan --json --compatible-mods --mods-dir ./Mods` reports the package plan and diagnostics. `juniboot dev --game-dir "$GAME" --mods-dir ./Mods --workspace /tmp/juniboot-check --check` preflights manifests and resources. Both modpack sets passed preflight. [Troubleshooting and diagnostics](docs/troubleshooting.md) · [Developer workflow](docs/development.md#validate-and-reload-package-resources)

## Performance comparisons

The completed gameplay comparisons used a cloned save for each run, the same packages within each comparison, and a **1,710 × 1,112** viewport on the reference Mac. Each stop contributed 120 frame intervals. The Expanded release and Valley Frontier runs added a 120-draw warmup after opening the save. The tables report the median across the listed runs. Title-screen timing starts at the game process, after build preparation. Save load runs from selecting the save until the player can act. A location transition ends at the first world draw in the destination. Smaller frame intervals indicate faster frames. [Benchmark procedure](docs/development.md#compare-juniboot-and-smapi) · [Benchmark code](tests/game-expanded/benchmark.py)

### Startup and save loading

| Game profile and run series | Runs per loader | Title screen, Juniboot / SMAPI (s) | Save load, Juniboot / SMAPI (s) |
| --- | ---: | ---: | ---: |
| Expanded pilot | 1 | 14.18 / 24.49 | 5.83 / 9.16 |
| Expanded early A/B | 2 | 14.09 / 19.67 | 6.10 / 11.98 |
| Expanded release | 2 | 13.67 / 27.39 | 6.31 / 15.97 |
| Valley Frontier | 2 | 15.02 / 16.32 | 8.99 / 14.19 |

Valley Frontier's measured save load was **36.6% shorter** and its title-screen time **8.0% shorter** on Juniboot. In the early A/B series, SMAPI's farm transitions were **92.92 s** and **0.50 s**, so the median captures a large one-run stall.

### Frame intervals and transitions

| Run series | Location | Juniboot p50 / p95 / p99 (ms) | SMAPI p50 / p95 / p99 (ms) | Transition, Juniboot / SMAPI (ms) |
| --- | --- | ---: | ---: | ---: |
| Expanded release | Farm | 16.62 / 18.36 / 30.19 | 25.06 / 32.48 / 105.34 | 790.50 / 794.58 |
| Expanded release | Town | 16.66 / 19.16 / 20.19 | 25.01 / 28.51 / 32.95 | 686.37 / 706.51 |
| Expanded release | Blue Moon Vineyard | 16.66 / 18.80 / 29.64 | 24.97 / 27.14 / 31.59 | 653.34 / 646.29 |
| Valley Frontier | Farm | 29.23 / 54.99 / 83.52 | 33.45 / 37.42 / 64.20 | 832.07 / 833.61 |
| Valley Frontier | Town | 29.37 / 36.97 / 48.71 | 33.38 / 37.81 / 45.12 | 699.32 / 696.34 |
| Valley Frontier | Blue Moon Vineyard | 30.51 / 37.48 / 39.69 | 25.09 / 29.10 / 34.11 | 660.22 / 615.19 |
| Valley Frontier | Grampleton Fields | 29.47 / 38.62 / 65.10 | 19.38 / 42.50 / 83.04 | 707.61 / 717.27 |

In the Expanded release runs, Juniboot had lower median p95 intervals at all three stops. In Valley Frontier it had lower median p50 intervals on the farm and in town, while SMAPI led at the vineyard and Grampleton Fields. On the farm, SMAPI had the lower p95. Juniboot's two Valley Frontier town p50 readings were **16.65 ms** and **42.10 ms**, which shows the run-to-run variation.

<details>
<summary>Earlier Expanded frame results and runtime optimization variants</summary>

| Run series | Location | Juniboot p50 / p95 / p99 (ms) | SMAPI p50 / p95 / p99 (ms) | Transition, Juniboot / SMAPI (ms) |
| --- | --- | ---: | ---: | ---: |
| Expanded pilot | Farm | 16.66 / 17.86 / 21.21 | 16.61 / 17.60 / 21.84 | 263.71 / 5,506.74 |
| Expanded pilot | Town | 16.67 / 18.05 / 18.73 | 16.63 / 17.52 / 18.29 | 680.15 / 675.38 |
| Expanded pilot | Blue Moon Vineyard | 16.68 / 17.18 / 22.62 | 16.63 / 17.49 / 18.10 | 649.17 / 639.60 |
| Expanded early A/B | Farm | 16.64 / 18.04 / 20.05 | 16.65 / 17.66 / 24.89 | 296.32 / 46,708.39 |
| Expanded early A/B | Town | 16.64 / 19.45 / 21.45 | 16.67 / 18.15 / 20.71 | 702.83 / 680.68 |
| Expanded early A/B | Blue Moon Vineyard | 16.62 / 18.46 / 19.00 | 16.62 / 17.66 / 18.38 | 645.48 / 642.60 |

The two A/B series also exercised Juniboot with texture prefetch disabled and with the experimental NPC schedule queue enabled. The prefetch-off and queue-on rows use two measurements each. The queue is opt-in. The schedule probe ran four Town routes five times. Recorded path signatures matched across the compared Juniboot variants and SMAPI. Where reported, the routes had 55, 75, and 56 steps and one unresolved path.

| Expanded run series | Mode | Title screen (s) | Save load (s) | NPC schedule probe (ms) | Farm / Town / Vineyard p95 (ms) |
| --- | --- | ---: | ---: | ---: | ---: |
| Early A/B | Juniboot | 14.09 | 6.10 | 75.45 | 18.04 / 19.45 / 18.46 |
| Early A/B | SMAPI | 19.67 | 11.98 | 74.82 | 17.66 / 18.15 / 17.66 |
| Early A/B | Juniboot, prefetch off | 14.20 | 6.46 | 62.74 | 18.19 / 18.28 / 18.29 |
| Early A/B | Juniboot, schedule queue on | 10.93 | 5.84 | 74.43 | 18.40 / 18.03 / 18.61 |
| Release | Juniboot | 13.67 | 6.31 | 70.27 | 18.36 / 19.16 / 18.80 |
| Release | SMAPI | 27.39 | 15.97 | 63.97 | 32.48 / 28.51 / 27.14 |
| Release | Juniboot, prefetch off | 12.05 | 39.98 | 71.80 | 36.80 / 19.22 / 18.95 |
| Release | Juniboot, schedule queue on | 10.66 | 5.93 | 74.19 | 18.91 / 26.21 / 19.04 |

In the release A/B run, save loading with prefetch disabled took **61.56 s** and **18.39 s**. With the schedule queue enabled, the Town p95 rose from **19.16 ms** to **26.21 ms** and the schedule probe rose from **70.27 ms** to **74.19 ms**. The Valley Frontier schedule probe took **73.99 ms** on Juniboot and **70.15 ms** on SMAPI, with matching route signatures.

| Juniboot variant | Location | p50 / p95 / p99 (ms) | Transition (ms) | Allocated (MiB) | GC collections, gen 0 / 1 / 2 |
| --- | --- | ---: | ---: | ---: | ---: |
| Early A/B, prefetch off | Farm | 16.72 / 18.19 / 20.52 | 778.54 | 25.78 | — |
| Early A/B, prefetch off | Town | 16.62 / 18.28 / 19.04 | 691.51 | 7.46 | — |
| Early A/B, prefetch off | Blue Moon Vineyard | 16.65 / 18.29 / 19.26 | 641.86 | 5.61 | — |
| Early A/B, schedule queue on | Farm | 16.67 / 18.40 / 19.88 | 265.29 | 25.61 | — |
| Early A/B, schedule queue on | Town | 16.64 / 18.03 / 19.36 | 690.78 | 7.04 | — |
| Early A/B, schedule queue on | Blue Moon Vineyard | 16.75 / 18.61 / 19.71 | 643.32 | 5.61 | — |
| Release, prefetch off | Farm | 23.61 / 36.80 / 45.03 | 772.41 | 21.95 | 6.5 / 1.5 / 0 |
| Release, prefetch off | Town | 16.59 / 19.22 / 21.56 | 693.47 | 11.61 | 4.5 / 1.5 / 0 |
| Release, prefetch off | Blue Moon Vineyard | 16.66 / 18.95 / 21.13 | 654.94 | 6.55 | 3 / 2 / 0 |
| Release, schedule queue on | Farm | 16.66 / 18.91 / 30.40 | 777.29 | 19.02 | 7.5 / 1.5 / 0 |
| Release, schedule queue on | Town | 16.88 / 26.21 / 30.39 | 698.28 | 7.90 | 3 / 0 / 0 |
| Release, schedule queue on | Blue Moon Vineyard | 16.83 / 19.04 / 28.76 | 656.91 | 7.51 | 3 / 1 / 0 |

</details>

<details>
<summary>Managed allocations and garbage collections</summary>

These counters span each location transition and its sampled frames. Allocated MiB measures allocations during the interval. Peak resident memory requires a separate measurement.

| Run series | Location | Allocated MiB, Juniboot / SMAPI | Juniboot GC, gen 0 / 1 / 2 | SMAPI GC, gen 0 / 1 / 2 |
| --- | --- | ---: | ---: | ---: |
| Expanded pilot | Farm | 25.33 / 95.67 | — | — |
| Expanded pilot | Town | 7.87 / 29.58 | — | — |
| Expanded pilot | Blue Moon Vineyard | 5.82 / 26.75 | — | — |
| Expanded early A/B | Farm | 25.20 / 402.93 | — | — |
| Expanded early A/B | Town | 7.97 / 29.23 | — | — |
| Expanded early A/B | Blue Moon Vineyard | 5.61 / 26.76 | — | — |
| Expanded release | Farm | 19.03 / 63.94 | 7.5 / 1 / 0 | 18 / 1.5 / 0 |
| Expanded release | Town | 7.45 / 42.44 | 2.5 / 0.5 / 0 | 17.5 / 1 / 0 |
| Expanded release | Blue Moon Vineyard | 8.13 / 37.58 | 3.5 / 1 / 0 | 16 / 1 / 0 |
| Valley Frontier | Farm | 27.06 / 75.44 | 9 / 1.5 / 0 | 23.5 / 2 / 0.5 |
| Valley Frontier | Town | 21.02 / 56.67 | 6.5 / 1 / 0 | 22.5 / 1 / 0 |
| Valley Frontier | Blue Moon Vineyard | 13.40 / 37.07 | 5.5 / 1.5 / 0 | 16.5 / 1 / 0 |
| Valley Frontier | Grampleton Fields | 23.27 / 46.62 | 10.5 / 2 / 0 | 19 / 1 / 0 |

</details>

The benchmark script runs Farm, Town, and Blue Moon Vineyard. The Valley Frontier run added Grampleton Fields at tile (2, 111). Raw summaries from the reference Mac are at `local-builds/developer-verification/expanded-comparison.json`, `local-builds/developer-verification/expanded-runs.json`, and `local-builds/valley-frontier/performance-results/comparison.json`. The two earlier Expanded comparisons were retained in local temporary workspaces.

To reproduce the release comparison with the original three-stop route, set `EXPANDED_SAVE` to the directory of a single Expanded farm and use a fresh output directory. `--compare-optimizations` includes the two Juniboot variants.

```sh
python3 tests/game-expanded/benchmark.py \
  --juniboot target/release/juniboot --game "$GAME" --api "$SMAPI_REFERENCE_DLL" \
  --mods "$EXPANDED_MODS" --save "$EXPANDED_SAVE" --output /tmp/juniboot-comparison \
  --repeat 2 --compare-optimizations
```

An interrupted development attempt produced only the Juniboot side, with a **16.25 s** title-screen time and **6.24 s** save load. It stands as an individual run. Another attempt stopped at setup because its output directory already existed.

### Planner, loader, and bake measurements

| Check | Recorded result |
| --- | --- |
| Synthetic package scan | 1,000 manifests with 999 dependencies. Median discovery **24.37 ms**, resolution **0.62 ms** across ten runs after the first. The fixture used empty entry DLLs. [Initial runtime](MODLOG.md#initial-runtime) |
| Planner implementation comparison | 1,600 synthetic manifests with 1,599 dependencies and ten alternating runs per variant after warmup. Median dependency resolution changed from **0.90 to 0.58 ms** while discovery changed from **42.66 to 45.53 ms**. [Core 0.3.0](MODLOG.md#core-030) |
| Managed startup parsing | Median hook time **93.60 ms** with reflection-based JSON metadata and **62.37 ms** with source-generated metadata, including plan parsing and one mod initialization across twelve warm fixture runs per mode. [Initial runtime](MODLOG.md#initial-runtime) |
| In-game settings hook | One-mod startup hook timings after moving the F8 hook from `Game1._update` to `Game1.Update` were **0.93–1.96 s**. [Control 0.4.0](MODLOG.md#juniboot-control-040) |
| Standalone two-package build | One DLL mod and one replacement texture baked in **11.40 s**. The second launch reused the same game build and both mods initialized twice. The texture and index used **163,994 bytes**. [Native XNB test](MODLOG.md#juniboot-050) · [Bake test](MODLOG.md#juniboot-060) |
| Rejecting an incompatible Expanded build | Moving the managed check before game-content copy reduced the median from **10.79 to 2.63 s**, three runs per variant. The gate reported 167 unsupported contracts at that development stage. [Rejection test](MODLOG.md#save-load-stages-and-earlier-dll-checks) |
| Earlier Expanded bake | An earlier five-package build took **120.95 s**, with **18.15 s** compiling 139 maps and **87.02 s** preparing 1,163 textures. The next launch reused the whole build. [Expanded verification](MODLOG.md#expanded-through-juniboot) |
| In-memory map conversion | Rust read and converted 139 Expanded TMX maps to approximately **16.6 MB** of tBIN data in **147–207 ms**. Timing covered conversion in memory. [Map compiler audit](docs/MIGRATION_STATUS.md#native-verification) |
| Expanded rebuild with cached assets | A separate rebuild completed in **8.14 s**. All 139 maps hit the asset cache (**130.84 ms**) and all 1,163 textures hit it (**426.37 ms**). [Developer workflow](docs/development.md#validate-and-reload-package-resources) |
| Valley Frontier bake | The first desktop build took **23.90 s**, preparing 162 maps in **1.00 s** and 1,219 textures in **3.19 s**, with 106 cached textures. A separate clean asset preparation with the test probe took **10.40 s** total, **246.52 ms** for maps and **624.93 ms** for textures. These runs used different caches and environments. [Valley Frontier verification](MODLOG.md#valley-frontier) |

## Documentation

- [Step-by-step guide to Rust mods](docs/rust-mods-guide.md)
- [Rust SDK reference](docs/rust-mods.md) · [Porting from SMAPI](docs/rust-migration.md)
- [Builds, profile files, and CLI commands](docs/builds.md)
- [Package manifests, textures, and the window API](docs/modding.md)
- [Live reload, in-game profiling, and the Expanded benchmark](docs/development.md)
- [Logs, diagnostics, and performance verification](docs/troubleshooting.md)
- [Development plan](MODDING_PLAN.md) and [verification history](MODLOG.md)
