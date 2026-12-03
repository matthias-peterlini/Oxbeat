//! Music theory for the helpers that write music for you: keys, scales and chords.
//! Pure functions, no audio and no UI.

pub mod loops;
pub mod starter;

/// Note names, spelled the way most players read them.
pub const NOTE_NAMES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

const MAJOR: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const MINOR: [u8; 7] = [0, 2, 3, 5, 7, 8, 10];

/// A song key, e.g. "A minor".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Key {
    /// Pitch class of the tonic, 0 = C.
    pub root: u8,
    pub minor: bool,
}

impl Key {
    #[cfg(test)]
    /// Every key, majors first, in the order a picker shows them.
    pub fn all() -> impl Iterator<Item = Key> {
        [false, true]
            .into_iter()
            .flat_map(|minor| (0..12).map(move |root| Key { root, minor }))
    }

    /// Reads names like "C major", "F# minor", "Bbm" or "eb". Unknown text is C major.
    pub fn parse(text: &str) -> Key {
        let t = text.trim();
        let mut chars = t.chars();
        let Some(letter) = chars.next() else {
            return Key::default();
        };
        let base: i32 = match letter.to_ascii_uppercase() {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' => 11,
            _ => return Key::default(),
        };
        let rest: String = chars.collect();
        // A sharp or flat sign right after the letter ("b" can't start "major"/"minor").
        let (shift, rest) = match rest.chars().next() {
            Some(c @ ('#' | '♯')) => (1, &rest[c.len_utf8()..]),
            Some(c @ ('b' | '♭')) => (-1, &rest[c.len_utf8()..]),
            _ => (0, rest.as_str()),
        };
        let rest = rest.trim().to_ascii_lowercase();
        let minor = rest.starts_with("min") || rest == "m" || rest.starts_with("m ");
        Key {
            root: (base + shift).rem_euclid(12) as u8,
            minor,
        }
    }

    pub fn name(self) -> String {
        format!(
            "{} {}",
            NOTE_NAMES[self.root as usize % 12],
            if self.minor { "minor" } else { "major" }
        )
    }

    /// Semitones of the seven scale notes above the tonic.
    pub fn scale(self) -> [u8; 7] {
        if self.minor { MINOR } else { MAJOR }
    }

    #[cfg(test)]
    /// True when `pitch` belongs to the key's scale.
    pub fn contains(self, pitch: u8) -> bool {
        let pc = (pitch + 12 - self.root % 12) % 12;
        self.scale().contains(&pc)
    }

    /// Pitch class of scale degree `degree` (0 = tonic; wraps past 7).
    pub fn degree_pc(self, degree: usize) -> u8 {
        (self.root + self.scale()[degree % 7]) % 12
    }

    /// The chord built on scale degree `degree` from stacked scale thirds:
    /// semitones above the chord's root (3 notes, or 4 with `seventh`).
    pub fn chord_intervals(self, degree: usize, seventh: bool) -> Vec<u8> {
        let scale = self.scale();
        let root = scale[degree % 7] as i32;
        let count = if seventh { 4 } else { 3 };
        (0..count)
            .map(|i| {
                let step = degree + 2 * i;
                let pc = scale[step % 7] as i32 + 12 * (step / 7) as i32;
                (pc - root) as u8
            })
            .collect()
    }

    /// The chord on `degree` as MIDI pitches, voiced close around middle C.
    pub fn chord(self, degree: usize, seventh: bool) -> Vec<u8> {
        let mut root = 60 + self.degree_pc(degree);
        while root > 65 {
            root -= 12;
        }
        self.chord_intervals(degree, seventh)
            .into_iter()
            .map(|i| root + i)
            .collect()
    }

    /// A chord symbol such as "Am", "G", "Bdim" or "Fmaj7".
    pub fn chord_name(self, degree: usize, seventh: bool) -> String {
        let iv = self.chord_intervals(degree, true);
        let root = NOTE_NAMES[self.degree_pc(degree) as usize];
        let quality = match (iv[1], iv[2]) {
            (4, 7) => "",
            (3, 7) => "m",
            (3, 6) => "dim",
            (4, 8) => "aug",
            _ => "",
        };
        if !seventh {
            return format!("{root}{quality}");
        }
        let seventh = match (quality, iv[3]) {
            ("", 11) => "maj7",
            ("", _) => "7",
            ("m", _) => "m7",
            ("dim", 10) => "m7b5",
            ("dim", _) => "dim7",
            _ => "7",
        };
        format!("{root}{seventh}")
    }

    /// Roman numeral of a degree, upper case for major chords: "I", "vi", "vii°".
    pub fn numeral(self, degree: usize) -> String {
        const NUMERALS: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];
        let iv = self.chord_intervals(degree, false);
        let n = NUMERALS[degree % 7];
        match (iv[1], iv[2]) {
            (4, _) => n.to_string(),
            (3, 6) => format!("{}°", n.to_lowercase()),
            _ => n.to_lowercase(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_key_names() {
        assert_eq!(Key::parse("C major"), Key::default());
        assert_eq!(
            Key::parse("A minor"),
            Key {
                root: 9,
                minor: true
            }
        );
        assert_eq!(
            Key::parse("F# minor"),
            Key {
                root: 6,
                minor: true
            }
        );
        assert_eq!(
            Key::parse("Bb major"),
            Key {
                root: 10,
                minor: false
            }
        );
        assert_eq!(
            Key::parse("Ebm"),
            Key {
                root: 3,
                minor: true
            }
        );
        assert_eq!(Key::parse("B major").root, 11);
        assert_eq!(Key::parse("nonsense"), Key::default());
        assert_eq!(Key::parse(""), Key::default());
    }

    #[test]
    fn names_round_trip() {
        for k in Key::all() {
            assert_eq!(Key::parse(&k.name()), k, "{}", k.name());
        }
        assert_eq!(Key::all().count(), 24);
    }

    #[test]
    fn diatonic_chords_in_c_major() {
        let c = Key::default();
        assert_eq!(c.chord(0, false), vec![60, 64, 67]);
        assert_eq!(c.chord_name(0, false), "C");
        assert_eq!(c.chord_name(1, false), "Dm");
        assert_eq!(c.chord_name(4, true), "G7");
        assert_eq!(c.chord_name(0, true), "Cmaj7");
        assert_eq!(c.chord_name(6, false), "Bdim");
        assert_eq!(c.chord_name(6, true), "Bm7b5");
        assert_eq!(c.numeral(5), "vi");
        assert_eq!(c.numeral(6), "vii°");
        assert_eq!(c.numeral(3), "IV");
    }

    #[test]
    fn minor_key_chords() {
        let a = Key::parse("A minor");
        assert_eq!(a.chord_name(0, false), "Am");
        assert_eq!(a.chord_name(2, false), "C");
        assert_eq!(a.numeral(0), "i");
        assert!(a.contains(57) && a.contains(60) && !a.contains(61));
    }

    #[test]
    fn chords_stay_near_middle_c() {
        for k in Key::all() {
            for d in 0..7 {
                let c = k.chord(d, true);
                assert!(c[0] >= 54 && c[0] <= 65, "{} {d}", k.name());
                assert!(c.windows(2).all(|w| w[0] < w[1]));
            }
        }
    }
}
