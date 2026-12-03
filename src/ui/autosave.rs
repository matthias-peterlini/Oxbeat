//! A safety copy of the song, written every few seconds while it changes, so a crash
//! or a power cut never costs more than a moment of work. A clean exit removes it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::project::Project;

const PROJECT: &str = "project.json";
const SESSION: &str = "session.json";

/// Where the project's recordings and its saved bundle (if any) live.
#[derive(Serialize, Deserialize)]
struct Session {
    audio_dir: PathBuf,
    bundle: Option<PathBuf>,
}

pub struct Recovered {
    pub project: Project,
    pub audio_dir: PathBuf,
    pub bundle: Option<PathBuf>,
}

fn dir() -> PathBuf {
    crate::sounds::library::data_dir().join("autosave")
}

pub fn write(project_json: &str, audio_dir: &Path, bundle: Option<&Path>) -> std::io::Result<()> {
    write_in(&dir(), project_json, audio_dir, bundle)
}

fn write_in(
    dir: &Path,
    project_json: &str,
    audio_dir: &Path,
    bundle: Option<&Path>,
) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let session = Session {
        audio_dir: audio_dir.to_path_buf(),
        bundle: bundle.map(Path::to_path_buf),
    };
    std::fs::write(dir.join(SESSION), serde_json::to_string(&session)?)?;
    let tmp = dir.join("project.json.tmp");
    std::fs::write(&tmp, project_json)?;
    std::fs::rename(tmp, dir.join(PROJECT))
}

/// The song left behind by a session that didn't close cleanly, if any.
pub fn take() -> Option<Recovered> {
    read_in(&dir())
}

fn read_in(dir: &Path) -> Option<Recovered> {
    let session: Session =
        serde_json::from_str(&std::fs::read_to_string(dir.join(SESSION)).ok()?).ok()?;
    let project = crate::project::io::load(dir).ok()?;
    // An untouched starter isn't worth asking about.
    if project.tracks.iter().all(|t| t.clips.is_empty()) {
        return None;
    }
    Some(Recovered {
        project,
        audio_dir: session.audio_dir,
        bundle: session.bundle.filter(|b| b.is_dir()),
    })
}

pub fn clear() {
    let _ = std::fs::remove_dir_all(dir());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_a_song_with_its_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("autosave");
        assert!(read_in(&d).is_none());
        let p = crate::music::starter::song(crate::music::loops::Genre::Funk, false);
        let json = serde_json::to_string(&p).unwrap();
        write_in(&d, &json, Path::new("/x/audio"), Some(tmp.path())).unwrap();
        let r = read_in(&d).unwrap();
        assert_eq!(r.project, p);
        assert_eq!(r.audio_dir, PathBuf::from("/x/audio"));
        assert_eq!(r.bundle.as_deref(), Some(tmp.path()));
    }

    #[test]
    fn empty_songs_are_not_offered() {
        let tmp = tempfile::tempdir().unwrap();
        let p = Project::default();
        write_in(
            tmp.path(),
            &serde_json::to_string(&p).unwrap(),
            Path::new("a"),
            None,
        )
        .unwrap();
        assert!(read_in(tmp.path()).is_none());
    }
}
