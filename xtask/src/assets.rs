//! `cargo xtask assets [<name>…]`: Blender run headless on each asset's source, the `.glb` exports and the
//! manifest of source hashes rewritten (journal/D-004). The manifest's test needs no Blender, so CI runs it.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::run;

/// Where the sources live, one directory per asset; `_lib` holds the code they share.
const SOURCES: &str = "assets/src";
const SHARED: &str = "_lib";
const MANIFEST: &str = "assets/MANIFEST";
const MANIFEST_HEADER: &str = "# Written by `cargo xtask assets` (journal/D-004); checked by its test. Do not edit.\n\
                               # <asset> <hash of its sources and of _lib> <Blender that exported it>\n";

/// Exports the named assets, or all of them, and records them in the manifest.
pub(crate) fn build(root: &Path, names: &[String]) -> Result<(), String> {
    let all = asset_names(root)?;
    let selected: Vec<String> = if names.is_empty() {
        all.clone()
    } else {
        names.to_vec()
    };
    if let Some(unknown) = selected.iter().find(|name| !all.contains(name)) {
        return Err(format!(
            "no asset `{unknown}` in {SOURCES}/ (there are: {})",
            all.join(", ")
        ));
    }

    let blender = find_blender()?;
    let version = blender_version(&blender)?;
    let mut manifest = read_manifest(root)?;
    for name in &selected {
        let source = root.join(SOURCES).join(name);
        let output = root.join("assets").join(format!("{name}.glb"));
        let mut command = Command::new(&blender);
        command.arg("--background").arg("--factory-startup");
        let blend = source.join(format!("{name}.blend"));
        if blend.is_file() {
            command.arg(&blend);
        }
        command
            .args(["--python-exit-code", "1", "--python"])
            .arg(source.join("build.py"))
            .arg("--")
            .arg("--output")
            .arg(&output);
        run(&mut command, &format!("blender: {name}"))?;
        let hash = source_hash(root, name).map_err(|error| format!("{name}: {error}"))?;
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

/// The assets that have a source directory, sorted.
fn asset_names(root: &Path) -> Result<Vec<String>, String> {
    let dir = root.join(SOURCES);
    let entries =
        fs::read_dir(&dir).map_err(|error| format!("cannot read {}: {error}", dir.display()))?;
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name != SHARED && !name.starts_with('.') && !name.starts_with('_'))
        .collect();
    names.sort();
    Ok(names)
}

/// The hash of an asset's sources and of the shared code: relative paths and contents, in a stable order.
fn source_hash(root: &Path, name: &str) -> Result<u64, String> {
    let mut files = Vec::new();
    for dir in [SHARED, name] {
        collect_files(&root.join(SOURCES).join(dir), &mut files)?;
    }
    files.sort();
    let base = root.join(SOURCES);
    let mut hash = Fnv1a::new();
    for file in files {
        let relative = file.strip_prefix(&base).unwrap_or(&file);
        hash.write(relative.to_string_lossy().replace('\\', "/").as_bytes());
        hash.write(&[0]);
        hash.write(
            &fs::read(&file).map_err(|error| format!("cannot read {}: {error}", file.display()))?,
        );
        hash.write(&[0]);
    }
    Ok(hash.finish())
}

/// Every source file under `dir`, skipping what tools leave behind (hidden files, bytecode, Blender backups).
fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries =
        fs::read_dir(dir).map_err(|error| format!("cannot read {}: {error}", dir.display()))?;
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

fn read_manifest(root: &Path) -> Result<BTreeMap<String, Entry>, String> {
    let path = root.join(MANIFEST);
    match fs::read_to_string(&path) {
        Ok(text) => parse_manifest(&text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

fn parse_manifest(text: &str) -> Result<BTreeMap<String, Entry>, String> {
    let mut entries = BTreeMap::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [name, hash, blender] = fields.as_slice() else {
            return Err(format!("bad manifest line: {line}"));
        };
        let hash = hash
            .strip_prefix("fnv1a64:")
            .and_then(|hex| u64::from_str_radix(hex, 16).ok())
            .ok_or_else(|| format!("bad hash in manifest line: {line}"))?;
        let blender = blender
            .strip_prefix("blender-")
            .unwrap_or(blender)
            .to_owned();
        entries.insert((*name).to_owned(), Entry { hash, blender });
    }
    Ok(entries)
}

fn write_manifest(root: &Path, entries: &BTreeMap<String, Entry>) -> Result<(), String> {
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
    fs::write(&path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// Blender, from `BLENDER`, the `PATH`, or the macOS application bundle.
fn find_blender() -> Result<PathBuf, String> {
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
    Err("Blender not found: set BLENDER to its executable, or put `blender` on the PATH".to_owned())
}

/// The version Blender reports, `5.3.0` from `Blender 5.3.0`.
fn blender_version(blender: &Path) -> Result<String, String> {
    let output = Command::new(blender)
        .arg("--version")
        .output()
        .map_err(|error| format!("cannot run {}: {error}", blender.display()))?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| line.strip_prefix("Blender "))
        .and_then(|rest| rest.split_whitespace().next())
        .map(str::to_owned)
        .ok_or_else(|| "Blender did not report its version".to_owned())
}

/// What is out of step between sources, exports and the manifest; empty when all agree. Run by the test below,
/// that is by `cargo test` and CI, which have no Blender.
#[cfg(test)]
fn check(root: &Path) -> Result<Vec<String>, String> {
    let names = asset_names(root)?;
    let manifest = read_manifest(root)?;
    let mut problems = Vec::new();
    for name in &names {
        let fix = format!("run `cargo xtask assets {name}`");
        if !root.join("assets").join(format!("{name}.glb")).is_file() {
            problems.push(format!("{name}: no assets/{name}.glb; {fix}"));
        }
        match manifest.get(name) {
            None => problems.push(format!("{name}: not in the manifest; {fix}")),
            Some(entry) if entry.hash != source_hash(root, name)? => {
                problems.push(format!(
                    "{name}: its sources changed since the export; {fix}"
                ));
            }
            Some(_) => {}
        }
    }
    for name in manifest.keys().filter(|name| !names.contains(name)) {
        problems.push(format!(
            "{name}: in the manifest but has no source in {SOURCES}/"
        ));
    }
    let exports = fs::read_dir(root.join("assets"))
        .map_err(|error| format!("cannot read assets/: {error}"))?;
    for entry in exports.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        if let Some(name) = file.strip_suffix(".glb")
            && !names.iter().any(|known| known == name)
        {
            problems.push(format!(
                "assets/{file}: an export without a source in {SOURCES}/"
            ));
        }
    }
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::{Entry, Fnv1a, check, parse_manifest};

    /// The repository's own exports agree with their sources (journal/D-004): no Blender needed.
    #[test]
    fn exports_match_their_sources() {
        let problems = check(&crate::workspace_root()).expect("the assets directory reads");
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    #[test]
    fn every_export_is_a_real_gltf_binary() {
        let root = crate::workspace_root();
        for entry in std::fs::read_dir(root.join("assets")).unwrap().flatten() {
            let path = entry.path();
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
