# Two Rust Mods for Juniboot

Both mods require a Juniboot build from this repository with the extended Rust SDK. The ZIP files in `dist/` target Intel Stardew Valley on Mac, including Apple Silicon through Rosetta. Import the archives through **Mods → Import archive**, enable the mods in a **Juniboot** profile, and launch Stardew.

## Round the Clock

**Round the Clock** lets you play past 2:00 a.m. At 6:00 a.m., Stardew runs its normal day rollover and saves the farm. In a persistent location, the farmer stays in place and retains their health and energy. From temporary mine and volcano floors, the farmer returns to the farm before the world updates. You can still sleep in bed at any time.

The mod is designed for single-player. You can toggle it under **F8 → Round the Clock** or check its status with `/roundtheclock`. If you disable it after 2:00 a.m., the change takes effect after dawn. Stardew still shows the save screen and runs its normal morning events. The game controls schedules and shop hours.

The Rust mod requests the `continuous_days` policy. Juniboot changes the game clock conditions and starts the normal day rollover at 6:00 a.m. Its hooks check the game methods before applying the changes. [Mod source](../examples/RoundTheClock/src/lib.rs) · [Game clock integration](../control/ContinuousDay.cs)

## Perfection Meter

**Perfection Meter** shows a HUD bar as soon as the farm loads. The `/perfection` command shows the base percentage, the number of Perfection Waivers bought from Fizz, and progress in 11 categories. You can hide the bar under **F8 → Perfection Meter**.

Juniboot uses the same calculation as Stardew’s Perfection Tracker and includes purchased waivers. Each category shows its own completion percentage. Stardew determines how much it contributes to the overall score. The mod refreshes the value when game time changes, after loading or saving, or when you run the command. The renderer draws the cached value. [Mod source](../examples/PerfectionMeter/src/lib.rs) · [HUD and counters](../control/NativeMeters.cs) · [Perfection in Stardew Valley](https://stardewvalleywiki.com/Perfection)

## In-game verification

In Stardew Valley 1.6.15 on macOS, the farmer remained active at 4:00 a.m. and reached day two in Pelican Town at the same position. Health and energy matched their values before dawn. The day-two save reopened successfully in a new game process. On a disposable farm, the test set seven waivers and verified that the HUD’s 7.0% matched Stardew’s calculation. No SMAPI assemblies were loaded during the run.

## Build from source

```sh
juniboot studio build examples/RoundTheClock --game-dir "$GAME"
juniboot studio build examples/PerfectionMeter --game-dir "$GAME"
```

The commands print the paths to the built packages. You can import the packages as folders. For a separate manual test, copy both package folders into a `test-mods` directory and run them in a dedicated profile.

```sh
juniboot run --game-dir "$GAME" --mods-dir ./test-mods --bake-cache ./bakes \
  --profile-dir ./showcase-test --control-settings ./showcase-test/mod-settings.json
```
