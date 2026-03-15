// SPDX-License-Identifier: Apache-2.0

mod pipeline;

use clap::Parser;
use eyre::Result;
use mofa_lib::config;
use mofa_lib::plugin::{self, ApiMode};
use mofa_lib::style;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "mofa-video", about = "Generate animated video cards with Veo")]
struct Cli {
    /// Image style name
    #[arg(long, default_value = "video-card")]
    style: String,
    /// Animation style name
    #[arg(long, default_value = "shuimo")]
    anim_style: String,
    /// Directory for PNGs and MP4s
    #[arg(long)]
    card_dir: PathBuf,
    /// Background music file
    #[arg(long)]
    bgm: Option<PathBuf>,
    /// Aspect ratio for images
    #[arg(long, default_value = "9:16")]
    aspect: String,
    /// Image size
    #[arg(long)]
    image_size: Option<String>,
    /// Parallel limit for image gen
    #[arg(long, default_value = "3")]
    concurrency: usize,
    /// Still image duration (seconds)
    #[arg(long, default_value = "2.0")]
    still_duration: f64,
    /// Crossfade duration (seconds)
    #[arg(long, default_value = "1.0")]
    crossfade_dur: f64,
    /// Fade out duration (seconds)
    #[arg(long, default_value = "1.5")]
    fade_out_dur: f64,
    /// Music volume (0.0-1.0)
    #[arg(long, default_value = "0.3")]
    music_volume: f64,
    /// Music fade in duration (seconds)
    #[arg(long, default_value = "2.0")]
    music_fade_in: f64,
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
    let style_name = args.get("style").and_then(|v| v.as_str()).unwrap_or("video-card");
    let anim_style_name = args.get("anim_style").and_then(|v| v.as_str()).unwrap_or("shuimo");
    let card_dir = args.get("card_dir").and_then(|v| v.as_str())
        .map(PathBuf::from)
        .ok_or_else(|| eyre::eyre!("missing 'card_dir'"))?;
    let bgm = args.get("bgm").and_then(|v| v.as_str()).map(std::path::Path::new);
    let aspect = args.get("aspect").and_then(|v| v.as_str()).unwrap_or("9:16");
    let image_size = args.get("image_size").and_then(|v| v.as_str());
    let concurrency = args.get("concurrency").and_then(|v| v.as_u64()).unwrap_or(3) as usize;
    let still_duration = args.get("still_duration").and_then(|v| v.as_f64()).unwrap_or(2.0);
    let crossfade_dur = args.get("crossfade_dur").and_then(|v| v.as_f64()).unwrap_or(1.0);
    let fade_out_dur = args.get("fade_out_dur").and_then(|v| v.as_f64()).unwrap_or(1.5);
    let music_volume = args.get("music_volume").and_then(|v| v.as_f64()).unwrap_or(0.3);
    let music_fade_in = args.get("music_fade_in").and_then(|v| v.as_f64()).unwrap_or(2.0);

    let cards_json = args.get("cards")
        .ok_or_else(|| eyre::eyre!("missing 'cards' array"))?;
    let cards: Vec<pipeline::VideoCardInput> = serde_json::from_value(cards_json.clone())?;

    let styles_dir = plugin::find_styles_dir(mofa_root, "video");
    let img_style_file = styles_dir.join(format!("{style_name}.toml"));
    let img_style = style::load_style(&img_style_file)?;
    let anim_style_file = styles_dir.join(format!("{anim_style_name}.toml"));
    let anim_style = if anim_style_file.exists() {
        style::load_style(&anim_style_file)?
    } else {
        style::load_style(&img_style_file)?
    };

    std::fs::create_dir_all(&card_dir).ok();

    let batch = args.get("api").and_then(|v| v.as_str()).unwrap_or("rt") == "batch";
    pipeline::run(
        &card_dir, &cards, &img_style, &anim_style, cfg,
        concurrency, Some(aspect), image_size, bgm, still_duration,
        crossfade_dur, fade_out_dur, music_volume, music_fade_in, batch,
    )?;

    Ok(format!("Generated {} video card(s) in {}", cards.len(), card_dir.display()))
}

fn main() -> Result<()> {
    color_eyre::install()?;

    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 2 && args[1] == "mofa_video" {
        let input = plugin::read_plugin_input()?;
        let mofa_root = plugin::detect_mofa_root();
        let cfg = config::MofaConfig::load_default(&mofa_root);
        plugin::emit_result(run_plugin(&input, &mofa_root, &cfg));
        return Ok(());
    }

    let cli = Cli::parse();
    let mofa_root = cli.root.unwrap_or_else(config::find_mofa_root);
    let cfg = config::MofaConfig::load_default(&mofa_root);

    let styles_dir = plugin::find_styles_dir(&mofa_root, "video");
    let img_style_file = styles_dir.join(format!("{}.toml", cli.style));
    let img_style = style::load_style(&img_style_file)?;

    let anim_style_file = styles_dir.join(format!("{}.toml", cli.anim_style));
    let anim_style = if anim_style_file.exists() {
        style::load_style(&anim_style_file)?
    } else {
        style::load_style(&img_style_file)?
    };

    let json = plugin::read_input(cli.input.as_ref())?;
    let cards: Vec<pipeline::VideoCardInput> = serde_json::from_str(&json)?;

    pipeline::run(
        &cli.card_dir,
        &cards,
        &img_style,
        &anim_style,
        &cfg,
        cli.concurrency,
        Some(&cli.aspect),
        cli.image_size.as_deref(),
        cli.bgm.as_deref(),
        cli.still_duration,
        cli.crossfade_dur,
        cli.fade_out_dur,
        cli.music_volume,
        cli.music_fade_in,
        matches!(cli.api, ApiMode::Batch),
    )?;

    Ok(())
}
