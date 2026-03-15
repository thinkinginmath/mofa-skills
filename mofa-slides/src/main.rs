// SPDX-License-Identifier: Apache-2.0

mod pipeline;

use clap::Parser;
use eyre::Result;
use mofa_lib::config;
use mofa_lib::plugin::{self, ApiMode};
use mofa_lib::style;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "mofa-slides", about = "Generate AI presentation slides with full-bleed Gemini images")]
struct Cli {
    /// Style name (from styles/ directory)
    #[arg(long, default_value = "nb-pro")]
    style: String,
    /// Output PPTX file
    #[arg(long, short)]
    out: PathBuf,
    /// Directory for intermediate slide PNGs
    #[arg(long)]
    slide_dir: PathBuf,
    /// Parallel generation limit
    #[arg(long, default_value = "5")]
    concurrency: usize,
    /// Image size: 1K, 2K, 4K
    #[arg(long)]
    image_size: Option<String>,
    /// Gemini model override
    #[arg(long)]
    gen_model: Option<String>,
    /// Lower-res image size for autoLayout Phase 1 reference images
    #[arg(long)]
    ref_image_size: Option<String>,
    /// Vision model for autoLayout text extraction
    #[arg(long)]
    vision_model: Option<String>,
    /// Enable editable text mode: extract text, clean background, overlay text boxes
    #[arg(long)]
    auto_layout: bool,
    /// Use Qwen-Edit to remove text from reference images (cleaner output)
    #[arg(long)]
    refine: bool,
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
    let style_name = args.get("style").and_then(|v| v.as_str()).unwrap_or("nb-pro");
    let out_str = args.get("out").and_then(|v| v.as_str())
        .ok_or_else(|| eyre::eyre!("missing 'out' (output PPTX path)"))?;
    let out = PathBuf::from(out_str);
    let slide_dir = args.get("slide_dir").and_then(|v| v.as_str())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let dir = std::env::temp_dir().join(format!("mofa-slides-{}", std::process::id()));
            std::fs::create_dir_all(&dir).ok();
            dir
        });
    let concurrency = args.get("concurrency").and_then(|v| v.as_u64()).unwrap_or(5) as usize;
    let image_size = args.get("image_size").and_then(|v| v.as_str());
    let gen_model = args.get("gen_model").and_then(|v| v.as_str());
    let ref_image_size = args.get("ref_image_size").and_then(|v| v.as_str());
    let vision_model = args.get("vision_model").and_then(|v| v.as_str());
    let auto_layout = args.get("auto_layout").and_then(|v| v.as_bool()).unwrap_or(false);
    let refine = args.get("refine").and_then(|v| v.as_bool()).unwrap_or(false);

    let slides_json = args.get("slides")
        .ok_or_else(|| eyre::eyre!("missing 'slides' array"))?;
    let mut slides: Vec<pipeline::SlideInput> = serde_json::from_value(slides_json.clone())?;

    if auto_layout {
        for slide in &mut slides {
            slide.auto_layout = true;
        }
    }

    let styles_dir = plugin::find_styles_dir(mofa_root, "slides");
    let style_file = styles_dir.join(format!("{style_name}.toml"));
    let loaded_style = style::load_style(&style_file)?;

    std::fs::create_dir_all(&slide_dir).ok();

    let batch = args.get("api").and_then(|v| v.as_str()).unwrap_or("rt") == "batch";
    pipeline::run(
        &slide_dir, &out, &slides, &loaded_style, cfg,
        concurrency, image_size, gen_model, ref_image_size, vision_model, refine, batch,
    )?;

    Ok(format!("Generated PPTX: {}", out.display()))
}

fn main() -> Result<()> {
    color_eyre::install()?;

    // Plugin protocol: if argv[1] is "mofa_slides", read JSON from stdin
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 2 && args[1] == "mofa_slides" {
        let input = plugin::read_plugin_input()?;
        let mofa_root = plugin::detect_mofa_root();
        let cfg = config::MofaConfig::load_default(&mofa_root);
        plugin::emit_result(run_plugin(&input, &mofa_root, &cfg));
        return Ok(());
    }

    // CLI mode
    let cli = Cli::parse();
    let mofa_root = cli.root.unwrap_or_else(config::find_mofa_root);
    let cfg = config::MofaConfig::load_default(&mofa_root);

    let styles_dir = plugin::find_styles_dir(&mofa_root, "slides");
    let style_file = styles_dir.join(format!("{}.toml", cli.style));
    let loaded_style = style::load_style(&style_file)?;

    let json = plugin::read_input(cli.input.as_ref())?;
    let mut slides: Vec<pipeline::SlideInput> = serde_json::from_str(&json)?;

    if cli.auto_layout {
        for slide in &mut slides {
            slide.auto_layout = true;
        }
    }

    pipeline::run(
        &cli.slide_dir,
        &cli.out,
        &slides,
        &loaded_style,
        &cfg,
        cli.concurrency,
        cli.image_size.as_deref(),
        cli.gen_model.as_deref(),
        cli.ref_image_size.as_deref(),
        cli.vision_model.as_deref(),
        cli.refine,
        matches!(cli.api, ApiMode::Batch),
    )?;

    Ok(())
}
