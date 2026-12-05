# Diagnose a build or launch

## Find the error

Open the launcher's log after a build or launch fails. You can also find `logs/latest.log` in Juniboot's app storage. A failed bake leaves existing successful builds available. The log shows the package, resource, or dependency that prevented the new build.

Check a package list without launching Stardew:

```sh
./target/release/juniboot scan --json --mods-dir /path/to/mods
```

The result includes `schemaVersion`, the ordered `mods`, and structured `diagnostics`. `discoveryMs` and `resolutionMs` measure discovery and dependency planning. A dependency cycle lists its members, and blocked dependents get separate diagnostics. Fix duplicate IDs, missing dependencies, and invalid manifests before retrying a bake.

For texture errors, verify the in-game asset key, the PNG's location inside its package, and the dimensions reported in the log. If a compiled assembly expects `Assembly.Location`, set `loadFromDisk` in that mod's manifest and rebuild. For missing dependencies, check the mod's `.deps.json` and staged files.

## Read startup timings

The launcher writes `logs/latest-startup.json` for Juniboot profiles after the game exits. A CLI launch can write the same format with `run --report path.json`. The report includes the exit code, the plan, and a startup result. Status values include `loaded`, `failed`, and `dependencyFailed`. `assemblyMs` measures loading the DLL and resolving its entry point. `initializeMs` measures `Initialize()`. `hookMs` measures the time inside Juniboot's managed startup before writing its receipt. A bridge that writes only an acknowledgement appears as `legacy`.

A mod exception is logged and its dependent mods are skipped. The game can still start. Check the in-game F8 panel for a quick view of status and options. A bake error occurs earlier and blocks publication of the new game copy.

## Compare performance

Separate the first build, cached launch, title-screen load, and location transitions when timing the game. Use the same game version, save, graphics settings, and equivalent mod behavior for comparisons. `run --vanilla` starts the original installation with the supplied game arguments and provides a baseline. Log timings inside the loader cover only their documented stages. To compare gameplay, measure actual location transition times and frame-time percentiles in the same scene. [Verification history](../MODLOG.md)
