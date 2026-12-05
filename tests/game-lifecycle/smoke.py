"""Exercise the Juniboot-compatible save lifecycle against an installed copy of Stardew."""

import argparse
import os
from pathlib import Path
import shutil
import signal
import subprocess
import tempfile
import time

FIXTURE = Path(__file__).resolve().parent
CREATE = (
    "load-stage=None->CreatedBasicInfo", "load-stage=CreatedBasicInfo->CreatedInitialLocations",
    "load-stage=CreatedInitialLocations->CreatedLocations", "creating ready=False", "create-data=17",
    "load-stage=CreatedLocations->CreatedSaveFile", "created", "load-stage=CreatedSaveFile->Loaded", "load-stage=Loaded->Ready",
    "loaded ready=True host=True screen=0 per-screen=4 data=17 deleted=False",
    "location-data=created", "save-path=True", "day-started=1", "command=juniboot_probe alpha|two words",
    "clock=600->610", "warp-out layers=3", "rendering-world", "rendered-world", "npc-added=Abigail",
    "npc-removed=Abigail", "opened-menu", "rendered-menu", "closed-menu", "warp-home", "sleeping",
    "day-ending=high", "day-ending=normal", "day-ending=low",
    "saving=2", "saved=2", "day-started=2",
)
RELOAD = (
    "loading-existing=", "activating-slot", "load-stage=None->SaveParsed", "parsed-data=42 ready=False",
    "load-stage=SaveParsed->SaveAddedLocations",
    "load-stage=SaveAddedLocations->SaveLoadedBasicInfo", "load-stage=SaveLoadedBasicInfo->SaveLoadedLocations",
    "load-stage=SaveLoadedLocations->Preloaded", "load-stage=Preloaded->Loaded", "load-stage=Loaded->Ready",
    "loaded ready=True host=True screen=0 per-screen=4 data=42 deleted=True", "location-data=restored", "early-data=73",
    "save-path=True",
    "day-started=2", "command=juniboot_probe alpha|two words",
)


def run_game(args, work, case, markers):
    profile = work / "profile"
    log_path = work / f"{case}.log"
    env = {
        **os.environ,
        "JUNIBOOT_PROBE_PROFILE": str(profile),
        "JUNIBOOT_PROBE_RELOAD": "1" if case == "reload" else "0",
    }
    command = [
        str(args.juniboot.resolve()), "run", "--compatible-mods",
        "--game-dir", str(args.game.resolve()), "--mods-dir", str(work / "mods"),
        "--profile-dir", str(profile), "--bake-cache", str(work / "cache"),
        "--control-settings", str(work / "settings.json"),
    ]
    with log_path.open("wb") as log:
        game = subprocess.Popen(command, env=env, stdin=subprocess.DEVNULL,
                                stdout=log, stderr=log, start_new_session=True)
        try:
            deadline = time.monotonic() + 180
            while game.poll() is None and time.monotonic() < deadline:
                output = log_path.read_text(errors="replace")
                if any(marker in output for marker in ("LIFECYCLE returned=False DONE", "[Error]", "Failed to initialize")):
                    break
                time.sleep(0.25)
        finally:
            if game.poll() is None:
                try:
                    game.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    os.killpg(game.pid, signal.SIGTERM)
                    game.wait(timeout=10)
    output = log_path.read_text(errors="replace")
    offset = 0
    for marker in ("launched=True upstream=False", "api=4.5.2+juniboot platform=True game-path=True",
                   "command-owner=Juniboot.LifecycleProbe duplicate=True", "early-asset=registered", "tick-before=0",
                   "second-before=True", "second=True",
                   *markers, "load-stage=Ready->ReturningToTitle", "load-stage=ReturningToTitle->None",
                   "title-save-cleared=True", "returned=False DONE"):
        line = "LIFECYCLE " + marker
        offset = output.find(line, offset)
        if offset < 0:
            raise RuntimeError(f"Missing event {marker!r} in {case}:\n{output}")
        offset += len(line)
    print(f"{case}: save lifecycle verified")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--juniboot", required=True, type=Path)
    parser.add_argument("--game", required=True, type=Path, help="directory containing Stardew Valley.dll")
    parser.add_argument("--api", required=True, type=Path, help="original StardewModdingAPI.dll, used for compilation")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="juniboot-lifecycle-") as directory:
        work = Path(directory).resolve()
        source = work / "source"
        shutil.copytree(FIXTURE, source, ignore=shutil.ignore_patterns("bin", "obj", "__pycache__"))
        package = work / "mods" / "Lifecycle"
        subprocess.run(
            ["dotnet", "build", str(source / "Lifecycle.csproj"), "-c", "Release", "-o", str(package),
             f"-p:LifecycleGameDir={args.game.resolve()}", f"-p:LifecycleApi={args.api.resolve()}"],
            check=True,
        )
        shutil.copyfile(source / "manifest.json", package / "manifest.json")
        run_game(args, work, "create", CREATE)
        run_game(args, work, "reload", RELOAD)


if __name__ == "__main__":
    main()
