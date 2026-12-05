"""Build and run native Rust mods on an isolated Stardew farm, then reload the save."""

import argparse
import json
import os
from pathlib import Path
import shutil
import signal
import struct
import subprocess
import tempfile
import time
import zlib

FILES = Path(__file__).resolve().parent


def fixture_png():
    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

    header = struct.pack(">IIBBBBB", 16, 16, 8, 6, 0, 0, 0)
    pixels = (b"\x00" + bytes((35, 122, 60, 200)) * 16) * 16
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(pixels)) + chunk(b"IEND", b"")


def prepare(args, root):
    root.mkdir(exist_ok=True, parents=True)
    mods = root / "mods"
    driver = mods / "driver"
    driver.mkdir(parents=True)
    source = root / "driver"
    source.mkdir()
    for name in ("Driver.cs", "Driver.csproj"):
        shutil.copyfile(FILES / name, source / name)
    subprocess.run(["dotnet", "build", str(source / "Driver.csproj"), "-c", "Release", "-o", str(driver),
                    f"-p:GameFiles={args.game}", f"-p:HarmonyFile={args.harmony}"], check=True)
    (driver / "juniboot.json").write_text(json.dumps({
        "id": "test.driver", "name": "Native test driver", "version": "0.1.0",
        "entryDll": "Driver.dll", "entryType": "Driver",
    }))
    pack = mods / "owned-pack"
    (pack / "assets").mkdir(parents=True)
    (pack / "juniboot.json").write_text(json.dumps({
        "id": "test.owned-pack", "name": "Owned data", "version": "0.1.0", "contentPackFor": "test.native-probe",
    }))
    (pack / "assets/message.txt").write_text("Owned content")
    probe = root / "probe"
    subprocess.run([args.juniboot, "studio", "new", probe, "--id", "test.native-probe", "--name", "Native Probe"], check=True)
    shutil.copyfile(FILES / "Probe.rs", probe / "src/lib.rs")
    assets = probe / "assets"
    (assets / "probe.png").write_bytes(fixture_png())
    (assets / "example.bin").write_bytes(b"\x00\x01\xff")
    (assets / "config.json").write_text('{"configured":1}')
    (assets / "i18n").mkdir()
    (assets / "i18n/default.json").write_text('{"probe":"Native probe"}')
    shutil.copyfile(FILES.parent / "game-lifecycle/probe-map.tmx", assets / "probe.tmx")
    ledger = root / "farm-ledger"
    subprocess.run([args.juniboot, "studio", "new", ledger, "--id", "juniboot.farm-ledger",
                    "--name", "Farm Ledger", "--template", "workshop"], check=True)
    for project in (probe, ledger):
        package = subprocess.check_output([args.juniboot, "studio", "build", project,
                                           "--game-dir", args.game], text=True).strip()
        shutil.copytree(package, mods / Path(package).name)


def play(args, root, reload):
    profile = root / "profile"
    log = root / ("reload.log" if reload else "create.log")
    env = {**os.environ, "JUNIBOOT_RUST_PROFILE": str(profile), "JUNIBOOT_RUST_RELOAD": "1" if reload else "0",
           "JUNIBOOT_NEXUS_API_KEY": "unused-smoke-test-value"}
    command = [args.juniboot, "run", "--game-dir", args.game, "--mods-dir", root / "mods",
               "--profile-dir", profile, "--bake-cache", root / "cache",
               "--control-settings", root / "settings.json"]
    with log.open("wb") as stream:
        process = subprocess.Popen(command, env=env, stdin=subprocess.DEVNULL,
                                   stdout=stream, stderr=stream, start_new_session=True)
        try:
            deadline = time.monotonic() + 120
            while process.poll() is None and time.monotonic() < deadline:
                output = log.read_text(errors="replace")
                if any(marker in output for marker in ("NATIVE-SDK DONE", "Stopped Rust callbacks",
                                                       "Failed to initialize", "Unhandled exception")):
                    break
                time.sleep(0.25)
        finally:
            if process.poll() is None:
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    os.killpg(process.pid, signal.SIGTERM)
                    process.wait(timeout=10)
    output = log.read_text(errors="replace")
    common = ("NATIVE-SDK owned package verified", "NATIVE-SDK deferred message",
              "NATIVE-SDK world overlay", "NATIVE-SDK input state", "NATIVE-SDK DONE")
    expected = (*common, "NATIVE-SDK reloaded data", "NATIVE-SDK warped to town") if reload else (
        *common, "NATIVE-SDK texture, map, and data record verified", "NATIVE-SDK saving",
    )
    for marker in expected:
        if marker not in output:
            raise RuntimeError(f"Missing {marker!r} in {log}:\n{output}")
    print(f"{log.stem}: native Rust SDK verified")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("juniboot", "game", "harmony"):
        parser.add_argument("--" + name, type=lambda path: Path(path).resolve(), required=True)
    parser.add_argument("--output", type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="juniboot-rust-") as directory:
        root = args.output or Path(directory).resolve()
        prepare(args, root)
        play(args, root, False)
        play(args, root, True)


if __name__ == "__main__":
    main()
