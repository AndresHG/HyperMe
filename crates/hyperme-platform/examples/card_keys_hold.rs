//! HyperMe's own card-key tap, driven line by line by `rig/fixture/KeyFilter.swift` in the live
//! job (#1559). `make` holds Escape as the quick panel does and answers `made`; when Escape goes
//! down the handle is dropped on another thread, as the app does when the panel closes; `end`
//! drops whatever is left and answers `gone`. It prints what the filter said (`event …`), never which
//! other key was pressed.

fn main() {
    #[cfg(target_os = "macos")]
    {
        use std::io::BufRead;
        use std::sync::{Arc, Mutex, mpsc};

        use hyperme_platform::card_keys::{
            CardEvent, CardKey, CardKeyTap, Held, KeyGate, macos::MacCardKeyTap,
        };

        // On the main thread, as main.rs does at launch.
        hyperme_platform::card_keys::macos::watch_input_source();
        let held: Arc<Mutex<Option<Box<dyn Held>>>> = Arc::new(Mutex::new(None));
        let (tx, rx) = mpsc::channel::<CardEvent>();
        let closing = held.clone();
        std::thread::spawn(move || {
            for event in rx {
                // What the panel does on Escape: it closes, and its keys go.
                closing.lock().expect("held").take();
                println!("event {event:?}");
            }
        });
        for line in std::io::stdin().lock().lines() {
            match line.expect("a line").as_str() {
                "make" => {
                    let tx = tx.clone();
                    let sink = Arc::new(move |event| {
                        let _ = tx.send(event);
                    });
                    match MacCardKeyTap.hold(KeyGate::new(&[CardKey::Escape], false), sink) {
                        Ok(tap) => {
                            *held.lock().expect("held") = Some(tap);
                            println!("made");
                        }
                        Err(why) => println!("refused {why}"),
                    }
                }
                "end" => {
                    held.lock().expect("held").take();
                    println!("gone");
                }
                other => println!("not a line it knows: {other}"),
            }
        }
    }
}
