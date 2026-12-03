//! Finding the VST3 plug-ins installed on this computer.
//!
//! Each bundle is looked at in a separate copy of Oxbeat (`--probe-vst3`), so a
//! plug-in that crashes while loading can't take the app down with it. What was
//! found is remembered, and a bundle is only looked at again when it changes.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant, UNIX_EPOCH};

use super::Info;

/// The argument that makes Oxbeat probe one bundle and print what it found.
pub const PROBE_ARG: &str = "--probe-vst3";
/// A plug-in that takes longer than this to load is skipped.
const PROBE_TIMEOUT: Duration = Duration::from_secs(30);

/// Everything found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    pub plugins: Vec<Info>,
    /// Bundles that could not be loaded, and why.
    pub failed: Vec<(PathBuf, String)>,
}

impl Catalog {
    pub fn instruments(&self) -> impl Iterator<Item = &Info> {
        self.plugins.iter().filter(|p| p.instrument)
    }

    pub fn effects(&self) -> impl Iterator<Item = &Info> {
        self.plugins.iter().filter(|p| !p.instrument)
    }
}

/// Where plug-ins are looked for: the system's usual VST3 folders, any in the
/// `OXBEAT_VST3_PATH` variable, then `extra`.
pub fn folders(extra: &[PathBuf]) -> Vec<PathBuf> {
    let mut all = vst3_host::discovery::scan_standard_paths();
    if let Some(list) = std::env::var_os("OXBEAT_VST3_PATH") {
        all.extend(std::env::split_paths(&list));
    }
    all.extend(extra.iter().cloned());
    let mut seen = Vec::new();
    all.retain(|p| {
        let fresh = !seen.contains(p);
        seen.push(p.clone());
        fresh
    });
    all
}

/// Load one bundle in this process and describe it.
pub fn probe(path: &Path) -> Result<Info, String> {
    let i = vst3_host::discovery::get_plugin_info(path).map_err(|e| e.to_string())?;
    let category = i.category.to_ascii_lowercase();
    let instrument = category.contains("instrument") || (i.audio_inputs == 0 && i.has_midi_input);
    Ok(Info {
        path: path.to_path_buf(),
        uid: i.uid,
        name: if i.name.trim().is_empty() {
            path.file_stem()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
        } else {
            i.name
        },
        vendor: i.vendor,
        instrument,
    })
}

/// Probe one bundle in a separate copy of this program.
pub fn probe_isolated(path: &Path) -> Result<Info, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(exe)
        .arg(PROBE_ARG)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() > PROBE_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("it took too long to load".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(e.to_string()),
        }
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().rev().find(|l| l.starts_with('{'));
    match line.map(serde_json::from_str::<Result<Info, String>>) {
        Some(Ok(result)) => result,
        _ if !out.status.success() => Err("it crashed while loading".into()),
        _ => Err("it did not describe itself".into()),
    }
}

/// When started as `oxbeat --probe-vst3 <bundle>`: probe it, print the result as
/// one line of JSON, and return the exit code. None for a normal start.
pub fn probe_main() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != PROBE_ARG {
        return None;
    }
    let path = PathBuf::from(args.next()?);
    let result = probe(&path);
    println!("{}", serde_json::to_string(&result).unwrap_or_default());
    Some(if result.is_ok() { 0 } else { 1 })
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Cache {
    entries: Vec<Entry>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Entry {
    path: PathBuf,
    /// Seconds since 1970 the bundle was last changed, when looked at.
    modified: u64,
    result: Result<Info, String>,
}

fn modified(path: &Path) -> u64 {
    // A bundle is a folder: its binary changes when the plug-in is updated.
    let binary = vst3_host::discovery::get_vst3_binary_path(path).unwrap_or(path.to_path_buf());
    [path, binary.as_path()]
        .iter()
        .filter_map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
        .filter_map(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .max()
        .unwrap_or(0)
}

/// Find the plug-ins in `folders`, reusing what `cache_file` remembers unless
/// `fresh`, and remember the result.
pub fn scan(
    folders: &[PathBuf],
    cache_file: &Path,
    fresh: bool,
    probe: &dyn Fn(&Path) -> Result<Info, String>,
) -> Catalog {
    let cache: Cache = if fresh {
        Cache::default()
    } else {
        std::fs::read(cache_file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    };
    let existing: Vec<&PathBuf> = folders.iter().filter(|f| f.is_dir()).collect();
    let mut bundles = Vec::new();
    for folder in existing {
        if let Ok(found) = vst3_host::discovery::scan_directories(std::slice::from_ref(folder)) {
            for b in found {
                if !bundles.contains(&b) {
                    bundles.push(b);
                }
            }
        }
    }
    let mut entries = Vec::new();
    for path in bundles {
        let m = modified(&path);
        let entry = match cache
            .entries
            .iter()
            .find(|e| e.path == path && e.modified == m)
        {
            Some(e) => e.clone(),
            None => Entry {
                result: probe(&path),
                path,
                modified: m,
            },
        };
        entries.push(entry);
    }
    if let Some(dir) = cache_file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let cache = Cache { entries };
    if let Ok(bytes) = serde_json::to_vec_pretty(&cache) {
        let _ = std::fs::write(cache_file, bytes);
    }
    let mut catalog = Catalog::default();
    for e in cache.entries {
        match e.result {
            Ok(info) => catalog.plugins.push(info),
            Err(why) => catalog.failed.push((e.path, why)),
        }
    }
    catalog
        .plugins
        .sort_by_key(|p| (p.name.to_lowercase(), p.vendor.to_lowercase()));
    catalog
}

/// The file found plug-ins are remembered in.
pub fn cache_file() -> PathBuf {
    crate::sounds::library::data_dir().join("plugins.json")
}

/// Folders the person added by hand, remembered between runs.
fn folders_file() -> PathBuf {
    crate::sounds::library::data_dir().join("plugin-folders.json")
}

pub fn added_folders() -> Vec<PathBuf> {
    std::fs::read(folders_file())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn add_folder(folder: PathBuf) {
    let mut all = added_folders();
    if !all.contains(&folder) {
        all.push(folder);
    }
    let _ = std::fs::create_dir_all(crate::sounds::library::data_dir());
    if let Ok(bytes) = serde_json::to_vec_pretty(&all) {
        let _ = std::fs::write(folders_file(), bytes);
    }
}

/// Scan on a background thread, each bundle in its own process.
pub fn start(fresh: bool) -> Receiver<Catalog> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("plug-in scan".into())
        .spawn(move || {
            let catalog = scan(
                &folders(&added_folders()),
                &cache_file(),
                fresh,
                &probe_isolated,
            );
            let _ = tx.send(catalog);
        })
        .expect("could not start the plug-in scan");
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn finds_the_test_plugins_and_remembers_them() {
        let Some(dir) = super::super::tests::test_bundles() else {
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("plugins.json");
        let probes = Cell::new(0);
        let counting = |p: &Path| {
            probes.set(probes.get() + 1);
            probe(p)
        };
        let c = scan(std::slice::from_ref(&dir), &cache, false, &counting);
        assert_eq!(probes.get(), 2);
        let synth: Vec<_> = c.instruments().map(|p| p.name.as_str()).collect();
        let fx: Vec<_> = c.effects().map(|p| p.name.as_str()).collect();
        assert_eq!(synth, ["Oxbeat Test Synth"]);
        assert_eq!(fx, ["Oxbeat Test Gain"]);
        assert_eq!(c.plugins[1].vendor, "Oxbeat");

        // Unchanged bundles come from the cache...
        let again = scan(std::slice::from_ref(&dir), &cache, false, &counting);
        assert_eq!(probes.get(), 2);
        assert_eq!(again, c);
        // ...unless asked to look again.
        scan(std::slice::from_ref(&dir), &cache, true, &counting);
        assert_eq!(probes.get(), 4);
    }

    #[test]
    fn broken_bundles_are_listed_with_a_reason() {
        let tmp = tempfile::tempdir().unwrap();
        let bundle = tmp.path().join("Broken.vst3/Contents/x86_64-linux");
        std::fs::create_dir_all(&bundle).unwrap();
        std::fs::write(bundle.join("Broken.so"), b"not a library").unwrap();
        let c = scan(
            &[tmp.path().to_path_buf(), tmp.path().join("missing")],
            &tmp.path().join("cache.json"),
            false,
            &probe,
        );
        assert!(c.plugins.is_empty());
        assert_eq!(c.failed.len(), 1);
        assert!(c.failed[0].0.ends_with("Broken.vst3"));
    }

    #[test]
    fn folders_have_no_repeats() {
        let extra = vec![PathBuf::from("/a"), PathBuf::from("/a")];
        let f = folders(&extra);
        assert_eq!(
            f.iter().filter(|p| p.as_path() == Path::new("/a")).count(),
            1
        );
    }
}
