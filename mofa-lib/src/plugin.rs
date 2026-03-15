// SPDX-License-Identifier: Apache-2.0
//! Shared plugin protocol helpers for mofa skill binaries.

use crate::config;
use clap::ValueEnum;
use eyre::Result;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Gemini API mode for image generation.
#[derive(Clone, Debug, ValueEnum)]
pub enum ApiMode {
    /// Realtime: parallel sync calls, fast (~2-3 min)
    Rt,
    /// Batch API: 50% cheaper, async (may take 5-30 min)
    Batch,
}

/// Read input JSON from a file or stdin.
pub fn read_input(path: Option<&PathBuf>) -> Result<String> {
    match path {
        Some(p) => Ok(std::fs::read_to_string(p)?),
        None => {
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf)?;
            Ok(buf)
        }
    }
}

/// Read JSON object from stdin for plugin protocol.
pub fn read_plugin_input() -> Result<serde_json::Value> {
    let mut input_json = String::new();
    std::io::stdin().read_to_string(&mut input_json)?;
    let args: serde_json::Value = serde_json::from_str(&input_json)
        .unwrap_or_else(|_| serde_json::json!({}));
    Ok(args)
}

/// Emit plugin result as JSON to stdout.
pub fn emit_result(result: Result<String>) {
    match result {
        Ok(output) => {
            println!(
                "{}",
                serde_json::json!({"output": output, "success": true})
            );
        }
        Err(e) => {
            println!(
                "{}",
                serde_json::json!({"output": format!("{e:#}"), "success": false})
            );
        }
    }
}

/// Detect mofa root directory relative to the running binary.
///
/// Looks for `mofa/config.json` in:
/// 1. Binary's parent's parent (skill binary layout: `<skills_dir>/<skill>/main`)
/// 2. `config::find_mofa_root()` fallback (CWD, binary parent, ~/.crew/skills/)
pub fn detect_mofa_root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        let skill_dir = exe.parent().unwrap_or(Path::new("."));
        let skills_dir = skill_dir.parent().unwrap_or(skill_dir);
        if skills_dir.join("mofa").join("config.json").exists() {
            return skills_dir.to_path_buf();
        }
    }
    config::find_mofa_root()
}

/// Find styles directory for a given skill.
///
/// Tries `mofa-<skill_name>/styles/` first, then falls back to `mofa/styles/`.
pub fn find_styles_dir(mofa_root: &Path, skill_name: &str) -> PathBuf {
    let skill_styles = mofa_root
        .join(format!("mofa-{skill_name}"))
        .join("styles");
    if skill_styles.exists() {
        return skill_styles;
    }
    mofa_root.join("mofa").join("styles")
}
