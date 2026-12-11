//! Offline CLI for rivals-modfix / ModMend.
//! Fixes Marvel Rivals mods whose MaterialInstanceConstant data is still in the
//! pre-Oct 30 2026 layout so the game no longer crashes a few seconds after launch.
//!
//! Usage:
//!   rivals-modfix <path-to-~mods> [--check] [--in-place]
//!
//! By default fixed files are written next to the originals with a "-fixed" suffix
//! (e.g. Foo_P.utoc -> Foo_P-fixed.utoc). Use --in-place to overwrite after making
//! .bak backups. --check only reports which mods need fixing.

use rivals_modfix::{parse_toc, process_mod, UPDATE_TIME};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn oodle_decompress(block: &[u8], raw_len: usize) -> Result<Vec<u8>, String> {
    // oozextract is pure-Rust and works on both native and wasm.
    let mut out = vec![0u8; raw_len];
    let n = oozextract::Extractor::new()
        .read_from_slice(block, &mut out)
        .map_err(|e| format!("Oodle block: {e}"))?;
    if n != raw_len {
        return Err("Oodle block: short output".into());
    }
    Ok(out)
}

fn file_mtime_secs(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn process_one(
    utoc_path: &Path,
    ucas_path: &Path,
    check_only: bool,
    in_place: bool,
) -> Result<String, String> {
    let utoc_bytes = fs::read(utoc_path).map_err(|e| e.to_string())?;
    let ucas_bytes = fs::read(ucas_path).map_err(|e| e.to_string())?;

    if utoc_bytes.len() < 144 || &utoc_bytes[..16] != b"-==--==--==--==-" {
        return Err("not a readable .utoc".into());
    }

    let mtime = file_mtime_secs(utoc_path);
    let assume_old = mtime < UPDATE_TIME;

    let toc = parse_toc(utoc_bytes)?;
    let mut dec = |b: &[u8], n: usize| oodle_decompress(b, n);
    let result = process_mod(&toc, &ucas_bytes, assume_old, check_only, &mut dec)?;

    if result.fixed == 0 {
        if result.materials == 0 {
            return Ok("not affected (no material instances)".into());
        }
        return Ok(format!("up to date ({} materials)", result.materials));
    }

    if check_only {
        return Ok(format!(
            "needs fix: {} outdated material{}",
            result.fixed,
            if result.fixed == 1 { "" } else { "s" }
        ));
    }

    // Write fixed files
    let stem = utoc_path.file_stem().unwrap().to_string_lossy();
    let parent = utoc_path.parent().unwrap_or(Path::new("."));

    if in_place {
        // Backup originals
        let bak_utoc = parent.join(format!("{}.utoc.bak", stem));
        let bak_ucas = parent.join(format!("{}.ucas.bak", stem));
        fs::copy(utoc_path, &bak_utoc).map_err(|e| e.to_string())?;
        fs::copy(ucas_path, &bak_ucas).map_err(|e| e.to_string())?;
        fs::write(utoc_path, &result.utoc).map_err(|e| e.to_string())?;
        fs::write(ucas_path, &result.ucas).map_err(|e| e.to_string())?;
        Ok(format!(
            "fixed {} material{} (backups: *.bak)",
            result.fixed,
            if result.fixed == 1 { "" } else { "s" }
        ))
    } else {
        let out_utoc = parent.join(format!("{}-fixed.utoc", stem));
        let out_ucas = parent.join(format!("{}-fixed.ucas", stem));
        fs::write(&out_utoc, &result.utoc).map_err(|e| e.to_string())?;
        fs::write(&out_ucas, &result.ucas).map_err(|e| e.to_string())?;
        // Also copy a .pak if present (some mods ship one)
        let pak = utoc_path.with_extension("pak");
        if pak.exists() {
            let out_pak = parent.join(format!("{}-fixed.pak", stem));
            let _ = fs::copy(&pak, &out_pak);
        }
        Ok(format!(
            "fixed {} material{} -> {}-fixed.{{utoc,ucas}}",
            result.fixed,
            if result.fixed == 1 { "" } else { "s" },
            stem
        ))
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 || args.iter().any(|a| a == "-h" || a == "--help") {
        eprintln!(
            "ModMend offline CLI – fix Marvel Rivals mods broken by the Oct 30 2026 update\n\
             \n\
             Usage:  rivals-modfix <path-to-~mods-folder> [options]\n\
             \n\
             Options:\n\
               --check      Only report which mods need fixing (do not write files)\n\
               --in-place   Overwrite originals after writing .bak backups\n\
               -h, --help   Show this help\n\
             \n\
             Default behaviour: write fixed copies next to the originals with a\n\
             \"-fixed\" suffix. Keep the originals until you confirm the game runs.\n\
             \n\
             Typical ~mods locations:\n\
               Steam:  ...\\MarvelRivals\\MarvelGame\\Marvel\\Content\\Paks\\~mods\n\
               Epic:   ...\\MarvelRivals\\MarvelGame\\Marvel\\Content\\Paks\\~mods"
        );
        std::process::exit(if args.len() < 2 { 1 } else { 0 });
    }

    let mut check_only = false;
    let mut in_place = false;
    let mut folder: Option<PathBuf> = None;

    for a in &args[1..] {
        match a.as_str() {
            "--check" => check_only = true,
            "--in-place" => in_place = true,
            s if !s.starts_with('-') => folder = Some(PathBuf::from(s)),
            other => {
                eprintln!("Unknown option: {}", other);
                std::process::exit(1);
            }
        }
    }

    let folder = match folder {
        Some(f) => f,
        None => {
            eprintln!("Error: path to ~mods folder required");
            std::process::exit(1);
        }
    };

    if !folder.is_dir() {
        eprintln!("Error: {} is not a directory", folder.display());
        std::process::exit(1);
    }

    // Collect .utoc files and pair with matching .ucas
    let mut pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
    let entries = match fs::read_dir(&folder) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("Error reading {}: {}", folder.display(), e);
            std::process::exit(1);
        }
    };

    for ent in entries.flatten() {
        let path = ent.path();
        if path.extension().and_then(|e| e.to_str()) == Some("utoc") {
            let ucas = path.with_extension("ucas");
            if ucas.exists() {
                pairs.push((path, ucas));
            } else {
                eprintln!("SKIP  {}  (missing .ucas)", path.file_name().unwrap().to_string_lossy());
            }
        }
    }

    pairs.sort_by(|a, b| a.0.file_name().cmp(&b.0.file_name()));

    if pairs.is_empty() {
        eprintln!("No .utoc+.ucas pairs found in {}", folder.display());
        eprintln!("Make sure you pointed at the ~mods folder itself.");
        std::process::exit(1);
    }

    println!(
        "Found {} mod container(s) in {}\n",
        pairs.len(),
        folder.display()
    );

    let mut need = 0usize;
    let mut fixed = 0usize;
    let mut ok = 0usize;
    let mut err = 0usize;

    for (utoc, ucas) in &pairs {
        let name = utoc.file_stem().unwrap().to_string_lossy();
        print!("{:40}  ", name);
        match process_one(utoc, ucas, check_only, in_place) {
            Ok(msg) => {
                println!("{}", msg);
                if msg.starts_with("needs fix") {
                    need += 1;
                } else if msg.starts_with("fixed") {
                    fixed += 1;
                } else {
                    ok += 1;
                }
            }
            Err(e) => {
                println!("ERROR: {}", e);
                err += 1;
            }
        }
    }

    println!();
    if check_only {
        println!(
            "Summary: {} need fixing, {} already fine, {} errors",
            need, ok, err
        );
    } else {
        println!(
            "Summary: {} fixed, {} already fine, {} errors",
            fixed, ok, err
        );
        if fixed > 0 && !in_place {
            println!(
                "\nReplace the original .utoc/.ucas with the *-fixed.* files\n\
                 (or delete the originals and rename the fixed ones) once you\n\
                 confirm the game no longer crashes."
            );
        }
    }
}
