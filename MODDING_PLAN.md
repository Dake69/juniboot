# Juniboot development plan

Juniboot targets Stardew Valley 1.6 and its bundled .NET 6 MonoGame runtime. Stardew Valley 1.6.15 on Steam for macOS is the reference installation for hands-on verification. On Apple Silicon, the game's x64 process runs through Rosetta.

The Rust launcher resolves manifests, dependencies, and texture assets before starting the game. A baked Juniboot profile contains a local game copy, native XNB replacements, and an embedded bootstrap in the managed game assembly. The bootstrap launches the pre-resolved packages from the copied game. The CLI also offers a startup-hook launch for development.

For SMAPI profiles, Juniboot uses the unmodified SMAPI 4.5.2 runtime from the official release. The desktop build verifies the pinned installer and platform payload. The launcher prepares a separate local game copy, sets the profile's enabled package directory as `SMAPI_MODS_PATH`, and captures SMAPI's output. Verify the route with Stardew Valley 1.6.15 on macOS using a disposable profile, a managed SMAPI mod, and a Content Patcher pack. [SMAPI release](https://github.com/Pathoschild/SMAPI/releases/tag/4.5.2) · [SMAPI source](https://github.com/Pathoschild/SMAPI/tree/4.5.2)

The test workflow covers dependency order, startup failures, standalone builds, cache invalidation, and asset loading. Use a disposable XDG profile on macOS or Linux for game verification. Verify changes in the title menu or a dedicated test save. [Build and launch guide](docs/builds.md)

The farm profile uses Stardew Valley's full-map screenshot and farmer renderer on a temporary copy of the selected save or after a native Juniboot save. Test this path with the Hello mod and a disposable copy. The game writes the panorama and the four-frame walk cycle to the launcher's local scene cache. [Stardew Valley map screenshots](https://stardewvalleywiki.com/Options#Screenshots)

Performance work tracks package discovery, dependency resolution, first bake time, cached startup, location transitions, and gameplay frame times separately. Compare the same mod behavior, game version, save, and graphics settings. [Verification history](MODLOG.md)
