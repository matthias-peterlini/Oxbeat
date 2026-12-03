//! Standard MIDI files (.mid): export a song's notes for other apps, and bring
//! notes from other apps in as tracks.

use std::path::Path;

use super::{Clip, Note, Project, TrackKind};

const PPQ: u16 = 480;
/// GM drums play on the tenth channel.
const DRUM_CHANNEL: u8 = 9;

fn vlq(mut v: u32, out: &mut Vec<u8>) {
    let mut bytes = [0u8; 5];
    let mut n = 0;
    loop {
        bytes[n] = (v & 0x7f) as u8;
        n += 1;
        v >>= 7;
        if v == 0 {
            break;
        }
    }
    for i in (0..n).rev() {
        out.push(bytes[i] | if i > 0 { 0x80 } else { 0 });
    }
}

fn chunk(kind: &[u8; 4], data: &[u8], out: &mut Vec<u8>) {
    out.extend_from_slice(kind);
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(data);
}

fn ticks(beat: f64) -> u32 {
    (beat.max(0.0) * PPQ as f64).round() as u32
}

/// The song as a type-1 MIDI file: a tempo track, then one track per note track.
pub fn write(project: &Project) -> Vec<u8> {
    let mut out = Vec::new();
    let note_tracks: Vec<_> = project.tracks.iter().filter(|t| !t.is_audio()).collect();
    let mut header = Vec::new();
    header.extend_from_slice(&1u16.to_be_bytes());
    header.extend_from_slice(&(note_tracks.len() as u16 + 1).to_be_bytes());
    header.extend_from_slice(&PPQ.to_be_bytes());
    chunk(b"MThd", &header, &mut out);

    let mut tempo = Vec::new();
    let usec = (60_000_000.0 / project.tempo_bpm.max(1.0)).round() as u32;
    tempo.extend_from_slice(&[0, 0xff, 0x51, 3]);
    tempo.extend_from_slice(&usec.to_be_bytes()[1..]);
    tempo.extend_from_slice(&[0, 0xff, 0x58, 4, 4, 2, 24, 8]);
    meta_text(0x03, &project.name, &mut tempo);
    tempo.extend_from_slice(&[0, 0xff, 0x2f, 0]);
    chunk(b"MTrk", &tempo, &mut out);

    let mut melodic_channel = 0u8;
    for t in note_tracks {
        let channel = if t.is_drums() {
            DRUM_CHANNEL
        } else {
            let c = melodic_channel;
            melodic_channel = (melodic_channel + 1) % 16;
            if melodic_channel == DRUM_CHANNEL {
                melodic_channel += 1;
            }
            c
        };
        // (tick, is_on, pitch, velocity); offs sort before ons at the same tick.
        let mut events: Vec<(u32, bool, u8, u8)> = Vec::new();
        for clip in &t.clips {
            for n in &clip.notes {
                if n.start_beat >= clip.length_beats {
                    continue;
                }
                let on = clip.start_beat + n.start_beat;
                let len = n.length_beats.min(clip.length_beats - n.start_beat);
                let (a, b) = (ticks(on), ticks(on + len).max(ticks(on) + 1));
                events.push((a, true, n.pitch.min(127), n.velocity.clamp(1, 127)));
                events.push((b, false, n.pitch.min(127), 0));
            }
        }
        events.sort_by_key(|e| (e.0, e.1, e.2));
        let mut data = Vec::new();
        meta_text(0x03, &t.name, &mut data);
        let mut now = 0;
        for (tick, on, pitch, velocity) in events {
            vlq(tick - now, &mut data);
            now = tick;
            let status = if on { 0x90 } else { 0x80 } | channel;
            data.extend_from_slice(&[status, pitch, if on { velocity } else { 64 }]);
        }
        data.extend_from_slice(&[0, 0xff, 0x2f, 0]);
        chunk(b"MTrk", &data, &mut out);
    }
    out
}

fn meta_text(kind: u8, text: &str, out: &mut Vec<u8>) {
    let bytes = text.as_bytes();
    out.extend_from_slice(&[0, 0xff, kind]);
    vlq(bytes.len() as u32, out);
    out.extend_from_slice(bytes);
}

pub fn export(project: &Project, path: &Path) -> std::io::Result<()> {
    std::fs::write(path, write(project))
}

/// Notes read from a MIDI file, one entry per track that has notes.
#[derive(Debug, Default)]
pub struct Imported {
    pub tempo_bpm: Option<f64>,
    pub tracks: Vec<ImportedTrack>,
}

#[derive(Debug, Default)]
pub struct ImportedTrack {
    pub name: String,
    pub drums: bool,
    /// Song time, in beats.
    pub notes: Vec<Note>,
}

#[derive(Debug, thiserror::Error)]
pub enum MidiError {
    #[error("This isn't a MIDI file.")]
    NotMidi,
    #[error("The MIDI file is cut short or damaged.")]
    Damaged,
    #[error("This MIDI file counts time in frames (SMPTE), which Oxbeat can't read yet.")]
    Smpte,
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, MidiError> {
        let b = *self.data.get(self.pos).ok_or(MidiError::Damaged)?;
        self.pos += 1;
        Ok(b)
    }
    fn take(&mut self, n: usize) -> Result<&[u8], MidiError> {
        let end = self.pos.checked_add(n).ok_or(MidiError::Damaged)?;
        let s = self.data.get(self.pos..end).ok_or(MidiError::Damaged)?;
        self.pos = end;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, MidiError> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn u16(&mut self) -> Result<u16, MidiError> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }
    fn vlq(&mut self) -> Result<u32, MidiError> {
        let mut v = 0u32;
        for _ in 0..4 {
            let b = self.byte()?;
            v = (v << 7) | (b & 0x7f) as u32;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(MidiError::Damaged)
    }
}

pub fn read(data: &[u8]) -> Result<Imported, MidiError> {
    let mut r = Reader { data, pos: 0 };
    if r.take(4).map_err(|_| MidiError::NotMidi)? != b"MThd" {
        return Err(MidiError::NotMidi);
    }
    let len = r.u32()? as usize;
    let header_start = r.pos;
    let _format = r.u16()?;
    let count = r.u16()?;
    let division = r.u16()?;
    if division & 0x8000 != 0 {
        return Err(MidiError::Smpte);
    }
    let ppq = division.max(1) as f64;
    r.pos = header_start + len;
    let mut result = Imported::default();
    for _ in 0..count {
        if r.pos + 8 > data.len() {
            break;
        }
        let kind: [u8; 4] = r.take(4)?.try_into().map_err(|_| MidiError::Damaged)?;
        let len = r.u32()? as usize;
        let body = r.take(len.min(data.len() - r.pos))?;
        if &kind != b"MTrk" {
            continue;
        }
        let mut tr = Reader { data: body, pos: 0 };
        // Notes per channel: channel -> track.
        let mut channels: Vec<ImportedTrack> = (0..16)
            .map(|c| ImportedTrack {
                drums: c == DRUM_CHANNEL,
                ..ImportedTrack::default()
            })
            .collect();
        let mut held: Vec<(u8, u8, u64, u8)> = Vec::new();
        let mut name = String::new();
        let mut tick: u64 = 0;
        let mut running = 0u8;
        let close = |channels: &mut Vec<ImportedTrack>,
                     ch: u8,
                     pitch: u8,
                     start: u64,
                     vel: u8,
                     end: u64| {
            channels[ch as usize].notes.push(Note {
                pitch: pitch.min(127),
                velocity: vel.clamp(1, 127),
                start_beat: start as f64 / ppq,
                length_beats: ((end.max(start + 1) - start) as f64 / ppq),
            });
        };
        while tr.pos < body.len() {
            let Ok(delta) = tr.vlq() else { break };
            tick += delta as u64;
            let Ok(mut status) = tr.byte() else { break };
            let mut first = None;
            if status < 0x80 {
                first = Some(status);
                status = running;
            }
            match status {
                0xff => {
                    let kind = tr.byte()?;
                    let len = tr.vlq()? as usize;
                    let payload = tr.take(len)?;
                    match kind {
                        0x03 if name.is_empty() => {
                            name = String::from_utf8_lossy(payload).trim().to_string()
                        }
                        0x51 if len == 3 && result.tempo_bpm.is_none() => {
                            let us = u32::from_be_bytes([0, payload[0], payload[1], payload[2]]);
                            if us > 0 {
                                result.tempo_bpm =
                                    Some((60_000_000.0 / us as f64 * 100.0).round() / 100.0);
                            }
                        }
                        _ => {}
                    }
                }
                0xf0 | 0xf7 => {
                    let len = tr.vlq()? as usize;
                    tr.take(len)?;
                }
                0x80..=0xef => {
                    running = status;
                    let ch = status & 0x0f;
                    let a = match first {
                        Some(a) => a,
                        None => tr.byte()?,
                    };
                    let two = !matches!(status & 0xf0, 0xc0 | 0xd0);
                    let b = if two { tr.byte()? } else { 0 };
                    let kind = status & 0xf0;
                    if kind == 0x90 && b > 0 {
                        held.push((ch, a, tick, b));
                    } else if (kind == 0x80 || (kind == 0x90 && b == 0))
                        && let Some(i) = held.iter().position(|h| h.0 == ch && h.1 == a)
                    {
                        let (ch, pitch, start, vel) = held.remove(i);
                        close(&mut channels, ch, pitch, start, vel, tick);
                    }
                }
                _ => break,
            }
        }
        for (ch, pitch, start, vel) in held {
            close(
                &mut channels,
                ch,
                pitch,
                start,
                vel,
                tick.max(start + ppq as u64 / 4),
            );
        }
        let used: Vec<usize> = (0..16).filter(|c| !channels[*c].notes.is_empty()).collect();
        for c in used {
            let mut t = std::mem::take(&mut channels[c]);
            t.name = if !name.is_empty() && !t.drums {
                name.clone()
            } else if t.drums {
                "Drums".into()
            } else {
                format!("MIDI {}", result.tracks.len() + 1)
            };
            t.notes
                .sort_by(|a, b| a.start_beat.total_cmp(&b.start_beat));
            result.tracks.push(t);
        }
    }
    Ok(result)
}

impl Project {
    /// Add the notes of a MIDI file as new tracks, one clip each, starting at `at_beat`.
    /// Returns the new track ids.
    pub fn add_midi(&mut self, imported: &Imported, at_beat: f64, essentials: bool) -> Vec<u64> {
        let mut ids = Vec::new();
        for t in &imported.tracks {
            let first = t.notes.first().map_or(0.0, |n| n.start_beat);
            let bar = (first / 4.0).floor() * 4.0;
            let end = t
                .notes
                .iter()
                .map(|n| n.start_beat + n.length_beats)
                .fold(0.0, f64::max);
            let length = ((end - bar) / 4.0).ceil().max(1.0) * 4.0;
            let id = if t.drums {
                self.add_drums_track(crate::sounds::default_kit(essentials))
            } else {
                self.add_track(
                    &t.name,
                    TrackKind::Instrument {
                        preset: crate::sounds::default_instrument(essentials).to_string(),
                    },
                )
            };
            let clip = self.new_id();
            if let Some(track) = self.track_mut(id) {
                track.clips.push(Clip {
                    id: clip,
                    start_beat: at_beat + bar,
                    length_beats: length,
                    notes: t
                        .notes
                        .iter()
                        .map(|n| Note {
                            start_beat: n.start_beat - bar,
                            ..*n
                        })
                        .collect(),
                    ..Clip::default()
                });
            }
            ids.push(id);
        }
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variable_length_numbers() {
        for (v, bytes) in [
            (0u32, vec![0u8]),
            (0x7f, vec![0x7f]),
            (0x80, vec![0x81, 0x00]),
            (0x0fff_ffff, vec![0xff, 0xff, 0xff, 0x7f]),
        ] {
            let mut out = Vec::new();
            vlq(v, &mut out);
            assert_eq!(out, bytes);
            assert_eq!(Reader { data: &out, pos: 0 }.vlq().unwrap(), v);
        }
    }

    #[test]
    fn round_trips_notes_tempo_and_drums() {
        let mut p = Project::new("Song", 93.0, "C major");
        let keys = p.add_instrument_track("Keys");
        let drums = p.add_drums_track("Studio Kit");
        let c = p.add_empty_clip(keys, 4.0, 8.0).unwrap();
        p.clip_mut(c).unwrap().notes = vec![
            Note {
                pitch: 60,
                velocity: 90,
                start_beat: 0.5,
                length_beats: 1.0,
            },
            Note {
                pitch: 64,
                velocity: 70,
                start_beat: 2.0,
                length_beats: 0.25,
            },
        ];
        let d = p.add_empty_clip(drums, 0.0, 4.0).unwrap();
        p.clip_mut(d).unwrap().notes = vec![Note {
            pitch: 36,
            velocity: 120,
            start_beat: 0.0,
            length_beats: 0.25,
        }];
        let bytes = write(&p);
        let m = read(&bytes).unwrap();
        assert_eq!(m.tempo_bpm, Some(93.0));
        assert_eq!(m.tracks.len(), 2);
        assert_eq!(m.tracks[0].name, "Keys");
        assert!(!m.tracks[0].drums && m.tracks[1].drums);
        assert_eq!(m.tracks[0].notes[0].start_beat, 4.5);
        assert_eq!(m.tracks[0].notes[0].length_beats, 1.0);
        assert_eq!(m.tracks[0].notes[1].velocity, 70);

        let mut q = Project::default();
        let ids = q.add_midi(&m, 0.0, false);
        assert_eq!(ids.len(), 2);
        let clip = &q.track(ids[0]).unwrap().clips[0];
        assert_eq!(clip.start_beat, 4.0);
        assert_eq!(clip.notes[0].start_beat, 0.5);
        assert!(q.track(ids[1]).unwrap().is_drums());
    }

    #[test]
    fn running_status_and_zero_velocity_offs() {
        // One track: note on C4, running-status note on E4, both ended by velocity 0.
        let mut f = Vec::new();
        chunk(b"MThd", &[0, 0, 0, 1, 0, 96], &mut f);
        let track = [
            0x00, 0x90, 60, 100, 0x00, 64, 100, 0x60, 60, 0, 0x00, 64, 0, 0x00, 0xff, 0x2f, 0,
        ];
        chunk(b"MTrk", &track, &mut f);
        let m = read(&f).unwrap();
        assert_eq!(m.tracks.len(), 1);
        assert_eq!(m.tracks[0].notes.len(), 2);
        assert!(m.tracks[0].notes.iter().all(|n| n.length_beats == 1.0));
    }

    #[test]
    fn rejects_other_files() {
        assert!(matches!(read(b"RIFF....WAVE"), Err(MidiError::NotMidi)));
        assert!(matches!(read(b"MThd"), Err(MidiError::Damaged)));
        let mut cut = write(&Project::default());
        cut.truncate(cut.len() - 3);
        // A damaged last track is skipped, not a crash.
        let _ = read(&cut);
    }
}
