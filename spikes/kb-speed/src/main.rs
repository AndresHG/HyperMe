//! kb-speed make <dir> <facts> <seed>   write invented pages, rebuild the index from them, time it
//! kb-speed ask  <dir> <seed>           in a fresh process: memory, slices, a save, the file check
//! Prints `name<TAB>value` lines; run.sh turns them into a table.
use rusqlite::{params, params_from_iter, Connection};
use std::{collections::{HashMap, HashSet}, fs, io::Write, path::{Path, PathBuf}, time::Instant};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    fn below(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize }
    /// Uneven: a few items get most of the picks, as a few people gather most facts.
    fn uneven(&mut self, n: usize) -> usize {
        let u = (self.next() >> 11) as f64 / (1u64 << 53) as f64;
        (((n as f64 + 1.0).powf(u) - 1.0) as usize).min(n - 1)
    }
}

fn fold(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).map(|c| match c {
        'á' | 'à' | 'ä' => 'a', 'é' | 'è' | 'ë' => 'e', 'í' | 'ï' => 'i', 'ó' | 'ò' | 'ö' => 'o', 'ú' | 'ü' => 'u', c => c,
    }).collect()
}
fn words(s: &str) -> Vec<String> {
    fold(s).split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(str::to_owned).collect()
}

struct Stems { #[cfg(feature = "stem")] es: frostem::Stemmer, #[cfg(feature = "stem")] en: frostem::Stemmer }
impl Stems {
    fn new() -> Self {
        Stems {
            #[cfg(feature = "stem")] es: frostem::Stemmer::new(frostem::Algorithm::Spanish),
            #[cfg(feature = "stem")] en: frostem::Stemmer::new(frostem::Algorithm::English),
        }
    }
    #[cfg(feature = "stem")]
    fn of(&self, w: &str) -> [String; 2] { [self.es.stem(w).to_string(), self.en.stem(w).to_string()] }
    #[cfg(not(feature = "stem"))]
    fn of(&self, w: &str) -> [String; 2] { [w.to_owned(), w.to_owned()] }
    fn column(&self, ws: &[String]) -> String {
        ws.iter().flat_map(|w| { let [a, b] = self.of(w); if a == b { vec![a] } else { vec![a, b] } }).collect::<Vec<_>>().join(" ")
    }
}

fn vocabulary(r: &mut Rng) -> Vec<String> {
    let syl = ["ca", "me", "ri", "to", "pla", "zo", "in", "for", "gen", "te", "ño", "ses", "mar", "di", "cu", "ver", "lo", "bra", "ción", "es"];
    let mut seen = HashSet::new();
    while seen.len() < 6000 {
        let n = 2 + r.below(3);
        seen.insert((0..n).map(|_| syl[r.below(syl.len())]).collect::<String>());
    }
    let mut v: Vec<_> = seen.into_iter().collect();
    v.sort(); // a set's order changes from run to run
    for i in (1..v.len()).rev() { v.swap(i, r.below(i + 1)); }
    v
}

const KINDS: [&str; 3] = ["people", "organisations", "contexts"];
fn name(i: usize) -> String { format!("Entity{i} Example{}", i / 7) }
fn file(root: &Path, i: usize) -> PathBuf { root.join(KINDS[i % 3]).join(format!("{}.md", name(i))) }
fn entities(facts: usize) -> usize { (facts / 15).max(30) }

fn make(root: &Path, facts: usize, seed: u64) {
    let mut r = Rng(seed | 1);
    let vocab = vocabulary(&mut r);
    let n = entities(facts);
    let mut now = vec![String::new(); n];
    let mut copies = vec![String::new(); n];
    let mut past = vec![String::new(); n];
    for f in 0..facts {
        let home = r.uneven(n);
        let mut links = vec![r.uneven(n), r.uneven(n)];
        links.retain(|&l| l != home);
        links.dedup();
        let text: Vec<_> = (0..12).map(|_| vocab[r.uneven(vocab.len())].as_str()).collect();
        let on: String = links.iter().map(|&l| format!(" [[{}]]", name(l))).collect();
        let day = format!("20{:02}-{:02}-{:02}", 24 + r.below(3), 1 + r.below(12), 1 + r.below(28));
        let open = r.below(12) == 0;
        let line = format!("- {}{}{on} ({day}) ^f{f:09}\n", if open { "[ ] " } else { "" }, text.join(" "));
        if r.below(4) == 0 { past[home].push_str(&line) } else {
            now[home].push_str(&line);
            for l in links { copies[l].push_str(&line) }
        }
    }
    for k in KINDS { fs::create_dir_all(root.join(k)).unwrap(); }
    for i in 0..n {
        let page = format!("---\nid: e{i:08}\ntype: {}\naliases: [Alias{i}, Nick{i}]\nemail: e{i}@acme.example\n---\n# {}\n\nA short summary.\n\n## Now\n{}\n### From other pages\n{}\n## History\n{}",
            KINDS[i % 3], name(i), now[i], copies[i], past[i]);
        fs::write(file(root, i), page).unwrap();
    }
}

fn pages(root: &Path) -> Vec<PathBuf> {
    KINDS.iter().flat_map(|k| fs::read_dir(root.join(k)).unwrap()).map(|e| e.unwrap().path()).collect()
}

fn rebuild(root: &Path, db: &Path) -> (f64, f64) {
    let t = Instant::now();
    let texts: Vec<_> = pages(root).iter().map(|p| fs::read_to_string(p).unwrap()).collect();
    let mut ids = HashMap::new();
    for t in &texts {
        let id: i64 = t.lines().nth(1).unwrap()[5..].parse().unwrap();
        ids.insert(t.lines().find_map(|l| l.strip_prefix("# ")).unwrap().to_owned(), id);
    }
    let read = ms(t);
    let t = Instant::now();
    let stems = Stems::new();
    let mut c = Connection::open(db).unwrap();
    c.execute_batch("pragma journal_mode=wal; pragma synchronous=normal;
        create table alias(key text, entity integer); create table fact(id integer primary key, home integer, now integer, open integer, day text, line text);
        create table link(entity integer, fact integer, primary key(entity, fact)) without rowid;
        create virtual table ft using fts5(t, s, tokenize=\"unicode61 remove_diacritics 0\");").unwrap();
    let tx = c.transaction().unwrap();
    {
        let mut alias = tx.prepare("insert into alias values(?,?)").unwrap();
        let mut fact = tx.prepare("insert into fact values(?,?,?,?,?,?)").unwrap();
        let mut link = tx.prepare("insert or ignore into link values(?,?)").unwrap();
        let mut ft = tx.prepare("insert into ft(rowid,t,s) values(?,?,?)").unwrap();
        for t in &texts {
            let (mut me, mut part) = (0i64, "");
            for l in t.lines() {
                if let Some(id) = l.strip_prefix("id: e") { me = id.parse().unwrap(); }
                else if let Some(a) = l.strip_prefix("aliases: [") {
                    for a in a.trim_end_matches(']').split(", ") { alias.execute(params![fold(a), me]).unwrap(); }
                } else if let Some(m) = l.strip_prefix("email: ") { alias.execute(params![m, me]).unwrap(); }
                else if let Some(n) = l.strip_prefix("# ") { alias.execute(params![fold(n), me]).unwrap(); }
                else if l.starts_with("##") { part = l; }
                else if l.starts_with("- ") && part != "### From other pages" {
                    let (body, id) = l.rsplit_once(" ^f").unwrap();
                    let id: i64 = id.parse().unwrap();
                    let day = &body[body.len() - 11..body.len() - 1];
                    fact.execute(params![id, me, part == "## Now", l.starts_with("- [ ]"), day, body]).unwrap();
                    link.execute(params![me, id]).unwrap();
                    for n in body.split("[[").skip(1) { link.execute(params![ids[n.split("]]").next().unwrap()], id]).unwrap(); }
                    let w = words(body);
                    ft.execute(params![id, w.join(" "), stems.column(&w)]).unwrap();
                }
            }
        }
    }
    tx.commit().unwrap();
    c.execute_batch("create index a on alias(key); analyze; pragma wal_checkpoint(truncate);").unwrap();
    (read, ms(t))
}

/// Who and what, then their current facts (open first, newest first), one link step, then words inside those pages and
/// everywhere, cut to a budget of about 4 characters a token.
fn slice(c: &Connection, stems: &Stems, focus: &[String], question: &str, tokens: usize) -> Vec<(i64, String)> {
    let mut who: Vec<i64> = Vec::new();
    let mut st = c.prepare_cached("select entity from alias where key=?").unwrap();
    for f in focus { who.extend(st.query_map([fold(f)], |r| r.get::<_, i64>(0)).unwrap().map(Result::unwrap)); }
    let marks = |n: usize| vec!["?"; n].join(",");
    let (mut out, mut seen, mut left) = (Vec::new(), HashSet::new(), tokens as i64 * 4);
    let mut take = |rows: Vec<(i64, String)>, share: i64| {
        let mut room = share.min(left);
        for (id, l) in rows { let n = l.len() as i64; if n > room { break } if seen.insert(id) { room -= n; left -= n; out.push((id, l)); } }
    };
    let get = |sql: &str, p: Vec<rusqlite::types::Value>| -> Vec<(i64, String)> {
        c.prepare_cached(sql).unwrap().query_map(params_from_iter(p), |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect()
    };
    let b = tokens as i64 * 4;
    let vals = |v: &[i64]| v.iter().map(|&x| x.into()).collect::<Vec<rusqlite::types::Value>>();
    if !who.is_empty() {
        take(get(&format!("select distinct f.id, f.line from link l join fact f on f.id=l.fact where l.entity in ({}) and f.now order by f.open desc, f.day desc limit 200", marks(who.len())), vals(&who)), b / 2);
        let near: Vec<i64> = c.prepare_cached(&format!("select b.entity from link a join link b on b.fact=a.fact where a.entity in ({0}) and b.entity not in ({0}) group by b.entity order by count(*) desc limit 3", marks(who.len()))).unwrap()
            .query_map(params_from_iter(vals(&[&who[..], &who[..]].concat())), |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        if !near.is_empty() {
            take(get(&format!("select distinct f.id, f.line from link l join fact f on f.id=l.fact where l.entity in ({}) and f.now order by f.open desc, f.day desc limit 60", marks(near.len())), vals(&near)), b / 5);
        }
    }
    let w = words(question);
    if !w.is_empty() {
        let q = w.iter().map(|x| format!("\"{x}\"")).chain(w.iter().flat_map(|x| stems.of(x)).map(|x| format!("s:\"{x}\""))).collect::<Vec<_>>().join(" OR ");
        if !who.is_empty() {
            let mut p: Vec<rusqlite::types::Value> = vec![q.clone().into()]; p.extend(vals(&who));
            take(get(&format!("select f.id, f.line from ft join fact f on f.id=ft.rowid where ft match ? and f.id in (select fact from link where entity in ({})) order by rank limit 40", marks(who.len())), p), b);
        }
        take(get("select f.id, f.line from (select rowid as r from ft where ft match ? order by rank limit 40) join fact f on f.id=r", vec![q.into()]), b);
    }
    out
}

fn ms(t: Instant) -> f64 { t.elapsed().as_secs_f64() * 1e3 }
fn rss() -> f64 {
    let o = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().unwrap();
    String::from_utf8(o.stdout).unwrap().trim().parse::<f64>().unwrap() / 1024.0
}
fn show(name: &str, mut v: Vec<f64>) {
    v.sort_by(f64::total_cmp);
    let at = |q: f64| v[((v.len() as f64 * q) as usize).min(v.len() - 1)];
    println!("{name} p50\t{:.3}\n{name} p95\t{:.3}\n{name} max\t{:.3}", at(0.5), at(0.95), v[v.len() - 1]);
}

/// As the design asks: plan in the log, each page through a temporary file and a rename, synced, then the index.
fn save(root: &Path, c: &Connection, stems: &Stems, id: i64, on: &[usize], text: &str) {
    let line = format!("- {text} (2026-12-22) ^f{id:09}\n");
    let mut log = fs::OpenOptions::new().create(true).append(true).open(root.join("log.jsonl")).unwrap();
    writeln!(log, "{{\"plan\":{id},\"line\":{line:?}}}").unwrap(); log.sync_all().unwrap();
    for &e in on {
        let p = file(root, e);
        let old = fs::read_to_string(&p).unwrap();
        let at = old.find("## Now\n").unwrap() + 7;
        let tmp = p.with_extension("tmp");
        let mut f = fs::File::create(&tmp).unwrap();
        f.write_all(old[..at].as_bytes()).unwrap(); f.write_all(line.as_bytes()).unwrap(); f.write_all(old[at..].as_bytes()).unwrap();
        f.sync_all().unwrap(); fs::rename(&tmp, &p).unwrap();
    }
    let w = words(text);
    c.execute_batch("begin").unwrap();
    c.execute("insert into fact values(?,?,1,0,'2026-12-22',?)", params![id, on[0] as i64, text]).unwrap();
    for &e in on { c.execute("insert or ignore into link values(?,?)", params![e as i64, id]).unwrap(); }
    c.execute("insert into ft(rowid,t,s) values(?,?,?)", params![id, w.join(" "), stems.column(&w)]).unwrap();
    c.execute_batch("commit").unwrap();
    writeln!(log, "{{\"done\":{id}}}").unwrap(); log.sync_all().unwrap();
}

fn ask(root: &Path, seed: u64) {
    let before = rss();
    let c = Connection::open(root.join("index.db")).unwrap();
    c.execute_batch("pragma cache_size=-2000").unwrap();
    let stems = Stems::new();
    let facts = c.query_row("select count(*) from fact", [], |r| r.get::<_, i64>(0)).unwrap() as usize;
    let n = entities(facts);
    let mut r = Rng(seed.wrapping_mul(7919) | 1);
    let some_line = |r: &mut Rng, k: usize| -> String {
        let l: String = c.query_row("select t from ft where rowid=?", [r.below(facts) as i64], |x| x.get(0)).unwrap();
        l.split(' ').filter(|w| !w.starts_with("entity") && !w.starts_with("example") && w.parse::<u32>().is_err()).take(k).collect::<Vec<_>>().join(" ")
    };
    let busiest: i64 = c.query_row("select entity from link group by entity order by count(*) desc limit 1", [], |r| r.get(0)).unwrap();
    let most: i64 = c.query_row("select count(*) from link where entity=?", [busiest], |r| r.get(0)).unwrap();
    println!("sqlite\t{}\nfacts of the busiest page\t{most}", rusqlite::version());
    let t = Instant::now();
    slice(&c, &stems, &[format!("Alias{busiest}")], &some_line(&mut r, 4), 2000);
    println!("first slice after opening ms\t{:.3}", ms(t));
    let mut run = |label: &str, people: usize, tokens: usize, k: usize, busy: bool| {
        let (mut v, mut got) = (Vec::new(), 0);
        for _ in 0..300 {
            let mut who: Vec<_> = (0..people).map(|_| format!("Alias{}", r.uneven(n))).collect();
            if busy { who[0] = format!("Alias{busiest}"); }
            let q = some_line(&mut r, k);
            let t = Instant::now();
            got += slice(&c, &stems, &who, &q, tokens).len();
            v.push(ms(t));
        }
        println!("{label} facts returned\t{}", got / 300);
        show(label, v);
    };
    run("draft: 1 person, 1,000 tokens", 1, 1000, 5, false);
    run("question: 1 person, 2,000 tokens", 1, 2000, 6, false);
    run("question about the busiest page", 1, 2000, 6, true);
    run("meeting prep: 6 people, 6,000 tokens", 6, 6000, 4, true);
    run("no name: words only", 0, 2000, 6, false);
    // The worst case a person could say: only the commonest words.
    let common: Vec<String> = c.prepare("select t from ft limit 3000").unwrap().query_map([], |r| r.get::<_, String>(0)).unwrap()
        .flat_map(|l| l.unwrap().split(' ').map(str::to_owned).collect::<Vec<_>>())
        .fold(HashMap::<String, u32>::new(), |mut m, w| { *m.entry(w).or_default() += 1; m })
        .into_iter().filter(|(w, _)| w.parse::<u32>().is_err()).collect::<Vec<_>>().tap_top(6);
    show("only the 6 commonest words", (0..60).map(|_| { let t = Instant::now(); slice(&c, &stems, &[], &common.join(" "), 2000); ms(t) }).collect());
    println!("memory before opening MB\t{before:.1}\nmemory after 1,560 slices MB\t{:.1}", rss());
    show("save a fact on 3 pages", (0..40).map(|i| {
        let on = [r2(seed, i, n), r2(seed, i + 100, n), r2(seed, i + 200, n)];
        let t = Instant::now(); save(root, &c, &stems, (facts + i) as i64, &on, "la reunión de Entity pasa a marzo con el nuevo plazo"); ms(t)
    }).collect());
    let stat = || { let t = Instant::now(); let k = pages(root).iter().map(|p| { let m = fs::metadata(p).unwrap(); m.len() + m.modified().unwrap().elapsed().map_or(0, |d| d.as_secs()) }).fold(0, u64::wrapping_add); std::hint::black_box(k); ms(t) };
    println!("pages\t{}", pages(root).len());
    show("check which pages changed", (0..40).map(|_| stat()).collect());
    drop(c);
    println!("memory after closing MB\t{:.1}", rss());
}
fn r2(seed: u64, i: usize, n: usize) -> usize { let mut r = Rng(seed.wrapping_mul(31).wrapping_add(i as u64 * 977) | 1); for _ in 0..5 { r.next(); } r.below(n) }

trait TapTop { fn tap_top(self, k: usize) -> Vec<String>; }
impl TapTop for Vec<(String, u32)> {
    fn tap_top(mut self, k: usize) -> Vec<String> { self.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))); self.into_iter().take(k).map(|x| x.0).collect() }
}

/// The slice must find what it should: a planted fact by name, by words and by a Spanish word form.
fn check() {
    let d = std::env::temp_dir().join(format!("kb-speed-check-{}", std::process::id()));
    make(&d, 300, 5);
    let p = file(&d, 4);
    let t = fs::read_to_string(&p).unwrap().replace("## Now\n", "## Now\n- [ ] envía las facturas pendientes [[Entity5 Example0]] (2026-12-22) ^f000000999\n");
    fs::write(&p, t).unwrap();
    rebuild(&d, &d.join("index.db"));
    let c = Connection::open(d.join("index.db")).unwrap();
    let s = Stems::new();
    let has = |who: &[String], q: &str| slice(&c, &s, who, q, 2000).iter().any(|x| x.0 == 999);
    assert!(has(&["Alias4".into()], ""), "by its own page");
    assert!(has(&["e5@acme.example".into()], ""), "by a linked page's address");
    assert!(has(&[], "facturas"), "by a word");
    if cfg!(feature = "stem") { assert!(has(&[], "factura pendiente"), "by another word form"); }
    assert!(!has(&[], "zzzz"), "not by a word it lacks");
    let ids: Vec<_> = slice(&c, &s, &["Alias4".into()], "facturas", 2000).iter().map(|x| x.0).collect();
    assert_eq!(ids.len(), ids.iter().collect::<HashSet<_>>().len(), "each fact once");
    assert!(slice(&c, &s, &["Alias4".into()], "facturas", 500).iter().map(|x| x.1.len()).sum::<usize>() <= 2000, "inside the budget");
    save(&d, &c, &s, 1000, &[4, 5, 6], "un dato nuevo");
    for e in [4, 5, 6] { assert!(fs::read_to_string(file(&d, e)).unwrap().contains("un dato nuevo"), "on every page"); }
    fs::remove_dir_all(&d).unwrap();
    println!("check\tok");
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("make") => {
            let (d, n, seed) = (Path::new(&a[2]), a[3].parse().unwrap(), a[4].parse().unwrap());
            make(d, n, seed);
            let bytes: u64 = pages(d).iter().map(|p| fs::metadata(p).unwrap().len()).sum();
            let (read, index) = rebuild(d, &d.join("index.db"));
            println!("pages MB\t{:.1}\nread pages ms\t{read:.1}\nbuild index ms\t{index:.1}\nindex MB\t{:.1}", bytes as f64 / 1e6, fs::metadata(d.join("index.db")).unwrap().len() as f64 / 1e6);
        }
        Some("ask") => ask(Path::new(&a[2]), a[3].parse().unwrap()),
        Some("check") => check(),
        #[cfg(feature = "md")]
        Some("md") => println!("{}", pulldown_cmark::Parser::new(&a[2]).count()),
        #[cfg(feature = "yaml")]
        Some("yaml") => {
            #[derive(serde::Deserialize, Debug)] #[allow(dead_code)] struct Front { id: String, aliases: Vec<String> }
            println!("{:?}", serde_saphyr::from_str::<Front>(&a[2]).map_err(|e| e.to_string()));
        }
        _ => eprintln!("make | ask | check"),
    }
}
