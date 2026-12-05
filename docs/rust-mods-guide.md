# Practical Guide to Rust Mods for Juniboot

Build **Farm Notes**, a mod that counts trips to Pelican Town, stores the count separately for each farm, and displays it in chat and in a Juniboot menu. Then add a texture, game data, or a content pack and export an installable ZIP. The examples use version 2 of the Juniboot Rust ABI.

- [Prerequisites](#prerequisites)
- [First launch](#first-launch)
- [State, events, and menus](#state-events-and-menus)
- [Saves, settings, and translations](#saves-settings-and-translations)
- [Textures, maps, and game data](#textures-maps-and-game-data)
- [Content packs and integrations](#content-packs-and-integrations)
- [Porting a mod from SMAPI](#porting-a-mod-from-smapi)
- [Debugging and performance](#debugging-and-performance)
- [Building and releasing](#building-and-releasing)

## Prerequisites

Install Stardew Valley and Juniboot, then install Rust with rustup. Open Juniboot and verify that it found the game. Use **Settings** to choose the game directory manually if needed. Edit your project in Mod Studio or in an editor with rust-analyzer. [Install Rust](https://rust-lang.org/tools/install/)

```sh
rustc --version
cargo --version
rustup target list --installed
```

**Build target** in Mod Studio shows the compilation target. Match it to the Stardew process architecture. For example, install the x86-64 Rust target when running Intel Stardew on Apple Silicon. On macOS, install the Xcode command line tools as well.

```sh
rustup target add x86_64-apple-darwin
```

| Game process | Cargo target | Library |
| --- | --- | --- |
| macOS Intel | `x86_64-apple-darwin` | `.dylib` |
| macOS Apple Silicon | `aarch64-apple-darwin` | `.dylib` |
| Windows x64 | `x86_64-pc-windows-msvc` | `.dll` |
| Windows ARM64 | `aarch64-pc-windows-msvc` | `.dll` |
| Linux x64 | `x86_64-unknown-linux-gnu` | `.so` |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | `.so` |

For a release on another operating system, use a machine or CI runner with that platform’s linker and SDK. The `rustup target add` command installs the Rust standard library for the target. Install the platform’s build tools separately. [Rust installation and platform tools](https://rust-lang.org/tools/install/)

## First launch

1. Open **Mod Studio → New Rust mod**.
2. Use `Farm Notes` as the name, `author.farm-notes` as the ID, and **Startup log** as the template. Before publishing, replace `author` with your name or handle. Keep the ID stable across versions.
3. Open `src/lib.rs` and replace its contents with the following code.

```rust
use juniboot_sdk::{listen, Event, Game, Level, Mod};

#[derive(Default)]
struct FarmNotes;

impl Mod for FarmNotes {
    const EVENTS: u32 = listen::GAME_READY | listen::SAVE_LOADED;

    fn initialize(&mut self, game: &mut Game<'_>) {
        game.log(Level::Info, "Farm Notes initialized");
    }

    fn event(&mut self, game: &mut Game<'_>, event: Event<'_>) {
        match event {
            Event::GameReady => game.log(Level::Info, "Stardew is ready"),
            Event::SaveLoaded => {
                if let Some(player) = game.player() {
                    game.hud(format!("Farm Notes is active on day {}", player.day));
                }
            }
            _ => {}
        }
    }
}

juniboot_sdk::export_mod!(FarmNotes);
```

Select **Check**, then **Build & play**. **Game log** should contain two entries with the mod ID. Create or load a farm to see the HUD message. On macOS and Linux, **Build & play** uses a separate profile for the project. On Windows, build and import the package, then use a separate modpack and test farm.

To work from the terminal, create the same project with the commands below. Set `GAME` to your Stardew installation. The examples assume `juniboot` is on your `PATH`. In the macOS app bundle, the binary is at `Contents/MacOS/juniboot`.

```sh
juniboot studio new ./farm-notes --id author.farm-notes --name "Farm Notes" --template starter
juniboot studio check ./farm-notes --game-dir "$GAME"
juniboot studio build ./farm-notes --game-dir "$GAME"
```

`studio new` creates a new directory. Use either the terminal or Mod Studio to create the project. For a project created in Mod Studio, select **Open folder** to find its files.

| File | What to edit |
| --- | --- |
| `src/lib.rs` | Mod logic, event subscriptions, and feature registration |
| `Cargo.toml` | Mod version, Rust dependencies, and build settings. Keep `crate-type = ["cdylib"]`. |
| `.juniboot-studio.json` | ID, display name, author, package dependencies, and ABI |
| `assets/` | Files shipped in the package, including default settings and translations |
| `sdk/` | Local SDK copy pinned to the generated project |
| `.juniboot/` | Build artifacts and a profile for local testing |

## State, events, and menus

Register settings, commands, menus, and assets in `initialize`. Check loaded dependencies in `GameReady` and read farm data in `SaveLoaded`. Subscribe to `ReturnedToTitle` to clear state when a farm closes. `Warped` and `TimeChanged` let the mod react to changes as they happen. [SDK event reference](rust-mods.md#project-files-and-lifecycle)

Replace `src/lib.rs` with the complete **Farm Notes** implementation below. It increments the count when the farmer enters `Town`, writes it when Stardew saves, and displays it through `/farm_notes` or **Show visit count** in the F8 menu. The mod stores its state on the host’s main screen. Split-screen mods can maintain a separate state indexed by `screen_id`.

```rust
use juniboot_sdk::{listen, Event, Game, Level, MenuItem, Mod, Setting};

const SAVE_KEY: &str = "town_visits";
const COMMAND: &str = "farm_notes";

#[derive(Default)]
struct FarmNotes {
    show_on_arrival: Option<Setting>,
    visits: Option<u32>,
    dirty: bool,
}

impl Mod for FarmNotes {
    const EVENTS: u32 =
        listen::SAVE_LOADED | listen::WARPED | listen::SAVING | listen::RETURNED_TO_TITLE;

    fn initialize(&mut self, game: &mut Game<'_>) {
        self.show_on_arrival = game.toggle("show_on_arrival", "Show count on arrival", true);
        if !game.command(COMMAND, "Show the number of town visits") {
            game.log(Level::Warn, "Could not register /farm_notes");
        }
        let menu = [
            MenuItem::Text("Counts arrivals in Pelican Town."),
            MenuItem::Button {
                action: "show_count",
                label: "Show visit count",
            },
        ];
        if let Err(error) = game.register_menu("notes", "Farm Notes", None, &menu) {
            game.log(Level::Warn, format!("Could not register Farm Notes menu: {error}"));
        }
    }

    fn event(&mut self, game: &mut Game<'_>, event: Event<'_>) {
        let Ok(context) = game.context() else { return };
        if context.screen_id != 0 {
            return;
        }

        match event {
            Event::SaveLoaded if context.host => self.load(game),
            Event::Warped { from, to: "Town" } if context.host && from != "Town" => {
                if let Some(count) = self.visits.as_mut() {
                    *count = count.saturating_add(1);
                    self.dirty = true;
                    if self.show_on_arrival.and_then(|id| game.setting(id)) == Some(1) {
                        self.report(game);
                    }
                }
            }
            Event::Saving if context.host => self.save(game),
            Event::ReturnedToTitle => {
                self.visits = None;
                self.dirty = false;
            }
            Event::Command { name: COMMAND, .. }
            | Event::MenuAction { menu: "notes", action: "show_count" } => self.report(game),
            _ => {}
        }
    }
}

impl FarmNotes {
    fn load(&mut self, game: &Game<'_>) {
        self.dirty = false;
        self.visits = match game.read_save(SAVE_KEY) {
            Ok(None) => Some(0),
            Ok(Some(value)) => match value.parse::<u32>() {
                Ok(count) => Some(count),
                Err(error) => {
                    game.log(Level::Warn, format!("Invalid town_visits: {error}"));
                    None
                }
            },
            Err(error) => {
                game.log(Level::Warn, format!("Could not read town_visits: {error}"));
                None
            }
        };
    }

    fn save(&mut self, game: &mut Game<'_>) {
        if let Some(count) = self.visits.filter(|_| self.dirty) {
            match game.write_save(SAVE_KEY, Some(&count.to_string())) {
                Ok(()) => self.dirty = false,
                Err(error) => game.log(Level::Warn, format!("Could not save town_visits: {error}")),
            }
        }
    }

    fn report(&self, game: &mut Game<'_>) {
        if let Some(count) = self.visits {
            let label = match game.translate("visits") {
                Ok(Some(text)) => text,
                _ => "Visits to town".to_owned(),
            };
            game.hud(format!("{label}: {count}"));
        } else {
            game.hud("Visit count is unavailable for this farm.");
        }
    }
}

juniboot_sdk::export_mod!(FarmNotes);
```

Build the mod, enter town, leave, and enter again. The command should show `2`. Open **F8 → Farm Notes** and turn off the arrival message. The mod should keep counting. Sleep to save the farm, close the game, and verify the count after reopening the same farm.

`Game<'_>` and strings borrowed from events are valid for the duration of a callback. Copy any text you need to keep into a `String`. You can pass data owned by the mod to background threads. Make changes to Stardew state in a game callback. Include a wildcard arm such as `_ => {}` when matching `Event` so your code can compile when the SDK adds variants.

### Keyboard shortcuts and drawing

To open the menu from a keyboard shortcut, add `listen::BUTTON_PRESSED` to `EVENTS` and call the function below from `Event::ButtonPressed(button)`. This example uses F9. Check how the shortcut interacts with game controls and other mods.

```rust
fn open_notes_on_key(game: &mut juniboot_sdk::Game<'_>, button: &str) {
    if button.eq_ignore_ascii_case("F9")
        && game.context().is_ok_and(|context| context.player_free)
    {
        if let Err(error) = game.open_menu("notes") {
            game.log(juniboot_sdk::Level::Warn, error.to_string());
        }
    }
}
```

`button_down` checks whether a key is held after the SDK enables input handling. `suppress_button` lets your mod consume the press until the key is released. Suppress the key only after handling the action. To draw text over the game world, subscribe to `RENDERED_WORLD` and call `game.draw_text(20, 20, &label)` from `RenderedWorld`. Coordinates are in pixels. Rebuild `label` when the count changes.

## Saves, settings, and translations

| Task | API | Scope |
| --- | --- | --- |
| Count visits on a specific farm | `read_save`, `write_save` | Farm save on the host |
| Let the player change a setting | `toggle`, `integer`, `setting` | F8 settings for the current profile |
| Store structured settings | `read_config`, `write_config` | Mod JSON object in the current profile |
| Share data across a profile’s farms | `read_global`, `write_global` | Juniboot profile |
| Read files shipped with the mod | `asset_bytes`, `asset_text`, `translate` | Package’s `assets/` directory |

`write_save` updates data on the active farm. Stardew writes it to disk during a save. To support format changes, store a version with the data, such as a `schemaVersion` field in your JSON. Use a default value for `Ok(None)` and log read or parsing errors for `Err(..)`.

Put the default configuration in `assets/config.json`. Juniboot uses it until the profile has its own copy. Give new fields Rust defaults so older files remain readable after an update. For structured settings, you can use `serde` and `serde_json` as Cargo dependencies.

The example below saves a setting to the profile. Write it when the setting changes. Read it with `read_config()` and handle missing files and parsing errors separately.

```rust
fn save_overlay_setting(
    game: &mut juniboot_sdk::Game<'_>,
    enabled: bool,
) -> Result<(), juniboot_sdk::HostError> {
    let json = format!(r#"{{"schemaVersion":1,"showOverlay":{enabled}}}"#);
    game.write_config(&json)
}
```

`write_config` replaces the entire JSON object. If a mod has several settings, load the object, change the relevant field, then write the full object back.

Add the English strings for **Farm Notes** through **Open folder**. Juniboot uses `default.json` as the fallback for every game language. You can also add a locale-specific file using the same keys.

`assets/i18n/default.json`

```json
{
  "visits": "Visits to town"
}
```

`assets/i18n/en.json`

```json
{
  "visits": "Town visits"
}
```

`translate("visits")` returns the label. Format it with the count in Rust. Rebuild the project after editing the files.

## Textures, maps, and game data

A game asset name is its path under `Content` with the `.xnb` extension omitted, such as `Portraits/Abigail`. A package asset path starts at the mod’s `assets/` directory. Refer to `assets/art/marker.png` as `art/marker.png`. Register content operations in `initialize`. Juniboot applies them when the game loads the asset. [Stardew Valley asset names](https://stardewvalleywiki.com/Modding:Modder_Guide/APIs/Content)

### A texture and a new item

Create a 16 × 16 image at `assets/art/marker.png` and add the function below to `src/lib.rs`. Call it from `initialize` and use `game.log` to report any registration errors.

```rust
fn register_marker(game: &mut juniboot_sdk::Game<'_>) -> Result<(), juniboot_sdk::HostError> {
    let sprite = "LooseSprites/AuthorFarmNotesMarker";
    game.replace_texture(sprite, "art/marker.png", 0)?;
    game.edit_record(
        "Data/Objects",
        "author.farm-notes_marker",
        Some(r#"{
            "Name": "Farm Notes Marker",
            "DisplayName": "Farm Notes Marker",
            "Description": "A marker for your farm notes.",
            "Type": "Basic",
            "Category": -300,
            "Price": 0,
            "Texture": "LooseSprites/AuthorFarmNotesMarker",
            "SpriteIndex": 0
        }"#),
        0,
    )
}
```

On a loaded farm, call `game.give_item("(O)author.farm-notes_marker", 1)` from a temporary command. Check that the item appears in the inventory, displays its sprite, and remains after reopening the save. A `false` result can indicate an invalid ID, an unavailable player, or a full inventory.

`edit_record` replaces the entire record at a given key. The SDK supports `Data/Objects`, `Data/Crops`, `Data/Weapons`, `Data/Characters`, and `Data/Locations`. Match the structure of the record to the Stardew type. Use `edit_string_asset` for string dictionaries such as `Data/Mail`. Pass `None` to remove a key. Adding a `Data/Mail` entry registers the text. Delivering the letter requires separate game logic. [Content API reference](rust-mods.md#game-content-and-content-packs)

### A map

1. Place the map in `assets/maps/`. Include TMX tilesets and use paths that match their locations. Keep large Tiled project files outside the release package.
2. Call `game.replace_map("Maps/WorkshopDemo", "maps/workshop.tmx", 0)` from `initialize`. Juniboot prepares the TMX map when building a local game copy. It also supports compiled tBIN maps.
3. For an existing location, use its actual asset name. For a new location, add a separate `Data/Locations` record that points to the map.
4. Visit the location in the game and check the layers, collision, and exits. To send the player there from your mod, pass tile coordinates to `game.warp` and verify the move in `Warped`.

If an asset fails to update, check its name and edit priority in **F8 → Developer tools → Recent asset operations**. Dictionary edits with higher priority run later. If several mods replace the entire file, test them separately to trace the conflict.

## Content packs and integrations

A content pack lets players add data to your Rust mod. Your mod defines the format. For example, it could read walking routes from `assets/routes.json` in each loaded pack.

Create a separate folder for the pack. In `juniboot.json`, declare the owner and the minimum version if the format requires a particular release of the mod.

```json
{
  "id": "author.farm-notes.demo-routes",
  "name": "Demo Routes",
  "version": "0.1.0",
  "contentPackFor": "author.farm-notes",
  "dependencies": [{"id": "author.farm-notes", "minVersion": "0.1.0"}]
}
```

Import the mod and pack into the same profile. In `GameReady`, list the loaded packs for your mod with `game.content_packs()`. Read each file with `game.pack_bytes(&pack.id, "routes.json")`, validate its schema, and log any errors with the pack ID. You can also check packages separately with `juniboot scan --mods-dir`. [Content pack reference](rust-mods.md#game-content-and-content-packs)

For an optional local integration, start with `game.is_loaded("other.mod")`. Send text with `send_message` using an agreed topic such as `routes.v1`. The receiver subscribes to `listen::MOD_MESSAGE` and checks the `sender`, `topic`, and contents. Juniboot queues the message in the game loop. If the receiver needs to respond, include a request ID in the payload.

For multiplayer, use compatible versions of the mod on all clients. `send_multiplayer` sends JSON to players running the same mod, and `Event::NetworkMessage` provides the sender and data. Validate the message before acting on it and leave save writes to the host. Test messaging, reconnecting, and farm state with two clients. [Integration reference](rust-mods.md#integration-and-multiplayer)

## Porting a mod from SMAPI

Start with one self-contained feature. List its inputs, event subscriptions, save keys, and expected player-visible behavior. Port the calculations to plain Rust functions, then connect Juniboot events and storage. This lets you verify one feature independently. [SMAPI and Juniboot API mapping](rust-migration.md)

Test on a copy of the old farm. Keep item, character, and location IDs that are already recorded in the save. You can read SMAPI-namespaced data using the old mod ID. For a counter stored as a JSON number, copy the existing value into the new key once.

```rust
fn migrate_visits(game: &mut juniboot_sdk::Game<'_>) -> Result<(), Box<dyn std::error::Error>> {
    if game.read_save("town_visits")?.is_some() {
        return Ok(());
    }

    if let Some(old_json) = game.read_smapi_save("OldAuthor.FarmNotes", "TownVisits")? {
        let count = old_json.trim().parse::<u32>()?;
        game.write_save("town_visits", Some(&count.to_string()))?;
    }

    Ok(())
}
```

Run the migration in `SaveLoaded` on the host’s main screen before loading your mod’s state. If the old mod stored a JSON object, parse its actual schema. Save the farm, restart the game, and verify that the new key loads and the migration runs only once. Also test a fresh farm without the old key.

Harmony patches, private .NET objects, and typed C# APIs each require an assessment of the contracts your mod uses. Check support for the required features before porting the whole project. [Current Rust SDK coverage](rust-migration.md#coverage-needed-for-broader-ports)

## Debugging and performance

| Symptom | What to check |
| --- | --- |
| Cargo cannot find `std` | Compare **Build target** with `rustup target list --installed` and install the matching target. |
| The linker fails | Check the build tools for the target operating system. On Mac, run `xcode-select -p`. |
| **Check** passes and the mod is missing in game | After building, check the architecture, ABI, enabled package, and dependencies. Use `scan --json` for a report. |
| A chat command is missing | Check the result of `game.command`. Give the command a unique name and run it with `/` in Stardew chat. |
| A mod loads and its handlers stop responding | Find the first panic or disabled-callback message in **Game log**. Handle expected conditions with `Option` and `Result`. |
| Data disappears after restarting | Confirm that you reopened the same profile and farm and that Stardew finished saving. |
| A dependency is missing in Studio playtests | Import all built packages into a single test profile. **Build & play** starts the current project in isolation. |

Use built packages for in-game tests and `cargo test` for isolated logic. For example, test save parsing, event counts, and settings conversion independently. In a gameplay profile, test a new farm, the day rollover, reopening the save, and returning to the title screen. [Automated Rust mod smoke test](../tests/game-rust/smoke.py)

Start by reducing unnecessary calls. Subscribe to `WARPED` for map changes and `TIME_CHANGED` for the game clock. In a frame callback, a single `snapshot()` call reads the screen and player state without allocating. Read files, parse JSON, and rebuild text when the underlying data changes.

To measure a change, open **F8 → Developer tools → Performance capture**, walk the same route, and export the report. Compare runs with matching game and mod versions, saves, graphics settings, and warm-up. Check p95 and p99 frame intervals and the time spent in individual callbacks. The .NET allocation metrics cover managed code. Measure Rust allocations separately with a profiler for your platform. [Juniboot profiling tools](development.md#record-a-gameplay-session)

## Building and releasing

1. Bump the version in `Cargo.toml`. Add `description`, `author`, and `dependencies` to `.juniboot-studio.json`. If your project has a Nexus page, add an `updateKeys` entry in the form `Nexus:<mod-id>`.
2. In Mod Studio, choose the target architecture and select **Export ZIP**. Build and label an archive for each supported target.
3. Inspect the ZIP. The mod directory should contain `juniboot.json`, a native library in `native/`, and any files used from `assets/`. Test the archive in a clean profile through **Mods → Import archive**.
4. List the Stardew version, Juniboot requirements, game architecture, dependencies, and verification steps in the release notes. Document the migration steps for existing saves.

For a command-line test, build the package, place it with its dependencies in a `test-mods` directory, and start a separate profile on macOS or Linux.

```sh
juniboot scan --mods-dir ./test-mods --json
juniboot run --game-dir "$GAME" --mods-dir ./test-mods --bake-cache ./bakes \
  --profile-dir ./test-profile --control-settings ./test-profile/mod-settings.json
```

For a larger example, open **Farm Ledger** in Mod Studio. It tracks unique days by year, season, and date, stores its data with the farm, and shows a localized greeting on arrival in town. [Farm Ledger source](../examples/RustWorkshop/src/lib.rs) · [Rust SDK reference](rust-mods.md)
