use std::collections::BTreeMap;
use std::fs;
#[cfg(feature = "desktop")]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use anyhow::{Context, Result, ensure};
use clap::{Args, Subcommand, ValueEnum};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::native_target::{ABI, Target};

const METADATA: &str = ".juniboot-studio.json";
const MANIFEST: &str = "Cargo.toml";
const SOURCE: &str = "src/lib.rs";
const SDK: &str = include_str!("../sdk/rust/src/lib.rs");
const SDK_SERVICES: &str = include_str!("../sdk/rust/src/services.rs");
const SDK_MANIFEST: &str = include_str!("../sdk/rust/Cargo.toml");
const OUTPUT_LIMIT: usize = 96 * 1024;

#[derive(Clone, Copy, Deserialize, Serialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Template {
    Starter,
    Morning,
    Command,
    Workshop,
}

impl Template {
    fn source(self, id: &str) -> String {
        match self {
            Self::Starter => include_str!("../sdk/rust/templates/starter.rs").to_owned(),
            Self::Morning => include_str!("../sdk/rust/templates/morning.rs").to_owned(),
            Self::Workshop => {
                let name = id.replace(['.', '-'], "_");
                include_str!("../examples/RustWorkshop/src/lib.rs")
                    .replace("\"farm_ledger\"", &format!("\"{name}\""))
            }
            Self::Command => {
                let name = id.replace(['.', '-'], "_");
                include_str!("../sdk/rust/templates/command.rs").replace("__COMMAND__", &name)
            }
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Project {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) template: Template,
    #[serde(default = "original_abi")]
    pub(crate) abi: u32,
    #[serde(flatten)]
    options: PackageOptions,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct PackageOptions {
    #[serde(skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    author: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    dependencies: Vec<crate::mods::Dependency>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    update_keys: Vec<String>,
}

fn original_abi() -> u32 {
    1
}

impl Project {
    pub(crate) fn new(id: String, name: String, template: Template) -> Self {
        Self {
            id,
            name,
            template,
            abi: ABI,
            options: PackageOptions::default(),
        }
    }

    fn read(path: &Path) -> Result<Self> {
        fs::read(path.join(METADATA))
            .context("Open a project created by Mod Studio")
            .and_then(|bytes| serde_json::from_slice(&bytes).context("Reading project metadata"))
    }
}

#[cfg(feature = "desktop")]
#[derive(Serialize)]
pub(crate) struct Document {
    pub(crate) text: String,
    pub(crate) revision: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Build {
    pub(crate) ok: bool,
    pub(crate) diagnostics: String,
    pub(crate) target: String,
    pub(crate) package: Option<PathBuf>,
}

#[derive(Args)]
pub(crate) struct StudioArgs {
    #[command(subcommand)]
    command: Operation,
}

#[derive(Subcommand)]
enum Operation {
    /// Create a Rust mod project with a local copy of the SDK.
    New {
        path: PathBuf,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: String,
        #[arg(long, value_enum, default_value_t = Template::Starter)]
        template: Template,
    },
    /// Type-check a Rust mod for the target game architecture.
    Check(BuildArgs),
    /// Build a release library and create an installable Juniboot package.
    Build(BuildArgs),
}

#[derive(Args)]
struct BuildArgs {
    path: PathBuf,
    #[arg(long, required_unless_present = "target", conflicts_with = "target")]
    game_dir: Option<PathBuf>,
    #[arg(long)]
    target: Option<String>,
}

impl BuildArgs {
    fn target(&self) -> Result<Target> {
        if let Some(target) = &self.target {
            return Target::parse(target);
        }
        let game = crate::launch::game_directory(
            self.game_dir
                .as_deref()
                .context("Specify a game directory")?,
        )?;
        Target::game(&game)
    }
}

pub(crate) fn run(args: StudioArgs) -> Result<i32> {
    let (args, release) = match args.command {
        Operation::New {
            path,
            id,
            name,
            template,
        } => {
            create(&path, Project::new(id, name, template))?;
            println!("{}", path.display());
            return Ok(0);
        }
        Operation::Check(args) => (args, false),
        Operation::Build(args) => (args, true),
    };
    let report = build(&args.path, args.target()?, release)?;
    eprint!("{}", report.diagnostics);
    if let Some(package) = report.package {
        println!("{}", package.display());
    }
    Ok(i32::from(!report.ok))
}

pub(crate) fn valid_id(id: &str) -> bool {
    id.len() <= 64
        && id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && id
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_'))
        && !id.ends_with('.')
        && !id.contains("..")
        && crate::mods::valid_id(id)
}

pub(crate) fn create(path: &Path, mut project: Project) -> Result<Project> {
    ensure!(
        valid_id(&project.id),
        "Use a lowercase mod ID such as author.my-mod"
    );
    project.name = project.name.trim().to_owned();
    ensure!(
        !project.name.is_empty() && project.name.chars().count() <= 80,
        "Enter a project name of 1–80 characters"
    );
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    fs::create_dir(path).context("Creating a new project folder")?;
    let result = (|| -> Result<()> {
        fs::create_dir(path.join("src"))?;
        fs::create_dir_all(path.join("sdk/src"))?;
        fs::write(path.join(METADATA), serde_json::to_vec_pretty(&project)?)?;
        let crate_name = format!("mod_{}", project.id.replace(['.', '-'], "_"));
        fs::write(
            path.join(MANIFEST),
            format!(
                "[package]\nname = \"{crate_name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\npublish = false\n\n[lib]\ncrate-type = [\"cdylib\"]\n\n[dependencies]\njuniboot_sdk = {{ path = \"sdk\" }}\n"
            ),
        )?;
        fs::write(path.join(SOURCE), project.template.source(&project.id))?;
        fs::write(path.join("sdk/Cargo.toml"), SDK_MANIFEST)?;
        fs::write(path.join("sdk/src/lib.rs"), SDK)?;
        fs::write(path.join("sdk/src/services.rs"), SDK_SERVICES)?;
        let assets = path.join("assets");
        fs::create_dir(&assets)?;
        if matches!(project.template, Template::Workshop) {
            fs::create_dir(assets.join("i18n"))?;
            fs::write(
                assets.join("i18n/default.json"),
                include_str!("../examples/RustWorkshop/assets/i18n/default.json"),
            )?;
        }
        fs::write(path.join(".gitignore"), "/target/\n/.juniboot/\n")?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(path);
        return Err(error).context("Writing project files");
    }
    Ok(project)
}

#[cfg(feature = "desktop")]
pub(crate) fn projects(root: &Path) -> Result<Vec<Project>> {
    fs::create_dir_all(root)?;
    let mut projects = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && let Some(id) = entry.file_name().to_str()
            && valid_id(id)
            && let Ok(project) = Project::read(&entry.path())
            && project.id == id
        {
            projects.push(project);
        }
    }
    projects.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.id.cmp(&right.id))
    });
    Ok(projects)
}

#[cfg(feature = "desktop")]
pub(crate) fn project_path(root: &Path, id: &str) -> Result<PathBuf> {
    ensure!(valid_id(id), "Invalid project ID");
    let path = root.join(id);
    ensure!(
        path.symlink_metadata()?.file_type().is_dir() && Project::read(&path)?.id == id,
        "Project folder does not match the project ID"
    );
    Ok(path)
}

#[cfg(feature = "desktop")]
pub(crate) fn document(path: &Path, file: &str) -> Result<Document> {
    let path = editable_path(path, file)?;
    ensure!(
        path.metadata()?.len() <= 512 * 1024,
        "Open files above 512 KiB in your editor"
    );
    let text = fs::read_to_string(path)?;
    let revision = format!("{:x}", Sha256::digest(text.as_bytes()));
    Ok(Document { text, revision })
}

#[cfg(feature = "desktop")]
pub(crate) fn save(path: &Path, file: &str, text: String, revision: &str) -> Result<Document> {
    ensure!(
        text.len() <= 512 * 1024,
        "Open files above 512 KiB in your editor"
    );
    let current = document(path, file)?;
    ensure!(
        current.revision == revision,
        "{file} changed on disk. Keep a copy of your edits and reload the file before saving."
    );
    let path = editable_path(path, file)?;
    let mut temporary =
        tempfile::NamedTempFile::new_in(path.parent().context("Missing source folder")?)?;
    temporary.write_all(text.as_bytes())?;
    temporary.persist(path)?;
    Ok(Document {
        revision: format!("{:x}", Sha256::digest(text.as_bytes())),
        text,
    })
}

#[cfg(feature = "desktop")]
fn editable_path(path: &Path, file: &str) -> Result<PathBuf> {
    ensure!(
        matches!(file, SOURCE | MANIFEST),
        "Choose a project source file"
    );
    let directory = path.canonicalize()?;
    let path = directory.join(file).canonicalize()?;
    ensure!(
        path.starts_with(directory),
        "The file must be inside your project"
    );
    Ok(path)
}

fn cargo(project: &Path) -> Command {
    let from_home = std::env::home_dir().map(|home| {
        home.join(".cargo/bin")
            .join(format!("cargo{}", std::env::consts::EXE_SUFFIX))
    });
    let executable = std::env::var_os("JUNIBOOT_CARGO")
        .map(PathBuf::from)
        .or_else(|| from_home.filter(|path| path.is_file()))
        .unwrap_or_else(|| PathBuf::from("cargo"));
    let mut command = crate::launch::child_command(executable);
    command
        .current_dir(project)
        .env("CARGO_TARGET_DIR", project.join("target"))
        .env("CARGO_TERM_COLOR", "never");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}

fn cargo_output(command: &mut Command) -> Result<Output> {
    command.stdin(Stdio::null()).output().context(
        "Could not start Cargo. Install the Rust toolchain with rustup or set JUNIBOOT_CARGO to your Cargo executable",
    )
}

#[derive(Deserialize)]
struct CargoMetadata {
    packages: Vec<CargoPackage>,
}

#[derive(Deserialize)]
struct CargoPackage {
    id: String,
    manifest_path: PathBuf,
    version: semver::Version,
}

#[derive(Deserialize, Default)]
struct CargoMessage {
    reason: String,
    package_id: Option<String>,
    target: Option<CargoArtifact>,
    filenames: Option<Vec<PathBuf>>,
    message: Option<CargoDiagnostic>,
}

#[derive(Deserialize)]
struct CargoArtifact {
    crate_types: Vec<String>,
}

#[derive(Deserialize)]
struct CargoDiagnostic {
    rendered: Option<String>,
}

pub(crate) fn build(path: &Path, target: Target, release: bool) -> Result<Build> {
    let path = path.canonicalize()?;
    let project = Project::read(&path)?;
    ensure!(valid_id(&project.id), "Invalid project ID");
    ensure!(
        (1..=ABI).contains(&project.abi),
        "Unsupported project SDK ABI {}",
        project.abi
    );
    crate::mods::validate_dependencies(&project.options.dependencies)?;
    let mut build = Build {
        ok: false,
        diagnostics: String::new(),
        target: target.0.to_owned(),
        package: None,
    };
    let mut cargo = cargo(&path);
    if release {
        cargo
            .args(["build", "--release"])
            .env("CARGO_PROFILE_RELEASE_PANIC", "unwind");
    } else {
        cargo.arg("check");
    }
    let output = cargo_output(cargo.args(["--target", target.0, "--message-format=json"]))?;
    build.diagnostics = String::from_utf8_lossy(&output.stderr).into_owned();
    let mut artifacts = Vec::new();
    for line in output.stdout.split(|byte| *byte == b'\n') {
        if let Ok(message) = serde_json::from_slice::<CargoMessage>(line) {
            if let Some(rendered) = message.message.and_then(|message| message.rendered) {
                build.diagnostics.push_str(&rendered);
            }
            if release
                && message.reason == "compiler-artifact"
                && message
                    .target
                    .is_some_and(|target| target.crate_types.iter().any(|kind| kind == "cdylib"))
                && let (Some(id), Some(files)) = (message.package_id, message.filenames)
            {
                artifacts.extend(
                    files
                        .into_iter()
                        .filter(|file| {
                            file.extension()
                                .is_some_and(|ext| ext == target.extension())
                        })
                        .map(|file| (id.clone(), file)),
                );
            }
        }
    }
    if build.diagnostics.len() > OUTPUT_LIMIT {
        let floor = build.diagnostics.len() - OUTPUT_LIMIT;
        let start = (floor..)
            .find(|index| build.diagnostics.is_char_boundary(*index))
            .unwrap();
        build.diagnostics = format!(
            "Earlier Cargo output omitted.\n{}",
            &build.diagnostics[start..]
        );
    }
    build.ok = output.status.success();
    if build.ok && release {
        let metadata = cargo_output(self::cargo(&path).args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
        ]))?;
        ensure!(
            metadata.status.success(),
            "Cargo metadata failed: {}",
            String::from_utf8_lossy(&metadata.stderr)
        );
        let manifest = path.join(MANIFEST);
        let package = serde_json::from_slice::<CargoMetadata>(&metadata.stdout)?
            .packages
            .into_iter()
            .find(|package| package.manifest_path == manifest)
            .context("Cargo.toml must define a mod package")?;
        let (_, library) = artifacts
            .into_iter()
            .find(|(id, _)| id == &package.id)
            .context("Cargo.toml must declare a cdylib; add crate-type = [\"cdylib\"] to [lib]")?;
        build.package = Some(stage(&path, &project, &package.version, target, &library)?);
    }
    Ok(build)
}

fn stage(
    path: &Path,
    project: &Project,
    version: &semver::Version,
    target: Target,
    library: &Path,
) -> Result<PathBuf> {
    let packages = path.join(".juniboot/packages");
    fs::create_dir_all(&packages)?;
    let temporary = tempfile::tempdir_in(&packages)?;
    let package = temporary.path().join(&project.id);
    fs::create_dir_all(package.join("native"))?;
    let relative = format!("native/mod.{}", target.extension());
    let staged = package.join(&relative);
    fs::copy(library, &staged)?;
    target.check_library(&staged)?;

    let mut digest = Sha256::new();
    digest.update(project.abi.to_le_bytes());
    digest.update(project.name.as_bytes());
    digest.update(serde_json::to_vec(&project.options)?);
    std::io::copy(&mut fs::File::open(&staged)?, &mut digest)?;
    let assets = path.join("assets");
    if assets.is_dir() {
        let assets = assets.canonicalize()?;
        ensure!(
            assets.starts_with(path),
            "Assets must be inside the project"
        );
        for file in crate::bake::files(&assets, |file| {
            file.components()
                .any(|part| part.as_os_str().to_string_lossy().starts_with('.'))
        })? {
            let input = assets.join(&file);
            let output = package.join("assets").join(&file);
            fs::create_dir_all(output.parent().unwrap())?;
            fs::copy(input, &output)?;
            let name = file.to_string_lossy();
            let size = fs::metadata(&output)?.len();
            digest.update(name.len().to_le_bytes());
            digest.update(name.as_bytes());
            digest.update(size.to_le_bytes());
            std::io::copy(&mut fs::File::open(output)?, &mut digest)?;
        }
    }
    let digest = format!("{:x}", digest.finalize());
    let builds = packages.join(format!("{version}-{}-{digest}", target.0));
    let destination = builds.join(&project.id);
    if destination.join("juniboot.json").is_file() {
        return Ok(destination);
    }
    fs::write(
        package.join("juniboot.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "id": project.id, "name": project.name, "version": version,
            "description": project.options.description, "author": project.options.author,
            "dependencies": project.options.dependencies, "updateKeys": project.options.update_keys,
            "native": {"abi": project.abi, "libraries": BTreeMap::from([(target.0, relative)])},
        }))?,
    )?;
    match fs::rename(temporary.path(), &builds) {
        Ok(()) => {}
        Err(_) if destination.join("juniboot.json").is_file() => {}
        Err(error) => return Err(error).context("Publishing the mod package"),
    }
    Ok(destination)
}

#[cfg(feature = "desktop")]
pub(crate) fn export(path: &Path, build_path: &Path, destination: &Path) -> Result<()> {
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    ensure!(
        build_path.starts_with(path.join(".juniboot/packages")),
        "Build this project first"
    );
    let project = Project::read(path)?;
    let directory = destination.parent().context("Choose the ZIP folder")?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    let mut zip = ZipWriter::new(temporary.as_file_mut());
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for file in crate::bake::files(build_path, |_| false)? {
        let relative = file
            .iter()
            .map(|name| name.to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        zip.start_file(format!("{}/{relative}", project.id), options)?;
        std::io::copy(&mut fs::File::open(build_path.join(file))?, &mut zip)?;
    }
    zip.finish()?;
    temporary.persist(destination)?;
    Ok(())
}

#[cfg(all(test, feature = "desktop"))]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn ships_a_plannable_native_package_and_checks_its_architecture() -> Result<()> {
        let temporary = tempfile::tempdir()?;
        let root = temporary.path().canonicalize()?;
        let project_path = root.join("source");
        let project = create(
            &project_path,
            Project {
                id: "author.trees".to_owned(),
                name: "Trees".to_owned(),
                template: Template::Starter,
                abi: ABI,
                options: PackageOptions::default(),
            },
        )?;
        let path = root.join("fixture.dylib");
        let mut header = [0; 32];
        header[..4].copy_from_slice(b"\xcf\xfa\xed\xfe");
        header[4..8].copy_from_slice(&0x01000007_u32.to_le_bytes());
        header[12..16].copy_from_slice(&6_u32.to_le_bytes());
        fs::write(&path, header)?;

        fs::write(project_path.join("assets/config.json"), b"{}")?;
        let target = Target::parse("x86_64-apple-darwin")?;
        let package = stage(
            &project_path,
            &project,
            &semver::Version::new(0, 1, 0),
            target,
            &path,
        )?;
        assert!(
            Target::parse("aarch64-apple-darwin")?
                .check_library(&path)
                .is_err()
        );
        let plan = crate::mods::plan(package.parent().unwrap(), false)?;
        assert_eq!(plan.mods.len(), 1);
        assert!(
            plan.mods[0]
                .native
                .as_ref()
                .unwrap()
                .libraries
                .contains_key(target.0)
        );

        let archive = root.join("export.zip");
        export(&project_path, &package, &archive)?;
        let mut archive = zip::ZipArchive::new(fs::File::open(archive)?)?;
        assert_eq!(archive.len(), 3);
        assert!(archive.by_name("author.trees/assets/config.json").is_ok());
        let mut bytes = Vec::new();
        archive
            .by_name("author.trees/native/mod.dylib")?
            .read_to_end(&mut bytes)?;
        assert_eq!(bytes, header);
        fs::write(
            project_path.join("assets/config.json"),
            b"{\"changed\":true}",
        )?;
        assert_ne!(
            package,
            stage(
                &project_path,
                &project,
                &semver::Version::new(0, 1, 0),
                target,
                &path
            )?
        );
        Ok(())
    }

    #[test]
    fn rejects_a_stale_editor_save_when_an_external_editor_changed_the_file() -> Result<()> {
        let temporary = tempfile::tempdir()?;
        let path = temporary.path().join("source");
        create(
            &path,
            Project {
                id: "author.mod".to_owned(),
                name: "Mod".to_owned(),
                template: Template::Starter,
                abi: ABI,
                options: PackageOptions::default(),
            },
        )?;
        let doc = document(&path, SOURCE)?;
        fs::write(path.join(SOURCE), "// From another editor\n")?;
        assert!(save(&path, SOURCE, doc.text, &doc.revision).is_err());
        let current = document(&path, SOURCE)?;
        assert_eq!(current.text, "// From another editor\n");
        let saved = save(
            &path,
            SOURCE,
            "// New source\n".to_owned(),
            &current.revision,
        )?;
        assert_ne!(saved.revision, current.revision);
        Ok(())
    }
}
