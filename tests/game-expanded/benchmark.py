"""Compare Juniboot and bundled SMAPI on cloned saves and the same Expanded route."""

import argparse
import json
import os
from pathlib import Path
import shutil
import signal
import statistics
import subprocess
import time

from smoke import build_probe


def run_trial(args, work, mode, trial):
    run = work / f"{mode}-{trial}"
    profile = run / "profile"
    saves = profile / "config" / "StardewValley" / "Saves"
    saves.mkdir(parents=True)
    shutil.copytree(args.save, saves / args.save.name)

    result_path = run / "measurements.json"
    base = work / ("smapi" if mode == "smapi" else "juniboot")
    command = [
        str(args.juniboot), "run", "--game-dir", str(args.game),
        "--mods-dir", str(base / "mods"), "--profile-dir", str(profile),
    ]
    if mode != "smapi":
        command += ["--bake-cache", str(base / "cache"), "--compatible-mods",
                    "--control-settings", str(run / "settings.json"), "--asset-cache", str(base / "assets")]
    else:
        command += ["--smapi-cache", str(base / "cache")]

    env = {
        **os.environ,
        "JUNIBOOT_EXPANDED_PROFILE": str(profile),
        "JUNIBOOT_EXPANDED_RELOAD": "1",
        "JUNIBOOT_BENCHMARK_RESULT": str(result_path),
    }
    env.pop("JUNIBOOT_PROFILE_CAPTURE", None)
    if mode != "smapi":
        env["JUNIBOOT_PREFETCH"] = "0" if mode == "juniboot-baseline" else "1"
        env["JUNIBOOT_PATH_QUEUE"] = "1" if mode == "juniboot-path" else "0"
        if args.capture_juniboot:
            env["JUNIBOOT_PROFILE_CAPTURE"] = "1"

    log_path = run / "game.log"
    with log_path.open("wb") as log:
        process = subprocess.Popen(command, env=env, stdin=subprocess.DEVNULL,
                                   stdout=log, stderr=log, start_new_session=True)
        try:
            deadline = time.monotonic() + args.timeout
            while process.poll() is None and time.monotonic() < deadline:
                if "EXPANDED done" in log_path.read_text(errors="replace"):
                    try:
                        process.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        pass
                    break
                time.sleep(0.5)
        finally:
            if process.poll() is None:
                os.killpg(process.pid, signal.SIGTERM)
                process.wait(timeout=10)

    output = log_path.read_text(errors="replace")
    if ("EXPANDED done" not in output or "EXPANDED benchmark-completed" not in output
            or not result_path.is_file() or "Unhandled exception." in output):
        raise RuntimeError(f"{mode} did not complete the route. See {log_path}")
    expected_upstream = "True" if mode == "smapi" else "False"
    if f"upstream={expected_upstream}" not in output:
        raise RuntimeError(f"{mode} ran with an unexpected loader. See {log_path}")

    if mode == "juniboot-path" and "NPC schedule queue optimization installed." not in output:
        raise RuntimeError(f"The experimental pathfinding optimization was unavailable. See {log_path}")
    result = json.loads(result_path.read_text())
    if [stage["location"] for stage in result["legs"]] != ["Farm", "Town", "Custom_BlueMoonVineyard"]:
        raise RuntimeError(f"{mode} did not complete the expected route. See {result_path}")
    if not any(result["schedules"]["signatures"]):
        raise RuntimeError(f"{mode} did not resolve any schedule test paths. See {result_path}")
    return result


def summarize(results):
    def median(records, key):
        return round(statistics.median(record[key] for record in records), 2)

    summary = {}
    for mode, runs in results.items():
        summary[mode] = {
            "runs": len(runs),
            "titleStartupMs": median(runs, "titleStartupMs"),
            "saveLoadMs": median(runs, "saveLoadMs"),
            "scheduleProbeMs": median([run["schedules"] for run in runs], "durationMs"),
            "schedulePathLengths": [run["schedules"]["lengths"] for run in runs],
            "scheduleSignatures": [run["schedules"]["signatures"] for run in runs],
            "legs": [],
        }
        for index, leg in enumerate(runs[0]["legs"]):
            records = [run["legs"][index] for run in runs]
            summary[mode]["legs"].append({
                "location": leg["location"],
                **{name: median(records, name) for name in ("transitionMs", "p50Ms", "p95Ms", "p99Ms",
                                                           "allocatedBytes", "gen0Collections", "gen1Collections",
                                                           "gen2Collections")},
                "viewports": sorted({(record["width"], record["height"]) for record in records}),
            })
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--juniboot", required=True, type=Path)
    parser.add_argument("--game", required=True, type=Path)
    parser.add_argument("--api", required=True, type=Path, help="SMAPI reference DLL used for compilation")
    parser.add_argument("--mods", required=True, type=Path)
    parser.add_argument("--save", required=True, type=Path, help="the directory of a single Expanded save")
    parser.add_argument("--output", required=True, type=Path, help="new directory for both profiles and the reports")
    parser.add_argument("--repeat", type=int, default=3)
    parser.add_argument("--mode", choices=("both", "juniboot", "smapi"), default="both")
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument("--compare-optimizations", action="store_true",
                        help="also measure Juniboot with prefetch disabled and with the experimental pathfinding queue")
    parser.add_argument("--capture-juniboot", action="store_true", help="collect an extra profiler report for diagnosis")
    args = parser.parse_args()
    if args.repeat < 1:
        parser.error("--repeat must be positive")
    for field in ("game", "juniboot", "mods", "api", "save", "output"):
        setattr(args, field, getattr(args, field).resolve())
    if not (args.save / args.save.name).is_file() or not (args.save / "SaveGameInfo").is_file():
        parser.error("--save must point to an existing Stardew save directory")
    args.output.mkdir(parents=True)
    executables = args.output / "launcher"
    executables.mkdir()
    executable = executables / args.juniboot.name
    shutil.copy2(args.juniboot, executable)
    args.juniboot = executable
    modes = ["juniboot", "smapi"] if args.mode == "both" else [args.mode]

    for mode in modes:
        (args.output / mode).mkdir()
        build_probe(args, args.output / mode)
    if args.compare_optimizations:
        if "juniboot" not in modes:
            parser.error("--compare-optimizations requires a Juniboot run")
        modes.extend(["juniboot-baseline", "juniboot-path"])

    results = {mode: [] for mode in modes}
    for trial in range(1, args.repeat + 1):
        for mode in modes if trial % 2 else reversed(modes):
            print(f"{mode} run {trial}/{args.repeat}", flush=True)
            results[mode].append(run_trial(args, args.output, mode, trial))
    summary = summarize(results)
    all_viewports = {tuple(viewport) for mode in summary.values() for leg in mode["legs"]
                     for viewport in leg["viewports"]}
    route_signatures = {tuple(signatures) for mode, result in summary.items() if mode.startswith("juniboot")
                        for signatures in result["scheduleSignatures"]}
    report = {
        "sameJunibootSchedulePaths": len(route_signatures) == 1 if route_signatures else None,
        "metric": "In-game milliseconds. Route runs after 120 warm-up world draws. "
                  "Frame intervals come from RenderedWorld. Transition ends on the first world draw.",
        "sameViewport": len(all_viewports) == 1,
        "junibootProfilerEnabled": args.capture_juniboot,
        "results": summary,
    }
    (args.output / "comparison.json").write_text(json.dumps(report, indent=2))
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
