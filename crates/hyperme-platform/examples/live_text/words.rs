//! Spec 1293, AC-30: whether live text, opened late, shows how a call began and who said it. The rule
//! was written before the first run; `tests/live_words.rs` holds it to its red cases.

use hyperme_core::meeting::Side;

/// Of the words a side opened with, at most 1 in this many may be wrong, missing or too many.
pub const ONE_WRONG_IN: usize = 5;

/// An invented call: what each side opens with, and what both go on to say until live text is opened.
pub struct Call {
    pub language: &'static str,
    /// The macOS voice of both sides, whose words tell them apart: one that Apple's recognizer reads well
    /// (docs/results/2026-12-23-two-recognizers.md), as this checks HyperMe and not the voice.
    pub voice: &'static str,
    pub opening: [&'static str; 2],
    pub after: [&'static str; 2],
}

/// First the user, then the others, who speak first.
pub const SIDES: [Side; 2] = [Side::Me, Side::Them];

pub const CALLS: [Call; 2] = [
    Call {
        language: "es-ES",
        voice: "Mónica",
        opening: [
            "Perfecto. Yo he medido las ventanas del salón y creo que hacen falta cortinas más largas que las de antes.",
            "Buenos días a todos. Hoy vamos a elegir la pintura de la cocina y a decidir cuándo empieza la obra del jardín.",
        ],
        after: [
            "De acuerdo, después llamo a la tienda y pregunto por la madera de las estanterías.",
            "El pintor puede venir por la mañana si alguien le abre la puerta del garaje.",
        ],
    },
    Call {
        language: "en-US",
        voice: "Samantha",
        opening: [
            "Perfect. I measured the living room windows yesterday and I think we need longer curtains than the old ones.",
            "Good morning everyone. Today we will choose the paint for the kitchen and decide when the garden work begins.",
        ],
        after: [
            "All right, I will call the shop later and ask about the wood for the shelves.",
            "The painter can come in the morning if somebody opens the garage door.",
        ],
    },
];

/// The words alone: no capitals, marks or accents.
fn plain(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    let letters = text.chars().map(|letter| match letter {
        'á' => 'a',
        'é' => 'e',
        'í' => 'i',
        'ó' => 'o',
        'ú' | 'ü' => 'u',
        letter if letter.is_alphanumeric() => letter,
        _ => ' ',
    });
    let text: String = letters.collect();
    text.split_whitespace().map(str::to_owned).collect()
}

/// How many words must be changed, taken out or put in to go from one to the other.
fn wrong(said: &[String], shown: &[String]) -> usize {
    let mut row: Vec<usize> = (0..=shown.len()).collect();
    for (n, word) in said.iter().enumerate() {
        let mut before = row[0];
        row[0] = n + 1;
        for (m, other) in shown.iter().enumerate() {
            let changed = before + usize::from(word != other);
            before = row[m + 1];
            row[m + 1] = changed.min(before + 1).min(row[m] + 1);
        }
    }
    row[shown.len()]
}

/// What is wrong with what a side shows for its opening, or nothing.
fn fault_of(said: &str, shown: &str) -> Option<String> {
    let (said, shown) = (plain(said), plain(shown));
    let wrong = wrong(&said, &shown);
    if wrong * ONE_WRONG_IN > said.len() {
        return Some(format!("{wrong} of {} words are wrong", said.len()));
    }
    // A call with its first words cut could still pass the line above.
    let start = &shown[..shown.len().min(5)];
    let first = said.iter().take(3).filter(|word| start.contains(word));
    (first.count() < 2).then(|| "its first words are missing".into())
}

/// What is wrong with what both sides show for the opening of the call, or nothing: who said it counts.
pub fn fault(call: &Call, shown: &[String; 2]) -> Option<String> {
    let faults: Vec<String> = SIDES
        .iter()
        .zip(call.opening.iter().zip(shown))
        .filter_map(|(side, (said, shown))| {
            fault_of(said, shown).map(|why| format!("{side:?}: {why}"))
        })
        .collect();
    (!faults.is_empty()).then(|| faults.join("; "))
}

/// The samples of a WAV that `say` wrote, 16-bit mono at 16 kHz. It puts other chunks before the sound,
/// which the app's own reader refuses, rightly: it reads only the files HyperMe writes.
pub fn sound_of(wav: &[u8]) -> Option<Vec<i16>> {
    let mut rest = wav.strip_prefix(b"RIFF")?.get(4..)?.strip_prefix(b"WAVE")?;
    let mut ours = false;
    loop {
        let (head, body) = rest.split_at_checked(8)?;
        let length = u32::from_le_bytes(head[4..].try_into().ok()?) as usize;
        let chunk = body.get(..length)?;
        match &head[..4] {
            // PCM, one channel, 16,000 a second; then 16 bits.
            b"fmt " => {
                ours = chunk.get(..8)? == [1, 0, 1, 0, 0x80, 0x3e, 0, 0]
                    && chunk.get(14..16)? == [16, 0];
            }
            b"data" => {
                let samples = chunk.as_chunks().0.iter();
                return ours.then(|| samples.map(|&s| i16::from_le_bytes(s)).collect());
            }
            _ => {}
        }
        rest = body.get(length + length % 2..)?;
    }
}
