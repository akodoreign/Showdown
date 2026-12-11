//! `rokugan-app` executable: windowed game by default, headless smoke with
//! `--smoke-frames`. See [`rokugan_app::cli::HELP`] for flags and keys.

use rokugan_app::{cli, game, headless};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{}", cli::HELP);
        return;
    }
    if let Some(result) = rokugan_app::preview::capture_from_args(&args) {
        match result {
            Ok(count) => println!("weapon capture: {count} sampled frames"),
            Err(e) => {
                eprintln!("weapon capture failed: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Some(request) = rokugan_app::preview::Request::parse(&args) {
        match request.and_then(|request| {
            let count = rokugan_app::preview::run(&request)?;
            Ok((count, request.png_dir))
        }) {
            Ok((count, dir)) => println!("preview: {count} frames under {}", dir.display()),
            Err(e) => {
                eprintln!("preview failed: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let cli = match cli::Cli::parse(args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("rokugan-app: {e}");
            std::process::exit(2);
        }
    };

    if cli.smoke_frames.is_some() {
        match headless::run_smoke(&cli) {
            Ok(report) => {
                print!("{}", report.summary());
                // A requested PNG that never landed is a failure, not a shrug.
                if cli.png.is_some() && report.png.is_none() {
                    std::process::exit(1);
                }
            }
            Err(e) => {
                eprintln!("smoke failed: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    match game::run_windowed(&cli) {
        Ok(report) => println!("{}", report.summary()),
        Err(e) => {
            eprintln!("windowed run failed: {e}");
            std::process::exit(1);
        }
    }
}
