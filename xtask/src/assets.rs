//! `cargo xtask assets [<name>…]`: Blender run headless on each asset's source, the `.glb` exports, their pictures
//! and the manifest of source hashes rewritten (journal/D-004). Sources and exports lie in one tree of categories:
//! `assets/src/<category>/…/<name>/` gives `assets/<category>/…/<name>.glb` and `.png`. The manifest's test needs no
//! Blender, so CI runs it.

use anyhow::{Context as _, Result, anyhow, bail};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::run;

/// Where the exports and their pictures live, in the sources' tree of categories.
const EXPORTS: &str = "assets";
/// Where the sources live, one directory per asset (the one holding `build.py`) in a tree of categories; `_lib`
/// holds the code they share.
const SOURCES: &str = "assets/src";
const SHARED: &str = "_lib";
const MANIFEST: &str = "assets/MANIFEST";
const MANIFEST_HEADER: &str = "# Written by `cargo xtask assets` (journal/D-004); checked by its test. Do not edit.\n\
                               # <asset> <hash of its sources and of the _lib modules they import> <Blender that exported it>\n";

/// Where the detailed exports go, for the native app: local, ignored by git (journal/D-011, R1).
const DETAILED: &str = "assets-hd";

/// Exports the named assets, or all of them, at the high level of detail into [`DETAILED`], each with its picture: no
/// manifest, nothing committed.
pub(crate) fn build_detailed(root: &Path, names: &[String]) -> Result<()> {
    let all = sources(root)?;
    let selected = selected(&all, names)?;
    let blender = find_blender()?;
    for asset in selected {
        let output = asset.detailed(root);
        if let Some(folder) = output.parent() {
            fs::create_dir_all(folder)
                .with_context(|| format!("cannot create {}", folder.display()))?;
        }
        let mut command = detailed_command(&blender, root, asset);
        run(&mut command, &format!("blender: {} (detailed)", asset.name))?;
        eprintln!("==> {}", output.display());
    }
    Ok(())
}

/// Blender, about to export `asset` at the high level of detail into [`DETAILED`], its picture beside it: the
/// catalogue shows it natively (lot 5n).
fn detailed_command(blender: &Path, root: &Path, asset: &Source) -> Command {
    let mut command = blender_on(blender, root, asset);
    command
        .arg("--output")
        .arg(asset.detailed(root))
        .arg("--picture")
        .arg(asset.detailed(root).with_extension("png"))
        .args(["--detail", "high"]);
    command
}

/// The sources `names` names, or all of them; a name no source has refused.
fn selected<'a>(all: &'a [Source], names: &[String]) -> Result<Vec<&'a Source>> {
    if names.is_empty() {
        return Ok(all.iter().collect());
    }
    names
        .iter()
        .map(|name| {
            all.iter()
                .find(|source| &source.name == name)
                .with_context(|| {
                    format!(
                        "no asset `{name}` in {SOURCES}/ (there are: {})",
                        all.iter()
                            .map(|source| source.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })
        })
        .collect()
}

/// Blender, headless, about to run `asset`'s script, its arguments to follow `--`.
fn blender_on(blender: &Path, root: &Path, asset: &Source) -> Command {
    let source = root.join(SOURCES).join(&asset.path);
    let mut command = Command::new(blender);
    command.arg("--background").arg("--factory-startup");
    let blend = source.join(format!("{}.blend", asset.name));
    if blend.is_file() {
        command.arg(&blend);
    }
    command
        .args(["--python-exit-code", "1", "--python"])
        .arg(source.join("build.py"))
        .arg("--");
    command
}

/// Exports the named assets, or all of them, and records them in the manifest.
pub(crate) fn build(root: &Path, names: &[String]) -> Result<()> {
    let all = sources(root)?;
    let selected = selected(&all, names)?;
    let blender = find_blender()?;
    let version = blender_version(&blender)?;
    let mut manifest = read_manifest(root)?;
    // An asset renamed or removed leaves no line behind.
    manifest.retain(|name, _| all.iter().any(|source| &source.name == name));
    for asset in selected {
        let name = &asset.name;
        let output = asset.export(root, "glb");
        let picture = asset.export(root, "png");
        if let Some(folder) = output.parent() {
            fs::create_dir_all(folder)
                .with_context(|| format!("cannot create {}", folder.display()))?;
        }
        let mut command = blender_on(&blender, root, asset);
        command
            .arg("--output")
            .arg(&output)
            .arg("--picture")
            .arg(&picture);
        run(&mut command, &format!("blender: {name}"))?;
        let hash = source_hash(root, &asset.path).with_context(|| name.clone())?;
        manifest.insert(
            name.clone(),
            Entry {
                hash,
                blender: version.clone(),
            },
        );
        eprintln!("==> {}", output.display());
    }
    write_manifest(root, &manifest)
}

/// What the manifest records for an asset.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    hash: u64,
    blender: String,
}

/// An asset's source: its name, and its directory's path below [`SOURCES`], `/` between folders, the category the
/// folders before its name.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Source {
    name: String,
    path: String,
}

impl Source {
    /// Its export (`glb`) or its picture (`png`), in the exports' tree.
    fn export(&self, root: &Path, extension: &str) -> PathBuf {
        root.join(EXPORTS)
            .join(format!("{}.{extension}", self.path))
    }

    /// Its detailed export, in [`DETAILED`]'s tree of categories, the same as the exports'.
    fn detailed(&self, root: &Path) -> PathBuf {
        root.join(DETAILED).join(format!("{}.glb", self.path))
    }
}

/// The assets' sources, the directories holding a `build.py` below [`SOURCES`] (hidden ones and those starting with
/// `_` skipped), sorted by name; a name found twice is refused, being what a project names (journal/D-004).
fn sources(root: &Path) -> Result<Vec<Source>> {
    let mut found = Vec::new();
    find_sources(&root.join(SOURCES), "", &mut found)?;
    found.sort_by(|a: &Source, b| a.name.cmp(&b.name));
    if let Some(pair) = found.windows(2).find(|pair| pair[0].name == pair[1].name) {
        bail!(
            "the asset name `{}` is given twice: {SOURCES}/{} and {SOURCES}/{}",
            pair[0].name,
            pair[0].path,
            pair[1].path
        );
    }
    Ok(found)
}

fn find_sources(dir: &Path, prefix: &str, found: &mut Vec<Source>) -> Result<()> {
    let entries = fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))?;
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !entry.path().is_dir() || name.starts_with('.') || name.starts_with('_') {
            continue;
        }
        let path = format!("{prefix}{name}");
        if name == "src" {
            // A library reads nothing under a `src` folder, where sources lie beside exports.
            bail!("{SOURCES}/{path}: a category cannot be named `src`");
        }
        if entry.path().join("build.py").is_file() {
            found.push(Source { name, path });
        } else {
            find_sources(&entry.path(), &format!("{path}/"), found)?;
        }
    }
    Ok(())
}

/// The hash of an asset's sources (`path` its directory below [`SOURCES`]) and of the shared modules they import,
/// directly or through one another: relative paths and contents, in a stable order. A shared module the asset does
/// not import leaves its hash, and its export, alone; an import in a form [`imported_modules`] does not read is
/// refused by [`unread_imports`]'s test on the tree, not missed.
fn source_hash(root: &Path, path: &str) -> Result<u64> {
    let base = root.join(SOURCES);
    let mut hash = Fnv1a::new();
    for file in hashed_files(root, path)? {
        let relative = file.strip_prefix(&base).unwrap_or(&file);
        hash.write(relative.to_string_lossy().replace('\\', "/").as_bytes());
        hash.write(&[0]);
        hash.write(&fs::read(&file).with_context(|| format!("cannot read {}", file.display()))?);
        hash.write(&[0]);
    }
    Ok(hash.finish())
}

/// The files an asset's hash covers, sorted: its own sources and the shared modules they import, directly or
/// through one another.
fn hashed_files(root: &Path, path: &str) -> Result<Vec<PathBuf>> {
    let base = root.join(SOURCES);
    let shared = base.join(SHARED);
    let mut files = Vec::new();
    collect_files(&base.join(path), &mut files)?;
    let mut read: Vec<PathBuf> = files
        .iter()
        .filter(|file| file.extension().is_some_and(|extension| extension == "py"))
        .cloned()
        .collect();
    while let Some(file) = read.pop() {
        let text =
            fs::read_to_string(&file).with_context(|| format!("cannot read {}", file.display()))?;
        for module in imported_modules(&text) {
            let candidate = shared.join(format!("{module}.py"));
            if candidate.is_file() && !files.contains(&candidate) {
                files.push(candidate.clone());
                read.push(candidate);
            }
        }
    }
    files.sort();
    Ok(files)
}

/// The top-level modules a Python source imports, read from its text line by line: `import a, b.c as d` gives `a`
/// and `b`, `from e.f import g` gives `e`, at any indentation (an import inside a function counts); a relative
/// import names none. A comment is left out; an import in a string counts, which costs at most an export for
/// nothing. Other forms are not read: [`unread_imports`] finds them.
fn imported_modules(text: &str) -> Vec<&str> {
    fn top(name: &str) -> Option<&str> {
        let name = name.split('.').next()?.trim();
        (!name.is_empty()).then_some(name)
    }
    let mut modules = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if let Some(rest) = line.strip_prefix("import ") {
            modules.extend(
                rest.split(',')
                    .filter_map(|item| item.split_whitespace().next())
                    .filter_map(top),
            );
        } else if let Some(rest) = line.strip_prefix("from ") {
            modules.extend(rest.split_whitespace().next().and_then(top));
        }
    }
    modules
}

/// The lines of a Python source that import in a form [`imported_modules`] does not read, with their numbers from
/// 1: the word `import` anywhere but at the start of `import …` or `from … import …`, a line of several statements
/// (`;`) or continued on the next (`\\`), and any `importlib` or `__import__`. A module so imported would be missing
/// from its asset's hash, its export going stale unseen: such a line is refused rather than read.
#[cfg(test)]
fn unread_imports(text: &str) -> Vec<(usize, &str)> {
    let is_word = |code: &str, word: &str| {
        code.match_indices(word).any(|(at, _)| {
            let around =
                |c: Option<char>| c.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
            around(code[..at].chars().next_back()) && around(code[at + word.len()..].chars().next())
        })
    };
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            let code = line.split('#').next().unwrap_or_default().trim();
            if code.contains("importlib") || code.contains("__import__") {
                return true;
            }
            if !is_word(code, "import") {
                return false;
            }
            let read = (code.starts_with("import ") || code.starts_with("from "))
                && !code.contains(';')
                && !code.ends_with('\\');
            !read
        })
        .map(|(number, line)| (number + 1, line))
        .collect()
}

/// Every source file under `dir`, skipping what tools leave behind (hidden files, bytecode, Blender backups).
fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    let entries = fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.')
            || name == "__pycache__"
            || name.ends_with(".blend1")
            || name.ends_with(".blend2")
        {
            continue;
        }
        if path.is_dir() {
            collect_files(&path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}

/// FNV-1a, 64 bits: enough to notice that a source changed; not a security measure.
struct Fnv1a(u64);

impl Fnv1a {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= u64::from(byte);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

fn read_manifest(root: &Path) -> Result<BTreeMap<String, Entry>> {
    let path = root.join(MANIFEST);
    match fs::read_to_string(&path) {
        Ok(text) => parse_manifest(&text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

fn parse_manifest(text: &str) -> Result<BTreeMap<String, Entry>> {
    let mut entries = BTreeMap::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [name, hash, blender] = fields.as_slice() else {
            bail!("bad manifest line: {line}");
        };
        let hash = hash
            .strip_prefix("fnv1a64:")
            .and_then(|hex| u64::from_str_radix(hex, 16).ok())
            .with_context(|| format!("bad hash in manifest line: {line}"))?;
        let blender = blender
            .strip_prefix("blender-")
            .unwrap_or(blender)
            .to_owned();
        entries.insert((*name).to_owned(), Entry { hash, blender });
    }
    Ok(entries)
}

fn write_manifest(root: &Path, entries: &BTreeMap<String, Entry>) -> Result<()> {
    let mut text = MANIFEST_HEADER.to_owned();
    for (name, entry) in entries {
        // Writing to a String cannot fail.
        let _ = writeln!(
            text,
            "{name} fnv1a64:{:016x} blender-{}",
            entry.hash, entry.blender
        );
    }
    let path = root.join(MANIFEST);
    fs::write(&path, text).with_context(|| format!("cannot write {}", path.display()))
}

/// Blender, from `BLENDER`, the `PATH`, or the macOS application bundle.
fn find_blender() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("BLENDER") {
        return Ok(PathBuf::from(path));
    }
    if Command::new("blender").arg("--version").output().is_ok() {
        return Ok(PathBuf::from("blender"));
    }
    let bundle = Path::new("/Applications/Blender.app/Contents/MacOS/Blender");
    if bundle.is_file() {
        return Ok(bundle.to_owned());
    }
    Err(anyhow!(
        "Blender not found: set BLENDER to its executable, or put `blender` on the PATH"
    ))
}

/// The version Blender reports, `5.3.0` from `Blender 5.3.0`.
fn blender_version(blender: &Path) -> Result<String> {
    let output = Command::new(blender)
        .arg("--version")
        .output()
        .with_context(|| format!("cannot run {}", blender.display()))?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| line.strip_prefix("Blender "))
        .and_then(|rest| rest.split_whitespace().next())
        .map(str::to_owned)
        .context("Blender did not report its version")
}

/// What is out of step between sources, exports, pictures and the manifest; empty when all agree. Run by the test
/// below, that is by `cargo test` and CI, which have no Blender.
#[cfg(test)]
fn check(root: &Path) -> Result<Vec<String>> {
    let sources = sources(root)?;
    let manifest = read_manifest(root)?;
    let mut problems = Vec::new();
    for source in &sources {
        let name = &source.name;
        let fix = format!("run `cargo xtask assets {name}`");
        for extension in ["glb", "png"] {
            if !source.export(root, extension).is_file() {
                problems.push(format!(
                    "{name}: no {EXPORTS}/{}.{extension}; {fix}",
                    source.path
                ));
            }
        }
        match manifest.get(name) {
            None => problems.push(format!("{name}: not in the manifest; {fix}")),
            Some(entry) if entry.hash != source_hash(root, &source.path)? => {
                problems.push(format!(
                    "{name}: its sources changed since the export; {fix}"
                ));
            }
            Some(_) => {}
        }
    }
    let names: Vec<&str> = sources.iter().map(|source| source.name.as_str()).collect();
    for name in manifest
        .keys()
        .filter(|name| !names.contains(&name.as_str()))
    {
        problems.push(format!(
            "{name}: in the manifest but has no source in {SOURCES}/"
        ));
    }
    for file in exported_files(root)? {
        let known = sources.iter().any(|source| {
            ["glb", "png"]
                .iter()
                .any(|extension| file == format!("{}.{extension}", source.path))
        });
        if !known {
            problems.push(format!(
                "{EXPORTS}/{file}: an export or a picture without a source in {SOURCES}/"
            ));
        }
    }
    Ok(problems)
}

/// The `.glb` and `.png` files of the exports' tree, [`SOURCES`] left out, as paths below [`EXPORTS`].
#[cfg(test)]
fn exported_files(root: &Path) -> Result<Vec<String>> {
    let mut files = Vec::new();
    collect_files(&root.join(EXPORTS), &mut files)?;
    let base = root.join(EXPORTS);
    let sources = root.join(SOURCES);
    Ok(files
        .into_iter()
        .filter(|file| !file.starts_with(&sources))
        .filter(|file| {
            file.extension()
                .is_some_and(|extension| extension == "glb" || extension == "png")
        })
        .filter_map(|file| {
            file.strip_prefix(&base)
                .ok()
                .map(|relative| relative.to_string_lossy().replace('\\', "/"))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{
        Entry, Fnv1a, check, exported_files, hashed_files, imported_modules, parse_manifest,
        source_hash, unread_imports,
    };

    /// The repository's own exports and their pictures agree with their sources (journal/D-004): no Blender needed.
    #[test]
    fn every_asset_has_its_export_and_its_picture() {
        let problems = check(&crate::workspace_root()).expect("the assets directory reads");
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    #[test]
    fn a_script_s_imports_are_read_from_its_text() {
        let text = "import os, sys\nimport h3d_assets  # noqa\nfrom h3d_assets import box, material\n\
                    def f():\n    import h3d_bake\n    from . import nothing\nimport bpy.ops as ops\n";
        assert_eq!(
            imported_modules(text),
            ["os", "sys", "h3d_assets", "h3d_assets", "h3d_bake", "bpy"]
        );
    }

    #[test]
    fn an_import_the_hash_would_miss_is_named() {
        let text = "import os, sys\n\
                    from h3d_assets import (\n\
                    import h3d_x  # read\n\
                    if DETAIL == \"high\": import h3d_bake\n\
                    try: import h3d_x\n\
                    x = 1; import h3d_x\n\
                    import os, \\\n\
                    import\th3d_x\n\
                    module = importlib.import_module(\"h3d_x\")\n\
                    __import__(\"h3d_x\")\n\
                    an important line # import in a comment\n\
                    \"\"\"the importer imports\"\"\"\n";
        let lines: Vec<usize> = unread_imports(text)
            .iter()
            .map(|(number, _)| *number)
            .collect();
        assert_eq!(lines, [4, 5, 6, 7, 8, 9, 10]);
    }

    #[test]
    fn every_shared_module_is_in_the_hash_of_an_asset_importing_it() {
        // A module the hash misses would leave its assets' exports stale unseen (journal/D-004).
        let root = crate::workspace_root();
        let base = root.join(super::SOURCES);
        let shared = base.join(super::SHARED);
        let mut modules = Vec::new();
        for entry in std::fs::read_dir(&shared).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "__pycache__" {
                continue;
            }
            let path = entry.path();
            assert!(
                path.is_file() && path.extension().is_some_and(|extension| extension == "py"),
                "{}: the shared code holds Python modules only, at its top",
                path.display()
            );
            modules.push(path);
        }
        let mut reached = std::collections::BTreeSet::new();
        for source in super::sources(&root).unwrap() {
            reached.extend(hashed_files(&root, &source.path).unwrap());
        }
        for module in modules {
            assert!(
                reached.contains(&module),
                "{}: imported by no asset",
                module.display()
            );
        }
        let mut files = Vec::new();
        super::collect_files(&base, &mut files).unwrap();
        for file in files
            .iter()
            .filter(|file| file.extension().is_some_and(|e| e == "py"))
        {
            let text = std::fs::read_to_string(file).unwrap();
            let unread = unread_imports(&text);
            assert!(
                unread.is_empty(),
                "{}: imports the hash cannot read: {unread:?}",
                file.display()
            );
        }
    }

    #[test]
    fn an_asset_s_hash_follows_only_the_shared_modules_it_imports() {
        let root = std::env::temp_dir().join(format!("h3d-assets-hash-{}", std::process::id()));
        let base = root.join(super::SOURCES);
        let write = |path: &str, text: &str| {
            let path = base.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("_lib/common.py", "import used\n");
        write("_lib/used.py", "x = 1\n");
        write("_lib/other.py", "y = 1\n");
        write("a/thing/build.py", "import common\n");
        let before = source_hash(&root, "a/thing").unwrap();
        // A shared module it does not import changes: its hash stays.
        write("_lib/other.py", "y = 2\n");
        assert_eq!(source_hash(&root, "a/thing").unwrap(), before);
        // One it imports through another changes: its hash follows.
        write("_lib/used.py", "x = 2\n");
        let after = source_hash(&root, "a/thing").unwrap();
        assert_ne!(after, before);
        // Its own sources, as before.
        write("a/thing/build.py", "import common  # changed\n");
        assert_ne!(source_hash(&root, "a/thing").unwrap(), after);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn every_export_is_a_real_gltf_binary() {
        let root = crate::workspace_root();
        for file in exported_files(&root).unwrap() {
            let path = root.join(super::EXPORTS).join(&file);
            if path.extension().is_some_and(|extension| extension == "glb") {
                let bytes = std::fs::read(&path).unwrap();
                assert_eq!(
                    bytes.get(..4),
                    Some(&b"glTF"[..]),
                    "{} is not glTF binary",
                    path.display()
                );
            }
        }
    }

    #[test]
    fn detailed_exports_lie_beside_the_tracked_tree_and_are_ignored() {
        // One per asset, in the exports' tree of categories, under a folder git ignores (journal/D-011,
        // R1): never committed, whatever `cargo xtask assets --detail` writes there.
        let root = crate::workspace_root();
        let sources = super::sources(&root).unwrap();
        let door = sources
            .iter()
            .find(|source| source.name == "door-kit")
            .unwrap();
        assert_eq!(
            door.detailed(&root),
            root.join("assets-hd/openings/door-kit.glb")
        );
        let ignored = std::fs::read_to_string(root.join(".gitignore")).unwrap();
        assert!(ignored.lines().any(|line| line.trim() == "/assets-hd"));
        // One export per asset, each its own path.
        let paths: std::collections::BTreeSet<_> = sources
            .iter()
            .map(|source| source.detailed(&root))
            .collect();
        assert_eq!(paths.len(), sources.len());
        // At the high level, into the detailed tree, its picture beside it (lot 5n).
        let command = super::detailed_command(std::path::Path::new("blender"), &root, door);
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(
            args.windows(2).any(|pair| pair == ["--detail", "high"]),
            "{args:?}"
        );
        assert!(
            args.windows(2).any(|pair| pair[0] == "--picture"
                && pair[1].ends_with("assets-hd/openings/door-kit.png")),
            "{args:?}"
        );
        assert!(
            args.iter()
                .any(|arg| arg.ends_with("assets-hd/openings/door-kit.glb"))
        );
    }

    #[test]
    fn the_manifest_reads_back() {
        let parsed =
            parse_manifest("# comment\n\ndoor fnv1a64:00000000000000ff blender-5.3.0\n").unwrap();
        assert_eq!(
            parsed.get("door"),
            Some(&Entry {
                hash: 0xff,
                blender: "5.3.0".to_owned()
            })
        );
        assert!(parse_manifest("door 12 blender-5.3.0").is_err());
    }

    #[test]
    fn fnv1a_matches_its_reference_values() {
        let mut empty = Fnv1a::new();
        empty.write(b"");
        assert_eq!(empty.finish(), 0xcbf2_9ce4_8422_2325);
        let mut a = Fnv1a::new();
        a.write(b"a");
        assert_eq!(a.finish(), 0xaf63_dc4c_8601_ec8c);
    }
}
