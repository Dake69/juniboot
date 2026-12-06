# Developer tools and performance

## Support and local event logs

Open **Settings → Data & support → Open data folder**. To enable the Patreon button, add a `support.json` file there with a `patreonUrl` field containing your HTTPS Patreon page, then restart Juniboot. Keep this file in the launcher’s data folder so the link stays outside the source checkout.

For release builds, set `JUNIBOOT_DEFAULT_PATREON_URL` to a public Patreon page before building the launcher. A `patreonUrl` in `support.json` takes precedence.

- `mock_log_event` accepts launcher errors and support interactions. Juniboot also records launcher start, game launch, and game exit events in `logs/mock-events.jsonl`. Error records contain the operation or exit code.
- `mock_submit_support` saves the category, reply email, and message to `logs/mock-support.jsonl` and returns a ticket ID and queue status. The event log contains the ID and category. Both commands keep local copies.

To configure forwarding, add a `reporting` object to `support.json` with the Juniboot service's HTTPS `url` and its `ingestToken`. Set `forwardEvents` to `true` to forward routine events and errors. Restart the launcher to load the settings.

## Record a gameplay session

Open **F8 → Developer tools → Performance capture**. Start recording, play the route you want to measure, then reopen the panel and select **Stop and export**. In the world, `/juniboot_profile start` and `/juniboot_profile stop` control the same capture. Set `JUNIBOOT_PROFILE_CAPTURE=1` to capture startup and export on normal process exit.

Find the JSON under `diagnostics/` beside the profile's control settings. It includes frame intervals, managed allocations and GC counts, and inclusive CPU timings for mod events, asset operations, and game update, draw, and simulation sections. Frame percentiles use the last 3,600 intervals. Inclusive timings can overlap when one operation calls another. Draw timing measures the managed call, and frame intervals include frame pacing.

## Trace assets and patches

- Open **Recent asset operations** to see loads, edits, skipped providers, and invalidations. Use `/juniboot_asset Maps/Town` to filter by asset in chat. The in-memory history is limited to 2,048 operations.
- Point at a tile before opening F8 in the world. **Inspect selected tile** shows the map asset, coordinates, properties, and tiles on each layer.
- Open **Methods patched by multiple owners** to inspect overlapping Harmony patches. Owners can share a method intentionally. **Export asset and Harmony report** saves the full patch inventory and recent asset operations locally.

## Validate and reload package resources

```sh
juniboot dev --game-dir "$GAME" --mods-dir ./Mods --workspace /tmp/my-juniboot-dev --check
juniboot dev --game-dir "$GAME" --mods-dir ./Mods --workspace /tmp/my-juniboot-dev
```

`--check` resolves dependencies and checks watchable JSON, PNGs, and inline TMX maps. Juniboot validates JSON with the same parser it uses in-game. The regular command builds and starts Stardew with a separate development save and settings. It watches compatible mods for JSON, PNG, TMX, and TBIN changes and refreshes the assets that consumed those files. Edit source data or art while Stardew runs. Watch the terminal for rejected inputs and restart requests.

Restart after changes to compiled code, manifests, mod configuration, translation files, or Content Patcher rules and includes. Juniboot package textures baked into game XNB files also need a rebuild. The isolated development launch is available on macOS and Linux.

## Smoke-test Valley Frontier

Use the following versions with Stardew Valley 1.6.15. Extract all components from each mod into the same package directory.

| Mod | Version |
| --- | --- |
| [Stardew Valley Expanded and Immersive Farm 2 Remastered](https://github.com/FlashShifter/StardewValleyExpanded/tree/7481ed586043802876d047d09aeaa3a6b7834858) | 1.15.11 |
| [Grampleton Fields](https://github.com/FlashShifter/StardewValleyExpanded/tree/7481ed586043802876d047d09aeaa3a6b7834858/GrampletonFields) | 1.15.9 |
| [Content Patcher](https://www.curseforge.com/stardewvalley/mods/content-patcher) and [Farm Type Manager](https://github.com/Esca-MMC/FarmTypeManager/releases/tag/1.26.1) | 2.9.1 and 1.26.1 |
| [Distant Lands](https://www.curseforge.com/stardewvalley/mods/distant-lands-a-small-witch-swamp-expansion/files/6156780) | 2.2.3 |
| [Aquatic Sea Fish](https://www.curseforge.com/stardewvalley/mods/aquatic-sea-fish/files/8715714) and [Letters of Ephemera](https://www.curseforge.com/stardewvalley/mods/letters-of-ephemera/files/9941581) | 1.4.4 and 2.0.0 |
| [Evelyn](https://www.curseforge.com/stardewvalley/mods/evelyn-expansion/files/9941494), [Linus](https://www.curseforge.com/stardewvalley/mods/linus-expansion/files/9941509), [Penny](https://www.curseforge.com/stardewvalley/mods/penny-expansion/files/9941544), and [Willy](https://www.curseforge.com/stardewvalley/mods/willy-expansion/files/9941534) expansions | 1.6, 1.1, 1.5, and 1.3 |

Set `GAME` to the game assembly directory and `FRONTIER_MODS` to the directory containing the 18 packages. Point `SMAPI_REFERENCE_DLL` at the API DLL from a local SMAPI installation to compile the test probe. Run the test in a new output directory.

```sh
python3 tests/game-expanded/smoke.py --frontier \
  --juniboot target/release/juniboot --game "$GAME" --api "$SMAPI_REFERENCE_DLL" \
  --mods "$FRONTIER_MODS" --output /tmp/valley-frontier-qa
```

The probe checks loaded assemblies, modded fish and quests, and visits Blue Moon Vineyard, Grampleton Fields, and the Witch's Swamp. It sets the test farmer's Magic Ink flag to exercise Distant Lands' unlock, advances the isolated farm to day two, starts a new process, and reloads the save.

## Compare Juniboot and SMAPI

```sh
python3 tests/game-expanded/benchmark.py \
  --juniboot target/release/juniboot --game "$GAME" --api "$SMAPI_REFERENCE_DLL" \
  --mods "$EXPANDED_MODS" --save "$EXPANDED_SAVE" --output /tmp/expanded-comparison \
  --repeat 3 --compare-optimizations
```

Use a desktop-feature build with bundled SMAPI. The reference DLL compiles the probe. The benchmark clones the same Expanded save for each run, alternates loader order, and records title time, save loading, frames and transitions in Farm, Town, and Blue Moon Vineyard, plus NPC route signatures. It lets 120 world frames settle after loading and then measures 120 intervals per location. Read `comparison.json` alongside the individual logs. Initial bake and game preparation run before the in-game timer. Leave the machine idle, keep the same viewport, and use `--capture-juniboot` for a separate diagnostic run.

Juniboot reuses Rust-compiled package textures and maps across builds. Set `JUNIBOOT_PREFETCH=0` to disable background preparation of known neighboring tilesheets for a comparison. The Stardew 1.6.15.24356 schedule queue uses `JUNIBOOT_PATH_QUEUE=1`. The queue is opt-in and skips methods already patched by other owners.
