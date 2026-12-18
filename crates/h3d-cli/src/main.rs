//! `home3d`: the project on the command line. Native only; the importer and the bundle it uses work on bytes and
//! also run in the browser (journal/D-002, D-005).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context as _, Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use h3d_core::Bundle;
use h3d_core::section::{Wind, compass, nearest_axis, wind};
use h3d_lh3d::{Import, Lh3dFile, debug_svg, joins};

/// home3d on the command line: import Live Home 3D projects, inspect bundles, print drawings.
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
    /// Draws a level's plan, a section, an elevation or the roof plan to scale on a sheet, with its frame and its title
    /// block, as SVG or PDF.
    Drawing(DrawingArgs),
}

#[derive(Debug, Args)]
struct DrawingArgs {
    /// The project: a home3d bundle (.h3d) or a Live Home 3D project (.lhzd).
    project: PathBuf,
    /// The level drawn: a storey's name, `site`, or a storey's number from 0 [default: the first storey].
    #[arg(long)]
    level: Option<String>,
    /// The scale's denominator: 100 for 1:100.
    #[arg(long, default_value_t = 100)]
    scale: u32,
    /// The paper.
    #[arg(long, value_enum, default_value_t = PaperArg::A3)]
    paper: PaperArg,
    /// Upright rather than on its side.
    #[arg(long)]
    portrait: bool,
    /// The date in the title block [default: today's, in UTC].
    #[arg(long)]
    date: Option<String>,
    /// A section instead of a plan: its plane's two points in plan, metres, `x0,y0,x1,y1`, looking to the left of the
    /// first to the second (the first on the paper's left).
    #[arg(
        long,
        value_name = "x0,y0,x1,y1",
        allow_hyphen_values = true,
        conflicts_with = "level"
    )]
    section: Option<String>,
    /// An elevation instead of a plan: the façade facing that way by the project's compass, square to the plan's
    /// nearest axis, seen from before it; titled by the point it faces.
    #[arg(long, value_enum, conflicts_with_all = ["level", "section"])]
    elevation: Option<Facing>,
    /// The roof plan instead of a plan: the tops of every level's roofs seen from above, their ridges, hips and
    /// valleys, what one roof hides of another dashed.
    #[arg(long, conflicts_with_all = ["level", "section", "elevation", "site"])]
    roof_plan: bool,
    /// The site's elements too (its fences, trees, cars) in a section or an elevation, which leave them out otherwise.
    #[arg(long)]
    site: bool,
    /// How far beyond its plane a section sees, metres [default: everything].
    #[arg(long, value_name = "METRES", requires = "section")]
    depth: Option<f64>,
    /// The file to write; its extension says the format: .svg or .pdf.
    #[arg(short, long, value_name = "FILE")]
    output: PathBuf,
}

/// The façade an elevation shows, by the compass point it faces, the project's north given.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum Facing {
    North,
    South,
    East,
    West,
}

impl Facing {
    fn wind(self) -> Wind {
        match self {
            Facing::North => Wind::North,
            Facing::South => Wind::South,
            Facing::East => Wind::East,
            Facing::West => Wind::West,
        }
    }
}

/// A paper of the A series.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum PaperArg {
    A4,
    A3,
    A2,
    A1,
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
        Command::Drawing(args) => drawing(&args),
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

fn drawing(args: &DrawingArgs) -> Result<()> {
    use h3d_core::sheet::{self, Layout, Orientation, Paper, Scale};

    let output = &args.output;
    let extension = output
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase());
    let pdf = match extension.as_deref() {
        Some("svg") => false,
        Some("pdf") => true,
        _ => bail!(
            "cannot write {}: a drawing is written as .svg or .pdf",
            output.display()
        ),
    };
    if args.site && args.section.is_none() && args.elevation.is_none() {
        bail!("--site is for a section or an elevation: a plan draws its level");
    }
    let plane = args
        .section
        .as_deref()
        .map(|text| cut_plane(text, args.depth))
        .transpose()?;
    let bundle = open(&args.project)?;
    let project = &bundle.project;
    let layout = Layout {
        paper: match args.paper {
            PaperArg::A4 => Paper::A4,
            PaperArg::A3 => Paper::A3,
            PaperArg::A2 => Paper::A2,
            PaperArg::A1 => Paper::A1,
        },
        orientation: if args.portrait {
            Orientation::Portrait
        } else {
            Orientation::Landscape
        },
        scale: Scale::new(args.scale).context("the scale's denominator must be above 0")?,
    };
    let date = args.date.clone().unwrap_or_else(today);
    let (name, drawing, title, north) = if args.roof_plan {
        let title = titled(project, "Roof plan".to_owned(), String::new(), date);
        (
            "the roof plan".to_owned(),
            sheet::roof_plan_drawing(project),
            title,
            Some(project.north),
        )
    } else if let Some(plane) = &plane {
        let drawing = sheet::section_drawing(
            project,
            &bundle.files,
            &h3d_core::library::Library::default(),
            plane,
            args.site,
        );
        let title = titled(project, "Section".to_owned(), String::new(), date);
        ("the section".to_owned(), drawing, title, None)
    } else if let Some(facing) = args.elevation {
        // The plan's axis nearest the compass's point: the house square on the paper.
        let faces = nearest_axis(compass(project.north, facing.wind()));
        let drawing = sheet::elevation_drawing(
            project,
            &bundle.files,
            &h3d_core::library::Library::default(),
            -faces,
            args.site,
        );
        let title = titled(
            project,
            format!("{} elevation", wind(project.north, faces).name()),
            String::new(),
            date,
        );
        ("the elevation".to_owned(), drawing, title, None)
    } else {
        // The level is looked for only for a plan: a section or an elevation draws every level.
        let (name, level) = level_of(project, args.level.as_deref())?;
        let drawing = sheet::plan_drawing(level, h3d_core::plan::Symbols::French, layout.scale);
        let title = titled(project, "Plan".to_owned(), name.clone(), date);
        (name, drawing, title, Some(project.north))
    };
    let sheet = sheet::view(&drawing, layout, north, &title)
        .with_context(|| format!("cannot draw {name}"))?;
    let bytes = if pdf {
        h3d_print::pdf::write(&sheet).with_context(|| format!("cannot draw {name} as PDF"))?
    } else {
        h3d_print::svg::write(&sheet).into_bytes()
    };
    std::fs::write(output, bytes).with_context(|| format!("cannot write {}", output.display()))?;
    println!("drawn: {}", output.display());
    Ok(())
}

/// The level `wanted` names in `project`, with its name for a title block: a storey of that name first, so that one
/// named `site` or `1` can be drawn too; then a storey's number from 0, as `import --svg` names them; then `site`,
/// which no number reads as. The first storey when none is named.
fn level_of<'a>(
    project: &'a h3d_core::Project,
    wanted: Option<&str>,
) -> Result<(String, &'a h3d_core::model::Level)> {
    let storeys = || project.storeys.iter().enumerate();
    match wanted {
        None => storeys()
            .next()
            .map(|(index, storey)| (storey_name(index, &storey.name), &storey.level))
            .context("the project has no storey; name the level, or `site`"),
        // A storey of that name first, so that one named `site` or `1` can be drawn too; then a storey's number from
        // 0, as `import --svg` names them; then `site`, which no number reads as.
        Some(wanted) => storeys()
            .find(|(_, storey)| storey.name == wanted)
            .or_else(|| {
                let number: usize = wanted.parse().ok()?;
                storeys().nth(number)
            })
            .map(|(index, storey)| (storey_name(index, &storey.name), &storey.level))
            .or_else(|| (wanted == "site").then(|| ("Site".to_owned(), &project.site)))
            .with_context(|| {
                let names: Vec<String> = storeys()
                    .map(|(index, storey)| format!("{index} {}", storey.name).trim_end().to_owned())
                    .collect();
                format!(
                    "no level {wanted:?}; the project has: site, {}",
                    names.join(", ")
                )
            }),
    }
}

/// A section's plane from `x0,y0,x1,y1`, metres in plan, two distinct points.
fn cut_plane(text: &str, depth: Option<f64>) -> Result<h3d_core::section::CutPlane> {
    let numbers: Vec<f64> = text
        .split(',')
        .map(|number| number.trim().parse::<f64>())
        .collect::<Result<_, _>>()
        .with_context(|| format!("--section {text:?}: four numbers, x0,y0,x1,y1"))?;
    let [x0, y0, x1, y1] = numbers[..] else {
        bail!("--section {text:?}: four numbers, x0,y0,x1,y1");
    };
    if numbers.iter().any(|number| !number.is_finite()) {
        bail!("--section {text:?}: four finite numbers, x0,y0,x1,y1");
    }
    if let Some(depth) = depth
        && !(depth.is_finite() && depth >= 0.0)
    {
        bail!("--depth {depth}: a distance beyond the plane, 0 or more");
    }
    let (from, to) = (glam::DVec2::new(x0, y0), glam::DVec2::new(x1, y1));
    if from.distance(to) < 1e-6 {
        bail!("--section {text:?}: its two points are one");
    }
    Ok(h3d_core::section::CutPlane { from, to, depth })
}

/// A storey's name for a title block: its own, or its number from 0 when it has none.
fn storey_name(index: usize, name: &str) -> String {
    if name.is_empty() {
        format!("Storey {index}")
    } else {
        name.to_owned()
    }
}

/// A bundle, or a Live Home 3D project imported, named after its file when it has no name.
fn open(path: &Path) -> Result<Bundle> {
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    let lh3d = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("lhzd"));
    let mut bundle = if lh3d {
        let file = Lh3dFile::read(&bytes).with_context(|| path.display().to_string())?;
        h3d_lh3d::import(&file)
            .with_context(|| path.display().to_string())?
            .bundle
    } else {
        Bundle::read(&bytes).with_context(|| path.display().to_string())?
    };
    if bundle.project.name.is_empty() {
        bundle.project.name = path
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    }
    Ok(bundle)
}

/// Today's date in UTC, `YYYY-MM-DD` (the proleptic Gregorian calendar, from the days since 1970-01-01).
fn today() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    let (year, month, day) = civil(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The year, month and day of `days` since 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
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

/// The title block of a sheet of `project` showing `view`, of `level` (empty for a view of every level), dated `date`.
fn titled(
    project: &h3d_core::Project,
    view: String,
    level: String,
    date: String,
) -> h3d_core::sheet::Title {
    h3d_core::sheet::Title {
        project: project.name.clone(),
        view,
        level,
        date,
        build: env!("H3D_VERSION").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    #[test]
    fn the_command_line_is_consistent() {
        super::Cli::command().debug_assert();
    }

    #[test]
    fn a_storey_without_a_name_is_named_by_its_number() {
        assert_eq!(super::storey_name(2, ""), "Storey 2");
        assert_eq!(super::storey_name(0, "Ground floor"), "Ground floor");
    }

    #[test]
    fn days_since_1970_are_dates() {
        assert_eq!(super::civil(0), (1970, 1, 1));
        assert_eq!(super::civil(59), (1970, 3, 1));
        assert_eq!(super::civil(11_016), (2000, 2, 29));
        assert_eq!(super::civil(20_797), (2026, 12, 10));
        assert_eq!(super::civil(-1), (1969, 12, 31));
    }
}
