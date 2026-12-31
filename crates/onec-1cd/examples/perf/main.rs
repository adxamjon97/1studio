//! Speed of the .1CD reader on reproducible data. `perf seed` writes a synthetic base into the folder `SEED_DIR`
//! (`SEED` - the start of the random generator, `SEED_ROWS` - how many records); `perf run` times the scenarios on it and
//! writes `[{ "name", "rows", "ms" }]` into the file `PERF_OUT`.

#[path = "../../tests/common/mod.rs"]
mod common;
mod data;
mod measure;
mod scenarios;

use std::error::Error;
use std::path::PathBuf;

fn variable(name: &str) -> Result<String, Box<dyn Error>> {
    std::env::var(name).map_err(|error| format!("{name}: {error}").into())
}

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(variable("SEED_DIR")?);
    let rows: usize = variable("SEED_ROWS")?.parse()?;

    match std::env::args().nth(1).as_deref() {
        Some("seed") => data::save(&folder, variable("SEED")?.parse()?, rows)?,
        Some("run") => {
            let measured = scenarios::run(&folder, rows)?;
            std::fs::write(variable("PERF_OUT")?, serde_json::to_vec(&measured)?)?;
        }
        _ => return Err("usage: perf seed | perf run".into()),
    }

    Ok(())
}
