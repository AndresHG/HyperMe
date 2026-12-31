//! Spec 1293, 1b-4: reads one WAV (mono, 16-bit, 16 kHz) with Apple's recognizer, as a side of a
//! meeting is read, and prints what it cost and how it ended. It prints no words. By hand:
//!
//!   cargo run --release -p hyperme-platform --example read_sound -- es-ES side.wav
//!
//! "difference" is what `SLACK_MS` (meeting_reader.rs) has to allow. The memory is this program's
//! own; Apple's service has more.

#[cfg(target_os = "macos")]
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use hyperme_core::meeting_reader::ready;
    use hyperme_core::meeting_steps::Heard;
    use hyperme_platform::meeting_reader::{macos::AppleReader, sound};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let [language, path] = args.as_slice() else {
        return Err("usage: read_sound <language> <wav>".into());
    };
    if !ready(&AppleReader::default(), language).await? {
        return Err("the language's model is not on this Mac".into());
    }
    let pieces = sound(std::path::Path::new(path))?.ok_or("no sound there")?;
    let (mut turns, mut words) = (0, 0);
    let mut count = |heard: Heard| {
        turns += 1;
        words += heard.words.split_whitespace().count();
    };
    let began = std::time::Instant::now();
    let ended = AppleReader::default()
        .hear(language, pieces, &mut count)
        .await?;
    let took = began.elapsed();

    println!("sound length:     {} ms", ended.given_ms);
    println!("last time given:  {} ms", ended.read_ms);
    println!("difference:       {} ms", ended.given_ms - ended.read_ms);
    println!("counts as whole:  {}", ended.whole().is_ok());
    println!("it took:          {:.1} s", took.as_secs_f64());
    println!("heard:            {turns} turns, {words} words");
    println!("peak memory:      {}", peak_footprint());
    Ok(())
}

/// The highest footprint this program had, which is what the budgets count, as macOS's own tool
/// says it.
#[cfg(target_os = "macos")]
fn peak_footprint() -> String {
    let out = std::process::Command::new("/usr/bin/footprint")
        .args(["-p", &std::process::id().to_string()])
        .output();
    let text = out.map_or(String::new(), |out| {
        String::from_utf8_lossy(&out.stdout).into_owned()
    });
    text.lines()
        .find_map(|line| line.trim().strip_prefix("phys_footprint_peak:"))
        .map_or("not known".into(), |peak| peak.trim().to_owned())
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("macOS only for now");
}
