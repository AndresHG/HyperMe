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
        ("Clave:\nperroazul\nHola", "Clave:\n[removed]\nHola"),
        (
            "The password for the wifi is\nHunter",
            "[removed]\n[removed]",
        ),
        ("Your code is\n4839", "Your code is\n[removed]"),
        (
            "G-483920 is your Google verification code",
            "[removed] is your Google verification code",
        ),
        ("Your code is 123-456", "Your code is [removed]"),
        ("Your code is A7x", "Your code is [removed]"),
        ("PIN 482", "PIN [removed]"),
        ("Account number\n12345678", "Account number\n[removed]"),
        ("link:acme.test/r/tokabc", "[link link:acme.test]"),
        ("The key is 4839", "The key is [removed]"),
        ("Clave 4839", "Clave [removed]"),
        ("PIN 482 opens it", "PIN [removed] opens it"),
        ("483920 es tu clave", "[removed] es tu clave"),
        ("Pay NL91 ABNA 0417 1643 00 today", "Pay [removed] today"),
        ("Your account\n12345678", "Your account\n[removed]"),
        ("Accounts: 12345678", "Accounts: [removed]"),
        (
            "Los códigos son 4821 y 9034",
            "Los códigos son [removed] y [removed]",
        ),
        ("Codigo de acceso 77-31-90", "Codigo de acceso [removed]"),
        ("miContraseña: PerroVerde", "[removed]"),
        ("wifiPwd=MarbleOtter", "[removed]"),
        ("acme.test:8443/r/tokabc", "[link acme.test:8443]"),
        ("//acme.test#tokabc", "[link acme.test]"),
        ("localhost:3000/r/tokabc", "[link localhost:3000]"),
        ("192.168.1.9/r/tokabc", "[link 192.168.1.9]"),
        (
            "ES91 2100 0418 4502 0005 1332\nPIN: 482913",
            "[removed]\nPIN: [removed]",
        ),
        (
            "ES91 2100 0418 4502 0005 1332\nPW: Hunter22",
            "[removed]\n[removed]",
        ),
        ("Account AB12345678", "Account [removed]"),
        ("cvc: 123", "cvc: [removed]"),
        ("The code is TULIP-9043-XK", "The code is [removed]"),
        ("userPassword: Hunter22", "[removed]"),
        (
            "Use token 550e8400-e29b-41d4-a716-446655440000",
            "Use token [removed]",
        ),
        (
            concat!("wJalrXUtnF", "EMI/K7MDENG/bPxRfiCYEXAMPLEKEY"),
            "[removed]",
        ),
        ("Your account:\n12345678", "Your account:\n[removed]"),
        ("SSN 078-05-1120", "SSN [removed]"),
        ("Cuenta 1500 0512", "Cuenta [removed] [removed]"),
        ("See acme.test/r/tokabcdef", "See [link acme.test]"),
        (
            "mailto:ana@acme.test?body=tokabc123",
            "mailto:ana@acme.test",
        ),
        (
            "Use 483 920 as the code",
            "Use [removed] [removed] as the code",
        ),
        (
            "483920 is your code. Expires: 10 min",
            "[removed] is your code. Expires: 10 min",
        ),
        (
            "Introduce la clave 483920 para continuar",
            "Introduce la clave [removed] para continuar",
        ),
        ("Usa 483920 como clave", "Usa [removed] como clave"),
        ("Clave de acceso 483920", "Clave de acceso [removed]"),
        (
            "Clave de acceso: 483920, válida 10 minutos",
            "Clave de acceso: [removed] válida 10 minutos",
        ),
        ("Key 483920 opens the gate", "Key [removed] opens the gate"),
        ("Use K7P2 as your code", "Use [removed] as your code"),
        ("Código de acceso K7P2", "Código de acceso [removed]"),
        ("Your code is\nk7p", "Your code is\n[removed]"),
        ("Your PIN is\n482", "Your PIN is\n[removed]"),
        ("192.168.1.9:8080/r/tokabc", "[link 192.168.1.9:8080]"),
        ("Clave de acceso: tulipan", "Clave de acceso: [removed]"),
        (
            "the pass is Luna_9x and Luna9x",
            "the pass is [removed] and [removed]",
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
            concat!("Authorization: Bearer a", "bcDEF123456ghiJKL7890mnoPQR"),
            "Authorization: Bearer [removed]",
        ),
        ("Account no. 000123456789", "Account no. [removed]"),
        ("card 4111 1111\n1111 1111", "card [removed]"),
        ("ES91 2100 0418 4502\n0005 1332", "[removed]"),
        ("acme.test/r/tok9z8y", "[link acme.test]"),
        ("(Card:4111111111111111)", "(Card:[removed]"),
        (
            "\"iban\":\"ES9121000418450200051332\"",
            "\"iban\":[removed]",
        ),
        ("Hola: 483920 es tu código", "Hola: [removed] es tu código"),
        ("IBAN:ES9121000418450200051332", "IBAN:[removed]"),
        ("Card:4111111111111111", "Card:[removed]"),
        (
            concat!("{\"key\":\"s", "k-abcdefghij1234\"}"),
            "{\"key\": [removed]",
        ),
        (concat!("`s", "k-abcdefghij1234`"), "`[removed]`"),
        (
            concat!("use s", "k-abcdefghij1234 now"),
            "use [removed] now",
        ),
        (
            concat!("KE", "Y=ghp_abc", "defghijklmnop1234"),
            "KEY= [removed]",
        ),
        (concat!("X=ghp_abc", "defghijklmnop1234"), "[removed]"),
        // One that only the list shared with what may leave knows, in letters alone.
        (concat!("use gs", "k_abcdefghijkl"), "use [removed]"),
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
            concat!(
                "-----BE",
                "GIN PRIVATE KEY-----\nabc\n-----END PRIVATE KEY-----\nHi"
            ),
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
        "The key point is that Acme signs in 2027, 1500 units",
        "We pass 12500 units to Sam",
        "Our key account, Globex, pays 40,000 euros",
        "Code freeze: Monday 9 March, 18:00",
        "Key dates: 3 March kickoff, 9 April launch",
        "Three things are key\n3 of them are for Sam",
        "Our key account, Globex, pays 400,000 euros",
        "On the 4th the code moves to the 2nd team",
        "The code goes out in 2027",
        "Call +34 600 123 456 about the account",
        "Call +34 600 123 456 for the code",
        "He signs and/or pays 1.5/2 of it",
        "The code goes out on 2026-03-03, 12 of us at 10:30",
        "The account grew by 40,000 euros in 2025, 1500 more",
        "Room 4 is where the code lives, from 10:30 to 11:45",
    ] {
        assert_eq!(cut(text), text);
    }
}
