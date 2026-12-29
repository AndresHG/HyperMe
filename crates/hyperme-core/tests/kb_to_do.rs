//! "Hyper, remember …": a to-do or a fact (specs/12-knowledge-base/remember-or-todo.md). The table
//! is the rule's examples: a new rule is a change of `is_to_do` and of these rows. All invented.

use hyperme_core::knowledge::remember::{NAME, Told};
use hyperme_core::knowledge::to_do::{asks_to_remember, instead, is_to_do, own_words};
use serde_json::{Value, json};
use time::macros::{date, datetime};

/// Who says so: code by the words alone, before any model; or code on the model's reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Is {
    ToDo,
    /// A to-do when a model reads it as this: about whom, of what kind, for what day.
    ToDoAs(&'static str, &'static str, &'static str),
    FactAs(&'static str, &'static str, &'static str),
}
use Is::{FactAs, ToDo, ToDoAs};

/// Said on Thursday 24 December 2026.
const EXAMPLES: [(&str, Is); 94] = [
    // Something to do.
    ("recuerda llamar a Ana", ToDo),
    ("Recuerda: enviar la factura el jueves.", ToDo),
    ("recuerda comprarle un regalo a Leo", ToDo),
    ("recuerda decírselo a Marta", ToDo),
    ("recuerda ir al notario", ToDo),
    ("recuerda mañana reservar la sala", ToDo),
    ("recuerda el viernes a las 5 llamar a Luis", ToDo),
    ("acuérdate de pedir los permisos", ToDo),
    ("acuérdate mañana de pedir los permisos", ToDo),
    ("no olvides revisar el contrato de Acme", ToDo),
    ("no te olvides de regar la menta", ToDo),
    ("remember to send the invoice", ToDo),
    ("Remember to ask Kim about the budget", ToDo),
    ("remember, tomorrow, to renew the domain", ToDo),
    ("remember on Friday at 5 to call Alex", ToDo),
    ("don't forget to book the room", ToDo),
    ("don’t forget to thank Sam", ToDo),
    // What the user or "we" owe, or have on a day to come.
    (
        "recuerda que tengo que renovar el seguro",
        ToDoAs("yo", "commitment", ""),
    ),
    (
        "recuerda que hay que mandar las actas",
        ToDoAs("", "commitment", ""),
    ),
    (
        "recuerda que le debo una respuesta a Luis",
        ToDoAs("me", "commitment", ""),
    ),
    (
        "recuerda que el viernes entregamos el informe",
        ToDoAs("nosotros", "event", "el viernes=2026-12-25"),
    ),
    (
        "recuerda que hoy me toca abrir",
        ToDoAs("me", "status", "hoy=2026-12-24"),
    ),
    (
        "remember that I have to renew the insurance",
        ToDoAs("me", "commitment", ""),
    ),
    (
        "remember that we owe Kim an answer",
        ToDoAs("we", "commitment", ""),
    ),
    (
        "remember I'm presenting to Acme tomorrow",
        ToDoAs("me", "event", "tomorrow=2026-12-25"),
    ),
    (
        "remember that we renew the lease in December",
        ToDoAs("we", "commitment", "in December=2026-12"),
    ),
    // Owed by its words, whatever a model makes of it.
    (
        "remember that I owe Kim an answer",
        ToDoAs("Kim", "status", ""),
    ),
    (
        "recuerda que mañana tenemos que cerrar el pedido de Acme",
        ToDoAs("Acme", "event", ""),
    ),
    (
        "remember that I'll send Kim the slides",
        ToDoAs("Kim", "commitment", ""),
    ),
    (
        "remember that I promised Kim an answer",
        ToDoAs("Kim", "event", ""),
    ),
    (
        "recuerda que antes del viernes tengo que mandar el contrato a Luis",
        ToDoAs("Luis", "commitment", ""),
    ),
    ("recuerda antes del viernes llamar a Luis", ToDo),
    (
        "remember that I must verify the invoice with Kim",
        ToDoAs("Kim", "event", ""),
    ),
    // The day of it given as the one it is true from.
    (
        "recuerda que el lunes abro yo la tienda",
        ToDoAs("me", "event", "since el lunes=2026-12-28"),
    ),
    (
        "recuerda que hoy abro yo la tienda",
        ToDoAs("me", "event", "since hoy=2026-12-24"),
    ),
    (
        "recuerda que debo decirle a Ana que no voy",
        ToDoAs("Ana", "event", ""),
    ),
    (
        "recuerda que hoy he quedado con Ana a las ocho",
        ToDoAs("me", "event", "since hoy=2026-12-24"),
    ),
    (
        "recuerda que hoy he de llamar a Ana",
        ToDoAs("me", "event", ""),
    ),
    // The user's or "ours" by its words, with a day ahead, whoever a model says it is about.
    (
        "recuerda que mañana por la tarde nos reunimos con los de Acme",
        ToDoAs("", "event", "mañana por la tarde=2026-12-25"),
    ),
    (
        "recuerda que nuestra oferta para Acme vence el lunes",
        ToDoAs("Acme", "date", "el lunes=2026-12-28"),
    ),
    (
        "remember that our offer to Acme is due on Monday",
        ToDoAs("Acme", "date", "on Monday=2026-12-28"),
    ),
    (
        "remember that on Monday we're meeting Acme",
        ToDoAs("Acme", "event", "since on Monday=2026-12-28"),
    ),
    (
        "remember that we need the contract from Acme on Monday",
        ToDoAs("Acme", "requirement", "on Monday=2026-12-28"),
    ),
    (
        "remember I'm expected at Acme on Monday",
        ToDoAs("Acme", "event", "on Monday=2026-12-28"),
    ),
    (
        "recuerda que el lunes tengo reunión con Acme",
        ToDoAs("Acme", "event", "el lunes=2026-12-28"),
    ),
    (
        "recuerda que el lunes me reúno con Acme",
        ToDoAs("Acme", "event", "el lunes=2026-12-28"),
    ),
    (
        "recuerda que el lunes doy la demo a Acme",
        ToDoAs("Acme", "event", "el lunes=2026-12-28"),
    ),
    (
        "recuerda que el lunes lo entrego a Acme",
        ToDoAs("Acme", "event", "el lunes=2026-12-28"),
    ),
    (
        "recuerda que el lunes voy a Acme",
        ToDoAs("Acme", "event", "el lunes=2026-12-28"),
    ),
    (
        "recuerda que he quedado con Ana el lunes",
        ToDoAs("Ana", "event", "el lunes=2026-12-28"),
    ),
    // The rest is a fact: how somebody is, what somebody else will do, what is past.
    (
        "recuerda que el lunes nos mandan el catálogo los de Acme",
        FactAs("Acme", "commitment", "el lunes=2026-12-28"),
    ),
    (
        "remember that Kim is moving to our Lugo office on Monday",
        FactAs("Kim", "event", "on Monday=2026-12-28"),
    ),
    (
        "remember that we agreed with Acme to start on Monday",
        FactAs("Acme", "terms", "on Monday=2026-12-28"),
    ),
    (
        "recuerda que acordamos con Acme empezar el lunes",
        FactAs("Acme", "terms", "el lunes=2026-12-28"),
    ),
    (
        "recuerda que los Ramos vienen el lunes",
        FactAs("los Ramos", "event", "el lunes=2026-12-28"),
    ),
    (
        "recuerda que me lo manda Ana el lunes",
        FactAs("Ana", "event", "el lunes=2026-12-28"),
    ),
    (
        "recuerda que me pidió Ana la sala para el lunes",
        FactAs("Ana", "event", "el lunes=2026-12-28"),
    ),
    (
        "recuerda que creo que Ana vuelve el lunes",
        FactAs("Ana", "event", "el lunes=2026-12-28"),
    ),
    (
        "remember that I think Kim is back on Monday",
        FactAs("Kim", "event", "on Monday=2026-12-28"),
    ),
    (
        "recuerda que la foto del equipo es el lunes",
        FactAs("", "event", "el lunes=2026-12-28"),
    ),
    (
        "remember that our offer to Acme was due on Monday",
        FactAs("Acme", "date", "on Monday=2026-12-21"),
    ),
    (
        "recuerda que Ana prefiere llamadas",
        FactAs("Ana", "preference", ""),
    ),
    (
        "recuerda que prefiero las reuniones por la mañana",
        FactAs("yo", "preference", ""),
    ),
    (
        "recuerda que Ana entrega el informe el viernes",
        FactAs("Ana", "commitment", "el viernes=2026-12-25"),
    ),
    (
        "recuerda que hablamos con Acme el martes pasado",
        FactAs("Acme", "event", ""),
    ),
    (
        "recuerda que ayer teníamos que pagar el alquiler",
        FactAs("nosotros", "commitment", "ayer=2026-12-23"),
    ),
    (
        "recuerda Omar prefiere llamadas",
        FactAs("Omar", "preference", ""),
    ),
    (
        "recuerda ayer hablamos con Acme",
        FactAs("Acme", "event", ""),
    ),
    (
        "no olvides que Beta cerró su oficina de Lisboa",
        FactAs("Beta", "event", ""),
    ),
    (
        "remember that Alex prefers calls",
        FactAs("Alex", "preference", ""),
    ),
    (
        "remember that Kim likes to swim",
        FactAs("Kim", "preference", ""),
    ),
    (
        "remember Kim is back from holiday on Friday",
        FactAs("Kim", "status", "on Friday=2026-12-25"),
    ),
    (
        "remember that we met Acme last Tuesday",
        FactAs("me", "event", ""),
    ),
    (
        "remember that's Alex's laptop",
        FactAs("Alex", "status", ""),
    ),
    (
        "don't forget that Beta closed its Lisbon office",
        FactAs("Beta", "event", ""),
    ),
    (
        "recuerda que vivo en Lugo desde marzo",
        FactAs("me", "status", "since desde marzo=2026-03"),
    ),
    (
        "remember that I must have left the badge at Acme",
        FactAs("me", "event", ""),
    ),
    (
        "remember that I must've left the badge at Acme",
        FactAs("me", "event", ""),
    ),
    (
        "recuerda que debo haberme dejado la llave en Acme",
        FactAs("me", "event", ""),
    ),
    (
        "recuerda que debo de tener la llave en casa de Ana",
        FactAs("me", "status", ""),
    ),
    (
        "recuerda que Ana tiene que viajar los lunes",
        FactAs("Ana", "commitment", ""),
    ),
    (
        "recuerda que tuve que cambiar de proveedor",
        FactAs("me", "event", ""),
    ),
    (
        "recuerda que hoy tuve que cambiar de proveedor",
        FactAs("me", "event", "since hoy=2026-12-24"),
    ),
    (
        "recuerda que hoy le he dicho que sí a Ana",
        FactAs("me", "event", ""),
    ),
    (
        "remember that today I had to change supplier",
        FactAs("me", "event", ""),
    ),
    (
        "remember that Kim says we had to change supplier",
        FactAs("Kim", "status", ""),
    ),
    (
        "remember that Kim owes me an answer",
        FactAs("Kim", "commitment", ""),
    ),
    (
        "remember that I don't have to renew the lease",
        FactAs("me", "status", ""),
    ),
    // Not to remember at all: this rule says nothing of them.
    ("recuérdame llamar a Ana", FactAs("me", "commitment", "")),
    ("remind me to call Alex", FactAs("me", "commitment", "")),
    ("Ana no recuerda la reunión", FactAs("Ana", "status", "")),
    (
        "dile a Luis que recuerde traer el contrato",
        FactAs("Luis", "commitment", ""),
    ),
    (
        "please remember to bring your badge",
        FactAs("me", "commitment", ""),
    ),
    (
        "remembering to call is hard",
        FactAs("me", "commitment", ""),
    ),
];

/// The model's answer for an example. "since …": it gave the day as the one it is true from.
fn answer(said: &str, about: &str, kind: &str, day: &str) -> Value {
    let mut answer =
        json!({"sentence": own_words(said).unwrap_or(said), "kind": kind, "sensitive": false});
    if !about.is_empty() {
        answer["about"] = json!({"said": about});
    }
    if let Some((words, iso)) = day.split_once('=') {
        let (key, words) = match words.strip_prefix("since ") {
            Some(words) => ("date", words),
            None => ("due", words),
        };
        answer[key] = json!(words);
        answer[format!("{key}_iso")] = json!(iso);
    }
    answer
}

/// AC-100 and AC-101, R-132, R-134, R-137.
#[test]
fn a_to_do_or_a_fact() {
    let today = date!(2026 - 12 - 24);
    for (said, is) in EXAMPLES {
        assert_eq!(
            is_to_do(said, today, None),
            is == ToDo,
            "{said}: by its words"
        );
        let (ToDoAs(about, kind, day) | FactAs(about, kind, day)) = is else {
            continue;
        };
        let answer = answer(said, about, kind, day);
        let told = Told::read(&answer, said, datetime!(2026-12-24 0:00)).unwrap();
        let to_do = matches!(is, ToDoAs(..));
        assert_eq!(
            is_to_do(said, today, Some(&told)),
            to_do,
            "{said}: as a fact"
        );
        assert_eq!(
            instead(said, today, NAME, &answer).is_some(),
            to_do,
            "{said}"
        );
    }
}

/// The user's own words, whole, whichever way the card is changed (R-136).
#[test]
fn what_was_said_after_remember() {
    for (said, own) in [
        (
            "recuerda que el viernes entregamos el informe.",
            "el viernes entregamos el informe",
        ),
        ("Remember that I owe Kim an answer", "I owe Kim an answer"),
        ("remember that's Alex's laptop", "that's Alex's laptop"),
        ("acuérdate de que Ana vive en Lugo", "Ana vive en Lugo"),
        ("acuérdate de llamar a Ana", "llamar a Ana"),
        ("don't forget to book the room", "to book the room"),
    ] {
        assert_eq!(own_words(said), Some(own));
        assert!(asks_to_remember(said));
    }
    assert_eq!(own_words("recuerda"), None);
    assert_eq!(own_words("recuérdame llamar a Ana"), None);
}

/// One to-do with all the words and the day as said, whichever tool the model chose; what to do
/// keeps the model's to-dos, and so does a command that only names the selected text.
#[test]
fn one_to_do_with_all_the_words() {
    let today = date!(2026 - 12 - 24);
    let owed = "recuerda que el viernes entregamos el informe";
    let fact = answer(owed, "nosotros", "commitment", "el viernes=2026-12-25");
    let task = json!({"tasks": [{"title": "el viernes entregamos el informe", "day": "el viernes", "day_iso": "2026-12-25"}]});
    assert_eq!(instead(owed, today, NAME, &fact), Some(task));

    let both = "remember that Ana is away and to call Luis tomorrow";
    let model = json!({"tasks": [{"title": "Call Luis", "remind": "tomorrow", "remind_iso": "2026-12-25"}]});
    let task = json!({"tasks": [{"title": "Ana is away and to call Luis tomorrow", "remind": "tomorrow", "remind_iso": "2026-12-25"}]});
    assert_eq!(instead(both, today, "add_tasks", &model), Some(task));

    let month = "remember that we renew the lease in January";
    let fact = answer(month, "we", "commitment", "in January=2027-01");
    let task = json!({"tasks": [{"title": "we renew the lease in January", "day": "in January"}]});
    assert_eq!(instead(month, today, NAME, &fact), Some(task));

    let since = "recuerda que el lunes abro yo la tienda";
    let fact = answer(since, "me", "event", "since el lunes=2026-12-28");
    let task = json!({"tasks": [{"title": "el lunes abro yo la tienda", "day": "el lunes", "day_iso": "2026-12-28"}]});
    assert_eq!(instead(since, today, NAME, &fact), Some(task));

    let two = json!({"tasks": [{"title": "Call Ana"}, {"title": "Buy bread"}]});
    for kept in [
        "remember to call Ana and buy bread",
        "remember this",
        "remind me to call Ana",
    ] {
        assert_eq!(instead(kept, today, "add_tasks", &two), None, "{kept}");
    }
    assert_eq!(
        instead("remember that x", today, "just_dictation", &json!({})),
        None
    );
}
