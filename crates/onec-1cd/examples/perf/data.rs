//! A synthetic .1CD: the test builder makes the file, the names, amounts and notes are random. The same seed gives the
//! same file: the only source of chance is one `StdRng`.

use crate::common::{goods_record, Builder, TableSpec, GOODS_DESC, GOODS_LEN};
use fake::faker::lorem::en::{Sentence, Word};
use fake::rand::rngs::StdRng;
use fake::rand::SeedableRng;
use fake::Fake;
use std::error::Error;
use std::path::Path;

pub const BASE: &str = "base.1CD";
/// Every tenth record has a note: a text kept outside the record, in the blob storage.
pub const NOTE_EVERY: usize = 10;
/// Every hundredth name holds this word, so the search has a known answer.
pub const NEEDLE: &str = "янтарь";
pub const NEEDLE_EVERY: usize = 100;
/// Bases of 1C 8.3.8 and newer have pages of 8 KiB by default.
const PAGE: usize = 8192;
/// Length of `_DESCRIPTION`.
const NAME: usize = 20;

pub fn save(folder: &Path, seed: u64, rows: usize) -> Result<(), Box<dyn Error>> {
    let mut random = StdRng::seed_from_u64(seed);
    let mut blob = Vec::new();
    let mut records = Vec::with_capacity(rows);

    for number in 1..=rows {
        let word: String = if number % NEEDLE_EVERY == 0 {
            NEEDLE.into()
        } else {
            Word().fake_with_rng(&mut random)
        };
        let name: String = format!("{word} {number}").chars().take(NAME).collect();
        let amount = format!(
            "{:010}",
            (0..1_000_000_000u64).fake_with_rng::<u64, _>(&mut random)
        );
        let day = format!(
            "2026{:02}{:02}120000",
            (1..=12).fake_with_rng::<u32, _>(&mut random),
            (1..=28).fake_with_rng::<u32, _>(&mut random)
        );
        let note: String = if number % NOTE_EVERY == 0 {
            Sentence(20..60).fake_with_rng(&mut random)
        } else {
            String::new()
        };
        records.push(goods_record(
            &mut blob,
            u32::try_from(number)?,
            &name,
            Some(&amount),
            &day,
            false,
            &note,
            false,
        ));
    }
    let goods = TableSpec {
        desc: GOODS_DESC.into(),
        records,
        record_len: GOODS_LEN,
        blob,
    };
    Builder::new(true, PAGE).finish(vec![goods], &folder.join(BASE));

    Ok(())
}
