//! What is cut from a text before a model reads it (spec 12, AC-37, R-76). All invented.

use hyperme_core::knowledge::secrets::cut;

/// AC-37: each kind of secret, in the ways people write them.
#[test]
fn cut_what_is_secret() {
    for (text, left) in [
        ("The password is Hunter22!", "The password is [removed]"),
        (
            "Usuario: ana  Contraseña: gato azul 7",
            "Usuario: ana  Contraseña: [removed]",
        ),
        ("contraseña=abc", "contraseña: [removed]"),
        (
            "La contraseña nueva es: Luna_9 y ya",
            "La contraseña nueva es: [removed]",
        ),
        (
            "Password:\n\nHunter\nSee you",
            "Password:\n\n[removed]\nSee you",
        ),
        ("Your code is 483920.", "Your code is [removed]"),
        ("Tu código: 48 39 20", "Tu código: [removed]"),
        ("PIN: 4821", "PIN: [removed]"),
        ("Password Hunter22", "Password [removed]"),
        ("PIN 4821", "PIN [removed]"),
        (
            "483920 is your verification code",
            "[removed] is your verification code",
        ),
        ("Hola: 483920 es tu código", "Hola: [removed] es tu código"),
        ("IBAN:ES9121000418450200051332", "IBAN:[removed]"),
        ("Card:4111111111111111", "Card:[removed]"),
        ("{\"key\":\"sk-abcdefghij1234\"}", "{\"[removed]\"}"),
        ("`sk-abcdefghij1234`", "`[removed]`"),
        ("use sk-abcdefghij1234 now", "use [removed] now"),
        (concat!("KE", "Y=ghp_abc", "defghijklmnop1234"), "[removed]"),
        (concat!("(AK", "IAABCDEFGHIJKLMNOP)"), "([removed])"),
        ("card 4111 1111 1111 1111, thanks", "card [removed] thanks"),
        ("card 4111-1111-1111-1111", "card [removed]"),
        ("card 4111111111111111", "card [removed]"),
        (
            "to ES91 2100 0418 4502 0005 1332 today",
            "to [removed] today",
        ),
        ("to ES9121000418450200051332", "to [removed]"),
        ("GB29 NWBK 6016 1331 9268 19", "[removed]"),
        (
            "See https://acme.test/reset?t=8f7a6b.",
            "See [link acme.test]",
        ),
        ("<https://ana:pw@acme.test/x>", "<[link acme.test]>"),
        ("[here](https://acme.test/a/b)", "[here]([link acme.test])"),
        ("www.acme.test/a", "[link www.acme.test]"),
        ("acme.test/invite/8f7a6b5c4d3e", "[link acme.test]"),
        (
            "-----BEGIN PRIVATE KEY-----\nabc\n-----END PRIVATE KEY-----\nHi",
            "[removed]\n[removed]\n[removed]\nHi",
        ),
    ] {
        assert_eq!(cut(text), left, "{text}");
    }
    assert_eq!(cut(&format!("a {} b", "x1".repeat(40))), "a [removed] b");
}

/// What a fact needs stays as it was written, spaces included.
#[test]
fn what_stays() {
    for text in [
        "The offer is 1.250.000 euros, 40,000 more than in 2025.",
        "From 2026-03-03 to 2026-04-15, 3/3/2026 and 15.04.2026 2027",
        "Call +34 600 123 456",
        "The code of conduct is ready and the key is Friday.",
        "La clave es firmar antes del viernes",
        "Ana <ana@acme.test> signs v1.2.3 / 24/7",
        "  indented\n\n\ttext",
        "Send the pass to Sam",
        "Room 4 is where the code lives, from 10:30 to 11:45",
    ] {
        assert_eq!(cut(text), text);
    }
}
