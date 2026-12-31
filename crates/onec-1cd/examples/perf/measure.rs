//! Timing of one scenario: the median of `REPEATS` runs after one warm-up run. A wrong answer is an error, however fast.

use serde_json::{json, Value};
use std::error::Error;
use std::hint::black_box;
use std::time::Instant;

const REPEATS: usize = 7;

/// One line of `PERF_OUT`; `rows` - how many rows the scenario goes through.
pub fn time(
    name: &str,
    rows: usize,
    scenario: impl Fn() -> Result<bool, Box<dyn Error>>,
) -> Result<Value, Box<dyn Error>> {
    let mut milliseconds = Vec::with_capacity(REPEATS);
    for repeat in 0..=REPEATS {
        let started = Instant::now();
        let correct = black_box(scenario()?);
        let spent = started.elapsed().as_secs_f64() * 1000.0;
        if !correct {
            return Err(format!("{name}: wrong answer").into());
        }
        if repeat > 0 {
            milliseconds.push(spent);
        }
    }
    milliseconds.sort_by(f64::total_cmp);

    Ok(json!({ "name": name, "rows": rows, "ms": milliseconds[REPEATS / 2] }))
}
