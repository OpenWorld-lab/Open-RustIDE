//! Open RustIDE benchmarks: `cargo run --release --example bench`.
//!
//! Measures the core the editor runs on every keystroke, search and file open, on
//! synthetic text built by repeating this repository's own Rust source (so the content is
//! realistic and the run is reproducible). Each case reports the median of several runs; the
//! typing case reports per-keystroke percentiles. Nothing here touches the UI.

use rustide_text::find::{find_all, FindOptions};
use rustide_text::{EditorState, Position, TextModel};
use std::time::{Duration, Instant};

/// Deterministic xorshift, so runs are comparable.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn corpus(bytes: usize) -> String {
    let mut seed = String::new();
    for f in ["src/workbench/editor_view.rs", "src/workbench/mod.rs", "crates/text/src/piece_table.rs", "crates/syntax/src/lib.rs"] {
        seed.push_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/").to_string() + f).expect("source file"));
    }
    let mut s = String::with_capacity(bytes + seed.len());
    while s.len() < bytes {
        s.push_str(&seed);
    }
    s
}

fn median<F: FnMut()>(runs: usize, mut f: F) -> Duration {
    let mut v: Vec<Duration> = (0..runs)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed()
        })
        .collect();
    v.sort();
    v[v.len() / 2]
}

fn ms(d: Duration) -> String {
    let m = d.as_secs_f64() * 1e3;
    if m < 1.0 {
        format!("{:.1} µs", m * 1e3)
    } else {
        format!("{m:.1} ms")
    }
}

fn mb(n: usize) -> f64 {
    n as f64 / (1024.0 * 1024.0)
}

fn main() {
    let mut rows: Vec<(String, String, String)> = Vec::new();
    let mut row = |case: &str, size: String, result: String| {
        println!("{case:<48} {size:<14} {result}");
        rows.push((case.into(), size, result));
    };

    // Opening: decode the bytes and build the model (what happens after the read).
    let big = corpus(100 * 1024 * 1024);
    let bytes = big.as_bytes().to_vec();
    let lines = big.lines().count();
    let t = median(5, || {
        let (text, _) = rustide_files::decode(&bytes);
        std::hint::black_box(TextModel::new(&text));
    });
    row("Abrir: decodificar + montar o modelo", format!("{:.0} MB, {}k linhas", mb(bytes.len()), lines / 1000), ms(t));

    // Random line reads on the big model (what drawing visible lines does).
    let model = TextModel::new(&big);
    let n = model.line_count();
    let mut rng = Rng(7);
    let t = median(5, || {
        for _ in 0..10_000 {
            std::hint::black_box(model.line(rng.below(n)));
        }
    });
    row("Ler 10 mil linhas aleatórias", format!("{:.0} MB", mb(bytes.len())), format!("{} ({} por linha)", ms(t), ms(t / 10_000)));

    // Typing: one char at a time at random places in a 10 MB document, edits recorded for undo.
    let medium = corpus(10 * 1024 * 1024);
    let mut ed = EditorState::new(TextModel::new(&medium));
    let lc = ed.model.line_count();
    let mut per_key: Vec<Duration> = Vec::with_capacity(10_000);
    for i in 0..10_000 {
        let line = rng.below(lc);
        let col = rng.below(ed.model.line_len_chars(line) + 1);
        ed.set_cursor(Position::new(line, col), false);
        let t = Instant::now();
        ed.type_text(if i % 7 == 0 { "\n" } else { "x" });
        per_key.push(t.elapsed());
    }
    per_key.sort();
    let p = |q: f64| per_key[((per_key.len() as f64 - 1.0) * q) as usize];
    row(
        "Digitar 10 mil teclas em lugares aleatórios",
        format!("{:.0} MB", mb(medium.len())),
        format!("p50 {} · p99 {} · máx {}", ms(p(0.5)), ms(p(0.99)), ms(p(1.0))),
    );

    // Undo all of it.
    let t = Instant::now();
    while ed.model.can_undo() {
        ed.undo();
    }
    row("Desfazer as 10 mil edições", format!("{:.0} MB", mb(medium.len())), ms(t.elapsed()));

    // Find across the whole big text.
    let lit = FindOptions { query: "self.docs".into(), ..Default::default() };
    let mut hits = 0;
    let t = median(3, || hits = find_all(&big, &lit, usize::MAX).len());
    row("Buscar texto literal (todas as ocorrências)", format!("{:.0} MB", mb(bytes.len())), format!("{} · {}k achados", ms(t), hits / 1000));
    let re = FindOptions { query: r"fn \w+\(".into(), regex: true, ..Default::default() };
    let t = median(3, || hits = find_all(&big, &re, usize::MAX).len());
    row("Buscar expressão regular", format!("{:.0} MB", mb(bytes.len())), format!("{} · {}k achados", ms(t), hits / 1000));

    // Syntax colouring, line by line with carried state, as the editor does.
    let src: Vec<&str> = medium.lines().take(100_000).collect();
    let t = median(3, || {
        let mut st = Default::default();
        for l in &src {
            let (tok, s) = rustide_syntax::tokenize_line("rust", l, st);
            std::hint::black_box(tok);
            st = s;
        }
    });
    row("Colorir 100 mil linhas de Rust", "100k linhas".into(), format!("{} ({} por linha)", ms(t), ms(t / 100_000)));

    // Diff of two versions with ~1% of lines changed (the diff editor and gutter).
    let a: Vec<String> = medium.lines().take(20_000).map(String::from).collect();
    let mut b = a.clone();
    for _ in 0..200 {
        let i = rng.below(b.len());
        b[i].push_str(" // mudou");
    }
    let (ar, br): (Vec<&str>, Vec<&str>) = (a.iter().map(|s| s.as_str()).collect(), b.iter().map(|s| s.as_str()).collect());
    let t = median(5, || {
        std::hint::black_box(rustide_text::diff::diff_lines(&ar, &br));
    });
    row("Comparar 20 mil linhas com 1% alterado", "20k linhas".into(), ms(t));

    // Quick Open scoring over a large project's paths.
    let paths: Vec<String> = (0..100_000).map(|i| format!("crates/modulo_{}/src/arquivo_{}_{}.rs", i % 300, i, i % 17)).collect();
    let t = median(5, || {
        let n = paths.iter().filter(|p| rustide_files::fuzzy::score("modarq12", p).is_some()).count();
        std::hint::black_box(n);
    });
    row("Abrir rápido: pontuar 100 mil caminhos", "100k caminhos".into(), ms(t));

    println!();
    println!("| Caso | Tamanho | Resultado |");
    println!("|---|---|---|");
    for (c, s, r) in &rows {
        println!("| {c} | {s} | {r} |");
    }
}
