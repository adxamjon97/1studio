//! What the user of the reader waits for on a large table.

use crate::data::{BASE, NEEDLE, NEEDLE_EVERY};
use crate::measure::time;
use onec_1cd::refs::RefIndex;
use onec_1cd::{check, export, Db, NoProgress, Table};
use serde_json::Value;
use std::error::Error;
use std::path::Path;

/// Records drawn on one screen of the table.
const SCREEN: usize = 100;

pub fn run(folder: &Path, rows: usize) -> Result<Vec<Value>, Box<dyn Error>> {
    let path = folder.join(BASE);
    let database = Db::open(&path)?;
    let table = Table::open(
        &database,
        database
            .table_index("_Reference7")
            .ok_or("no table _Reference7")?,
    );
    let (slots, _) = table.live_slots(&database, &NoProgress)?;
    let screen = SCREEN.min(rows);
    let csv = folder.join("goods.csv");

    Ok(vec![
        time(
            "open the base",
            1,
            || Ok(Db::open(&path)?.tables.len() == 1),
        )?,
        time("list the records", rows, || {
            Ok(table.live_slots(&database, &NoProgress)?.0.len() == rows)
        })?,
        time("draw one screen", screen, || {
            let mut buffer = Vec::new();
            let mut shown = 0;
            for &slot in &slots[(rows - screen) / 2..][..screen] {
                table.read_slot(&database, slot, &mut buffer)?;
                shown += usize::from(
                    table
                        .decode(&buffer)
                        .iter()
                        .any(|value| !table.cell_text(&database, value, 60).is_empty()),
                );
            }
            Ok(shown == screen)
        })?,
        time("search in the fields", rows, || {
            Ok(table
                .search(&database, &slots, NEEDLE, false, &NoProgress)?
                .len()
                == rows / NEEDLE_EVERY)
        })?,
        time("search in the texts too", rows, || {
            Ok(table
                .search(&database, &slots, NEEDLE, true, &NoProgress)?
                .len()
                == rows / NEEDLE_EVERY)
        })?,
        time("export to CSV", rows, || {
            Ok(
                export::to_csv(&database, &table, None, None, &csv, &NoProgress)?.rows
                    == rows as u64,
            )
        })?,
        time("index of references", rows, || {
            Ok(RefIndex::build(&database, &NoProgress)?.len() == rows)
        })?,
        time("check of the file", rows, || {
            Ok(check::check(&database, true, &NoProgress)?.errors() == 0)
        })?,
    ])
}
