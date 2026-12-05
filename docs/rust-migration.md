# Port a SMAPI mod to Juniboot's Rust SDK

Use this guide to map the C# APIs your mod uses to Juniboot's native Rust API. Start with the API calls and observable behavior of one released version. Build and play that version on a disposable save to record what should stay the same. [SMAPI API index](https://stardewvalleywiki.com/Modding:Modder_Guide/APIs)

## API migration map

| Existing SMAPI feature | Native Juniboot equivalent and scope |
| --- | --- |
| `Mod.Entry`, `IMonitor`, manifest and required dependencies | `Mod::initialize`, `Game::log`, and `juniboot.json` |
| Game loop and saves | `listen` events for launch, saves, day boundaries, clock, and selected update phases |
| Player warp, menu changes, and rendering | `Warped`, `MenuChanged`, and world/menu drawing with `draw_text` and F8 windows with text and action buttons |
| Game context and player access | `snapshot`, location/season names, item grants, and local warp |
| Configuration, JSON, save and global data | Profile JSON, F8 settings, packaged text and bytes, and per-farm/profile data |
| Translation | Locale files in `assets/i18n` with a default fallback |
| Input | Named button press/release, held-state queries, and suppression |
| Asset loading/editing | PNG textures, TMX/tBIN maps, string dictionaries, selected typed records, and cache invalidation |
| Console commands | Namespaced commands in Stardew chat |
| Pack ownership | `contentPackFor`, `content_packs`, and `pack_bytes` |
| Registry and integration | Required dependencies, loaded checks, and asynchronous Rust-to-Rust messages |
| Multiplayer | Farmer IDs and JSON messages between Juniboot peers running the same mod |
| Update checks | Juniboot library's Nexus update flow with a published `Nexus:<id>` update key |

## Porting a mod in small steps

1. Inventory event handlers, patches, data keys, content targets, named commands, and dependencies in the C# release. Include generated inputs such as Content Patcher rules and other mods' API calls.
2. Create a Rust project. Port pure calculations and configuration structs first. Reuse fixtures with the same inputs and run Rust tests on expected outputs.
3. Translate handlers to `Event` variants. Register only the events that the mod uses. Move work driven by time, menu changes, or warps out of frame callbacks.
4. Choose the data and integration contracts before testing old saves. Rust save keys live under `juniboot/mod-data/<mod-id>/`. Existing SMAPI save keys use a different namespace. In a loaded host farm, use `read_smapi_save(old_id, key)` to read the old JSON. Validate it and write the new value once with `write_save`. Retain existing item, NPC, and location IDs when players depend on them.
5. Verify the port with both a fresh save and a copied existing save. For online mods, include a second player. Check settings, save/reload behavior, interactions with other mods, and frame-time percentiles.
6. Publish the Rust package with target and version details. Keep its Juniboot package ID stable between Rust releases.

## Coverage needed for broader ports

The Rust SDK currently covers the documented contracts above. Mods that use arbitrary managed reflection, Harmony prefixes/transpilers, rich custom menus, typed API proxies to C# mods, custom network synchronization, or dynamic Content Patcher token graphs need additional game-host contracts. Some other event families, such as arbitrary inventory diffs, full mouse/cursor events, and exact world object list changes, also need native subscriptions. The separate Juniboot compatibility profile can run supported existing C# mods during a migration. [Compatibility inventory](MIGRATION_STATUS.md)

## Performance and measurement

Rust code runs as a native library. Juniboot dispatches subscribed events and passes frame snapshots through a typed ABI. Render, input, and network hooks are enabled by the corresponding native subscriptions when a profile uses only native mods. The baker caches prepared maps and textures. These properties reduce specific costs in a port. Time spent in Stardew, graphics work, subscriptions, allocations, and game behavior still affect the result.

For a comparison, use the same release behavior, save, enabled mods, device, graphics settings, and active route. Record first-start and warm launch separately. For stable gameplay, record frame p50, p95, and p99, allocated bytes, and callback time. Publish the raw captures along with measured differences. [Existing Juniboot/SMAPI benchmark methodology](../README.md#performance-comparisons)
