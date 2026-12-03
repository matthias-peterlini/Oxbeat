//! Loops written on the spot: drum grooves, bass lines, chords and arpeggios in a
//! dozen styles, always in the song's key. Nothing is sampled, so every loop is
//! free to use and fits any tempo.

use super::Key;
use crate::project::Note;

pub const BEATS_PER_BAR: f64 = 4.0;
/// Every loop is this many bars long.
pub const LOOP_BARS: u32 = 4;
const STEP: f64 = 0.25;

// General MIDI drum notes, as the built-in kits and the packs play them.
pub const KICK: u8 = 36;
pub const RIM: u8 = 37;
pub const SNARE: u8 = 38;
pub const CLAP: u8 = 39;
pub const HAT: u8 = 42;
pub const OPEN_HAT: u8 = 46;
pub const CRASH: u8 = 49;
pub const RIDE: u8 = 51;
pub const LOW_TOM: u8 = 45;
pub const MID_TOM: u8 = 47;
pub const HIGH_TOM: u8 = 50;
pub const SHAKER: u8 = 54;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Genre {
    Pop,
    HipHop,
    Trap,
    LoFi,
    House,
    Rock,
    Funk,
    Reggaeton,
}

impl Genre {
    pub const ALL: [Genre; 8] = [
        Genre::Pop,
        Genre::HipHop,
        Genre::Trap,
        Genre::LoFi,
        Genre::House,
        Genre::Rock,
        Genre::Funk,
        Genre::Reggaeton,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Genre::Pop => "Pop",
            Genre::HipHop => "Hip-Hop",
            Genre::Trap => "Trap",
            Genre::LoFi => "Lo-fi",
            Genre::House => "House",
            Genre::Rock => "Rock",
            Genre::Funk => "Funk",
            Genre::Reggaeton => "Reggaeton",
        }
    }

    pub fn caption(self) -> &'static str {
        match self {
            Genre::Pop => "Bright, steady and catchy",
            Genre::HipHop => "Boom-bap swing",
            Genre::Trap => "Rolling hats, deep 808",
            Genre::LoFi => "Lazy, warm, a little behind the beat",
            Genre::House => "Four on the floor",
            Genre::Rock => "Driving live-band groove",
            Genre::Funk => "Tight sixteenths and ghost notes",
            Genre::Reggaeton => "The dembow rhythm",
        }
    }

    /// A tempo that suits the style.
    pub fn tempo(self) -> f64 {
        match self {
            Genre::Pop => 110.0,
            Genre::HipHop => 90.0,
            Genre::Trap => 140.0,
            Genre::LoFi => 78.0,
            Genre::House => 124.0,
            Genre::Rock => 120.0,
            Genre::Funk => 104.0,
            Genre::Reggaeton => 95.0,
        }
    }

    /// The key a fresh song in this style starts in.
    pub fn key(self) -> Key {
        let (root, minor) = match self {
            Genre::Pop => (0, false),
            Genre::HipHop => (2, true),
            Genre::Trap => (4, true),
            Genre::LoFi => (5, false),
            Genre::House => (9, true),
            Genre::Rock => (4, false),
            Genre::Funk => (4, true),
            Genre::Reggaeton => (11, true),
        };
        Key { root, minor }
    }

    /// How far the off-beat sixteenths lean late: 0 straight, 1 full triplet feel.
    fn swing(self) -> f64 {
        match self {
            Genre::HipHop => 0.45,
            Genre::LoFi => 0.6,
            Genre::Funk => 0.25,
            _ => 0.0,
        }
    }

    /// Chord progression as scale degrees, one chord per bar.
    fn progression(self) -> [usize; 4] {
        match self {
            Genre::Pop => [0, 4, 5, 3],
            Genre::HipHop => [0, 5, 3, 4],
            Genre::Trap => [0, 5, 2, 6],
            Genre::LoFi => [1, 4, 0, 5],
            Genre::House => [0, 5, 3, 4],
            Genre::Rock => [0, 3, 4, 3],
            Genre::Funk => [0, 3, 0, 4],
            Genre::Reggaeton => [0, 5, 2, 6],
        }
    }

    fn sevenths(self) -> bool {
        matches!(self, Genre::LoFi | Genre::Funk | Genre::HipHop)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// The main groove.
    Beat,
    /// A busier groove for a chorus.
    BusyBeat,
    /// The main groove with a fill into the next section.
    BeatFill,
    Bass,
    Chords,
    Arp,
    Melody,
}

impl Part {
    pub const ALL: [Part; 7] = [
        Part::Beat,
        Part::BusyBeat,
        Part::BeatFill,
        Part::Bass,
        Part::Chords,
        Part::Arp,
        Part::Melody,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Part::Beat => "Beat",
            Part::BusyBeat => "Busy Beat",
            Part::BeatFill => "Beat + Fill",
            Part::Bass => "Bass Line",
            Part::Chords => "Chords",
            Part::Arp => "Arpeggio",
            Part::Melody => "Melody",
        }
    }

    pub fn is_drums(self) -> bool {
        matches!(self, Part::Beat | Part::BusyBeat | Part::BeatFill)
    }
}

/// One loop: a style, a part, and a variation number for melodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Loop {
    pub genre: Genre,
    pub part: Part,
}

impl Loop {
    #[cfg(test)]
    pub fn name(self) -> String {
        format!("{} {}", self.genre.name(), self.part.name())
    }

    pub fn length_beats(self) -> f64 {
        LOOP_BARS as f64 * BEATS_PER_BAR
    }

    /// The loop's notes (clip-relative) in `key`.
    pub fn notes(self, key: Key) -> Vec<Note> {
        let mut notes = match self.part {
            Part::Beat => drums(self.genre, false, false),
            Part::BusyBeat => drums(self.genre, true, false),
            Part::BeatFill => drums(self.genre, false, true),
            Part::Bass => bass(self.genre, key),
            Part::Chords => chords(self.genre, key),
            Part::Arp => arp(self.genre, key),
            Part::Melody => melody(self.genre, key),
        };
        let swing = self.genre.swing() * STEP / 3.0;
        let mut rng = Rng(seed(self));
        for n in &mut notes {
            // Off-beat sixteenths lean late; every hit gets a little human variation.
            let step = (n.start_beat / STEP).round();
            if swing > 0.0 && (n.start_beat / STEP - step).abs() < 1e-6 && step as i64 % 2 == 1 {
                n.start_beat += swing;
                n.length_beats = n.length_beats.min(self.length_beats() - n.start_beat);
            }
            let wobble = (rng.next() % 11) as i32 - 5;
            n.velocity = (n.velocity as i32 + wobble).clamp(1, 127) as u8;
        }
        notes.sort_by(|a, b| {
            a.start_beat
                .total_cmp(&b.start_beat)
                .then(a.pitch.cmp(&b.pitch))
        });
        notes
    }
}

#[cfg(test)]
/// Every loop in the library.
pub fn catalog() -> impl Iterator<Item = Loop> {
    Genre::ALL
        .into_iter()
        .flat_map(|genre| Part::ALL.into_iter().map(move |part| Loop { genre, part }))
}

fn seed(l: Loop) -> u32 {
    let g = Genre::ALL.iter().position(|x| *x == l.genre).unwrap_or(0) as u32;
    let p = Part::ALL.iter().position(|x| *x == l.part).unwrap_or(0) as u32;
    0x9e37_79b9 ^ (g * 31 + p + 1).wrapping_mul(2_654_435_761)
}

/// A tiny deterministic random source, so the same loop always comes out the same.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
}

fn note(pitch: u8, velocity: u8, start_beat: f64, length_beats: f64) -> Note {
    Note {
        pitch,
        velocity,
        start_beat,
        length_beats,
    }
}

/// Reads a one-bar, sixteen-step pattern: `x` accent, `o` normal, `-` ghost,
/// `r` a quick roll of three, `.` rest.
fn pattern(pitch: u8, steps: &str, bar: u32, out: &mut Vec<Note>) {
    let base = bar as f64 * BEATS_PER_BAR;
    for (i, c) in steps.chars().enumerate() {
        let at = base + i as f64 * STEP;
        match c {
            'x' => out.push(note(pitch, 112, at, STEP)),
            'o' => out.push(note(pitch, 88, at, STEP)),
            '-' => out.push(note(pitch, 46, at, STEP)),
            'r' => {
                for k in 0..3 {
                    out.push(note(
                        pitch,
                        70 + 12 * k as u8,
                        at + k as f64 * STEP / 3.0,
                        STEP / 3.0,
                    ));
                }
            }
            _ => {}
        }
    }
}

struct Groove {
    kick: &'static str,
    snare: &'static str,
    snare_note: u8,
    hats: &'static str,
    hat_note: u8,
    extra: Option<(u8, &'static str)>,
}

fn groove(genre: Genre, busy: bool) -> Groove {
    let g = |kick, snare, snare_note, hats, hat_note, extra| Groove {
        kick,
        snare,
        snare_note,
        hats,
        hat_note,
        extra,
    };
    match (genre, busy) {
        (Genre::Pop, false) => g(
            "x.......x.x.....",
            "....x.......x...",
            SNARE,
            "o.o.o.o.o.o.o.o.",
            HAT,
            None,
        ),
        (Genre::Pop, true) => g(
            "x.....o.x.x.....",
            "....x.......x..-",
            SNARE,
            "xoxoxoxoxoxoxoxo",
            HAT,
            Some((CLAP, "....x.......x...")),
        ),
        (Genre::HipHop, false) => g(
            "x......o..x.....",
            "....x.......x...",
            SNARE,
            "o.o.o.o.o.o.o.o.",
            HAT,
            None,
        ),
        (Genre::HipHop, true) => g(
            "x......o..x..o..",
            "....x.......x.-.",
            SNARE,
            "o.o.o.o.o.o.o.oo",
            HAT,
            Some((OPEN_HAT, "..............o.")),
        ),
        (Genre::Trap, false) => g(
            "x......x..x.....",
            "........x.......",
            CLAP,
            "o.o.o.o.o.o.o.o.",
            HAT,
            None,
        ),
        (Genre::Trap, true) => g(
            "x......x..x...x.",
            "........x.......",
            CLAP,
            "ooooo.r.ooooro.r",
            HAT,
            Some((OPEN_HAT, "......o.........")),
        ),
        (Genre::LoFi, false) => g(
            "x.......x.o.....",
            "....o.......o...",
            RIM,
            "o.o.o.o.o.o.o.o.",
            HAT,
            None,
        ),
        (Genre::LoFi, true) => g(
            "x......ox.o.....",
            "....o.......o..-",
            SNARE,
            "o.ooo.ooo.ooo.oo",
            HAT,
            Some((SHAKER, "-.-.-.-.-.-.-.-.")),
        ),
        (Genre::House, false) => g(
            "x...x...x...x...",
            "....x.......x...",
            CLAP,
            "..o...o...o...o.",
            OPEN_HAT,
            None,
        ),
        (Genre::House, true) => g(
            "x...x...x...x...",
            "....x.......x...",
            CLAP,
            "-.o--.o--.o--.o-",
            HAT,
            Some((OPEN_HAT, "..o...o...o...o.")),
        ),
        (Genre::Rock, false) => g(
            "x.....x.x.......",
            "....x.......x...",
            SNARE,
            "x.o.x.o.x.o.x.o.",
            HAT,
            None,
        ),
        (Genre::Rock, true) => g(
            "x.....x.x.x.....",
            "....x.......x...",
            SNARE,
            "x.o.x.o.x.o.x.o.",
            RIDE,
            Some((CRASH, "x...............")),
        ),
        (Genre::Funk, false) => g(
            "x..x..x...x..x..",
            "....x..-.-..x..-",
            SNARE,
            "oooooooooooooooo",
            HAT,
            None,
        ),
        (Genre::Funk, true) => g(
            "x..x..x.x.x..x..",
            "....x..-.-..x.--",
            SNARE,
            "oooooooooooooo.o",
            HAT,
            Some((OPEN_HAT, "..............o.")),
        ),
        (Genre::Reggaeton, false) => g(
            "x...x...x...x...",
            "...x..x....x..x.",
            SNARE,
            "o.o.o.o.o.o.o.o.",
            HAT,
            None,
        ),
        (Genre::Reggaeton, true) => g(
            "x...x...x...x...",
            "...x..x....x..x.",
            SNARE,
            "oooooooooooooooo",
            HAT,
            Some((RIM, "...x..x....x..x.")),
        ),
    }
}

fn drums(genre: Genre, busy: bool, fill: bool) -> Vec<Note> {
    let g = groove(genre, busy);
    let mut out = Vec::new();
    for bar in 0..LOOP_BARS {
        let last = bar == LOOP_BARS - 1;
        if fill && last {
            // Groove for two beats, then a fill down the toms.
            pattern(KICK, &g.kick[..8], bar, &mut out);
            pattern(g.snare_note, &g.snare[..8], bar, &mut out);
            pattern(g.hat_note, &g.hats[..8], bar, &mut out);
            let base = bar as f64 * BEATS_PER_BAR + 2.0;
            let toms = [
                SNARE, SNARE, HIGH_TOM, HIGH_TOM, MID_TOM, MID_TOM, LOW_TOM, LOW_TOM,
            ];
            for (i, t) in toms.iter().enumerate() {
                out.push(note(*t, 84 + 4 * i as u8, base + i as f64 * STEP, STEP));
            }
            out.push(note(KICK, 110, base + 1.75, STEP));
            continue;
        }
        pattern(KICK, g.kick, bar, &mut out);
        pattern(g.snare_note, g.snare, bar, &mut out);
        // Busy trap hats roll differently on alternate bars.
        let hats = if genre == Genre::Trap && busy && bar % 2 == 1 {
            "ooooooooo.rrooo."
        } else {
            g.hats
        };
        pattern(g.hat_note, hats, bar, &mut out);
        if let Some((pitch, steps)) = g.extra {
            // A crash only marks the top of the loop.
            if pitch != CRASH || bar == 0 {
                pattern(pitch, steps, bar, &mut out);
            }
        }
    }
    if fill && genre != Genre::Trap {
        out.push(note(CRASH, 100, 0.0, STEP));
    }
    out
}

/// The bass note for a chord root: between G1 and F#2.
fn bass_root(key: Key, degree: usize) -> u8 {
    let mut p = 36 + key.degree_pc(degree);
    if p > 42 {
        p -= 12;
    }
    p
}

fn bass(genre: Genre, key: Key) -> Vec<Note> {
    // `x` root, `o` octave up, `5` the fifth, `.` rest.
    let (steps, legato) = match genre {
        Genre::Pop => ("x.....x.x.....o.", false),
        Genre::HipHop => ("x......x..x.....", true),
        Genre::Trap => ("x.........x.....", true),
        Genre::LoFi => ("x.......x...5...", true),
        Genre::House => ("..x...x...x...x.", false),
        Genre::Rock => ("x.x.x.x.x.x.x.x.", false),
        Genre::Funk => ("x..o..x.5..x.o..", false),
        Genre::Reggaeton => ("x..x....x..x....", false),
    };
    let hits: Vec<(usize, char)> = steps
        .chars()
        .enumerate()
        .filter(|(_, c)| *c != '.')
        .collect();
    let mut out = Vec::new();
    for (bar, degree) in genre
        .progression()
        .iter()
        .cycle()
        .take(LOOP_BARS as usize)
        .enumerate()
    {
        let root = bass_root(key, *degree);
        let fifth = root + key.chord_intervals(*degree, false)[2];
        for (i, (step, c)) in hits.iter().enumerate() {
            let next = hits.get(i + 1).map_or(16, |(s, _)| *s);
            let gap = (next - step) as f64 * STEP;
            let length = if legato {
                gap - 0.02
            } else {
                (gap * 0.6).min(0.45)
            };
            let pitch = match c {
                'o' => root + 12,
                '5' => fifth,
                _ => root,
            };
            let velocity = if *step % 4 == 0 { 104 } else { 88 };
            out.push(note(
                pitch,
                velocity,
                bar as f64 * BEATS_PER_BAR + *step as f64 * STEP,
                length,
            ));
        }
    }
    out
}

fn chords(genre: Genre, key: Key) -> Vec<Note> {
    // Rhythm as (step, length in beats) within a bar.
    let rhythm: &[(usize, f64)] = match genre {
        Genre::Pop | Genre::HipHop | Genre::LoFi | Genre::Trap => &[(0, 3.9)],
        Genre::House => &[(2, 0.3), (6, 0.3), (10, 0.3), (14, 0.3)],
        Genre::Rock => &[(0, 1.4), (6, 0.4), (8, 1.9)],
        Genre::Funk => &[(0, 0.2), (3, 0.2), (6, 0.4), (10, 0.2), (12, 0.2)],
        Genre::Reggaeton => &[(0, 0.7), (3, 0.4), (6, 0.4), (10, 0.7)],
    };
    let strum = if genre == Genre::LoFi { 0.03 } else { 0.0 };
    let mut out = Vec::new();
    for (bar, degree) in genre
        .progression()
        .iter()
        .cycle()
        .take(LOOP_BARS as usize)
        .enumerate()
    {
        let pitches = key.chord(*degree, genre.sevenths());
        for (step, length) in rhythm {
            let at = bar as f64 * BEATS_PER_BAR + *step as f64 * STEP;
            for (i, p) in pitches.iter().enumerate() {
                let late = strum * i as f64;
                out.push(note(*p, 82, at + late, length - late));
            }
        }
    }
    out
}

fn arp(genre: Genre, key: Key) -> Vec<Note> {
    let eighths = matches!(genre, Genre::LoFi | Genre::HipHop | Genre::Trap);
    let step = if eighths { 0.5 } else { STEP };
    let per_bar = (BEATS_PER_BAR / step) as usize;
    let mut out = Vec::new();
    for (bar, degree) in genre
        .progression()
        .iter()
        .cycle()
        .take(LOOP_BARS as usize)
        .enumerate()
    {
        let chord: Vec<u8> = key.chord(*degree, false).iter().map(|p| p + 12).collect();
        // Up through the chord and its octave, then back down.
        let mut shape = chord.clone();
        shape.push(chord[0] + 12);
        let down: Vec<u8> = shape[1..shape.len() - 1].iter().rev().copied().collect();
        shape.extend(down);
        for i in 0..per_bar {
            let at = bar as f64 * BEATS_PER_BAR + i as f64 * step;
            let velocity = if i % 4 == 0 { 96 } else { 74 };
            out.push(note(shape[i % shape.len()], velocity, at, step * 0.8));
        }
    }
    out
}

/// A simple tune on the chord tones, with passing notes from the scale.
fn melody(genre: Genre, key: Key) -> Vec<Note> {
    let mut rng = Rng(seed(Loop {
        genre,
        part: Part::Melody,
    }) | 1);
    // Rhythm of one bar: (step, length in steps). The last bar ends on a long note.
    let rhythms: [&[(usize, usize)]; 3] = [
        &[(0, 3), (4, 2), (6, 2), (8, 4), (12, 2), (14, 2)],
        &[(0, 2), (2, 2), (4, 4), (10, 2), (12, 4)],
        &[(2, 2), (4, 2), (6, 4), (12, 2), (14, 2)],
    ];
    let scale_notes: Vec<u8> = (0..14)
        .map(|i| 72 + key.scale()[i % 7] + 12 * (i / 7) as u8 - 12 + key.root)
        .filter(|p| (66..=86).contains(p))
        .collect();
    let mut out = Vec::new();
    let mut last = scale_notes[scale_notes.len() / 2];
    for (bar, degree) in genre
        .progression()
        .iter()
        .cycle()
        .take(LOOP_BARS as usize)
        .enumerate()
    {
        let chord_pcs: Vec<u8> = key.chord(*degree, false).iter().map(|p| p % 12).collect();
        let final_bar = bar + 1 == LOOP_BARS as usize;
        let rhythm: &[(usize, usize)] = if final_bar {
            &[(0, 2), (2, 2), (4, 12)]
        } else {
            rhythms[(rng.next() % 3) as usize]
        };
        for (i, (step, len)) in rhythm.iter().enumerate() {
            // Strong beats land on chord tones near the last note; others may pass.
            let strong = step % 4 == 0;
            let candidates: Vec<u8> = scale_notes
                .iter()
                .copied()
                .filter(|p| !strong || chord_pcs.contains(&(p % 12)))
                .filter(|p| (*p as i32 - last as i32).abs() <= 5)
                .collect();
            let pick = if final_bar && i + 1 == rhythm.len() {
                // Home: the nearest tonic.
                scale_notes
                    .iter()
                    .copied()
                    .filter(|p| p % 12 == key.root)
                    .min_by_key(|p| (*p as i32 - last as i32).abs())
                    .unwrap_or(last)
            } else if candidates.is_empty() {
                last
            } else {
                candidates[(rng.next() as usize) % candidates.len()]
            };
            last = pick;
            out.push(note(
                pick,
                if strong { 98 } else { 82 },
                bar as f64 * BEATS_PER_BAR + *step as f64 * STEP,
                *len as f64 * STEP * 0.92,
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_loop_fits_its_clip() {
        for k in [
            Key::default(),
            Key::parse("F# minor"),
            Key::parse("Bb major"),
        ] {
            for l in catalog() {
                let notes = l.notes(k);
                assert!(!notes.is_empty(), "{}", l.name());
                for n in &notes {
                    assert!(
                        n.start_beat >= 0.0 && n.start_beat < l.length_beats(),
                        "{}",
                        l.name()
                    );
                    assert!(n.length_beats > 0.0, "{}", l.name());
                    assert!(
                        n.start_beat + n.length_beats <= l.length_beats() + 1e-9,
                        "{}",
                        l.name()
                    );
                    assert!(n.velocity > 0 && n.pitch < 128);
                }
            }
        }
        assert_eq!(catalog().count(), Genre::ALL.len() * Part::ALL.len());
    }

    #[test]
    fn pitched_loops_stay_in_key() {
        for k in [Key::parse("E minor"), Key::parse("Ab major")] {
            for l in catalog().filter(|l| !l.part.is_drums()) {
                for n in l.notes(k) {
                    assert!(
                        k.contains(n.pitch),
                        "{} {} in {}",
                        l.name(),
                        n.pitch,
                        k.name()
                    );
                }
            }
        }
    }

    #[test]
    fn loops_are_repeatable() {
        let l = Loop {
            genre: Genre::LoFi,
            part: Part::Melody,
        };
        assert_eq!(l.notes(Key::default()), l.notes(Key::default()));
    }

    #[test]
    fn house_kick_is_four_on_the_floor() {
        let n = Loop {
            genre: Genre::House,
            part: Part::Beat,
        }
        .notes(Key::default());
        let kicks: Vec<f64> = n
            .iter()
            .filter(|n| n.pitch == KICK)
            .map(|n| n.start_beat)
            .collect();
        assert_eq!(kicks.len(), 16);
        assert!(kicks.iter().all(|b| b.fract() == 0.0));
    }

    #[test]
    fn swing_delays_offbeat_sixteenths() {
        let n = Loop {
            genre: Genre::LoFi,
            part: Part::BusyBeat,
        }
        .notes(Key::default());
        assert!(n.iter().any(|n| {
            let s = n.start_beat / STEP;
            (s - s.round()).abs() > 1e-6
        }));
    }

    #[test]
    fn fill_ends_on_the_toms() {
        let n = Loop {
            genre: Genre::Rock,
            part: Part::BeatFill,
        }
        .notes(Key::default());
        assert!(n.iter().any(|n| n.pitch == LOW_TOM && n.start_beat > 15.0));
    }
}
