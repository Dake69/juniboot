#[cfg(feature = "desktop")]
#[path = "smapi/build.rs"]
mod smapi;

fn main() {
    #[cfg(feature = "desktop")]
    desktop::build();
}

#[cfg(feature = "desktop")]
mod desktop {
    use std::{
        env, fs,
        path::{Path, PathBuf},
        process::Command,
    };

    const REFERENCES: &[(&str, &str)] = &[
        ("Stardew Valley.dll", "Stardew%20Valley.dll"),
        ("MonoGame.Framework.dll", "MonoGame.Framework.dll"),
        ("xTile.dll", "xTile.dll"),
        ("StardewValley.GameData.dll", "StardewValley.GameData.dll"),
    ];
    const REFERENCE_REPO: &str = "https://raw.githubusercontent.com/StardewModders/mod-reference-assemblies/0141355fecb8536715ecff22f99374b5e632cbed";

    pub fn build() {
        for path in [
            "Directory.Build.props",
            "bridge/Juniboot.Bridge.csproj",
            "bridge/StartupHook.cs",
            "bridge/RuntimeDiagnostics.cs",
            "bridge/ModSettings.cs",
            "bridge/ModMenu.cs",
            "bridge/ModAssets.cs",
            "bridge/BakedEntry.cs",
            "bridge/NativeMod.cs",
            "bridge/NativeMod.Services.cs",
            "bridge/Compatibility.cs",
            "bridge/CompatibilityContent.cs",
            "bridge/CompatibilityAssets.cs",
            "bridge/CompatibilityReflection.cs",
            "bridge/CompatibilityVersion.cs",
            "bridge/CompatibilityRegistry.cs",
            "bridge/CompatibilityUtilities.cs",
            "bridge/CompatibilityTranslations.cs",
            "bridge/CompatibilityDate.cs",
            "bridge/CompatibilityAssetTypes.cs",
            "bridge/CompatibilityInput.cs",
            "bridge/CompatibilityMultiplayer.cs",
            "bridge/Newtonsoft.LICENSE",
            "bridge/CompatibilityData.cs",
            "bridge/CompatibilityCommands.cs",
            "bridge/CompatibilityContext.cs",
            "bridge/CompatibilityGameLoop.cs",
            "bridge/CompatibilityWorldEvents.cs",
            "baker/Juniboot.Baker.csproj",
            "baker/Program.cs",
            "baker/Compatibility.cs",
            "control/Juniboot.Control.csproj",
            "control/BootSplash.cs",
            "control/NativeGame.cs",
            "control/NativeGame.Services.cs",
            "control/ContinuousDay.cs",
            "control/NativeMeters.cs",
            "control/SeamlessWorld.cs",
            "control/SeamTerrain.cs",
            "control/HighRefresh.cs",
            "control/ControlEntry.cs",
            "control/DeveloperTools.cs",
            "control/DevelopmentAssets.cs",
            "control/PathfindingOptimization.cs",
            "control/ControlMenu.cs",
            "control/ControlSkin.cs",
            "control/TextureBundle.cs",
            "control/TexturePrefetch.cs",
            "control/CompatibilityEvents.cs",
            "control/FarmScene.cs",
            "control/CompatibilityWorldEvents.cs",
            "control/CompatibilityRendering.cs",
            "control/CompatibilityNetworking.cs",
            "control/CompatibilityAssets.cs",
            "control/TiledDisplay.cs",
            "ui",
        ] {
            println!("cargo:rerun-if-changed={path}");
        }
        println!("cargo:rerun-if-env-changed=DOTNET");
        println!("cargo:rerun-if-env-changed=JUNIBOOT_GAME_DIR");
        let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
        crate::smapi::prepare(&output).expect("preparing the bundled SMAPI runtime");
        let references = reference_path(&output);
        let status = Command::new(env::var_os("DOTNET").unwrap_or_else(|| "dotnet".into()))
            .args([
                "build",
                "control/Juniboot.Control.csproj",
                "-c",
                "Release",
                "-o",
            ])
            .arg(&output)
            .env("JUNIBOOT_GAME_DIR", references)
            .status()
            .expect("install the .NET SDK or set DOTNET to build the desktop launcher");
        assert!(
            status.success(),
            "could not build the Juniboot .NET bridge and control panel"
        );
        let status = Command::new(env::var_os("DOTNET").unwrap_or_else(|| "dotnet".into()))
            .args([
                "build",
                "baker/Juniboot.Baker.csproj",
                "-c",
                "Release",
                "-o",
            ])
            .arg(&output)
            .status()
            .expect("install the .NET SDK or set DOTNET to build the Juniboot baker");
        assert!(status.success(), "could not build the Juniboot baker");
        tauri_build::build();
    }

    fn reference_path(output: &Path) -> PathBuf {
        if let Some(path) = env::var_os("JUNIBOOT_GAME_DIR") {
            let path = PathBuf::from(path);
            for candidate in [path.clone(), path.join("Contents/MacOS")] {
                if REFERENCES
                    .iter()
                    .all(|(file, _)| candidate.join(file).is_file())
                {
                    return candidate.canonicalize().expect("resolve JUNIBOOT_GAME_DIR");
                }
            }
            panic!(
                "JUNIBOOT_GAME_DIR must contain Stardew Valley.dll, MonoGame.Framework.dll, xTile.dll and StardewValley.GameData.dll"
            );
        }
        let directory = output.join("stardew-reference");
        fs::create_dir_all(&directory).expect("create Stardew reference directory");
        for (file, url_name) in REFERENCES {
            let destination = directory.join(file);
            if destination.is_file() {
                continue;
            }
            let temporary = destination.with_extension("download");
            let status = Command::new("curl")
                .args([
                    "--fail",
                    "--silent",
                    "--show-error",
                    "--location",
                    "--max-time",
                    "30",
                ])
                .arg(format!("{REFERENCE_REPO}/{url_name}"))
                .arg("--output")
                .arg(&temporary)
                .status()
                .expect("install curl or set JUNIBOOT_GAME_DIR to the Stardew Valley installation");
            assert!(
                status.success(),
                "could not download Stardew references. Set JUNIBOOT_GAME_DIR to use an installed copy"
            );
            fs::rename(temporary, destination).expect("cache Stardew reference assembly");
        }
        directory
    }
}
