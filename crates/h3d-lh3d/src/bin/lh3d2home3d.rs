//! `lh3d2home3d <project.lhzd> <project.h3d> [--svg <directory>]`: converts a Live Home 3D project into a home3d
//! bundle (journal/D-003), prints what was converted and skipped, and optionally writes a debug SVG per level to
//! check the import by eye.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("lh3d2home3d: {message}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "usage: lh3d2home3d <project.lhzd> <project.h3d> [--svg <directory>]";

fn run(args: &[String]) -> Result<(), String> {
    let (input, output, svg) = match args {
        [input, output] => (input, output, None),
        [input, output, flag, dir] if flag == "--svg" => (input, output, Some(PathBuf::from(dir))),
        _ => return Err(USAGE.to_owned()),
    };
    let bytes = std::fs::read(input).map_err(|error| format!("cannot read {input}: {error}"))?;
    let file = h3d_lh3d::Lh3dFile::read(&bytes).map_err(|error| format!("{input}: {error}"))?;
    let mut imported = h3d_lh3d::import(&file).map_err(|error| format!("{input}: {error}"))?;
    imported.bundle.project.name = Path::new(input)
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());

    let bundle = imported
        .bundle
        .write()
        .map_err(|error| format!("cannot build the bundle: {error}"))?;
    std::fs::write(output, &bundle).map_err(|error| format!("cannot write {output}: {error}"))?;

    let report = &imported.report;
    println!("{input} → {output} ({} KiB)", bundle.len() / 1024);
    println!("converted:");
    for (what, count) in &report.converted {
        println!("  {count:4}  {what}");
    }
    println!("skipped:");
    for (why, count) in &report.skipped {
        println!("  {count:4}  {why}");
    }
    if !report.notes.is_empty() {
        println!("notes:");
        for note in &report.notes {
            println!("  - {note}");
        }
    }

    if let Some(dir) = svg {
        std::fs::create_dir_all(&dir)
            .map_err(|error| format!("cannot create {}: {error}", dir.display()))?;
        let project = &imported.bundle.project;
        let mut levels = vec![("site".to_owned(), &project.site)];
        for (index, storey) in project.storeys.iter().enumerate() {
            let name = if storey.name.is_empty() {
                format!("storey-{index}")
            } else {
                format!("storey-{index} {}", storey.name)
            };
            levels.push((name, &storey.level));
        }
        for (name, level) in levels {
            let path = dir.join(format!("{}.svg", name.replace(['/', '\\'], "_")));
            let svg = h3d_lh3d::debug_svg::level(&imported.bundle, level, &name);
            std::fs::write(&path, svg)
                .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
            println!("drawn: {}", path.display());
        }
    }
    Ok(())
}
