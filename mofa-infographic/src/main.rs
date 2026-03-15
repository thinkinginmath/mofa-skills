// SPDX-License-Identifier: Apache-2.0

mod pipeline;

use clap::Parser;
use eyre::Result;
use mofa_lib::config;
use mofa_lib::plugin::{self, ApiMode};
use mofa_lib::style;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "mofa-infographic", about = "Generate multi-section infographics with AI")]
struct Cli {
    /// Style name
    #[arg(long, default_value = "cyberpunk-neon")]
    style: String,
    /// Output PNG file
    #[arg(long, short)]
    out: PathBuf,
    /// Working directory for section PNGs
    #[arg(long)]
    work_dir: Option<PathBuf>,
    /// Parallel generation limit
    #[arg(long, default_value = "3")]
    concurrency: usize,
    /// Image size
    #[arg(long)]
    image_size: Option<String>,
    /// Aspect ratio per section
    #[arg(long)]
    aspect: Option<String>,
    /// Refine sections with Qwen-Edit
    #[arg(long)]
    refine: bool,
    /// Gap between sections in pixels
    #[arg(long, default_value = "0")]
    gutter: u32,
    /// API mode: rt (realtime, default) or batch (50% cheaper, async)
    #[arg(long, value_enum, default_value = "rt")]
    api: ApiMode,
    /// Input JSON file (or stdin if omitted)
    #[arg(long, short)]
    input: Option<PathBuf>,
    /// Path to mofa root directory (auto-detected if omitted)
    #[arg(long)]
    root: Option<PathBuf>,
}

fn run_plugin(args: &serde_json::Value, mofa_root: &std::path::Path, cfg: &config::MofaConfig) -> Result<String> {
    let style_name = args.get("style").and_then(|v| v.as_str()).unwrap_or("cyberpunk-neon");
    let out_str = args.get("out").and_then(|v| v.as_str())
        .ok_or_else(|| eyre::eyre!("missing 'out' (output PNG path)"))?;
    let out = PathBuf::from(out_str);
    let work_dir = args.get("work_dir").and_then(|v| v.as_str())
        .map(PathBuf::from)
        .unwrap_or_else(|| out.parent().unwrap_or(std::path::Path::new(".")).to_path_buf());
    let concurrency = args.get("concurrency").and_then(|v| v.as_u64()).unwrap_or(3) as usize;
    let image_size = args.get("image_size").and_then(|v| v.as_str());
    let aspect = args.get("aspect").and_then(|v| v.as_str());
    let refine = args.get("refine").and_then(|v| v.as_bool()).unwrap_or(false);
    let gutter = args.get("gutter").and_then(|v| v.as_u64()).unwrap_or(0) as u32;

    let sections_json = args.get("sections")
        .ok_or_else(|| eyre::eyre!("missing 'sections' array"))?;
    let sections: Vec<pipeline::SectionInput> = serde_json::from_value(sections_json.clone())?;

    let styles_dir = plugin::find_styles_dir(mofa_root, "infographic");
    let style_file = styles_dir.join(format!("{style_name}.toml"));
    let loaded_style = style::load_style(&style_file)?;

    std::fs::create_dir_all(&work_dir).ok();

    let batch = args.get("api").and_then(|v| v.as_str()).unwrap_or("rt") == "batch";
    pipeline::run(
        &work_dir, &out, &sections, &loaded_style, cfg,
        concurrency, image_size, aspect, refine, gutter, None, batch,
    )?;

    Ok(format!("Generated infographic: {}", out.display()))
}

fn main() -> Result<()> {
    color_eyre::install()?;

    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 2 && args[1] == "mofa_infographic" {
        let input = plugin::read_plugin_input()?;
        let mofa_root = plugin::detect_mofa_root();
        let cfg = config::MofaConfig::load_default(&mofa_root);
        plugin::emit_result(run_plugin(&input, &mofa_root, &cfg));
        return Ok(());
    }

    let cli = Cli::parse();
    let mofa_root = cli.root.unwrap_or_else(config::find_mofa_root);
    let cfg = config::MofaConfig::load_default(&mofa_root);

    let styles_dir = plugin::find_styles_dir(&mofa_root, "infographic");
    let style_file = styles_dir.join(format!("{}.toml", cli.style));
    let loaded_style = style::load_style(&style_file)?;

    let out_dir = cli.work_dir.unwrap_or_else(|| {
        cli.out.parent().unwrap_or(std::path::Path::new(".")).to_path_buf()
    });

    let json = plugin::read_input(cli.input.as_ref())?;
    let sections: Vec<pipeline::SectionInput> = serde_json::from_str(&json)?;

    pipeline::run(
        &out_dir,
        &cli.out,
        &sections,
        &loaded_style,
        &cfg,
        cli.concurrency,
        cli.image_size.as_deref(),
        cli.aspect.as_deref(),
        cli.refine,
        cli.gutter,
        None,
        matches!(cli.api, ApiMode::Batch),
    )?;

    Ok(())
}
