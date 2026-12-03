//! Song starters: a new project with drums, bass, chords and a tune already laid
//! out in a style, ready to play over, change or record onto.

use super::loops::{BEATS_PER_BAR, Genre, LOOP_BARS, Loop, Part};
use crate::project::effects::{Effect, EffectKind};
use crate::project::{Clip, Project, TrackKind};

/// (track name, sound id) a starter uses for each part: built-in synths, or Essentials when it is there.
pub fn sound(genre: Genre, part: Part, essentials: bool) -> (&'static str, &'static str) {
    if !essentials {
        return match part {
            Part::Bass => ("Bass", "Bass"),
            Part::Chords if matches!(genre, Genre::Trap | Genre::House) => ("Pad", "Pad"),
            Part::Chords => ("Keys", "Keys"),
            _ => ("Lead", "Lead"),
        };
    }
    match part {
        Part::Bass => match genre {
            Genre::Trap | Genre::House | Genre::Reggaeton => {
                ("Synth Bass", "pack:essentials/GeneralUser-GS.sf2#0:38")
            }
            Genre::Funk => ("Slap Bass", "pack:essentials/GeneralUser-GS.sf2#0:36"),
            _ => ("Finger Bass", "pack:essentials/GeneralUser-GS.sf2#0:33"),
        },
        Part::Chords => match genre {
            Genre::LoFi | Genre::HipHop | Genre::Funk => {
                ("Electric Piano", "pack:essentials/E-Piano.sfz")
            }
            Genre::Trap | Genre::House => ("Warm Pad", "pack:essentials/GeneralUser-GS.sf2#0:89"),
            Genre::Rock => (
                "Overdrive Guitar",
                "pack:essentials/GeneralUser-GS.sf2#0:29",
            ),
            _ => ("Grand Piano", crate::sounds::ESSENTIALS_PIANO),
        },
        _ => match genre {
            Genre::LoFi | Genre::HipHop => {
                ("Vibraphone", "pack:essentials/GeneralUser-GS.sf2#0:11")
            }
            Genre::Rock | Genre::Pop => ("Square Lead", "pack:essentials/GeneralUser-GS.sf2#0:80"),
            _ => ("Saw Lead", "pack:essentials/GeneralUser-GS.sf2#0:81"),
        },
    }
}

/// The instrument name of a sound starters use, e.g. "Finger Bass" for its preset.
pub fn known_name(sound_id: &str) -> Option<&'static str> {
    Genre::ALL.into_iter().find_map(|g| {
        [Part::Bass, Part::Chords, Part::Melody]
            .into_iter()
            .map(|p| sound(g, p, true))
            .find(|(_, id)| *id == sound_id)
            .map(|(name, _)| name)
    })
}

/// An eight-bar song: an intro of chords and a beat, then everything together.
pub fn song(genre: Genre, essentials: bool) -> Project {
    let key = genre.key();
    let mut p = Project::new(
        &format!("{} Song", genre.name()),
        genre.tempo(),
        &key.name(),
    );
    let section = LOOP_BARS as f64 * BEATS_PER_BAR;
    let kit = crate::sounds::default_kit(essentials);
    let drums = p.add_drums_track(kit);
    let parts: [(Part, &[(f64, Part)]); 4] = [
        (
            Part::Chords,
            &[(0.0, Part::Chords), (section, Part::Chords)],
        ),
        (Part::Bass, &[(section, Part::Bass)]),
        (Part::Melody, &[(section, Part::Melody)]),
        (Part::Beat, &[(0.0, Part::Beat), (section, Part::BusyBeat)]),
    ];
    for (role, clips) in parts {
        let track = if role.is_drums() {
            drums
        } else {
            let (_, id) = sound(genre, role, essentials);
            let name = match role {
                Part::Bass => "Bass",
                Part::Chords => "Chords",
                _ => "Melody",
            };
            let t = p.add_track(
                name,
                TrackKind::Instrument {
                    preset: id.to_string(),
                },
            );
            if let Some(track) = p.track_mut(t) {
                track.volume = match role {
                    Part::Bass => 0.8,
                    Part::Chords => 0.6,
                    _ => 0.55,
                };
                if role == Part::Melody {
                    track.effects = vec![
                        Effect::with(
                            EffectKind::Delay,
                            &[(0, 60_000.0 / genre.tempo() as f32 * 0.75), (2, 0.2)],
                        ),
                        Effect::with(EffectKind::Reverb, &[(2, 0.2)]),
                    ];
                } else if role == Part::Chords {
                    track.effects = vec![Effect::with(EffectKind::Reverb, &[(0, 0.5), (2, 0.18)])];
                }
            }
            t
        };
        for (start, part) in clips {
            let l = Loop { genre, part: *part };
            let id = p.new_id();
            if let Some(t) = p.track_mut(track) {
                t.clips.push(Clip {
                    id,
                    start_beat: *start,
                    length_beats: l.length_beats(),
                    notes: l.notes(key),
                    ..Clip::default()
                });
            }
        }
    }
    // The intro beat ends with a fill into the full section.
    if let Some(t) = p.track_mut(drums)
        && let Some(first) = t.clips.iter_mut().find(|c| c.start_beat == 0.0)
    {
        first.notes = Loop {
            genre,
            part: Part::BeatFill,
        }
        .notes(key);
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_makes_a_full_song() {
        for genre in Genre::ALL {
            for essentials in [false, true] {
                let p = song(genre, essentials);
                assert_eq!(p.tracks.len(), 4, "{}", genre.name());
                assert_eq!(p.tempo_bpm, genre.tempo());
                assert!(p.tracks.iter().all(|t| !t.clips.is_empty()));
                assert!(p.tracks[0].is_drums());
                let end = p
                    .tracks
                    .iter()
                    .flat_map(|t| &t.clips)
                    .map(|c| c.end_beat())
                    .fold(0.0, f64::max);
                assert_eq!(end, 32.0);
                // Ids stay unique.
                let mut ids: Vec<u64> = p
                    .tracks
                    .iter()
                    .flat_map(|t| std::iter::once(t.id).chain(t.clips.iter().map(|c| c.id)))
                    .collect();
                ids.sort_unstable();
                let n = ids.len();
                ids.dedup();
                assert_eq!(ids.len(), n);
            }
        }
    }

    #[test]
    fn preset_sounds_have_readable_names() {
        assert_eq!(
            known_name("pack:essentials/GeneralUser-GS.sf2#0:33"),
            Some("Finger Bass")
        );
        assert_eq!(known_name("Keys"), None);
    }

    #[test]
    fn built_in_sounds_without_essentials() {
        let p = song(Genre::Pop, false);
        for t in &p.tracks {
            let s = t.sound().unwrap();
            assert!(
                crate::engine::instrument::Instrument::builtin(s, 48_000).is_some(),
                "{s}"
            );
        }
    }
}
