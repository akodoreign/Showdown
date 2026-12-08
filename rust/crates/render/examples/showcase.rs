//! Renderer showcase.
//!
//! Headless still:
//!   cargo run --release -p rokugan-render --example showcase -- --fighter natsuko --arena kakita_garden --png out.png
//! Interactive window (A/D, arrows move fighters, Esc quits):
//!   cargo run --release -p rokugan-render --example showcase -- --fighter natsuko --vs sayo --arena lion_ford
//!
//! Options: --fighter ID, --vs ID (opponent; `--vs none` for a solo),
//! --arena ID|none, --png PATH, --size WxH, --seconds S (window auto-quit).

use rokugan_render::app::{render_png, run_window};
use rokugan_render::repo_root;

fn main() {
    if let Err(e) = run() {
        eprintln!("showcase: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut fighter = "natsuko".to_string();
    let mut vs = Some("sayo".to_string());
    let mut arena = Some("kakita_garden".to_string());
    let mut png = None;
    let (mut w, mut h) = (1600u32, 900u32);
    let mut seconds = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--fighter" => fighter = val()?,
            "--vs" => vs = Some(val()?).filter(|v| v != "none"),
            "--arena" => arena = Some(val()?).filter(|v| v != "none"),
            "--png" => png = Some(std::path::PathBuf::from(val()?)),
            "--size" => {
                let v = val()?;
                let (a, b) = v.split_once('x').ok_or("--size wants WxH")?;
                (w, h) = (a.parse()?, b.parse()?);
            }
            "--seconds" => seconds = Some(val()?.parse::<f32>()?),
            "-h" | "--help" => {
                println!("showcase [--fighter ID] [--vs ID|none] [--arena ID|none] [--png PATH] [--size WxH] [--seconds S]");
                return Ok(());
            }
            other => return Err(format!("unknown argument {other:?}").into()),
        }
    }
    let root = repo_root().ok_or("repo root with assets/ not found (set ROKUGAN_ROOT)")?;
    let mut fighters = vec![fighter];
    fighters.extend(vs);
    match png {
        Some(out) => {
            let t = std::time::Instant::now();
            let gpu = render_png(&root, &fighters, arena.as_deref(), w, h, &out)?;
            println!("wrote {} ({w}x{h}, {gpu}, {:.2}s)", out.display(), t.elapsed().as_secs_f32());
        }
        None => run_window(&root, &fighters, arena.as_deref(), seconds)?,
    }
    Ok(())
}
