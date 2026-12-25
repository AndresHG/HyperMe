//! Spec 1293, 1b-4: reads one WAV (mono, 16-bit, 16 kHz) as a side of a meeting is read, with
//! Apple's recognizer, and prints its turns. By hand, on invented sound only: it prints the words.
//!
//!   cargo run --release -p hyperme-platform --example read_sound -- es-ES side.wav

#[cfg(target_os = "macos")]
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use hyperme_core::meeting_reader::{read_side, ready};
    use hyperme_core::meeting_steps::Heard;
    use hyperme_platform::meeting_reader::{macos::AppleReader, sound};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let [language, path] = args.as_slice() else {
        return Err("usage: read_sound <language> <wav>".into());
    };
    if !ready(&AppleReader, language).await? {
        return Err("the language's model is not on this Mac".into());
    }
    let sound = sound(std::path::Path::new(path))?.ok_or("no such file")?;
    let began = std::time::Instant::now();
    let side = read_side(&AppleReader, language, sound, &mut |heard: Heard| {
        println!("{:>8} {:>8} {}", heard.start_ms, heard.end_ms, heard.words);
    })
    .await?;
    println!("{side:?} in {:.1} s", began.elapsed().as_secs_f64());
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("macOS only for now");
}
