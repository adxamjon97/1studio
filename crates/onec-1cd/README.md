# onec-1cd

Read-only reader of 1C:Enterprise 8 file infobases (`.1CD`), container formats 8.2.14 and 8.3.8,
without the 1C platform. Part of [1Studio](https://github.com/adxamjon97/1studio).

What it reads:

- **Tables and schema**: the table list, field types, indexes, record layout.
- **Rows**: records by slot, live (not deleted) records, values, texts and binary data (blobs), search.
- **Configuration**: the stored configuration (`.cf`), 1C names of tables and fields, the modules
  (BSL code) with their methods, references between records, an integrity check.
- **Infobase dumps (`.dt`)**: tables, rows and the stored configuration, without 1C.
- **Event log** (журнал регистрации): the old text format (`.lgf`/`.lgp`) and the SQLite one (`.lgd`).
- **Export**: CSV and Excel.

The file is opened read-only and never written. The format was learned from the open Tool_1CD
project and checked on real bases; no code was copied.

## Example

```rust,no_run
use onec_1cd::{Db, Table};

fn main() -> anyhow::Result<()> {
    let db = Db::open("1Cv8.1CD")?;
    for (i, desc) in db.tables.iter().enumerate().take(5) {
        let table = Table::open(&db, i);
        println!("{} ({} fields, up to {} records)", desc.name, desc.fields.len(), table.record_slots());
        // The first record: slot 0 is the free-list header, records start at slot 1.
        let mut rec = Vec::new();
        if table.record_slots() > 0 && table.read_slot(&db, 1, &mut rec).is_ok() && !Table::is_deleted(&rec) {
            for (field, value) in desc.fields.iter().zip(table.decode(&rec)) {
                println!("  {} = {}", field.name, table.cell_text(&db, &value, 80));
            }
        }
    }
    Ok(())
}
```

The `1studio-cli read` command and the 1Studio window are built on this crate.

## License

MIT.
