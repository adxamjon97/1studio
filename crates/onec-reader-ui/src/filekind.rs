//! studio (ST-39): which 1C file a path is, for the section «Файлы»: an infobase dump (.dt), an event log
//! (.lgf/.lgp/.lgd or its folder) or a spreadsheet document (.mxl, Template.xml). Told by the content first
//! (the `1CIBDmpF` signature, `MOXCEL`, `1CV8LOG`, SQLite, the spreadsheet namespace), then by the extension,
//! so a renamed file opens as what it is and a broken .dt still reaches its page with the reason.
//! The Reader hands such files over to «Файлы»; it keeps .1CD bases and sources.

use crate::i18n::tr;
use crate::icons;
use std::io::Read;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Dt,
    Log,
    Mxl,
}

impl FileKind {
    pub const ALL: [FileKind; 3] = [FileKind::Dt, FileKind::Log, FileKind::Mxl];

    /// The word kept in the settings.
    pub fn id(self) -> &'static str {
        match self {
            FileKind::Dt => "dt",
            FileKind::Log => "log",
            FileKind::Mxl => "mxl",
        }
    }

    pub fn by_id(id: &str) -> Option<FileKind> {
        FileKind::ALL.into_iter().find(|k| k.id() == id)
    }

    /// What the file is, for people.
    pub fn label(self) -> &'static str {
        match self {
            FileKind::Dt => tr("Выгрузка базы"),
            FileKind::Log => tr("Журнал регистрации"),
            FileKind::Mxl => tr("Табличный документ"),
        }
    }

    pub fn glyph(self) -> char {
        match self {
            FileKind::Dt => icons::DATABASE,
            FileKind::Log => icons::LIST,
            FileKind::Mxl => icons::GRID_3X3,
        }
    }
}

/// The kind of `path`, or None for anything else (a .1CD, sources, a .cf …).
pub fn sniff(path: &Path) -> Option<FileKind> {
    if path.is_dir() {
        // a folder of sources stays with the Reader; a log folder (1Cv8Log) or a base folder with only its log is a log
        if onec_1cd::sources::is_sources(path) {
            return None;
        }
        return onec_1cd::eventlog::locate(path).map(|_| FileKind::Log);
    }
    let mut head = Vec::with_capacity(512);
    if let Ok(f) = std::fs::File::open(path) {
        let _ = f.take(512).read_to_end(&mut head);
    }
    if let Some(k) = by_content(&head) {
        return Some(k);
    }
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "dt" => Some(FileKind::Dt),
        "mxl" => Some(FileKind::Mxl),
        "lgf" | "lgp" | "lgd" => Some(FileKind::Log),
        _ => None,
    }
}

/// The kind told by the first bytes of a file.
pub fn by_content(head: &[u8]) -> Option<FileKind> {
    if head.starts_with(b"1CIBDmpF") {
        return Some(FileKind::Dt);
    }
    if head.starts_with(b"MOXCEL") {
        return Some(FileKind::Mxl);
    }
    let text = head.strip_prefix("\u{feff}".as_bytes()).unwrap_or(head);
    if text.starts_with(b"1CV8LOG") {
        return Some(FileKind::Log);
    }
    if head.starts_with(b"SQLite format 3\0") {
        // the new event log is SQLite (.lgd); other SQLite files are told apart by the extension in `sniff`
        return None;
    }
    let s = String::from_utf8_lossy(text);
    if s.trim_start().starts_with('<') && s.contains("v8.1c.ru/8.2/data/spreadsheet") {
        return Some(FileKind::Mxl);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("filekind-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn tells_files_by_content_then_extension() {
        let d = dir("kinds");
        let w = |n: &str, b: &[u8]| {
            let p = d.join(n);
            std::fs::write(&p, b).unwrap();
            p
        };
        assert_eq!(sniff(&w("a.bin", b"1CIBDmpF\x01xyz")), Some(FileKind::Dt));
        assert_eq!(sniff(&w("renamed.txt", b"MOXCEL\0\x08\0")), Some(FileKind::Mxl));
        assert_eq!(sniff(&w("1Cv8.lgf", "\u{feff}1CV8LOG(ver 2.0)\n".as_bytes())), Some(FileKind::Log));
        assert_eq!(sniff(&w("t.xml", br#"<?xml version="1.0"?><document xmlns="http://v8.1c.ru/8.2/data/spreadsheet">"#)), Some(FileKind::Mxl));
        // a broken .dt still goes to its page (which says why it is not read)
        assert_eq!(sniff(&w("broken.dt", b"not a dump")), Some(FileKind::Dt));
        assert_eq!(sniff(&w("1Cv8.lgd", b"SQLite format 3\0rest")), Some(FileKind::Log));
        assert_eq!(sniff(&w("other.db", b"SQLite format 3\0rest")), None);
        assert_eq!(sniff(&w("1Cv8.1CD", b"1CDBMSV8\0")), None);
        assert_eq!(sniff(&w("x.cf", b"\xff\xff\xff\x7f")), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ids_round_trip() {
        for k in FileKind::ALL {
            assert_eq!(FileKind::by_id(k.id()), Some(k));
        }
        assert_eq!(FileKind::by_id("cfu"), None);
    }

    #[test]
    fn reader_hands_these_files_over() {
        let d = dir("handoff");
        let dt = d.join("demo.dt");
        std::fs::write(&dt, b"1CIBDmpF\x01").unwrap();
        let mxl = d.join("demo.mxl");
        std::fs::write(&mxl, b"MOXCEL\0").unwrap();
        let log = d.join("1Cv8Log");
        std::fs::create_dir_all(&log).unwrap();
        std::fs::write(log.join("1Cv8.lgf"), "\u{feff}1CV8LOG(ver 2.0)\n").unwrap();
        let base = d.join("1Cv8.1CD");
        std::fs::write(&base, b"not a base").unwrap();
        let ctx = eframe::egui::Context::default();
        let mut app = crate::App::new(Default::default(), Default::default());
        app.embedded = true;
        for p in [&dt, &mxl, &log] {
            app.open(&ctx, p.clone());
            assert_eq!(app.handoff.take().as_ref(), Some(p), "{}", p.display());
            assert!(app.dt_job.is_none() && app.log_job.is_none() && app.mxl_job.is_none());
        }
        // a .1CD stays with the Reader
        app.open(&ctx, base);
        assert!(app.handoff.is_none());
        // the Reader on its own still opens them itself
        let mut alone = crate::App::new(Default::default(), Default::default());
        alone.open(&ctx, dt);
        assert!(alone.handoff.is_none() && alone.dt_job.is_some());
        let _ = std::fs::remove_dir_all(&d);
    }
}
