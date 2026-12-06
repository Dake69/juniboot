# Build and launch a profile

## Build from the launcher

Choose a Juniboot launch profile and click Play. A first build copies the installed game and validates the entire selected profile. It compiles PNG replacements into XNB resources and writes them into the copy. It also integrates the selected mod entry assemblies and their startup plan. Future launches reuse a matching build.

Use Settings to open Juniboot's storage folder. Generated games live in `profiles/<id>/builds/<fingerprint>/`. On macOS, each build contains a local `Stardew Valley.app` bundle. Windows and Linux builds contain the game's native executable in the `Stardew Valley` directory. A changed installation, launcher runtime, or package produces a new build. The fingerprint uses file paths, sizes, and modification times for the installation and staged package files. Previewing a package change with the same version requires updating the actual files in the staged profile or importing a new package version.

Keep the original installation as the input for later builds. The launcher keeps successful older builds in the profile's `builds` directory. After closing the game, you can delete a generated build you no longer use. The next launch recreates it if needed. The mod library, profile settings, and isolated saves live outside that directory. Your original Steam installation remains available for regular launches and updates.

On macOS and Linux, enable **Separate saves** in the profile editor to keep XDG data and config under that profile. Opening a generated game directly uses the normal save locations unless you set the XDG environment yourself. A launcher-managed session uses `profiles/<id>/mod-settings.json` for Juniboot Control. A standalone game uses `Juniboot/mod-settings.json` next to the game executable.

In **Profiles**, use **Export as modpack** to write a ZIP containing the selected packages and profile metadata. Keep generated game builds local because they contain original game files.

## Launch a Juniboot compatibility profile

Choose **Juniboot compatibility (experimental)** and enable the original packages alongside any Juniboot packages. Juniboot reads the original manifests and checks each DLL before publishing a local copy. It rewrites assembly references in the staged copies and launches the original Stardew executable with Juniboot's startup code. The resulting build uses Juniboot's implementation of the supported API.

Compatible mods initialize after Stardew loads its base content. The API covers game and save events, mod settings, translations, keybinds, and game assets. Content Patcher can load and edit game data, images, and maps. Farm Type Manager can discover assets supplied by another mod. Namespaced mod messages between Juniboot peers travel through Stardew's network connection. Registered commands are available through the in-game chat as `/command`.

Rust prepares TMX maps as TBIN and decodes package PNGs to compressed premultiplied RGBA during the bake. Juniboot reuses that work when the profile inputs stay the same. Profile configuration and JSON writes live under `profiles/<id>/compatibility/<mod-id>/`. The save data API writes through Stardew's own saves.

For Expanded 1.15.11, enable **Stardew Valley Expanded**, its **Content Patcher** and **Farm Type Manager** content packs, **Content Patcher 2.9.1**, and **Farm Type Manager 1.26.1**. Launch the profile in Juniboot compatibility mode. Open **Log** for package and DLL diagnostics. [Expanded verification](MIGRATION_STATUS.md)

Use `juniboot scan --compatible-mods --mods-dir ./mods` to check package manifests and required dependencies. Append `--compatible-mods` to `bake` or `run --bake-cache` to check DLL contracts and build with the same mode.

Run the live save and world event smoke test on macOS or Linux using the desktop-enabled CLI and the API DLL from a local SMAPI installation. The compiler also reads the interface assembly in its sibling `smapi-internal/` directory. The test visits a custom location, checks NPC and rendering events, and reopens the disposable farm in a second Stardew process.

```sh
python3 tests/game-lifecycle/smoke.py \
  --juniboot target/debug/juniboot \
  --game "/path/to/Stardew Valley/Contents/MacOS" \
  --api "/path/to/StardewModdingAPI.dll"
```

## Launch a SMAPI profile

Choose **SMAPI (bundled)** as the profile's loader. Import a mod's original ZIP or folder and enable it along with its dependencies. Content packs need their corresponding loader mod, such as Content Patcher, in the same profile. SMAPI reads the original manifests and handles dependency order and load errors.

The first launch prepares a copy of the selected Stardew installation under `smapi-builds/` in Juniboot's data folder. Profiles using that installation share the game copy and each profile has its own enabled packages. **Separate saves** continues to set profile-specific XDG paths on macOS and Linux. Use **Log** to see SMAPI's startup and mod diagnostics. The bundled runtime is SMAPI 4.5.2 for Stardew 1.6.14 or later. [SMAPI release](https://github.com/Pathoschild/SMAPI/releases/tag/4.5.2)

## Build from the terminal

Build the Rust CLI and the managed tools. Set `JUNIBOOT_GAME_DIR` to the directory containing the game's managed assemblies for the control project and game events. On macOS, this is usually `Contents/MacOS` inside the installation. The Hello sample only uses the standalone Juniboot interfaces.

```sh
cargo build --locked --release
JUNIBOOT_GAME_DIR="/path/to/Stardew Valley/Contents/MacOS" \
  dotnet build control/Juniboot.Control.csproj -c Release -o .juniboot-tools
dotnet build baker/Juniboot.Baker.csproj -c Release -o .juniboot-tools
dotnet build examples/Hello/Hello.csproj -c Release
```

Build a standalone copy. The output path must be new. Pass a `.app` path for a macOS application bundle.

```sh
./target/release/juniboot bake \
  --game-dir "/path/to/Stardew Valley" \
  --mods-dir examples/Hello/bin/Release/net6.0 \
  --tools-dir .juniboot-tools \
  --output "local-builds/Stardew Valley Juniboot.app"
```

Open the resulting app on macOS. On Windows or Linux, use the generated game's executable and start it from its own directory. The build carries a copy of the original game's platform runtime and retains its normal platform dependencies.

You can also pass a generated game to `juniboot run --game-dir` to collect a report or use an isolated test profile.

Use `run --bake-cache` to build on demand, reuse an existing build, and start it with a diagnostic report. On macOS or Linux, `--profile-dir` keeps test saves separate.

```sh
./target/release/juniboot run \
  --game-dir "/path/to/Stardew Valley" \
  --mods-dir examples/Hello/bin/Release/net6.0 \
  --tools-dir .juniboot-tools \
  --bake-cache local-builds/cache \
  --asset-cache local-builds/textures \
  --profile-dir .juniboot-profile \
  --report startup.json
```

For rapid iteration, `run --bootstrap` starts the original installation with the startup hook and loads the package directories directly. Add `--control-settings` to enable the in-game panel on this path. The path also supports loading texture replacements from a prepared memory bundle.

```sh
./target/release/juniboot run \
  --game-dir "/path/to/Stardew Valley" \
  --mods-dir examples/Hello/bin/Release/net6.0 \
  --bootstrap .juniboot-tools/Juniboot.Bridge.dll \
  --control-settings .juniboot-profile/mod-settings.json \
  --profile-dir .juniboot-profile
```

`--game-dir` accepts the assembly directory or the macOS app bundle. The CLI uses `juniboot.exe` on Windows. The desktop launcher includes the managed tools and supplies them automatically when building a profile.
