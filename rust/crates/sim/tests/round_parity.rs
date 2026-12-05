//! U1-P5 js_round gate: jsmath::js_round must equal Node's Math.round
//! bit-for-bit on every recorded vector (tests/round-vectors.jsonl, generated
//! by rust/tools/gen_round_vectors.mjs).
//!
//! Same sentinel encoding as the hypot gate: "NaN" / "Inf" / "-Inf" / "-0".
//! Numbers parse via str::parse::<f64>() (correctly rounded — the rng_parity
//! pattern). Comparisons are by to_bits() EXCEPT NaN, where only is_nan() is
//! meaningful (payload bits of the canonical quiet NaN are an implementation
//! detail). Signed zero IS compared by bits: Math.round(-0.25) === -0 and the
//! sim's fists-normal startup depends on that sign.

use rokugan_sim::jsmath::js_round;

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.find(key).map(|i| &line[i + key.len()..])
}

/// One of the x/v slots: a bare number or a quoted special ("NaN" etc).
fn slot<'a>(line: &'a str, key: &str) -> &'a str {
    let rest = field(line, key).unwrap_or_else(|| panic!("no {key} field in {line}"));
    if let Some(after_quote) = rest.strip_prefix('"') {
        let end = after_quote.find('"').unwrap_or_else(|| panic!("unterminated {key} in {line}"));
        // end indexes after_quote, which is 1 byte into rest -> +2 to include both quotes.
        &rest[..end + 2]
    } else {
        match rest.find(',') {
            Some(comma) => &rest[..comma],
            // v is the last field: {"id":...,"v":0.5}
            None => rest.trim_end_matches('}').trim(),
        }
    }
}

fn decode(tok: &str) -> f64 {
    match tok {
        "\"NaN\"" => f64::NAN,
        "\"Inf\"" => f64::INFINITY,
        "\"-Inf\"" => f64::NEG_INFINITY,
        "\"-0\"" => -0.0,
        other => other
            .parse::<f64>()
            .unwrap_or_else(|e| panic!("bad number {other:?}: {e}")),
    }
}

#[test]
fn round_matches_v8_bit_exact() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/round-vectors.jsonl");
    let text = std::fs::read_to_string(path).expect("read round-vectors.jsonl (run: node rust/tools/gen_round_vectors.mjs)");
    let mut n = 0usize;
    let mut nan_seen = 0usize;
    let mut inf_seen = 0usize;
    let mut neg_zero_in = 0usize;
    let mut neg_zero_out = 0usize;
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let x = decode(slot(line, "\"x\":"));
        let want = decode(slot(line, "\"v\":"));
        if x.is_nan() {
            nan_seen += 1;
        }
        if want.is_infinite() {
            inf_seen += 1;
        }
        if x.is_sign_negative() && x == 0.0 {
            neg_zero_in += 1;
        }
        if want.is_sign_negative() && want == 0.0 {
            neg_zero_out += 1;
        }
        let got = js_round(x);
        if want.is_nan() {
            assert!(got.is_nan(), "line {}: js_round({x:?}) = {got:?}, want NaN", i + 1);
        } else {
            assert_eq!(
                got.to_bits(),
                want.to_bits(),
                "line {}: js_round({x:?}) = {got:?} (0x{:016x}), want {want:?} (0x{:016x})",
                i + 1,
                got.to_bits(),
                want.to_bits()
            );
        }
        n += 1;
    }
    // Coverage assertions: the gate must actually exercise the edge families.
    assert!(n >= 20061, "only {n} vectors — regenerate (node rust/tools/gen_round_vectors.mjs)");
    assert!(nan_seen >= 1, "NaN coverage missing");
    assert!(inf_seen >= 2, "Infinity coverage too small: {inf_seen}");
    // One canonical -0 input edge pins the sign-preserving pass-through; the
    // sim never feeds -0 to round (its -0 is an OUTPUT — see neg_zero_out).
    assert!(neg_zero_in >= 1, "-0 input coverage missing");
    // The sim-critical case: negative inputs that round to a signed zero
    // (Math.round(-0.5) === -0 drives every disarmed/fists normal startup).
    assert!(neg_zero_out >= 3, "-0 output coverage too small: {neg_zero_out}");
}