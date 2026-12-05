# Native Rust mods for Juniboot

The practical guide covers the full workflow from installing Rust to releasing a mod. [Practical guide to Rust mods](rust-mods-guide.md)

Write mod logic in Rust and compile it as a Cargo `cdylib`. Juniboot loads that library into Stardew Valley through its own game host. The game host translates SDK calls into Stardew's managed API. Mod authors ship a Rust library, a manifest, and their optional assets.

- [Quick start](#quick-start)
- [Project files and lifecycle](#project-files-and-lifecycle)
- [Gameplay, input, and UI](#gameplay-input-and-ui)
- [Data and translations](#data-and-translations)
- [Game content and content packs](#game-content-and-content-packs)
- [Integration and multiplayer](#integration-and-multiplayer)
- [Testing and distribution](#testing-and-distribution)
- [Migration from SMAPI](rust-migration.md)

## Quick start

1. Install Cargo and Rust with rustup. For Intel Stardew on Apple Silicon, run `rustup target add x86_64-apple-darwin` and install the Xcode command line tools. Other game targets require the corresponding Rust standard library, platform SDK, and linker.
2. Open **Mod Studio → New Rust mod**. Use a stable ID such as `author.farm-ledger`. Choose **Farm Ledger** for a complete example that tracks days, saves its state, reads translations, and responds to entering town.
3. Edit `src/lib.rs`. **Check** shows Cargo diagnostics. **Go to error** jumps to a reported source line. **Open folder** lets you use your own editor and ordinary Cargo dependencies.
4. Choose **Build & play** on macOS or Linux. This launches only the project with its own test saves, settings, and bake cache under `.juniboot/test`. Open **Game log**, enter a farm, try the command listed in the Studio quick reference, and open **F8** to inspect the mod and its settings.

The installed game determines the target architecture. Studio chooses it automatically until you select another. Set `JUNIBOOT_CARGO` before starting Juniboot to use a specific Cargo executable. [Complete Farm Ledger source](../examples/RustWorkshop/src/lib.rs)

### Create and build from a shell

```sh
juniboot studio new farm-notes --id author.farm-notes --name "Farm Notes" --template workshop
juniboot studio check farm-notes --game-dir "$GAME"
juniboot studio build farm-notes --game-dir "$GAME"
```

Set `GAME` to the directory containing `Stardew Valley.dll` or to the game bundle on macOS. Replace `--game-dir "$GAME"` with `--target x86_64-apple-darwin` to select a Rust target explicitly. `studio build` prints the installable package directory.

## Project files and lifecycle

| Path | Purpose |
| --- | --- |
| `src/lib.rs` | Rust mod entry and behavior |
| `Cargo.toml` | Mod version, dependencies, and `crate-type = ["cdylib"]` |
| `sdk/src/` | Vendored SDK, with Rustdoc on public APIs |
| `assets/` | Optional files packaged with the mod |
| `.juniboot-studio.json` | Package ID, display name, template, and SDK ABI |
| `.juniboot/packages/` | Installable release packages |
| `.juniboot/test/` | Private test saves, settings, logs, and local builds |

Implement `Mod`, provide a `Default` constructor, and invoke `export_mod!` once at the crate root. Keep persistent mod logic in the Rust struct. `Game<'_>` and borrowed event strings belong to one callback. Background Rust workers can compute with owned values. Apply changes to Stardew from a callback on its game thread.

```rust
use juniboot_sdk::{listen, Event, Game, Level, Mod};

#[derive(Default)]
struct Hello;

impl Mod for Hello {
    const EVENTS: u32 = listen::SAVE_LOADED;

    fn event(&mut self, game: &mut Game<'_>, event: Event<'_>) {
        if let Event::SaveLoaded = event {
            if let Ok(frame) = game.snapshot() {
                if let Some(player) = frame.player {
                    game.log(Level::Info, format!("Loaded day {}", player.day));
                }
            }
        }
    }
}

juniboot_sdk::export_mod!(Hello);
```

`initialize` runs once before `GameReady`. Register settings, commands, and content rules during `initialize`. At `GameReady` the launch plan has initialized and the loaded package registry is available. Start farm-specific work at `SaveLoaded`. Use `ReturnedToTitle` to clear state associated with the previous farm.

| Subscription | Event and data |
| --- | --- |
| `GAME_READY`, `RETURNED_TO_TITLE` | `GameReady`, `ReturnedToTitle` |
| `SAVE_CREATING`, `SAVE_CREATED`, `SAVE_LOADED` | Save lifecycle. Check readiness in the callback where you use player state. |
| `DAY_STARTED`, `DAY_ENDING`, `SAVING`, `SAVED` | Day or save boundary. Persist dirty state during `Saving`. |
| `TIME_CHANGED` | `TimeChanged { old, new }`. Times use Stardew's integers, for example `630` for 6:30 AM. |
| `TICKING`, `TICK`, `ONE_SECOND` | Game tick counter before or after update, or after every 60 game ticks |
| `WARPED`, `MENU_CHANGED` | Departure and destination names. Empty menu name represents an absent menu. |
| `BUTTON_PRESSED`, `BUTTON_RELEASED` | Button name for the current screen |
| `RENDERED_WORLD`, `RENDERED_MENU` | Draw during the relevant phase |
| `MOD_MESSAGE`, `NETWORK_MESSAGE` | Deferred local Rust messages and messages from Juniboot multiplayer peers |

`Event::Command` arrives for registered commands without an event flag. Keep a wildcard match arm so a newer SDK can extend `Event`.

## Gameplay, input, and UI

`snapshot()` captures screen ID, world flags, and optional player state in one typed call without heap allocation. Use per-screen state keyed by `frame.context.screen_id` for split-screen and check `world_ready`, `player_free`, and `host` before game mutations. The player snapshot includes day, year, time, money, and tile coordinates. Read `location()` or `season()` when you need their names.

- Use `game.hud(text)` to display a message in a loaded world and `game.log(Level::Info, text)` for the launcher log.
- Use `game.give_item("(O)388", 5)` to give Wood. Check the return value for invalid IDs, full inventory, or missing world state.
- Use `game.warp("Town", 48, 23)` when the player is free. Coordinates are tiles and are checked against the destination's Back layer. Observe the actual transition via `Warped`.
- Register `game.command("author_notes", "Show the farm notes")` during initialization. In game, enter `/author_notes` in Stardew chat. `Event::Command` contains the name and argument text.
- Subscribe to at least one button event to enable sampled input for the mod. Match button names such as `F9`, then use `button_down` or `suppress_button`. Suppression applies to the held press until release in the current screen. Choose bindings that fit the game's own controls.
- Call `draw_text(x, y, text)` from `RenderedWorld` or `RenderedMenu` using screen-pixel coordinates. Cache the text outside the render callback if it changes infrequently.
- Register a game-themed window with `register_menu` during initialization. Add text and action buttons with `MenuItem`. Players can open it in your mod’s F8 page, or you can request it with `open_menu`. Button actions arrive as deferred `Event::MenuAction`.
- Register `toggle` or `integer` settings during initialization. Store the returned `Setting` and use `game.setting(setting)` when its value is needed. The player edits it in **F8**.

## Data and translations

Choose the storage scope that matches the feature.

| Scope | API | Lifetime |
| --- | --- | --- |
| Farm save | `read_save`, `write_save` | Host farm. Stardew commits writes on its next save. |
| Profile settings | `read_config`, `write_config` | JSON object. Defaults come from `assets/config.json`. |
| Profile data | `read_global`, `write_global` | Shared by the mod across farms in one profile. |
| Packaged files | `asset_bytes`, `asset_text` | Read files relative to the mod's `assets/`. |
| Player-facing strings | `translate` | Looks up the active game locale and falls back to `assets/i18n/default.json`. |

Use letters, digits, periods, hyphens, and underscores for data keys. Save and profile data values can contain up to 1 MiB. `Ok(None)` reports a missing value. `write_save(key, None)` or `write_global(key, None)` removes one. For structured state, serialize your Rust types into JSON with your preferred Rust crate. Read data on load or on demand and persist on meaningful boundaries.

For translations, add flat JSON string dictionaries such as `assets/i18n/default.json` and `assets/i18n/en.json`. Build the final message in Rust after translation. Keep the same keys across languages.

## Game content and content packs

Register asset operations in `initialize`. Names use Stardew's asset paths without an extension. Juniboot applies the operations when the game requests the asset. A higher edit priority runs after a lower one. Equal priorities follow mod load order. For texture and map replacements, use distinct targets or coordinate the loader priorities with other authors.

```rust
fn register_content(game: &mut juniboot_sdk::Game<'_>) -> Result<(), juniboot_sdk::HostError> {
    game.edit_string_asset("Data/Mail", "author.farm-notes_welcome", Some("Welcome to the farm!"), 0)?;
    game.replace_texture("Portraits/ExampleNpc", "characters/example.png", 0)?;
    game.replace_map("Maps/ExampleFarm", "maps/example.tmx", 0)?;
    Ok(())
}
```

Ship the PNG and TMX/tBIN and any tilesheets they need under `assets/`. The Rust baker prepares package PNGs and TMX maps and caches the result between builds. Read an existing string entry with `asset_string`. Use `edit_record` to set or delete complete JSON records in `Data/Objects`, `Data/Crops`, `Data/Weapons`, `Data/Characters`, or `Data/Locations`. The JSON uses the corresponding Stardew data type. Pass `None` to remove a key. Call `invalidate_asset` when you have a reason to force a subsequent reload. [Stardew content and asset names](https://stardewvalleywiki.com/Modding:Modder_Guide/APIs/Content)

A data-only pack can target your native mod using its own `juniboot.json`.

```json
{
  "id": "author.farm-notes-trails",
  "name": "Farm Notes Trails",
  "version": "0.1.0",
  "contentPackFor": "author.farm-notes",
  "dependencies": [{"id": "author.farm-notes", "minVersion": "0.1.0"}]
}
```

Place the pack files under its `assets/` directory. The creator of the owner mod defines the format, such as a JSON list of routes. In `GameReady` or later, use `content_packs()` to list active packs and `pack_bytes(id, path)` to read their files. Publish the pack folder or ZIP through the ordinary Juniboot library.

## Integration and multiplayer

Use required manifest dependencies when your mod must load after another package. Use `is_loaded(id)` for optional integrations. For a local Rust protocol, agree on a topic, schema, and version with the other author. The recipient enables `MOD_MESSAGE`. Send with `send_message(recipient, topic, text)` and handle `Event::ModMessage { sender, topic, text }`. Delivery is queued so a callback can send a reply without recursively entering the receiver.

For co-op, have each Juniboot peer run the same mod and enable `NETWORK_MESSAGE`. `online_players()` returns Stardew farmer IDs. Use `send_multiplayer("sync-v1", json, player)` with a target ID or `None` for peers running the same mod. Validate the incoming schema in `Event::NetworkMessage` and apply authoritative save changes on the host. A JSON payload is limited to 32 KiB. Test both a host and a farmhand for multiplayer releases.

## Engine extensions and HUD meters

`perfection()` reads Stardew's score, waivers, and category progress. Values use basis points, where 10,000 is 100%. Update `set_hud_meter(Some((value, label)))` when the data changes. The game host draws the last value at the HUD stage. Clear it with `set_hud_meter(None)`.

`continuous_days(true)` enables the 24-hour clock policy on a loaded single-player farm. At dawn the host runs normal overnight processing and preserves the standing player's location and vitals when the location remains in the world. The Rust mod can turn that policy off. [Native showcase mods](native-showcase.md)

`seamless_world(&[WorldSeam { .. }])` registers bidirectional outdoor seams for single-player. An endpoint gives a map name, the boundary tile coordinate and the path's center along the perpendicular axis. The host checks both maps for matching walking exits before composing their tiles. Pass an empty slice to disable the seams.

`high_refresh(true)` requests a 120 FPS render cap and preserves Stardew's simulation timestep. `frame_rate()` reports the latest render and simulation counts per second. [Seamless Valley and Valley 120](seamless-valley-and-120.md)

## Testing and distribution

Run **Check** or `juniboot studio check` before packaging. Use Rust unit tests for the mod's pure logic and an isolated save for game behavior. Verify your feature on a new farm and after reloading an existing farm. For a manual CLI launch, put your installable packages inside a common folder.

```sh
juniboot run --game-dir "$GAME" --mods-dir ./test-mods --bake-cache ./bakes \
  --profile-dir ./test-profile --control-settings ./test-profile/mod-settings.json
```

When profiling, subscribe only to the events you use. `ONE_SECOND`, `TIME_CHANGED`, and `WARPED` can replace frame polling for many tasks. For frame callbacks, read one `snapshot()`, reuse your buffers, and keep file I/O, JSON parsing, and configuration writes off the frame path. Compare equivalent mod behavior before and after a change with the same game, save, graphics settings, and warmed caches. **F8 → Developer tools → Performance capture** shows frame percentiles and measured callbacks. [Juniboot diagnostic tools](development.md)

Update the version in `Cargo.toml`. Set optional `description`, `author`, `dependencies`, and `updateKeys` in `.juniboot-studio.json`, then choose **Export ZIP**. It contains the library, manifest, and assets for the chosen game target. Publish a ZIP per supported target. Players import it through **Mods → Import archive**, then enable it in a Juniboot modpack. Keep source, local saves, game files, and credentials out of release ZIPs.

A manually assembled package uses the same manifest.

```json
{
  "id": "author.farm-notes",
  "name": "Farm Notes",
  "version": "0.2.0",
  "updateKeys": ["Nexus:12345"],
  "native": {
    "abi": 2,
    "libraries": { "x86_64-apple-darwin": "native/mod.dylib" }
  }
}
```

Replace the example Nexus ID with your actual published mod ID, or omit `updateKeys`. Juniboot verifies the architecture and ABI. Existing ABI 1 packages continue to load in the new host. To update an old Studio project, create a fresh ABI 2 project with a temporary ID in a separate location, copy its `sdk/` into your old project, and set `"abi": 2` in the old `.juniboot-studio.json`. Keep your existing mod ID and source. [SDK Rustdoc source](../sdk/rust/src/lib.rs) · [SDK service source](../sdk/rust/src/services.rs)

The build smoke test uses a real game installation and the Harmony DLL from Juniboot’s Control build.

```sh
python3 tests/game-rust/smoke.py --juniboot target/release/juniboot   --game "$GAME" --harmony control/bin/Release/net6.0/0Harmony.dll
```

### Common errors

| Symptom | Check |
| --- | --- |
| Cargo cannot find `std` | Install the target with `rustup target add <target>`. |
| No matching library | Check the game architecture and the manifest target key. |
| The mod initialized and later stopped | Look for a panic or a failed callback in **Game log**. Studio builds unwind Rust panics and Juniboot disables subsequent callbacks from the affected mod. |
| A setting or command is absent | Register it during `initialize` and check its return status. |
| The asset did not change | Check the target name, the packaged relative path, and competing priorities. Test with a minimal profile. |
| Data is empty after relaunch | Check whether the project opened the same test profile and whether Stardew completed its save. |
