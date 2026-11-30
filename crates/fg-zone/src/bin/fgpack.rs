//! `fgpack` : convertit les tuiles BIL (RGE ALTI, 25 m) d'un dossier en tuiles FGT1 (`.fgt`) que `load_mosaic` relit.
//!
//! Usage : `fgpack <dossier_bil> <dossier_sortie> [--eps 1.0] [--sans-perte]`
//! - par défaut, codec 3 (perte bornée) avec une erreur maximale de `--eps` mètres (1,0 par défaut) ;
//! - `--sans-perte` : codec 2 (erreur au plus 0,05 m, la quantification à 0,1 m).

use std::path::Path;
use std::process::ExitCode;

use fg_zone::real::{PackMode, pack_dir};

const USAGE: &str = "usage : fgpack <dossier_bil> <dossier_sortie> [--eps 1.0] [--sans-perte]";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("fgpack : {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut paths = Vec::new();
    let mut eps = 1.0;
    let mut lossless = false;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--eps" => {
                let v = it.next().ok_or("--eps demande une valeur en mètres")?;
                eps = v
                    .replace(',', ".")
                    .parse::<f64>()
                    .map_err(|_| format!("--eps : `{v}` n'est pas un nombre"))?;
            }
            "--sans-perte" => lossless = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            s if s.starts_with("--") => return Err(format!("option inconnue `{s}`\n{USAGE}")),
            _ => paths.push(a),
        }
    }
    let [src, dst] = paths.as_slice() else {
        return Err(USAGE.into());
    };
    let mode = if lossless {
        PackMode::Lossless
    } else {
        PackMode::Lossy(eps)
    };
    let tiles = pack_dir(Path::new(src), Path::new(dst), mode)?;
    let (mut bil, mut fgt, mut worst) = (0usize, 0usize, 0.0f64);
    println!("tuile            BIL (octets)  FGT1 (octets)   facteur  erreur max (m)");
    for t in &tiles {
        println!(
            "{:<14} {:>14} {:>14} {:>9.1} {:>15.4}",
            t.name,
            t.bil_bytes,
            t.fgt_bytes,
            t.bil_bytes as f64 / t.fgt_bytes as f64,
            t.max_err
        );
        bil += t.bil_bytes;
        fgt += t.fgt_bytes;
        worst = worst.max(t.max_err);
    }
    println!(
        "total : {} tuiles, BIL {bil} octets, FGT1 {fgt} octets, facteur ×{:.1}, erreur maximale mesurée {worst:.4} m",
        tiles.len(),
        bil as f64 / fgt as f64
    );
    Ok(())
}
