//! `home3d`: the project on the command line. Native only; the importer and the bundle it uses work on bytes and
//! also run in the browser (journal/D-002, D-005).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use h3d_core::Bundle;
use h3d_lh3d::{Import, Lh3dFile, debug_svg};

/// home3d on the command line: import Live Home 3D projects, inspect bundles.
#[derive(Debug, Parser)]
#[command(name = "home3d", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Converts a Live Home 3D project (.lhzd) into a home3d bundle (.h3d), and reports what was converted and
    /// what was left out.
    Import(ImportArgs),
    /// Describes a home3d bundle: its storeys, their elements, its files.
    Info {
        /// The bundle to describe.
        bundle: PathBuf,
    },
}

#[derive(Debug, Args)]
struct ImportArgs {
    /// The Live Home 3D project to read.
    input: PathBuf,
    /// The bundle to write [default: the input's name with the .h3d extension, beside it].
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
    /// Also draws each level as SVG into this directory, the underlay under the imported plan, to check by eye.
    #[arg(long, value_name = "DIR")]
    svg: Option<PathBuf>,
    /// Replaces the output if it exists.
    #[arg(short, long)]
    force: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Import(args) => import(&args),
        Command::Info { bundle } => info(&bundle),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("home3d: {message}");
            ExitCode::FAILURE
        }
    }
}

fn import(args: &ImportArgs) -> Result<(), String> {
    let input = &args.input;
    let output = args
        .output
        .clone()
        .unwrap_or_else(|| input.with_extension(h3d_core::bundle::EXTENSION));
    if output.exists() && !args.force {
        return Err(format!(
            "{} exists; pass --force to replace it",
            output.display()
        ));
    }
    let bytes = std::fs::read(input)
        .map_err(|error| format!("cannot read {}: {error}", input.display()))?;
    let file = Lh3dFile::read(&bytes).map_err(|error| format!("{}: {error}", input.display()))?;
    let mut imported =
        h3d_lh3d::import(&file).map_err(|error| format!("{}: {error}", input.display()))?;
    imported.bundle.project.name = input
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());

    let bundle = imported
        .bundle
        .write()
        .map_err(|error| format!("cannot build the bundle: {error}"))?;
    std::fs::write(&output, &bundle)
        .map_err(|error| format!("cannot write {}: {error}", output.display()))?;
    println!(
        "{} → {} ({} KiB)",
        input.display(),
        output.display(),
        bundle.len() / 1024
    );
    print_report(&imported);
    if let Some(dir) = &args.svg {
        draw(&imported.bundle, dir)?;
    }
    Ok(())
}

fn print_report(imported: &Import) {
    let report = &imported.report;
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
}

/// One SVG per level: `site.svg`, then `storey-<n> <name>.svg`.
fn draw(bundle: &Bundle, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("cannot create {}: {error}", dir.display()))?;
    let project = &bundle.project;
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
        std::fs::write(&path, debug_svg::level(bundle, level, &name))
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        println!("drawn: {}", path.display());
    }
    Ok(())
}

fn info(path: &Path) -> Result<(), String> {
    let bytes =
        std::fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let bundle = Bundle::read(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    let project = &bundle.project;
    println!("{} ({} KiB)", project.name, bytes.len() / 1024);
    let describe = |name: &str, level: &h3d_core::model::Level| {
        println!(
            "  {name}: {} walls, {} openings, {} rooms, {} roofs, {} measurements, {} underlays, {} objects",
            level.walls.len(),
            level.openings.len(),
            level.rooms.len(),
            level.roofs.len(),
            level.measurements.len(),
            level.underlays.len(),
            level.objects.len()
        );
    };
    describe("site", &project.site);
    for storey in &project.storeys {
        let name = format!(
            "{} (elevation {:.2} m, height {:.2} m)",
            if storey.name.is_empty() {
                "storey"
            } else {
                &storey.name
            },
            storey.elevation.in_metres(),
            storey.height.in_metres()
        );
        describe(&name, &storey.level);
    }
    let size: usize = bundle.files.values().map(Vec::len).sum();
    println!("  files: {} ({} KiB)", bundle.files.len(), size / 1024);
    let issues = project.validate();
    if !issues.is_empty() {
        println!("  {} issues:", issues.len());
        for issue in issues {
            println!("    - {}: {}", issue.element, issue.problem);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    #[test]
    fn the_command_line_is_consistent() {
        super::Cli::command().debug_assert();
    }
}
