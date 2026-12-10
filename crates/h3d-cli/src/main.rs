//! `home3d`: the project on the command line. Native only; the importer and the bundle it uses work on bytes and
//! also run in the browser (journal/D-002, D-005).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context as _, Result, bail};
use clap::{Args, Parser, Subcommand};
use h3d_core::Bundle;
use h3d_lh3d::{Import, Lh3dFile, debug_svg, joins};

/// home3d on the command line: import Live Home 3D projects, inspect bundles.
#[derive(Debug, Parser)]
#[command(name = "home3d", version = env!("H3D_VERSION"))]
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
        // `{:#}` prints the chain of causes on one line: "context: error: cause".
        Err(error) => {
            eprintln!("home3d: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn import(args: &ImportArgs) -> Result<()> {
    let input = &args.input;
    let output = args
        .output
        .clone()
        .unwrap_or_else(|| input.with_extension(h3d_core::bundle::EXTENSION));
    if output.exists() && !args.force {
        bail!("{} exists; pass --force to replace it", output.display());
    }
    let bytes = std::fs::read(input).with_context(|| format!("cannot read {}", input.display()))?;
    let file = Lh3dFile::read(&bytes).with_context(|| input.display().to_string())?;
    let mut imported = h3d_lh3d::import(&file).with_context(|| input.display().to_string())?;
    imported.bundle.project.name = input
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());

    let bundle = imported.bundle.write().context("cannot build the bundle")?;
    std::fs::write(&output, &bundle)
        .with_context(|| format!("cannot write {}", output.display()))?;
    println!(
        "{} → {} ({} KiB)",
        input.display(),
        output.display(),
        bundle.len() / 1024
    );
    print_report(&imported);
    print_joins(&imported);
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

/// How our wall joins compare with LH3D's corners (journal/D-007), with the farthest corners.
fn print_joins(imported: &Import) {
    const SHOWN: usize = 10;
    let tolerance = h3d_core::Length::metres(0.01);
    let comparison = joins::compare(&imported.bundle.project, &imported.corners, tolerance);
    println!(
        "joins: {} of {} corners within 1 cm of LH3D's ({:.1} %)",
        comparison.within,
        comparison.corners,
        comparison.ratio() * 100.0
    );
    for outlier in comparison.outliers.iter().take(SHOWN) {
        println!(
            "  - wall {} {}: {:.0} mm off",
            outlier.wall,
            outlier.corner,
            outlier.distance().in_metres() * 1000.0
        );
    }
    if comparison.outliers.len() > SHOWN {
        println!("  - and {} more", comparison.outliers.len() - SHOWN);
    }
}

/// One SVG per level: `site.svg`, then `storey-<n> <name>.svg`.
fn draw(bundle: &Bundle, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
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
            .with_context(|| format!("cannot write {}", path.display()))?;
        println!("drawn: {}", path.display());
    }
    Ok(())
}

fn info(path: &Path) -> Result<()> {
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    let bundle = Bundle::read(&bytes).with_context(|| path.display().to_string())?;
    let project = &bundle.project;
    println!("{} ({} KiB)", project.name, bytes.len() / 1024);
    let describe = |name: &str, level: &h3d_core::model::Level| {
        // Imported ones and those placed on a slope.
        let roof_windows: usize = level
            .roofs
            .iter()
            .map(|roof| roof.windows.len() + roof.slope_windows().count())
            .sum();
        println!(
            "  {name}: {} walls, {} openings, {} rooms, {} roofs, {roof_windows} roof windows, {} stairs, \
             {} measurements, {} texts, {} underlays, {} objects, {} panels",
            level.walls.len(),
            level.openings.len(),
            level.rooms.len(),
            level.roofs.len(),
            level.stairs.len(),
            level.measurements.len(),
            level.texts.len(),
            level.underlays.len(),
            level.objects.len(),
            level.panels.len()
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
