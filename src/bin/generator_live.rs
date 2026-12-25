use std::{error::Error, path::PathBuf};

use clap::Parser;

mod helper;

#[derive(Parser)]
#[command(about = "Live world generator editor and JPG renderer")]
struct Args {
    /// Render the current biome map to a JPEG and exit instead of opening the editor.
    #[arg(long)]
    render: bool,

    /// Directory containing settings.noise, layer.lmap, biome.bmap, and biome/*.biome.
    #[arg(long, default_value = "assets/worldgen")]
    assets: PathBuf,

    /// JPG output path used with --render.
    #[arg(long, default_value = "worldgen.jpg")]
    output: PathBuf,

    /// Output image width used with --render.
    #[arg(long, default_value_t = 1024)]
    width: u32,

    /// Output image height used with --render.
    #[arg(long, default_value_t = 512)]
    height: u32,

    /// World seed (kept separate from the noise settings asset).
    #[arg(long, default_value_t = 0)]
    seed: u32,
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    if args.render {
        helper::render_to_jpg(
            &args.assets,
            &args.output,
            args.width,
            args.height,
            args.seed,
        )?;
        println!("Rendered world map to {}", args.output.display());
        Ok(())
    } else {
        helper::run_live(args.assets, args.seed)
    }
}
