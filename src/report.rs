use std::fs;
use std::io::{BufWriter, Write};
use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::mods::Plan;

pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupMetrics {
    protocol_version: u32,
    hook_ms: f64,
    mods: Vec<ModMetrics>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModMetrics {
    id: String,
    version: String,
    status: ModStatus,
    assembly_ms: f64,
    initialize_ms: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    dependency: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum ModStatus {
    Loaded,
    Failed,
    DependencyFailed,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Bridge {
    Completed { metrics: StartupMetrics },
    Legacy,
    NotUsed,
    Incomplete { detail: String },
}

impl Bridge {
    pub fn read(receipt: &Path) -> Self {
        match read_receipt(receipt) {
            Ok(Some(metrics)) => Self::Completed { metrics },
            Ok(None) => Self::Legacy,
            Err(error) => Self::Incomplete {
                detail: format!("{error:#}"),
            },
        }
    }
}

fn read_receipt(receipt: &Path) -> Result<Option<StartupMetrics>> {
    let bytes = fs::read(receipt).context("reading startup hook receipt")?;
    if bytes == b"ok" {
        return Ok(None);
    }
    let metrics: StartupMetrics =
        serde_json::from_slice(&bytes).context("decoding startup hook receipt")?;
    ensure!(
        metrics.protocol_version == PROTOCOL_VERSION,
        "unsupported startup hook report protocol {}",
        metrics.protocol_version
    );
    Ok(Some(metrics))
}

pub fn write(
    path: &Path,
    plan: Option<&Plan>,
    bridge: &Bridge,
    exit_code: Option<i32>,
) -> Result<()> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct RunReport<'a> {
        schema_version: u32,
        game_exit_code: Option<i32>,
        planner: Option<&'a Plan>,
        bridge: &'a Bridge,
    }

    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut output = tempfile::NamedTempFile::new_in(parent)?;
    {
        let mut writer = BufWriter::new(output.as_file_mut());
        serde_json::to_writer_pretty(
            &mut writer,
            &RunReport {
                schema_version: 1,
                game_exit_code: exit_code,
                planner: plan,
                bridge,
            },
        )?;
        writeln!(writer)?;
        writer.flush()?;
    }
    output.persist(path)?;
    Ok(())
}
