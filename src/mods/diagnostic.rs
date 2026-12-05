use std::fmt;
use std::path::PathBuf;

use semver::Version;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(
    tag = "code",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Diagnostic {
    InvalidManifest {
        path: PathBuf,
        detail: String,
    },
    UnreadablePath {
        path: PathBuf,
        detail: String,
    },
    SmapiPackage {
        path: PathBuf,
    },
    DuplicateId {
        id: String,
        path: PathBuf,
        previous: Option<PathBuf>,
    },
    MissingDependency {
        id: String,
        dependency: String,
    },
    InvalidContentPackOwner {
        id: String,
        owner: String,
    },
    IncompatibleVersion {
        id: String,
        dependency: String,
        minimum: Version,
        found: Version,
    },
    DependencyCycle {
        members: Vec<String>,
    },
    BlockedDependency {
        id: String,
        dependency: String,
    },
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidManifest { path, detail } | Self::UnreadablePath { path, detail } => {
                write!(out, "{}: {detail}", path.display())
            }
            Self::SmapiPackage { path } => {
                write!(
                    out,
                    "{}: SMAPI package skipped (requires {})",
                    path.display(),
                    super::MANIFEST
                )
            }
            Self::DuplicateId {
                id,
                path,
                previous: Some(previous),
            } => {
                write!(
                    out,
                    "duplicate mod ID {id}: {} and {} were skipped",
                    previous.display(),
                    path.display()
                )
            }
            Self::DuplicateId {
                id,
                path,
                previous: None,
            } => {
                write!(out, "duplicate mod ID {id}: {} was skipped", path.display())
            }
            Self::MissingDependency { id, dependency } => {
                write!(out, "{id} requires missing mod {dependency}")
            }
            Self::InvalidContentPackOwner { id, owner } => {
                write!(
                    out,
                    "{id} requires a compatible code mod as its owner, found {owner}"
                )
            }
            Self::IncompatibleVersion {
                id,
                dependency,
                minimum,
                found,
            } => {
                write!(
                    out,
                    "{id} requires {dependency} >= {minimum}, found {found}"
                )
            }
            Self::DependencyCycle { members } => {
                write!(out, "dependency cycle among {}", members.join(", "))
            }
            Self::BlockedDependency { id, dependency } => {
                write!(out, "{id}: dependency {dependency} was skipped")
            }
        }
    }
}
