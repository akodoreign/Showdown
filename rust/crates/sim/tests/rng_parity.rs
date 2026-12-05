//! U0 parity gate: the Rust rng must be bit-identical to js/rng.js on the
//! recorded vectors (tests/rng-vectors.json, generated from the JS original
//! by rust/tools/gen_rng_vectors.mjs).
//!
//! NOTE: floats are parsed with Rust's core `str::parse` (correctly rounded).
//! serde_json's float parser is NOT correctly rounded (rare 1-ulp edge cases —
//! caught here on seed 1234 draw 2: it parsed the recorded token as one ulp
//! below the true double), so this test hand-extracts the numeric tokens
//! instead. The vector file format is frozen by the generator.
use rokugan_sim::rng::{next_seed, Rng};

const SEEDS: [&str; 5] = ["1234", "5678", "0", "42", "4294967295"];
const N: usize = 1000;

fn read_file() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/rng-vectors.json");
    std::fs::read_to_string(path).expect("read rng-vectors.json")
}

/// Extract the comma-separated numeric tokens of the array stored at
/// `"section":{"seed":[...]}` in the machine-generated single-object JSON.
fn array_tokens(text: &str, section: &str, seed: &str) -> Vec<String> {
    let sec = format!("\"{section}\":{{");
    let s0 = text.find(&sec).unwrap_or_else(|| panic!("missing section {section}")) + sec.len();
    let key = format!("\"{seed}\":[");
    let s1 = text[s0..]
        .find(&key)
        .unwrap_or_else(|| panic!("missing {section}[{seed}]"))
        + s0
        + key.len();
    let e = text[s1..]
        .find(']')
        .unwrap_or_else(|| panic!("unterminated {section}[{seed}]"))
        + s1;
    text[s1..e].split(',').map(|t| t.trim().to_string()).collect()
}

#[test]
fn mulberry32_next_matches_js_bit_exact() {
    let text = read_file();
    for s in SEEDS {
        let toks = array_tokens(&text, "mulberry32", s);
        assert_eq!(toks.len(), N, "seed {s} vector length");
        let mut r = Rng::new(s.parse().unwrap());
        for (i, tok) in toks.iter().enumerate() {
            let expect: f64 = tok.parse().unwrap_or_else(|e| panic!("parse {s}[{i}] '{tok}': {e}"));
            let got = r.next();
            assert_eq!(got.to_bits(), expect.to_bits(), "seed {s} draw {i}");
        }
        assert_eq!(r.calls, N as u64, "seed {s} call count");
        assert_eq!(r.seed(), s.parse::<u32>().unwrap(), "seed {s} preserved");
    }
}

#[test]
fn int_matches_js_bit_exact() {
    let text = read_file();
    for s in SEEDS {
        let toks = array_tokens(&text, "int6", s);
        assert_eq!(toks.len(), N, "seed {s} int vector length");
        let mut r = Rng::new(s.parse().unwrap());
        for (i, tok) in toks.iter().enumerate() {
            let expect: u32 = tok.parse().unwrap_or_else(|e| panic!("parse int {s}[{i}] '{tok}': {e}"));
            assert_eq!(r.int(6), expect, "seed {s} int {i}");
        }
    }
}

#[test]
fn next_seed_cursor_matches_js() {
    let text = read_file();
    let toks = array_tokens(&text, "nextSeed", "1234");
    assert_eq!(toks.len(), 100, "chain length");
    let mut cur = 1234u32;
    for (i, tok) in toks.iter().enumerate() {
        let expect: u32 = tok.parse().unwrap_or_else(|e| panic!("parse chain[{i}] '{tok}': {e}"));
        cur = next_seed(cur);
        assert_eq!(cur, expect, "chain step {i}");
    }
}