//! Spec 671, slice 5: may a binary started on a hosted runner record from the microphone?
//!
//! `rig-probe-mic [--tone] [--seconds N] [--out FILE] [--began FILE]` prints one JSON line (and writes it to
//! FILE when given): the default input's name, every input's name, the callbacks counted, the
//! samples seen, how many were not silent and the loudest. A callback count above zero alone
//! does not prove anything: macOS feeds silence to a process that may not use the microphone,
//! so the answer is "yes" only when a played tone comes back (`--tone`, with a loopback device
//! as default input and output).
//!
//! `--began` makes FILE just before the input is opened, where a process with no permission may
//! wait for ever: with FILE and no answer it did, with neither it never got that far.
//!
//! Refuses to run unless `GITHUB_ACTIONS=true` and `RUNNER_ENVIRONMENT=github-hosted`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};

/// A sample counts as sound above this level (full scale is 1.0); the tone plays at 0.3.
const SOUND: f32 = 0.01;

#[derive(Default)]
struct Counts {
    callbacks: AtomicU64,
    samples: AtomicU64,
    loud: AtomicU64,
    /// The loudest absolute sample, as f32 bits (non-negative floats order as their bits).
    peak_bits: AtomicU64,
}

/// Two independent checks (rig/probe/guard.sh): the variables, and the machine. The login user
/// comes from `id -un`, the system's answer, so exporting variables on a person's Mac does not pass.
fn hosted_runner() -> bool {
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    let user = std::process::Command::new("/usr/bin/id")
        .arg("-un")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    var("GITHUB_ACTIONS") == "true"
        && var("RUNNER_ENVIRONMENT") == "github-hosted"
        && user == "runner"
        && var("ImageOS").starts_with("macos")
}

fn main() {
    if !hosted_runner() {
        eprintln!("REFUSED: rig-probe-mic runs only on a GitHub-hosted macOS runner");
        std::process::exit(2);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let tone = args.iter().any(|a| a == "--tone");
    let seconds = value(&args, "--seconds")
        .and_then(|s| s.parse().ok())
        .unwrap_or(3u64);
    let out = value(&args, "--out");

    let host = cpal::default_host();
    let inputs: Vec<String> = host
        .input_devices()
        .map(|d| d.map(|d| name(&d)).collect())
        .unwrap_or_default();
    let input = host.default_input_device();
    let counts = Arc::new(Counts::default());
    let mut error = String::new();
    let mut streams = Vec::new();

    match &input {
        None => error = "no default input device".into(),
        Some(device) => {
            if let Some(path) = value(&args, "--began") {
                let _ = std::fs::write(path, "");
            }
            match open_input(device, counts.clone()) {
                Ok(stream) => streams.push(stream),
                Err(e) => error = e,
            }
        }
    }
    if tone && error.is_empty() {
        match host.default_output_device() {
            None => error = "no default output device".into(),
            Some(device) => match open_tone(&device) {
                Ok(stream) => streams.push(stream),
                Err(e) => error = e,
            },
        }
    }
    for stream in &streams {
        if let Err(e) = stream.play() {
            error = format!("play: {e}");
        }
    }
    std::thread::sleep(Duration::from_secs(seconds));
    drop(streams);

    let peak = f32::from_bits(counts.peak_bits.load(Ordering::Relaxed) as u32);
    let line = format!(
        "{{\"exe\":{},\"tone\":{},\"seconds\":{},\"default_input\":{},\"default_output\":{},\"inputs\":[{}],\"callbacks\":{},\"samples\":{},\"loud_samples\":{},\"peak\":{:.4},\"error\":{}}}",
        json(
            &std::env::current_exe()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        ),
        tone,
        seconds,
        json(&input.as_ref().map(name).unwrap_or_default()),
        json(
            &host
                .default_output_device()
                .as_ref()
                .map(name)
                .unwrap_or_default()
        ),
        inputs.iter().map(|n| json(n)).collect::<Vec<_>>().join(","),
        counts.callbacks.load(Ordering::Relaxed),
        counts.samples.load(Ordering::Relaxed),
        counts.loud.load(Ordering::Relaxed),
        peak,
        json(&error),
    );
    println!("{line}");
    if let Some(path) = out {
        let _ = std::fs::write(path, format!("{line}\n"));
    }
}

fn value(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1).cloned())
}

fn name(device: &cpal::Device) -> String {
    device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_default()
}

fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn open_input(device: &cpal::Device, counts: Arc<Counts>) -> Result<cpal::Stream, String> {
    let supported = device
        .default_input_config()
        .map_err(|e| format!("input format: {e}"))?;
    let config = supported.config();
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => input::<f32>(device, &config, counts),
        cpal::SampleFormat::I16 => input::<i16>(device, &config, counts),
        cpal::SampleFormat::I32 => input::<i32>(device, &config, counts),
        other => return Err(format!("input sample format {other:?} not handled")),
    };
    stream.map_err(|e| format!("open input: {e}"))
}

fn input<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    counts: Arc<Counts>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device.build_input_stream(
        *config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            counts.callbacks.fetch_add(1, Ordering::Relaxed);
            counts
                .samples
                .fetch_add(data.len() as u64, Ordering::Relaxed);
            let mut loud = 0;
            let mut peak = 0f32;
            for &s in data {
                let v: f32 = <f32 as FromSample<T>>::from_sample_(s).abs();
                if v > SOUND {
                    loud += 1;
                }
                peak = peak.max(v);
            }
            counts.loud.fetch_add(loud, Ordering::Relaxed);
            counts
                .peak_bits
                .fetch_max(u64::from(peak.to_bits()), Ordering::Relaxed);
        },
        |err| eprintln!("input stream: {err}"),
        None,
    )
}

fn open_tone(device: &cpal::Device) -> Result<cpal::Stream, String> {
    let supported = device
        .default_output_config()
        .map_err(|e| format!("output format: {e}"))?;
    if supported.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!(
            "output sample format {:?} not handled",
            supported.sample_format()
        ));
    }
    let config = supported.config();
    let rate = config.sample_rate as f32;
    let channels = usize::from(config.channels);
    let mut phase = 0f32;
    device
        .build_output_stream(
            config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                for frame in data.chunks_mut(channels) {
                    let s = 0.3 * (phase * std::f32::consts::TAU).sin();
                    phase = (phase + 440.0 / rate).fract();
                    frame.fill(s);
                }
            },
            |err| eprintln!("output stream: {err}"),
            None,
        )
        .map_err(|e| format!("open output: {e}"))
}
