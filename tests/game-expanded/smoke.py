"""Run the original Stardew Valley Expanded packages through Juniboot on an isolated farm."""

import argparse
import os
from pathlib import Path
import shutil
import signal
import subprocess
import tempfile
import time

FIXTURE = Path(__file__).resolve().parent
MODS = (
    "FlashShifter.SVECode", "Pathoschild.ContentPatcher", "Esca.FarmTypeManager",
    "FlashShifter.SVE-FTM", "FlashShifter.StardewValleyExpandedCP",
)
FRONTIER_MODS = (
    "FlashShifter.SVE-IF2R-FTM", "flashshifter.immersivefarm2remastered",
    "Aimon111.WitchSwampOverhaulCP", "Aimon111.WitchSwampOverhaulFTM",
    "AimonsWitchSwampOverhaulPatches",
    "flashshifter.GrampletonFields", "LucyTheDove.ASF", "LucyTheDove.ASF.Code",
    "LucyTheDove.EvelynExpansion", "LucyTheDove.LettersOfEphemera",
    "LucyTheDove.LinusExpansion", "LucyTheDove.PennyExpansion", "LucyTheDove.WillyExpansion",
)
GAME_ERRORS = ("[Error]", "[Juniboot] Failed to initialize", "Unhandled exception.")


def run_game(args, work, case):
    profile = work / "profile"
    log_path = work / f"{case}.log"
    command = [
        str(args.juniboot.resolve()), "run", "--compatible-mods",
        "--game-dir", str(args.game.resolve()), "--mods-dir", str(work / "mods"),
        "--profile-dir", str(profile), "--bake-cache", str(work / "cache"),
        "--control-settings", str(work / "settings.json"),
    ]
    env = {
        **os.environ,
        "JUNIBOOT_EXPANDED_PROFILE": str(profile),
        "JUNIBOOT_EXPANDED_RELOAD": "1" if case == "reload" else "0",
        "JUNIBOOT_EXPANDED_FRONTIER": "1" if args.frontier else "0",
    }
    with log_path.open("wb") as log:
        game = subprocess.Popen(command, env=env, stdin=subprocess.DEVNULL,
                                stdout=log, stderr=log, start_new_session=True)
        try:
            deadline = time.monotonic() + 300
            while game.poll() is None and time.monotonic() < deadline:
                output = log_path.read_text(errors="replace")
                if any(marker in output for marker in ("EXPANDED done", *GAME_ERRORS)):
                    break
                time.sleep(0.5)
            if game.poll() is None and "EXPANDED done" in log_path.read_text(errors="replace"):
                try:
                    game.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    pass
        finally:
            if game.poll() is None:
                os.killpg(game.pid, signal.SIGTERM)
                game.wait(timeout=10)

    output = log_path.read_text(errors="replace")
    if any(marker in output for marker in GAME_ERRORS):
        raise RuntimeError(f"Expanded {case} reported a game error:\n{output}")
    markers = [
        *(f"Loaded {mod} " for mod in MODS),
        "API found: Content Patcher (CP).",
        "Generating monsters for content pack: Stardew Valley Expanded Farm Type Manager",
        "Spawned ",
        "EXPANDED monster-sprite=",
        f"EXPANDED world mode={case} sophia=Sophia vineyard=Custom_BlueMoonVineyard",
        "upstream=False",
        "EXPANDED in-vineyard layers=9",
        *(("EXPANDED save-completed", "EXPANDED day-two") if case == "create" else ("EXPANDED screenshot=",)),
        "EXPANDED done",
    ]
    if args.frontier:
        markers.extend((
            *(f"Loaded {mod} " for mod in FRONTIER_MODS),
            "Generating forage for content pack: Stardew Valley Expanded Forage Locations - Immersive Farm 2",
            "EXPANDED frontier content loaded",
            "EXPANDED in-grampleton 194x156",
            "EXPANDED in-witch-swamp",
        ))
        if case == "reload":
            markers.extend(("EXPANDED grampleton-screenshot=", "EXPANDED distant-lands-introduction"))
    for marker in markers:
        if marker not in output:
            raise RuntimeError(f"Missing {marker!r} in {case}:\n{output}")
    print(f"{case}: original Expanded packages and world verified")


def build_probe(args, work):
    source = work / "source"
    shutil.copytree(FIXTURE, source, ignore=shutil.ignore_patterns("bin", "obj", "__pycache__"))
    shutil.copytree(args.mods.resolve(), work / "mods")
    package = work / "mods" / "ExpandedProbe"
    subprocess.run(
        ["dotnet", "build", str(source / "Expanded.csproj"), "-c", "Release", "-o", str(package),
         f"-p:ExpandedGameDir={args.game.resolve()}", f"-p:ExpandedApi={args.api.resolve()}"],
        check=True,
    )
    shutil.copyfile(source / "manifest.json", package / "manifest.json")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--juniboot", required=True, type=Path)
    parser.add_argument("--game", required=True, type=Path, help="directory containing Stardew Valley.dll")
    parser.add_argument("--api", required=True, type=Path, help="original StardewModdingAPI.dll, used for compilation")
    parser.add_argument("--mods", required=True, type=Path, help="directory containing the original mod packages")
    parser.add_argument("--frontier", action="store_true", help="also drive and verify the Valley Frontier modpack")
    parser.add_argument("--output", type=Path, help="new directory in which to keep the reports and screenshot")
    args = parser.parse_args()

    def verify(work):
        build_probe(args, work)
        run_game(args, work, "create")
        run_game(args, work, "reload")

    if args.output is None:
        with tempfile.TemporaryDirectory(prefix="juniboot-expanded-") as directory:
            verify(Path(directory).resolve())
    else:
        work = args.output.resolve()
        work.mkdir(parents=True)
        verify(work)


if __name__ == "__main__":
    main()
