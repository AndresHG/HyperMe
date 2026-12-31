//! AC-30 (spec 1293): the rule of `examples/live_text.rs words`, which is run by hand on a Mac with
//! Apple's recognizer, is red when it must be.

#[path = "../examples/live_text/words.rs"]
mod words;

use words::{CALLS, Call, fault, sound_of};

fn shown(call: &Call) -> [String; 2] {
    call.opening.map(str::to_owned)
}

#[test]
fn both_languages_are_tried() {
    let tried = CALLS.each_ref().map(|call| (call.language, call.voice));
    assert_eq!(tried, [("es-ES", "Mónica"), ("en-US", "Samantha")]);
}

/// A file as `say` writes it: other chunks come before the sound.
fn said(rate: u32, samples: &[i16]) -> Vec<u8> {
    let mut format = vec![1, 0, 1, 0];
    format.extend(rate.to_le_bytes());
    format.extend((rate * 2).to_le_bytes());
    format.extend([2, 0, 16, 0]);
    let data = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut file = b"RIFF\0\0\0\0WAVE".to_vec();
    for (name, body) in [
        (b"JUNK", vec![0; 28]),
        (b"fmt ", format),
        (b"FLLR", vec![0; 4_008]),
        (b"data", data),
    ] {
        file.extend(name);
        file.extend((body.len() as u32).to_le_bytes());
        file.extend(body);
    }
    file
}

#[test]
fn the_sound_of_a_file_that_say_wrote_is_read() {
    let file = said(16_000, &[1, -2, 300]);
    assert_eq!(sound_of(&file), Some(vec![1, -2, 300]));
    assert_eq!(sound_of(&file[..file.len() - 1]), None, "cut off");
    assert_eq!(sound_of(&said(24_000, &[1, -2, 300])), None, "another rate");
}

#[test]
fn an_opening_on_its_own_side_passes_with_small_differences() {
    for call in &CALLS {
        assert_eq!(fault(call, &shown(call)), None);
        // No marks, no capitals, and three words of about twenty heard wrong on each side.
        let near = shown(call).map(|text| {
            let text = text.to_lowercase().replace(['.', ','], "");
            let mut all: Vec<&str> = text.split(' ').collect();
            for n in [6, 10, 14] {
                all[n] = "otra";
            }
            all.join(" ")
        });
        assert_eq!(fault(call, &near), None);
    }
}

#[test]
fn the_sides_swapped_are_red() {
    for call in &CALLS {
        let [me, them] = shown(call);
        let why = fault(call, &[them, me]).unwrap();
        assert!(why.contains("Me: ") && why.contains("Them: "), "{why}");
    }
}

#[test]
fn a_side_without_its_opening_is_red() {
    for call in &CALLS {
        let [me, them] = shown(call);
        for (side, all) in [
            ("Me: ", [String::new(), them.clone()]),
            ("Them: ", [me.clone(), String::new()]),
            // What was said later is not how it began.
            ("Me: ", [call.after[0].to_owned(), them]),
        ] {
            let why = fault(call, &all).unwrap();
            assert!(why.starts_with(side) && !why.contains(';'), "{why}");
        }
    }
}

#[test]
fn an_opening_with_its_first_words_cut_is_red() {
    for call in &CALLS {
        let [me, them] = shown(call);
        let cut = them.split(' ').skip(3).collect::<Vec<_>>().join(" ");
        assert_eq!(
            fault(call, &[me, cut]).unwrap(),
            "Them: its first words are missing"
        );
    }
}

#[test]
fn the_words_of_both_on_one_side_are_red() {
    for call in &CALLS {
        let [me, them] = shown(call);
        let both = format!("{them} {me}");
        assert!(fault(call, &[me, both]).unwrap().starts_with("Them: "));
    }
}
