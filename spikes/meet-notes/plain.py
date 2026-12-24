"""Candidate 1 of the notes study: no model. Finds the turns where somebody says that he will do something.
  usage: plain.py texts|read ID...     writes answers/plain-<folder>/<ID>.json
An open item is a turn with a promise in the first person, or a request the next turn accepts, and a day near it.
It finds no decisions: words alone do not tell "we go with B" from "we could go with B"."""
import datetime, json, re, sys
from notes import HERE, load, plain, turns

DAY = {"es": "lunes martes miercoles jueves viernes sabado domingo".split(), "en": "monday tuesday wednesday thursday friday saturday sunday".split()}
MONTH = {"es": "enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre".split(),
         "en": "january february march april may june july august september october november december".split()}
WILL = {"es": r"\b((te|se|os|le|les|me|lo|la) )*(lo |la |los |las )?(mando|paso|envio|escribo|preparo|hago|miro|llamo|encargo|reviso|busco|pregunto|mandare|pasare|enviare|escribire|preparare|hare|mirare|llamare|encargare|revisare|hablare|pedire)\b|\b(ya )?(me encargo|lo hago yo|de eso me ocupo|voy a (mandar|pasar|enviar|escribir|preparar|hacer|mirar|llamar|revisar|hablar|pedir))\b",
        "en": r"\b(i ll|i will|let me|i can|i m going to) (\w+ )?(send|write|draft|prepare|call|ring|check|ask|get|book|do|make|look|talk|speak|find|order|set|put|share|review|fix|finish)\b"}
ASK = {"es": r"\b(puedes|podrias|te encargas|me mandas|me pasas|encargate)\b", "en": r"\b(can you|could you|would you|will you)\b"}
YES = {"es": r"^(si|vale|claro|hecho|venga|perfecto|de acuerdo|ok)\b", "en": r"^(yes|yeah|sure|ok|okay|will do|of course|right|fine|done)\b"}


def due(text, day, lang):
    w = text.split()
    for i, x in enumerate(w):
        if x in DAY[lang]:
            return day + datetime.timedelta((DAY[lang].index(x) - day.weekday() - 1) % 7 + 1)
        if x in ("manana", "tomorrow"):
            return day + datetime.timedelta(1)
        if x in MONTH[lang]:
            for y in w[max(0, i - 3):i + 3]:
                if n := re.fullmatch(r"(\d{1,2})(st|nd|rd|th)?", y):
                    try:
                        return datetime.date(day.year, MONTH[lang].index(x) + 1, int(n[1]))
                    except ValueError:
                        pass


def read(folder, id):
    k, said = load("keys", f"{id}.json"), turns(id, folder)
    lang, day, open_ = k["lang"], datetime.date.fromisoformat(k["date"]), []
    for n, (t, who, words) in enumerate(said):
        text, after = plain(words), plain(said[n + 1][2]) if n + 1 < len(said) else ""
        asked = re.search(ASK[lang], text) and re.match(YES[lang], after)
        when = due(text, day, lang) or due(after, day, lang)
        if when and (re.search(WILL[lang], text) or asked):
            mine = (who == "Me") != bool(asked and not re.search(WILL[lang], text))
            open_.append(dict(what=words, owner="me" if mine else k["them"][0] if len(k["them"]) == 1 else "unknown", due=str(when), quote=words, at=t))
    p = HERE / "answers" / f"plain-{folder}" / f"{id}.json"
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(json.dumps(dict(decisions=[], open=open_), ensure_ascii=False, indent=1))


for i in sys.argv[2:]:
    read(sys.argv[1], i)
