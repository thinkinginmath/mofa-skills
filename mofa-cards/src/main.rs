// SPDX-License-Identifier: Apache-2.0

mod pipeline;

use clap::Parser;
use eyre::Result;
use mofa_lib::config;
use mofa_lib::plugin::{self, ApiMode};
use mofa_lib::style;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "mofa-cards", about = "Generate PNG greeting/holiday cards with AI")]
struct Cli {
    /// Style name
    #[arg(long, default_value = "cny-guochao")]
    style: String,
    /// Directory for card PNGs
    #[arg(long)]
    card_dir: PathBuf,
    /// Aspect ratio
    #[arg(long)]
    aspect: Option<String>,
    /// Parallel generation limit
    #[arg(long, default_value = "5")]
    concurrency: usize,
    /// Image size: 1K, 2K, 4K
    #[arg(long)]
    image_size: Option<String>,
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
    let style_name = args.get("style").and_then(|v| v.as_str()).unwrap_or("cny-guochao");
    let card_dir = args.get("card_dir").and_then(|v| v.as_str())
        .map(PathBuf::from)
        .ok_or_else(|| eyre::eyre!("missing 'card_dir'"))?;
    let aspect = args.get("aspect").and_then(|v| v.as_str());
    let concurrency = args.get("concurrency").and_then(|v| v.as_u64()).unwrap_or(5) as usize;
    let image_size = args.get("image_size").and_then(|v| v.as_str());

    let cards_json = args.get("cards")
        .ok_or_else(|| eyre::eyre!("missing 'cards' array"))?;
    let cards: Vec<pipeline::CardInput> = serde_json::from_value(cards_json.clone())?;

    let styles_dir = plugin::find_styles_dir(mofa_root, "cards");
    let style_file = styles_dir.join(format!("{style_name}.toml"));
    let loaded_style = style::load_style(&style_file)?;

    std::fs::create_dir_all(&card_dir).ok();

    let batch = args.get("api").and_then(|v| v.as_str()).unwrap_or("rt") == "batch";
    pipeline::run(
        &card_dir, &cards, &loaded_style, cfg,
        concurrency, aspect, image_size, None, batch,
    )?;

    Ok(format!("Generated {} card(s) in {}", cards.len(), card_dir.display()))
}

fn main() -> Result<()> {
    color_eyre::install()?;

    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 2 && args[1] == "mofa_cards" {
        let input = plugin::read_plugin_input()?;
        let mofa_root = plugin::detect_mofa_root();
        let cfg = config::MofaConfig::load_default(&mofa_root);
        plugin::emit_result(run_plugin(&input, &mofa_root, &cfg));
        return Ok(());
    }

    let cli = Cli::parse();
    let mofa_root = cli.root.unwrap_or_else(config::find_mofa_root);
    let cfg = config::MofaConfig::load_default(&mofa_root);

    let styles_dir = plugin::find_styles_dir(&mofa_root, "cards");
    let style_file = styles_dir.join(format!("{}.toml", cli.style));
    let loaded_style = style::load_style(&style_file)?;

    let json = plugin::read_input(cli.input.as_ref())?;
    let cards: Vec<pipeline::CardInput> = serde_json::from_str(&json)?;

    pipeline::run(
        &cli.card_dir,
        &cards,
        &loaded_style,
        &cfg,
        cli.concurrency,
        cli.aspect.as_deref(),
        cli.image_size.as_deref(),
        None,
        matches!(cli.api, ApiMode::Batch),
    )?;

    Ok(())
}
