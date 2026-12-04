//! #441 probe: does the calling thread's quality of service change how long the microphone's
//! `play()` takes? 30 starts of one built stream at the default QoS, then 30 with the thread set
//! to user-interactive, 1.5 s apart as `scripts/gate-391.sh`'s taps. Prints the median, p90 and
//! max of `play()` returning and of the first captured sample (the first callback's arrival less
//! its length). Numbers only; no audio is kept. macOS only.
//! `cargo run --release -p hyperme-platform --example mic_start_qos`

#[cfg(target_os = "macos")]
mod probe {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    type First = Arc<Mutex<Option<(Instant, usize)>>>;

    /// `QOS_CLASS_USER_INTERACTIVE` in `<sys/qos.h>`.
    const USER_INTERACTIVE: u32 = 0x21;

    #[allow(unsafe_code)]
    unsafe extern "C" {
        fn pthread_set_qos_class_self_np(class: u32, relative_priority: i32) -> i32;
    }

    pub fn main() {
        let device = cpal::default_host()
            .default_input_device()
            .expect("no microphone found");
        let supported = device.default_input_config().expect("no input format");
        let rate = f64::from(supported.sample_rate());
        let channels = usize::from(supported.channels());
        let first: First = Arc::default();
        let seen = Arc::clone(&first);
        let stream = device
            .build_input_stream(
                supported.config(),
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    let now = Instant::now();
                    seen.lock()
                        .unwrap()
                        .get_or_insert((now, data.len() / channels));
                },
                |e| eprintln!("stream error: {e}"),
                None,
            )
            .expect("could not build the input stream");
        // The first start after building is not a key-down's cost.
        stream.play().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        stream.pause().unwrap();
        std::thread::sleep(Duration::from_millis(1500));

        for (label, qos) in [("default QoS", false), ("user-interactive", true)] {
            if qos {
                // SAFETY: sets this thread's own QoS class; takes plain integers.
                #[allow(unsafe_code)]
                unsafe {
                    pthread_set_qos_class_self_np(USER_INTERACTIVE, 0);
                }
            }
            let (mut play, mut sample) = (vec![], vec![]);
            for _ in 0..30 {
                *first.lock().unwrap() = None;
                let start = Instant::now();
                stream.play().expect("could not start the microphone");
                let played = Instant::now();
                let (arrived, frames) = loop {
                    std::thread::sleep(Duration::from_millis(1));
                    if let Some(got) = *first.lock().unwrap() {
                        break got;
                    }
                };
                std::thread::sleep(Duration::from_millis(100));
                stream.pause().expect("could not pause the microphone");
                let ms = |at: Instant| (at - start).as_secs_f64() * 1000.0;
                play.push(ms(played));
                sample.push(ms(arrived) - frames as f64 / rate * 1000.0);
                std::thread::sleep(Duration::from_millis(1500));
            }
            for (what, mut v) in [("play() returns", play), ("first sample", sample)] {
                v.sort_by(f64::total_cmp);
                println!(
                    "{label:17} {what:15} median {:5.1} ms, p90 {:5.1} ms, max {:5.1} ms",
                    v[v.len() / 2],
                    v[v.len() * 9 / 10],
                    v[v.len() - 1]
                );
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn main() {
    probe::main();
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("mic_start_qos runs on macOS only");
}
