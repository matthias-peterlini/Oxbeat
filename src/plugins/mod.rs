//! VST3 plug-ins: loading them, saving their settings, and running them in the
//! engine as instruments and effects.
//!
//! A loaded plug-in is shared between the window (which reads and turns its
//! parameters, saves its state and shows its own editor) and the audio thread
//! (which runs it). The audio thread only ever *tries* the lock: if the window
//! happens to hold it, that one block plays silence (or, for an effect, passes
//! the sound through) instead of waiting.
//!
//! Plug-ins are created, and finally dropped, on the window's thread: many expect
//! to live on the thread that made them.

pub mod scan;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};

use vst3_host::audio::AudioBuffers;
use vst3_host::midi::{MidiChannel, MidiEvent};

/// A running plug-in, shared by the window and the engine.
pub type Shared = Arc<Mutex<vst3_host::Plugin>>;

/// Largest block the engine hands a plug-in at once.
pub const MAX_BLOCK: usize = 1024;
/// Note events a plug-in instrument queues between two blocks.
const MAX_EVENTS: usize = 512;

/// Sound ids of plug-in instruments: `vst3:<bundle path>#<class id>`.
const PREFIX: &str = "vst3:";

/// A plug-in found on this computer.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Info {
    /// The `.vst3` bundle.
    pub path: PathBuf,
    /// Class id of the plug-in in the bundle, 32 hex digits.
    pub uid: String,
    pub name: String,
    pub vendor: String,
    /// Plays notes (otherwise it is an effect).
    pub instrument: bool,
}

impl Info {
    /// The sound id a track plays this instrument with.
    pub fn sound_id(&self) -> String {
        sound_id(&self.path, &self.uid)
    }
}

pub fn sound_id(path: &Path, uid: &str) -> String {
    format!("{PREFIX}{}#{uid}", path.display())
}

/// True for the sound id of a plug-in instrument.
pub fn is_plugin_sound(sound: &str) -> bool {
    sound.starts_with(PREFIX)
}

/// (bundle, class id) of a plug-in sound id.
pub fn parse_sound(sound: &str) -> Option<(PathBuf, String)> {
    let rest = sound.strip_prefix(PREFIX)?;
    let (path, uid) = rest.rsplit_once('#')?;
    // An empty class id means the bundle's first plug-in.
    (!path.is_empty()).then(|| (PathBuf::from(path), uid.to_string()))
}

/// A plug-in used in a song: which one, and the settings it was left with.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Default)]
pub struct PluginRef {
    /// Tells this use of the plug-in apart from others in the song.
    pub id: u64,
    pub path: PathBuf,
    pub uid: String,
    pub name: String,
    /// The plug-in's own saved state, base64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

/// Lock for the window's thread. A plug-in that panicked while locked is still usable.
pub fn lock(plugin: &Shared) -> MutexGuard<'_, vst3_host::Plugin> {
    plugin.lock().unwrap_or_else(|p| p.into_inner())
}

/// Lock without waiting, for the audio thread.
fn try_lock(plugin: &Shared) -> Option<MutexGuard<'_, vst3_host::Plugin>> {
    match plugin.try_lock() {
        Ok(g) => Some(g),
        Err(TryLockError::Poisoned(p)) => Some(p.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// Load the plug-in `uid` from the bundle at `path`, restore its saved `state`,
/// and get it ready to run at `sample_rate`. Call on the window's thread.
pub fn instantiate(
    path: &Path,
    uid: &str,
    state: Option<&str>,
    sample_rate: u32,
) -> Result<Shared, String> {
    if !path.exists() {
        return Err(format!(
            "the plug-in {} is not installed on this computer",
            path.display()
        ));
    }
    let mut host = vst3_host::Vst3Host::builder()
        .sample_rate(sample_rate as f64)
        .block_size(MAX_BLOCK)
        .input_channels(2)
        .output_channels(2)
        .build()
        .map_err(|e| e.to_string())?;
    let mut plugin = if uid.len() == 32 {
        host.load_plugin_class(path, uid)
    } else {
        host.load_plugin(path)
    }
    .map_err(|e| e.to_string())?;
    if let Some(state) = state.and_then(base64_decode) {
        // A plug-in that refuses its old settings still plays, with its defaults.
        let _ = plugin.load_state(&state);
    }
    plugin.start_processing().map_err(|e| e.to_string())?;
    Ok(Arc::new(Mutex::new(plugin)))
}

/// The plug-in's current settings, base64, for saving in the song.
pub fn capture(plugin: &Shared) -> Option<String> {
    lock(plugin).save_state().ok().map(|s| base64_encode(&s))
}

/// One parameter, ready to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub id: u32,
    pub name: String,
    /// 0.0..=1.0
    pub value: f64,
    pub default: f64,
    /// The value as the plug-in writes it, e.g. "-6.0 dB".
    pub text: String,
    /// 0 for a smooth range, else the number of steps between its values.
    pub steps: i32,
}

/// Every parameter a person can change.
pub fn params(plugin: &Shared) -> Vec<Param> {
    let p = lock(plugin);
    let Ok(all) = p.get_parameters() else {
        return Vec::new();
    };
    all.into_iter()
        .filter(|x| !x.is_read_only)
        .map(|x| Param {
            text: p.format_parameter(x.id, x.value).unwrap_or_default(),
            id: x.id,
            name: x.name,
            value: x.value,
            default: x.default,
            steps: x.step_count,
        })
        .collect()
}

pub fn set_param(plugin: &Shared, id: u32, value: f64) {
    let _ = lock(plugin).set_parameter(id, value.clamp(0.0, 1.0));
}

/// The engine's side of a plug-in: buffers to run it with, and the notes waiting
/// for its next block. Built off the audio thread; never allocates after that.
pub struct Runner {
    plugin: Shared,
    buffers: AudioBuffers,
    /// (on, pitch, velocity, offset in the block)
    events: Box<[(bool, u8, u8, u32); MAX_EVENTS]>,
    queued: usize,
    held: [bool; 128],
    /// Where in the next block notes arriving now belong.
    offset: u32,
}

impl Runner {
    pub fn new(plugin: Shared) -> Runner {
        Runner {
            plugin,
            buffers: AudioBuffers::new(2, 2, MAX_BLOCK, 48_000.0),
            events: Box::new([(false, 0, 0, 0); MAX_EVENTS]),
            queued: 0,
            held: [false; 128],
            offset: 0,
        }
    }

    /// Notes from now on land this many samples into the next block.
    pub fn set_offset(&mut self, offset: usize) {
        self.offset = offset as u32;
    }

    fn queue(&mut self, on: bool, pitch: u8, velocity: u8) {
        if self.queued < MAX_EVENTS {
            self.events[self.queued] = (on, pitch.min(127), velocity, self.offset);
            self.queued += 1;
        }
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8) {
        self.held[pitch as usize & 127] = true;
        self.queue(true, pitch, velocity.max(1));
    }

    pub fn note_off(&mut self, pitch: u8) {
        self.held[pitch as usize & 127] = false;
        self.queue(false, pitch, 0);
    }

    pub fn all_notes_off(&mut self) {
        for pitch in 0..128u8 {
            if self.held[pitch as usize] {
                self.note_off(pitch);
            }
        }
    }

    /// Size the buffers for `n` frames (within their capacity: no allocation).
    fn size(&mut self, n: usize) {
        for b in self
            .buffers
            .inputs
            .iter_mut()
            .chain(&mut self.buffers.outputs)
        {
            b.resize(n, 0.0);
        }
        self.buffers.block_size = n;
    }

    /// Run one block of up to `MAX_BLOCK` frames. False when the plug-in was busy.
    fn run(&mut self, n: usize) -> bool {
        let Some(mut p) = try_lock(&self.plugin) else {
            return false;
        };
        let last = n.saturating_sub(1) as u32;
        for &(on, pitch, velocity, offset) in &self.events[..self.queued] {
            let channel = MidiChannel::Ch1;
            let event = if on {
                MidiEvent::NoteOn {
                    channel,
                    note: pitch,
                    velocity,
                }
            } else {
                MidiEvent::NoteOff {
                    channel,
                    note: pitch,
                    velocity: 0,
                }
            };
            let _ = p.send_midi_event_at(event, offset.min(last) as i32);
        }
        self.queued = 0;
        self.offset = 0;
        p.process_audio(&mut self.buffers).is_ok()
    }

    /// Play the instrument into `left`/`right` (added on top).
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let n = left.len().min(right.len());
        let mut done = 0;
        while done < n {
            let len = (n - done).min(MAX_BLOCK);
            self.size(len);
            for b in &mut self.buffers.inputs {
                b.fill(0.0);
            }
            if self.run(len) {
                let o = &self.buffers.outputs;
                let r_out = &o[o.len().min(2) - 1];
                for i in 0..len {
                    left[done + i] += o[0][i];
                    right[done + i] += r_out[i];
                }
            }
            done += len;
        }
    }

    /// Run the effect over `left`/`right` in place. A busy plug-in passes the sound through.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let n = left.len().min(right.len());
        let mut done = 0;
        while done < n {
            let len = (n - done).min(MAX_BLOCK);
            self.size(len);
            self.buffers.inputs[0].copy_from_slice(&left[done..done + len]);
            self.buffers.inputs[1].copy_from_slice(&right[done..done + len]);
            if self.run(len) {
                let o = &self.buffers.outputs;
                left[done..done + len].copy_from_slice(&o[0][..len]);
                right[done..done + len].copy_from_slice(&o[o.len().min(2) - 1][..len]);
            }
            done += len;
        }
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for c in text
        .bytes()
        .filter(|c| !c.is_ascii_whitespace() && *c != b'=')
    {
        let v = B64.iter().position(|x| *x == c)? as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Folder of the test plug-ins (tools/test-vst3/bundle.sh), when built.
    pub fn test_bundles() -> Option<PathBuf> {
        let dir = PathBuf::from(std::env::var_os("OXBEAT_TEST_VST3")?);
        dir.join("OxbeatTestSynth.vst3").exists().then_some(dir)
    }

    #[test]
    fn base64_round_trips() {
        for data in [
            &b""[..],
            b"a",
            b"ab",
            b"abc",
            b"abcd",
            &[0, 255, 7, 128, 64],
        ] {
            let text = base64_encode(data);
            assert_eq!(text.len() % 4, 0);
            assert_eq!(base64_decode(&text).unwrap(), data);
        }
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_encode(b"Ma"), "TWE=");
        assert!(base64_decode("!!").is_none());
    }

    #[test]
    fn sound_ids_carry_the_bundle_and_class() {
        let id = sound_id(Path::new("/usr/lib/vst3/My Synth.vst3"), "0A7BEA71");
        assert!(is_plugin_sound(&id));
        assert_eq!(
            parse_sound(&id),
            Some((
                PathBuf::from("/usr/lib/vst3/My Synth.vst3"),
                "0A7BEA71".into()
            ))
        );
        assert!(parse_sound("Keys").is_none());
        assert!(parse_sound("vst3:#x").is_none());
    }

    #[test]
    fn missing_plugins_explain_themselves() {
        let e = instantiate(Path::new("/nowhere/X.vst3"), "", None, 48_000)
            .err()
            .unwrap();
        assert!(e.contains("not installed"), "{e}");
    }

    #[test]
    fn test_synth_plays_notes_and_keeps_its_settings() {
        let Some(dir) = test_bundles() else {
            eprintln!("skipped: set OXBEAT_TEST_VST3 (tools/test-vst3/bundle.sh)");
            return;
        };
        let path = dir.join("OxbeatTestSynth.vst3");
        let synth = instantiate(&path, "", None, 48_000).unwrap();
        let found = params(&synth);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Gain");
        assert_eq!(found[0].text, "50%");

        let mut r = Runner::new(synth.clone());
        let (mut l, mut rr) = (vec![0.0; 2000], vec![0.0; 2000]);
        r.render(&mut l, &mut rr);
        assert!(l.iter().all(|x| *x == 0.0), "silent before any note");
        r.set_offset(100);
        r.note_on(69, 100);
        let (mut l, mut rr) = (vec![0.0; 512], vec![0.0; 512]);
        r.render(&mut l, &mut rr);
        assert!(
            l[..100].iter().all(|x| *x == 0.0),
            "the note starts on time"
        );
        let peak = l.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!((peak - 0.125).abs() < 0.01, "{peak}");

        // Turn it up; the setting survives saving and loading the song.
        set_param(&synth, 0, 1.0);
        // The change reaches the sound with the next block the engine plays.
        let (mut l, mut rr) = (vec![0.0; 512], vec![0.0; 512]);
        r.render(&mut l, &mut rr);
        let peak = l.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!((peak - 0.25).abs() < 0.01, "{peak}");
        let state = capture(&synth).unwrap();
        let again = instantiate(&path, "", Some(&state), 48_000).unwrap();
        assert_eq!(params(&again)[0].value, 1.0);
        r.all_notes_off();
        let (mut l, mut rr) = (vec![0.0; 512], vec![0.0; 512]);
        r.render(&mut l, &mut rr);
        assert!(l[10..].iter().all(|x| *x == 0.0), "notes off silence it");

        // While the window holds the plug-in, the engine plays silence instead of waiting.
        r.note_on(60, 100);
        let guard = lock(&synth);
        let (mut l, mut rr) = (vec![0.0; 256], vec![0.0; 256]);
        r.render(&mut l, &mut rr);
        assert!(l.iter().all(|x| *x == 0.0));
        drop(guard);
        r.render(&mut l, &mut rr);
        assert!(l.iter().any(|x| *x != 0.0), "the held note arrives late");
    }

    #[test]
    fn test_gain_effect_changes_the_sound() {
        let Some(dir) = test_bundles() else {
            return;
        };
        let gain = instantiate(&dir.join("OxbeatTestGain.vst3"), "", None, 44_100).unwrap();
        let mut r = Runner::new(gain.clone());
        let mut l = vec![0.8f32; 3000];
        let mut rr = vec![-0.4f32; 3000];
        r.process(&mut l, &mut rr);
        assert!(l.iter().all(|x| (*x - 0.4).abs() < 1e-6));
        assert!(rr.iter().all(|x| (*x + 0.2).abs() < 1e-6));
        set_param(&gain, 0, 0.0);
        r.process(&mut l, &mut rr);
        assert!(l.iter().all(|x| *x == 0.0));
    }
}
