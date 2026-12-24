//! What is cut from a text before a model reads it (spec 12, AC-37, R-76). All invented.

use hyperme_core::knowledge::secrets::cut;

/// AC-37: each kind of secret, in the ways people write them.
#[test]
fn cut_what_is_secret() {
    for (text, left) in [
        ("Hi\nThe password is Hunter22!\nBye", "Hi\n[removed]\nBye"),
        ("Usuario: ana  Contraseña: gato azul 7", "[removed]"),
        ("Use Hunter22 as the password", "[removed]"),
        (
            "Password:\n\nHunter\nSee you",
            "[removed]\n\n[removed]\nSee you",
        ),
        (
            "The password is below:\nHunter\nSee you",
            "[removed]\n[removed]\nSee you",
        ),
        ("passphrase: correct horse battery", "[removed]"),
        ("Your code is 483920.", "Your code is [removed]"),
        ("Tu código: 48 39 20", "Tu código: [removed]"),
        (
            "Verification code\n739114\n2026",
            "Verification code\n[removed]\n2026",
        ),
        ("PIN: 4821", "PIN: [removed]"),
        ("PIN 4821", "PIN [removed]"),
        ("Clave: Perroazul", "Clave: [removed]"),
        ("Clave de acceso: tulipan", "Clave de acceso: [removed]"),
        (
            "the pass is Luna_9x and Luna9x",
            "the pass is Luna_9x and [removed]",
        ),
        (
            "483920 is your verification code. It is valid for 10 minutes",
            "[removed] is your verification code. It is valid for 10 minutes",
        ),
        (
            concat!("API ke", "y: 8f7a6b5c", "4d3e2f1a0b9c8d7e6f5a4b3c"),
            "API key: [removed]",
        ),
        (
            "Authorization: Bearer abcDEF123456ghiJKL7890mnoPQR",
            "Authorization: Bearer [removed]",
        ),
        ("Account no. 000123456789", "Account no. [removed]"),
        ("card 4111 1111\n1111 1111", "card [removed]"),
        ("ES91 2100 0418 4502\n0005 1332", "[removed]"),
        ("acme.test/r/tok9z8y", "[link acme.test]"),
        ("(Card:4111111111111111)", "(Card:[removed]"),
        ("\"iban\":\"ES9121000418450200051332\"", "\"[removed]\""),
        ("Hola: 483920 es tu código", "Hola: [removed] es tu código"),
        ("IBAN:ES9121000418450200051332", "[removed]"),
        ("Card:4111111111111111", "Card:[removed]"),
        ("{\"key\":\"sk-abcdefghij1234\"}", "{\"key\": [removed]"),
        ("`sk-abcdefghij1234`", "`[removed]`"),
        ("use sk-abcdefghij1234 now", "use [removed] now"),
        (concat!("KE", "Y=ghp_abc", "defghijklmnop1234"), "KEY= [removed]"),
        (concat!("X=ghp_abc", "defghijklmnop1234"), "[removed]"),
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
        ("<https://ana:luna@acme.test/x>", "<[link acme.test]>"),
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
        "The account grew by 40,000 euros in 2025, 1500 more",
        "Room 4 is where the code lives, from 10:30 to 11:45",
    ] {
        assert_eq!(cut(text), text);
    }
}
