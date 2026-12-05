"""Verify that dev reloads edited JSON, PNG and TMX through cached game asset aliases."""

import argparse
from html import escape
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

from smoke import FIXTURE


def png(red):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(bytes([0, red, 12, 34, 255]))) + chunk(b"IEND", b""))


def wait(process, log, marker):
    deadline = time.monotonic() + 180
    while time.monotonic() < deadline:
        output = log.read_text(errors="replace")
        if marker in output:
            return
        if "[Error]" in output or "Unhandled exception" in output or process.poll() is not None:
            break
        time.sleep(0.25)
    raise RuntimeError(f"Missing {marker!r}:\n{log.read_text(errors='replace')}")


def build_native_fixture(work):
    bridge = FIXTURE.parents[1] / "bridge" / "Juniboot.Bridge.csproj"
    source = work / "sdk-source"
    source.mkdir()
    project = source / "Native.csproj"
    project.write_text(f"""<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup><TargetFramework>net6.0</TargetFramework></PropertyGroup>
  <ItemGroup><ProjectReference Include="{escape(str(bridge))}" Private="false" /></ItemGroup>
</Project>""")
    (source / "Entry.cs").write_text("""
using System.Collections.Generic;
using Juniboot;

public static class Entry
{
    public static void Initialize()
    {
        ModAssets.Load("Data/JunibootSdkProbe", () => new Dictionary<string, string> { ["registered"] = "load" });
        ModAssets.Edit<Dictionary<string, string>>("Data/JunibootSdkProbe", data => data["registered"] = "edited");
    }
}
""")
    package = work / "mods" / "Native"
    subprocess.run(["dotnet", "build", str(project), "-c", "Release", "-o", str(package),
                    "-p:NuGetAudit=false"], check=True)
    (package / "juniboot.json").write_text(json.dumps({
        "id": "Juniboot.SdkProbe", "name": "Native SDK probe", "version": "1.0.0",
        "entryDll": "Native.dll", "entryType": "Entry",
    }))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--juniboot", required=True, type=Path)
    parser.add_argument("--game", required=True, type=Path)
    parser.add_argument("--api", required=True, type=Path)
    parser.add_argument("--report", type=Path, help="copy the verified profiler report to this file")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="juniboot-dev-smoke-", ignore_cleanup_errors=True) as directory:
        work = Path(directory).resolve()
        source = work / "source"
        shutil.copytree(FIXTURE, source, ignore=shutil.ignore_patterns("bin", "obj", "__pycache__"))
        package = work / "mods" / "Lifecycle"
        subprocess.run(["dotnet", "build", str(source / "Lifecycle.csproj"), "-c", "Release", "-o", str(package),
                        f"-p:LifecycleGameDir={args.game.resolve()}", f"-p:LifecycleApi={args.api.resolve()}"], check=True)
        shutil.copyfile(source / "manifest.json", package / "manifest.json")
        (package / "probe.png").write_bytes(png(17))
        build_native_fixture(work)
        hello = FIXTURE.parents[1] / "examples" / "Hello" / "Hello.csproj"
        subprocess.run(["dotnet", "build", str(hello), "-c", "Release", "-o", str(work / "mods" / "Hello"),
                        "-p:NuGetAudit=false"], check=True)
        workspace = work / "workspace"
        log_path = work / "game.log"
        command = [str(args.juniboot.resolve()), "dev", "--game-dir", str(args.game.resolve()), "--mods-dir",
                   str(package.parent), "--workspace", str(workspace)]
        subprocess.run([*command, "--check"], check=True)
        invalid = package / "invalid.json"
        invalid.write_text('{"invalid": [}')
        check = subprocess.run([*command, "--check"], capture_output=True, text=True, check=False)
        if check.returncode == 0 or "invalid.json" not in check.stderr:
            raise RuntimeError(f"Validation accepted invalid JSON:\n{check.stdout}\n{check.stderr}")
        invalid.unlink()
        with log_path.open("wb") as log:
            game = subprocess.Popen(command, env={**os.environ, "JUNIBOOT_DEV_PROBE": "1", "JUNIBOOT_PROFILE_CAPTURE": "1"},
                                    stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True)
            try:
                wait(game, log_path, "dev-ready data=registered map=T red=17")
                if "[Hello] Welcome to Stardew Valley!" not in log_path.read_text(errors="replace"):
                    raise RuntimeError("The Hello example failed to initialize.")
                data = package / "probe-assets.json"
                data.write_text('{"value":[}')
                wait(game, log_path, "[Juniboot Dev] Could not apply")
                data.write_text('{"value":"updated"}', encoding="utf-8-sig")
                map_path = package / "probe-map.tmx"
                map_path.write_text(map_path.read_text().replace('name="Outdoors" value="T"', 'name="Outdoors" value="F"'))
                (package / "probe.png").write_bytes(png(209))
                wait(game, log_path, "dev-updated data=updated map=F red=209")
                if game.wait(timeout=10) != 0:
                    raise RuntimeError(log_path.read_text(errors="replace"))
            finally:
                if game.poll() is None:
                    os.killpg(game.pid, signal.SIGTERM)
                    game.wait(timeout=10)

        reports = list((workspace / "diagnostics").glob("juniboot-*.json"))
        if len(reports) != 1:
            raise RuntimeError(f"Expected a single profiler report:\n{log_path.read_text()}")
        report = json.loads(reports[0].read_text())
        metrics = report["Performance"]["Metrics"]
        if not any(item["Kind"] == "asset load" and item["Owner"] == "Juniboot.LifecycleProbe" for item in metrics):
            raise RuntimeError("The profiler missed the test mod's asset loads.")
        if not any(item["Kind"] == "asset edit" and item["Owner"] == "Juniboot.SdkProbe" for item in metrics):
            raise RuntimeError("The profiler missed the native asset edit.")
        if not any(item["Action"] == "dev reloaded" for item in report["Assets"]):
            raise RuntimeError("Asset diagnostics missed development changes.")
        if args.report is not None:
            shutil.copyfile(reports[0], args.report)
        print("Hello, native asset SDK, developer tools, profiler attribution and JSON/PNG/TMX reload verified.")


if __name__ == "__main__":
    main()
