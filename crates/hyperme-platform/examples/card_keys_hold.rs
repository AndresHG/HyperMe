//! HyperMe's own card-key tap, driven line by line by `rig/fixture/KeyFilter.swift` in the live
//! job (#1559). `make` holds Escape as the quick panel does and answers `made`; when Escape goes
//! down the handle is dropped on another thread, as the app does when the panel closes; `end`
//! drops whatever is left and answers `gone`. It prints what the filter said (`event …`), never which
//! other key was pressed.
//!
//! Behind each `event …`, with a tab between: the number of the `make` whose filter said it, when that
//! filter said it and when it is printed, in ns of the clock KeyFilter.swift reads. Behind `made`: when
//! its filter was about to be stored. An event handled after that may drop this filter instead of its
//! own, which is this helper's race and not the filter's. `look` answers `looked` and drops nothing.

fn main() {
    #[cfg(target_os = "macos")]
    {
        use std::io::BufRead;
        use std::sync::{Arc, Mutex, mpsc};

        use hyperme_platform::card_keys::{
            CardEvent, CardKey, CardKeyTap, Held, KeyGate, macos::MacCardKeyTap,
        };
        use hyperme_platform::perf_marks::uptime_ns;

        // On the main thread, as main.rs does at launch.
        hyperme_platform::card_keys::macos::watch_input_source();
        let held: Arc<Mutex<Option<Box<dyn Held>>>> = Arc::new(Mutex::new(None));
        let (tx, rx) = mpsc::channel::<(u64, u64, CardEvent)>();
        let closing = held.clone();
        std::thread::spawn(move || {
            for (n, took, event) in rx {
                // What the panel does on Escape: it closes, and its keys go.
                closing.lock().expect("held").take();
                println!("event {event:?}\t{n}\t{took}\t{}", uptime_ns());
            }
        });
        let mut n = 0;
        for line in std::io::stdin().lock().lines() {
            match line.expect("a line").as_str() {
                "make" => {
                    n += 1;
                    let tx = tx.clone();
                    let sink = Arc::new(move |event| {
                        let _ = tx.send((n, uptime_ns(), event));
                    });
                    match MacCardKeyTap.hold(KeyGate::new(&[CardKey::Escape], false), sink) {
                        Ok(tap) => {
                            let stored = uptime_ns();
                            *held.lock().expect("held") = Some(tap);
                            println!("made\t{stored}");
                        }
                        Err(why) => println!("refused {why}"),
                    }
                }
                "look" => println!("looked"),
                "end" => {
                    held.lock().expect("held").take();
                    println!("gone");
                }
                other => println!("not a line it knows: {other}"),
            }
        }
    }
}
