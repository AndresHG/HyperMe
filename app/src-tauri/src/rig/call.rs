//! The scripted sensor of a rig build (specs/1291-alerts, slice 8): nobody uses the microphone
//! until a test says so. The app has it in place of the Mac's (`call_sense::make`), but for a
//! scenario that asks for the Mac's.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use hyperme_core::call_sense::{AppKey, AppUse, At, CallSense, Reading, Since};
use serde_json::json;
use tauri::Manager;
use tokio::sync::watch;

static READINGS: LazyLock<watch::Sender<Arc<Reading>>> =
    LazyLock::new(|| watch::Sender::new(Arc::new(Reading::Apps(Vec::new()))));

/// The longest ago a call may have started: a day.
const LONGEST: u64 = 86_400;

/// Whether the scenario asks for the Mac's own sensor. [`super::begin`] accepts one only on a
/// hosted runner.
pub(crate) fn is_real() -> bool {
    super::scenario().is_some_and(|s| s.real_call_sense)
}

pub(crate) struct ScriptedCalls;

impl CallSense for ScriptedCalls {
    fn subscribe(&self) -> watch::Receiver<Arc<Reading>> {
        READINGS.subscribe()
    }

    /// Nothing more is sent: a script loses no notice.
    fn check_often(&self) -> Box<dyn Send + Sync> {
        Box::new(())
    }
}

/// The moment now, on the clock of the readings: the Mac's, moved with `/rig/clock`.
pub(crate) fn now() -> At {
    hyperme_platform::call_sense::macos::now() + super::clock::ahead()
}

/// Sends a reading with `app` using the microphone since `since`, or letting it go now, and playing
/// sound since `sound`.
fn send(app: AppKey, since: Option<At>, sound: Option<At>) {
    READINGS.send_modify(|reading| {
        let mut apps = match &**reading {
            Reading::Apps(apps) => apps.clone(),
            Reading::Unreadable { .. } => Vec::new(),
        };
        // As the Mac's: one that let go is named once.
        apps.retain(|a| a.microphone.is_some() && a.app != app);
        let seen = |at| Since { at, seen: true };
        apps.push(AppUse {
            app,
            microphone: since.map(seen),
            sound: sound.map(seen),
            microphone_last_seen: Some(now()),
            released: since.is_none().then(now),
        });
        apps.sort_by(|a, b| a.app.cmp(&b.app));
        *reading = Arc::new(Reading::Apps(apps));
    });
}

/// The call app of a scripted meeting ([`super::meeting`]) takes the microphone and plays sound from
/// now on, or lets both go; one that already does goes on. Answers with the reading there is then.
pub(super) fn talk(app: &str, on: bool) -> Arc<Reading> {
    let app = AppKey::Bundle(app.to_owned());
    let uses = READINGS.borrow().app(&app).and_then(|a| a.microphone);
    if uses.is_some() != on {
        let since = on.then(now);
        send(app, since, since);
    }
    READINGS.borrow().clone()
}

fn not_yet() -> (&'static str, String) {
    let why = json!({"error": "the app does not listen yet"});
    ("503 Service Unavailable", why.to_string())
}

/// The routes of a call; `None` for any other request.
///
/// - `POST /rig/call/start/<bundle id>/<s>`: that app has used the microphone for that many
///   seconds. 202, `{"call": <bundle id>, "seconds": <s>}`; 400 when `<s>` is no whole number up to a day.
/// - `POST /rig/call/end/<bundle id>`: it lets go of it now. 202, `{"call": <bundle id>, "ended":
///   true}`; 404 when it was not using it.
/// - `POST /rig/call/meeting/<s|off>`: HyperMe has recorded a meeting for that many seconds, or
///   records none now, as the recorder tells the alerts. 202, `{"meeting": <s|off>}`; 400 for
///   anything else, 503 before the app listens.
/// - `GET /rig/call/sensor`: 200, `{"real": <bool>, "reads": <bool>}`: whether the app has the Mac's
///   sensor, and whether it can say who uses the microphone. 503 before the app listens.
pub(super) fn request(
    line: &str,
    app: Option<&tauri::AppHandle>,
) -> Option<(&'static str, String)> {
    if line.starts_with("GET /rig/call/sensor ") {
        let Some(app) = app else {
            return Some(not_yet());
        };
        let readings = app.state::<Arc<dyn CallSense>>().subscribe();
        let reads = matches!(**readings.borrow(), Reading::Apps(_));
        let answer = json!({"real": is_real(), "reads": reads});
        return Some(("200 OK", answer.to_string()));
    }
    let path = line.strip_prefix("POST /rig/call/")?.split(' ').next()?;
    let (what, rest) = path.split_once('/')?;
    match what {
        "start" => {
            let (app, ago) = rest.split_once('/')?;
            let ago = ago.parse::<u64>().ok().filter(|&s| s <= LONGEST);
            let Some(ago) = ago.filter(|_| !app.is_empty()) else {
                let why = "not an app and a whole number of seconds up to a day";
                return Some(("400 Bad Request", json!({"error": why}).to_string()));
            };
            let since = now().saturating_sub(Duration::from_secs(ago));
            send(AppKey::Bundle(app.to_owned()), Some(since), None);
            let answer = json!({"call": app, "seconds": ago});
            Some(("202 Accepted", answer.to_string()))
        }
        "end" => {
            let app = AppKey::Bundle(rest.to_owned());
            let uses = READINGS.borrow().app(&app).map(|a| a.microphone);
            if uses.flatten().is_none() {
                return Some(("404 Not Found", json!({"call": rest}).to_string()));
            }
            send(app, None, None);
            let answer = json!({"call": rest, "ended": true});
            Some(("202 Accepted", answer.to_string()))
        }
        "meeting" => {
            let ago = rest.parse::<u64>().ok().filter(|&s| s <= LONGEST);
            if ago.is_none() && rest != "off" {
                let why = "not a whole number of seconds up to a day, or off";
                return Some(("400 Bad Request", json!({"error": why}).to_string()));
            }
            let Some(app) = app else {
                return Some(not_yet());
            };
            let since = ago.map(|s| now().saturating_sub(Duration::from_secs(s)));
            crate::tasks::meeting_recorded(app, since);
            Some(("202 Accepted", json!({"meeting": rest}).to_string()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec 1291 slice 8, AC-32: the sensor of a rig build names nobody until a call starts, says
    /// since when, and names the app that let go once; a refused request changes nothing.
    #[test]
    fn a_scripted_call_starts_and_ends() {
        let clock = &crate::rig::clock::MOVING;
        let _still = clock.lock().unwrap_or_else(|p| p.into_inner());
        let post = |path: &str| request(&format!("POST {path} HTTP/1.1"), None);
        let sense = crate::call_sense::make();
        let mut readings = sense.subscribe();
        // The rig's meeting may have named its app as one that let go.
        let nobody = |reading: &Reading| match reading {
            Reading::Apps(apps) => apps.iter().all(|a| a.microphone.is_none()),
            Reading::Unreadable { .. } => false,
        };
        assert!(nobody(&readings.borrow_and_update()));

        for bad in ["/com.example.Talk/soon", "/com.example.Talk/86401", "//5"] {
            let answer = post(&format!("/rig/call/start{bad}")).unwrap();
            assert_eq!(answer.0, "400 Bad Request", "{bad}");
        }
        let end = "/rig/call/end/com.example.Talk";
        assert_eq!(post(end).unwrap().0, "404 Not Found");
        assert!(post("/rig/call/pause/com.example.Talk").is_none());
        assert!(request("GET /rig/call/end/com.example.Talk HTTP/1.1", None).is_none());
        for (what, status) in [
            ("soon", "400 Bad Request"),
            ("86401", "400 Bad Request"),
            ("40", "503 Service Unavailable"),
            ("off", "503 Service Unavailable"),
        ] {
            let answer = post(&format!("/rig/call/meeting/{what}")).unwrap();
            assert_eq!(answer.0, status, "{what}");
        }
        let sensor = request("GET /rig/call/sensor HTTP/1.1", None).unwrap();
        assert_eq!(sensor.0, "503 Service Unavailable");
        assert!(!readings.has_changed().unwrap());

        let start = post("/rig/call/start/com.example.Talk/90").unwrap();
        assert_eq!(start.0, "202 Accepted");
        let app = AppKey::Bundle("com.example.Talk".into());
        let since = |reading: &Reading| reading.app(&app).map(|a| a.microphone);
        let at = since(&readings.borrow_and_update()).unwrap().unwrap().at;
        assert!(now() - at >= Duration::from_secs(90));

        assert_eq!(post(end).unwrap().0, "202 Accepted");
        assert_eq!(since(&readings.borrow_and_update()), Some(None));
        assert_eq!(post(end).unwrap().0, "404 Not Found");
    }
}
