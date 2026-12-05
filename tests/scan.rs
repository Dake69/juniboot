use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

fn package(root: &Path, folder: &str, id: &str, dependencies: Value) {
    let directory = root.join(folder);
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("Entry.dll"), []).unwrap();
    fs::write(
        directory.join("juniboot.json"),
        json!({
            "id": id,
            "version": "1.0.0",
            "entryDll": "Entry.dll",
            "entryType": "Example.Entry",
            "dependencies": dependencies,
        })
        .to_string(),
    )
    .unwrap();
}

fn scan(root: &Path) -> (String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_juniboot"))
        .args(["scan", "--mods-dir"])
        .arg(root)
        .output()
        .unwrap();
    let diagnostics = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{diagnostics}");
    (String::from_utf8(output.stdout).unwrap(), diagnostics)
}

#[test]
fn rejects_oversized_native_manifests_and_keeps_scanning() {
    let root = tempfile::tempdir().unwrap();
    package(root.path(), "normal", "Example.Normal", json!([]));
    let oversized = root.path().join("oversized");
    fs::create_dir(&oversized).unwrap();
    fs::File::create(oversized.join("juniboot.json"))
        .unwrap()
        .set_len(1024 * 1024 + 1)
        .unwrap();

    let (packages, diagnostics) = scan(root.path());
    assert!(packages.contains("Example.Normal"));
    assert!(
        diagnostics.contains("manifest exceeds 1 MiB"),
        "{diagnostics}"
    );
}

#[test]
fn compatible_mods_order_present_optional_dependencies_without_creating_cycles() {
    let root = tempfile::tempdir().unwrap();
    for (id, dependencies) in [
        (
            "A.Addon",
            json!([
                { "UniqueID": "Z.World", "IsRequired": false },
                { "UniqueID": "Missing", "IsRequired": false },
                { "UniqueID": "Alternate", "MinimumVersion": "2.0.0", "IsRequired": false }
            ]),
        ),
        ("Alternate", json!([{ "UniqueID": "A.Addon" }])),
        (
            "Z.World",
            json!([{ "UniqueID": "Alternate", "IsRequired": false }]),
        ),
    ] {
        let dir = root.path().join(id);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("Entry.dll"), []).unwrap();
        fs::write(
            dir.join("manifest.json"),
            json!({
                "UniqueID": id, "Name": id, "Version": "1.0.0", "EntryDll": "Entry.dll",
                "Dependencies": dependencies
            })
            .to_string(),
        )
        .unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_juniboot"))
        .args(["scan", "--compatible-mods", "--mods-dir"])
        .arg(root.path())
        .output()
        .unwrap();
    let diagnostics = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && diagnostics.contains("0 diagnostics"),
        "{diagnostics}"
    );
    let order = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        order.lines().collect::<Vec<_>>(),
        ["Z.World 1.0.0", "A.Addon 1.0.0", "Alternate 1.0.0"]
    );
}

#[test]
fn plans_texture_only_mod_before_its_dependent() {
    let root = tempfile::tempdir().unwrap();
    let visual = root.path().join("visual");
    fs::create_dir(&visual).unwrap();
    fs::write(visual.join("portrait.png"), []).unwrap();
    fs::write(
        visual.join("juniboot.json"),
        json!({
            "id": "Visual.Portrait",
            "version": "1.0.0",
            "textures": [{ "target": "Portraits/Abigail", "png": "portrait.png" }]
        })
        .to_string(),
    )
    .unwrap();
    package(
        root.path(),
        "dependent",
        "Test.Dependent",
        json!([{ "id": "Visual.Portrait" }]),
    );

    let (order, diagnostics) = scan(root.path());
    assert_eq!(
        order.lines().collect::<Vec<_>>(),
        ["Visual.Portrait 1.0.0", "Test.Dependent 1.0.0"]
    );
    assert!(diagnostics.contains("0 diagnostics"), "{diagnostics}");
}

#[test]
fn loads_dependencies_first_and_skips_blocked_mods() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    package(root, "z", "Z.Base", json!([]));
    package(
        root,
        "group/a",
        "A.Feature",
        json!([{ "id": "z.base", "minVersion": "1.0.0" }]),
    );
    package(
        root,
        "newer",
        "Bad.Version",
        json!([{ "id": "Z.Base", "minVersion": "2.0.0" }]),
    );
    package(
        root,
        "blocked",
        "Bad.Blocked",
        json!([{ "id": "Bad.Version" }]),
    );
    package(root, "missing", "Bad.Missing", json!([{ "id": "Unknown" }]));
    package(
        root,
        "cycle-one",
        "Cycle.One",
        json!([{ "id": "Cycle.Two" }]),
    );
    package(
        root,
        "cycle-two",
        "Cycle.Two",
        json!([{ "id": "Cycle.One" }]),
    );

    let (order, diagnostics) = scan(root);
    assert_eq!(
        order.lines().collect::<Vec<_>>(),
        ["Z.Base 1.0.0", "A.Feature 1.0.0"]
    );
    assert!(diagnostics.contains("Bad.Version requires z.base >= 2.0.0"));
    assert!(diagnostics.contains("Bad.Blocked: dependency Bad.Version was skipped"));
    assert!(diagnostics.contains("Bad.Missing requires missing mod Unknown"));
    assert!(diagnostics.contains("dependency cycle among Cycle.One, Cycle.Two"));
}

#[test]
fn json_identifies_cycle_members_and_reports_downstream_failures_separately() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    package(
        root,
        "first",
        "Cycle.First",
        json!([{ "id": "Cycle.Second" }]),
    );
    package(
        root,
        "second",
        "Cycle.Second",
        json!([{ "id": "cycle.first" }]),
    );
    package(
        root,
        "consumer",
        "Consumer",
        json!([{ "id": "Cycle.Second" }]),
    );
    package(
        root,
        "grandchild",
        "Downstream",
        json!([{ "id": "Consumer" }]),
    );
    package(root, "self", "Recursive", json!([{ "id": "Recursive" }]));
    package(root, "unrelated", "Independent", json!([]));

    let output = Command::new(env!("CARGO_BIN_EXE_juniboot"))
        .args(["scan", "--json", "--mods-dir"])
        .arg(root)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schemaVersion"], 1);
    assert_eq!(report["mods"].as_array().unwrap().len(), 1);
    assert_eq!(report["mods"][0]["id"], "Independent");
    let diagnostics = report["diagnostics"].as_array().unwrap();
    for expected in [
        json!({"code": "dependencyCycle", "members": ["Cycle.First", "Cycle.Second"]}),
        json!({"code": "dependencyCycle", "members": ["Recursive"]}),
        json!({"code": "blockedDependency", "id": "Consumer", "dependency": "Cycle.Second"}),
        json!({"code": "blockedDependency", "id": "Downstream", "dependency": "Consumer"}),
    ] {
        assert!(diagnostics.contains(&expected), "{diagnostics:?}");
    }
}

#[test]
fn skips_duplicate_ids_legacy_packages_and_invalid_paths() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    package(root, "a", "Duplicate", json!([]));
    package(root, "b", "duplicate", json!([]));
    package(root, "c", "DUPLICATE", json!([]));
    package(root, "independent", "Valid", json!([]));

    fs::create_dir(root.join("legacy")).unwrap();
    fs::write(root.join("legacy/manifest.json"), "{}").unwrap();
    fs::create_dir(root.join("traversal")).unwrap();
    fs::write(
        root.join("traversal/juniboot.json"),
        json!({
            "id": "Traversal",
            "version": "1.0.0",
            "entryDll": "../independent/Entry.dll",
            "entryType": "Example.Entry",
        })
        .to_string(),
    )
    .unwrap();

    let (order, diagnostics) = scan(root);
    assert_eq!(order.lines().collect::<Vec<_>>(), ["Valid 1.0.0"]);
    assert_eq!(
        diagnostics.matches("duplicate mod ID duplicate:").count(),
        2
    );
    assert!(diagnostics.contains("SMAPI package skipped"));
    assert!(diagnostics.contains("entryDll must be a relative .dll path"));
}

#[test]
fn plans_original_code_and_content_packages_in_compatibility_mode() {
    let root = tempfile::tempdir().unwrap();
    let owner = root.path().join("z-owner");
    fs::create_dir(&owner).unwrap();
    fs::write(owner.join("Entry.dll"), []).unwrap();
    fs::write(
        owner.join("manifest.json"),
        "\u{feff}{\n// An original package\n\"Name\":\"Owner\",\"UniqueID\":\"Test.Owner\",\"Version\":\"1.2\",\"EntryDll\":\"Entry.dll\",}",
    )
    .unwrap();
    let pack = root.path().join("a-pack");
    fs::create_dir(&pack).unwrap();
    fs::write(
        pack.join("manifest.json"),
        json!({
            "Name": "Pack", "UniqueID": "Test.Pack", "Version": "1.0.0",
            "ContentPackFor": { "UniqueID": "test.owner", "MinimumVersion": "1.2" },
            "Dependencies": [{ "UniqueID": "Optional", "IsRequired": false }]
        })
        .to_string(),
    )
    .unwrap();
    let child = root.path().join("child");
    fs::create_dir(&child).unwrap();
    fs::write(
        child.join("manifest.json"),
        json!({
            "Name": "Child", "UniqueID": "Test.Child", "Version": "1.0.0",
            "ContentPackFor": { "UniqueID": "Test.Pack" }
        })
        .to_string(),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_juniboot"))
        .args(["scan", "--compatible-mods", "--json", "--mods-dir"])
        .arg(root.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let mods = report["mods"].as_array().unwrap();
    assert_eq!(mods.len(), 2);
    assert_eq!(mods[0]["id"], "Test.Owner");
    assert_eq!(mods[0]["version"], "1.2.0");
    assert_eq!(mods[0]["compatibility"], true);
    assert_eq!(mods[1]["id"], "Test.Pack");
    assert_eq!(mods[1]["contentPackFor"], "test.owner");
    assert_eq!(mods[1]["requires"], json!(["test.owner"]));
    assert_eq!(
        report["diagnostics"],
        json!([
            {"code": "invalidContentPackOwner", "id": "Test.Child", "owner": "Test.Pack"}
        ])
    );

    let (order, diagnostics) = scan(root.path());
    assert!(order.is_empty());
    assert_eq!(diagnostics.matches("SMAPI package skipped").count(), 3);
}
