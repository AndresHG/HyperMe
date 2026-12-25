//! The app's sensor of who uses the microphone and the alerts' rule over it, in a process of its own
//! (specs/1291-alerts, AC-33), for the live job: its rig build has a scripted sensor. One line for each
//! reading, and one when a use becomes a call: the moment in milliseconds, on the sensor's clock;
//! the apps with the microphone, `-` for none or `unreadable`; `no`, `soon` or `call`; and since when
//! the first of those apps has it, on the same clock, or `-`. It opens no sound itself, and runs
//! until it is stopped.
//!
//! `call_watch [<seconds>]` waits that long before the sensor has a reader, so that what the
//! sensor adds can be told from the rest: Core Audio is there first, as in the app at its launch.

fn main() {
    #[cfg(target_os = "macos")]
    {
        use hyperme_core::alerts::{Call, Calls};
        use hyperme_core::call_sense::{CallSense, Reading};
        use hyperme_platform::call_sense::macos::{MacCallSense, now};

        hyperme_platform::microphone::warm_up();
        let sense = MacCallSense::of_this_mac();
        let wait = std::env::args()
            .nth(1)
            .map_or(0, |s| s.parse().expect("seconds"));
        std::thread::sleep(std::time::Duration::from_secs(wait));
        let watch = async {
            let mut readings = sense.subscribe();
            let mut calls = Calls::default();
            loop {
                let reading = readings.borrow_and_update().clone();
                let at = now();
                calls.hear(&reading, at);
                let call = calls.at(at);
                let mut since = None;
                let holders = match &*reading {
                    Reading::Unreadable { .. } => "unreadable".to_owned(),
                    Reading::Apps(apps) => {
                        let starts = apps.iter().filter_map(|a| a.microphone);
                        since = starts.map(|s| s.at).min();
                        let uses = apps.iter().filter(|a| a.microphone.is_some());
                        let names: Vec<String> = uses.map(|a| format!("{:?}", a.app)).collect();
                        if names.is_empty() {
                            "-".to_owned()
                        } else {
                            names.join(" ")
                        }
                    }
                };
                let says = match call {
                    Call::No => "no",
                    Call::Soon(_) => "soon",
                    Call::On(_) => "call",
                };
                let since = since.map(|at| at.as_millis().to_string());
                let since = since.as_deref().unwrap_or("-");
                println!("{}\t{holders}\t{says}\t{since}", at.as_millis());
                let next = readings.changed();
                let goes_on = match call {
                    // Its own time is over: no reading says that it is a call now.
                    Call::Soon(left) => tokio::time::timeout(left, next).await.unwrap_or(Ok(())),
                    _ => next.await,
                };
                if goes_on.is_err() {
                    return;
                }
            }
        };
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("a runtime")
            .block_on(watch);
    }
}
