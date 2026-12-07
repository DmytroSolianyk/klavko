//! Measures detector quality on held-out words (ranked after the embedded
//! dictionary, so the detector has never seen them).
//!
//! Prepare data:  python3 -I tools/gen_models.py
//! Run:           cargo run --release -p klavko-core --example eval

use std::collections::HashSet;

use klavko_core::detect::{suggest_with, Sensitivity};
use klavko_core::{convert, Layout};

fn heldout(lang: &str) -> Vec<String> {
    let path = format!("build/freq/{lang}_heldout.txt");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("{path} missing: run python3 -I tools/gen_models.py"));
    text.lines()
        .filter_map(|l| l.split_whitespace().next().map(str::to_string))
        .filter(|w| w.chars().count() >= 2)
        .collect()
}

fn main() {
    let layouts = [
        ("en", Layout::us()),
        ("uk", Layout::ukrainian()),
        ("ru", Layout::russian()),
    ];
    let none = HashSet::new();
    for level in [
        Sensitivity::Cautious,
        Sensitivity::Normal,
        Sensitivity::Eager,
    ] {
        let suggest =
            |w: &str, from: &Layout, to: &Layout| suggest_with(w, from, &[to], &none, level);
        println!("\nSensitivity: {level:?}");
        println!(
            "{:<10} {:>8} {:>14} {:>14}",
            "pair", "words", "false conv.", "recall"
        );
        for (a_name, a) in &layouts {
            let words = heldout(a_name);
            for (b_name, b) in &layouts {
                if a_name == b_name {
                    continue;
                }
                // Typed correctly in `a`: must NOT be converted to `b`.
                let false_pos = words.iter().filter(|w| suggest(w, a, b).is_some()).count();
                // Meant `a`, typed in `b`: should be converted back to `a`.
                let mut tried = 0;
                let mut fixed = 0;
                for w in &words {
                    let typed = convert(w, a, b);
                    if typed == *w {
                        continue;
                    }
                    tried += 1;
                    if suggest(&typed, b, a).is_some_and(|s| s.text == *w) {
                        fixed += 1;
                    }
                }
                println!(
                    "{:<10} {:>8} {:>13.2}% {:>13.1}%",
                    format!("{a_name}→{b_name}"),
                    words.len(),
                    100.0 * false_pos as f64 / words.len() as f64,
                    100.0 * fixed as f64 / tried.max(1) as f64,
                );
            }
        }
    }
}
