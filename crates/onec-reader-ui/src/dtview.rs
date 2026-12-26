//! The page of an infobase dump (.dt, ST-39b; laid out by the ST-39 mockup): a strip with what the file holds and
//! its actions, the tables grouped by 1C kind on the left, the rows of a table in pages of 200 in the middle, and
//! the card of the chosen record as a column on the right. Read-only; all reading is in the background; what is
//! drawn every frame is built once per change (titles, the table list, the cells, the row filter), and long lists
//! draw only their visible rows.
//!
//! «Колонки» hides columns of the rows table (per table, for the session). The card lists the tabular sections
//! of a record: the rows of all subtables of a table are read once in the background and indexed by their owner
//! (cached per table). A reference in the card opens its record in the same tab; the arrow goes back.
use crate::fx::Fx;
use crate::i18n::{tr, trf};
use crate::jobs::Job;
use crate::kit;
use crate::theme::{self, Look, S2, S3, S4};
use crate::icons;
use eframe::egui::{self, pos2, vec2, Id, Rect, RichText, Sense, UiBuilder};
use onec_1cd::dt::{self, Dump, Rows};
use onec_1cd::NameMap;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

/// Rows of a page.
pub const PAGE: usize = 200;
const LINE_H: f32 = 28.0;

/// A line of the table list: a group of one 1C kind, or a table.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Group { key: String, label: String, tables: usize, open: bool },
    Table { index: usize, title: String, rows: u64 },
}

/// A record of the dump: its table and row (from 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub table: usize,
    pub row: usize,
}

impl Spot {
    pub fn page(&self) -> usize {
        self.row / PAGE
    }
    /// The row on its page.
    pub fn within(&self) -> usize {
        self.row % PAGE
    }
}

/// The records left by following references, for «Назад».
#[derive(Default, Debug)]
pub struct Trail {
    spots: Vec<Spot>,
}

impl Trail {
    const MAX: usize = 100;
    /// Remembers `from` before a reference is followed (the same record twice in a row is kept once).
    pub fn push(&mut self, from: Spot) {
        if self.spots.last() != Some(&from) {
            self.spots.push(from);
        }
        if self.spots.len() > Self::MAX {
            self.spots.remove(0);
        }
    }
    pub fn back(&mut self) -> Option<Spot> {
        self.spots.pop()
    }
    pub fn is_empty(&self) -> bool {
        self.spots.is_empty()
    }
    pub fn clear(&mut self) {
        self.spots.clear();
    }
}

/// Where a reference value (as the dump has it) leads: its record, when the dump has it.
pub fn ref_spot(refs: &dt::Refs, v: &str) -> Option<Spot> {
    refs.get(v).map(|(table, row, _)| Spot { table: *table, row: *row })
}

/// The columns shown of `n`, without the hidden ones.
pub fn visible_cols(n: usize, hidden: Option<&HashSet<usize>>) -> Vec<usize> {
    (0..n).filter(|c| hidden.is_none_or(|h| !h.contains(c))).collect()
}

/// Shows or hides column `c` of `n`; the last shown column stays.
pub fn toggle_col(hidden: &mut HashSet<usize>, n: usize, c: usize) {
    if !hidden.remove(&c) && c < n && visible_cols(n, Some(hidden)).len() > 1 {
        hidden.insert(c);
    }
}

/// The first field of a subtable row that is its own (after the owner's reference, the separator, KeyField).
pub fn body_start(fields: &[dt::Field]) -> usize {
    fields.iter().position(|f| f.name == "KeyField").map_or(1.min(fields.len()), |i| i + 1)
}

/// The tabular sections of a table, being read or read.
enum Kids {
    Reading(Job<dt::Children>),
    Ready(Arc<dt::Children>),
    Failed(String),
}

/// A tabular section of the record in the card: title, rows (a line and its fields for the hint).
struct Section {
    title: String,
    count: usize,
    lines: Vec<(String, String)>,
}

/// What the card's sections and links were built for: table, page, row on the page, then what had arrived.
type SectionKey = (usize, usize, usize, bool, bool);
type LinkKey = (usize, usize, usize, bool);

/// Rows of a tabular section shown in the card; the rest is counted.
const SECTION_ROWS: usize = 50;

pub struct DtView {
    pub dump: Arc<Dump>,
    /// The size of the file, for the strip.
    pub size: u64,
    names: Option<Arc<NameMap>>,
    names_job: Option<Job<NameMap>>,
    /// records that references point to, read after opening (references are shown by name)
    refs: Option<Arc<dt::Refs>>,
    refs_job: Option<Job<dt::Refs>>,
    /// Tables whose rows do not all match their fields (one pass over the dump after opening).
    pub odd: Option<Vec<usize>>,
    odd_job: Option<Job<Vec<(usize, usize, usize)>>>,
    only_odd: bool,
    /// 1C titles of all tables, built when the names arrive.
    titles: Arc<Vec<String>>,
    filter: String,
    all: bool,
    folded: HashSet<String>,
    /// The table list and what it was built for.
    lines: Option<(String, Arc<Vec<Line>>)>,
    selected: Option<usize>,
    page: usize,
    rows: Option<Rows>,
    rows_job: Option<Job<Rows>>,
    /// The page as shown: column titles and cells (references by name), built when the page, names or refs change.
    heads: Vec<String>,
    cells: Vec<Vec<String>>,
    /// Columns of references (shown in the accent colour in the card).
    ref_cols: Vec<bool>,
    built_for: (bool, bool),
    /// The filter over the page and the rows it keeps.
    row_filter: String,
    kept: Option<(String, Vec<usize>)>,
    record: Option<usize>,
    cf_job: Option<(bool, Job<PathBuf>)>,
    /// The configuration was saved to this .cf for opening: the window opens it as sources.
    pub open_cf: Option<PathBuf>,
    pub close: bool,
    /// Shown in a tab of «Файлы» (the tab has its own «×»): no «Закрыть» on the page.
    pub tabbed: bool,
    /// A message for the window's notifications (from the CSV export).
    said: Option<(kit::Tone, &'static str, String)>,
    /// Hidden columns by table (for the session) and the columns shown of the page.
    hidden: HashMap<usize, HashSet<usize>>,
    vis: Vec<usize>,
    cols_open: bool,
    cols_anchor: Rect,
    /// Followed references, and the row to choose when the page arrives.
    trail: Trail,
    want_record: Option<usize>,
    /// Tabular sections by table, and what the card shows of them (built per record).
    kids: HashMap<usize, Kids>,
    sections: Option<(SectionKey, Arc<Vec<Section>>)>,
    /// Where the references of the card lead (built per record).
    links: Option<(LinkKey, Vec<Option<Spot>>)>,
}

/// Group of a table by its 1C title: `Справочник.Товары` → (`Справочник`, `Товары`); no 1C name → service tables.
pub fn group_of(title: &str) -> (&str, &str) {
    match title.split_once('.') {
        Some((k, rest)) if k.chars().next().is_some_and(char::is_uppercase) && !k.contains('(') => (k, rest),
        _ => ("", title),
    }
}

/// The label of a group, in the plural.
pub fn group_label(key: &str) -> String {
    match key {
        "" => tr("Служебные таблицы").to_string(),
        "Справочник" => tr("Справочники").to_string(),
        "Документ" => tr("Документы").to_string(),
        "Перечисление" => tr("Перечисления").to_string(),
        "Константа" => tr("Константы").to_string(),
        "РегистрСведений" => tr("Регистры сведений").to_string(),
        "РегистрНакопления" => tr("Регистры накопления").to_string(),
        "РегистрБухгалтерии" => tr("Регистры бухгалтерии").to_string(),
        "ПланСчетов" => tr("Планы счетов").to_string(),
        "ПланВидовХарактеристик" => tr("Планы видов характеристик").to_string(),
        "ПланОбмена" => tr("Планы обмена").to_string(),
        "БизнесПроцесс" => tr("Бизнес-процессы").to_string(),
        "Задача" => tr("Задачи").to_string(),
        k => k.to_string(),
    }
}

/// The order of groups: as the 1C configurator lists them, others after, service tables last.
fn group_rank(key: &str) -> usize {
    const ORDER: [&str; 12] = [
        "Константа",
        "Справочник",
        "Документ",
        "Перечисление",
        "ПланВидовХарактеристик",
        "ПланСчетов",
        "ПланОбмена",
        "РегистрСведений",
        "РегистрНакопления",
        "РегистрБухгалтерии",
        "БизнесПроцесс",
        "Задача",
    ];
    if key.is_empty() {
        return usize::MAX;
    }
    ORDER.iter().position(|k| *k == key).unwrap_or(ORDER.len())
}

/// The table list: tables (with rows, unless `all`) whose title or storage name has `filter`, grouped by kind;
/// a folded group keeps only its line; a filter opens every group.
pub fn build_lines(titles: &[String], names: &[&str], rows: &[u64], all: bool, filter: &str, only: Option<&[usize]>, folded: &HashSet<String>) -> Vec<Line> {
    let f = filter.to_lowercase();
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for i in 0..titles.len() {
        if !all && rows[i] == 0 && only.is_none() {
            continue;
        }
        if only.is_some_and(|o| !o.contains(&i)) {
            continue;
        }
        if !f.is_empty() && !titles[i].to_lowercase().contains(&f) && !names[i].to_lowercase().contains(&f) {
            continue;
        }
        let (k, _) = group_of(&titles[i]);
        match groups.iter_mut().find(|(g, _)| g == k) {
            Some((_, v)) => v.push(i),
            None => groups.push((k.to_string(), vec![i])),
        }
    }
    groups.sort_by(|a, b| group_rank(&a.0).cmp(&group_rank(&b.0)).then(a.0.cmp(&b.0)));
    let mut out = Vec::new();
    for (key, mut v) in groups {
        v.sort_by(|a, b| titles[*a].cmp(&titles[*b]));
        let open = !f.is_empty() || only.is_some() || !folded.contains(&key);
        out.push(Line::Group { label: group_label(&key), tables: v.len(), open, key: key.clone() });
        if open {
            for i in v {
                let title = group_of(&titles[i]).1.to_string();
                out.push(Line::Table { index: i, title, rows: rows[i] });
            }
        }
    }
    out
}

/// Rows of the page whose cells have `q` (any case); all rows for an empty `q`.
pub fn filter_rows(cells: &[Vec<String>], q: &str) -> Vec<usize> {
    let q = q.trim().to_lowercase();
    (0..cells.len()).filter(|&i| q.is_empty() || cells[i].iter().any(|c| c.to_lowercase().contains(&q))).collect()
}

/// The rows as CSV (`;`, quoted, with a BOM so Excel reads UTF-8).
/// Only the columns `cols`.
pub fn to_csv(heads: &[String], cells: &[Vec<String>], keep: &[usize], cols: &[usize]) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("\u{feff}");
    out += &cols.iter().map(|c| q(heads.get(*c).map_or("", String::as_str))).collect::<Vec<_>>().join(";");
    out.push('\n');
    for &i in keep {
        out += &cols.iter().map(|c| q(cells[i].get(*c).map_or("", String::as_str))).collect::<Vec<_>>().join(";");
        out.push('\n');
    }
    out
}

impl DtView {
    pub fn new(ctx: &egui::Context, dump: Dump) -> DtView {
        let size = std::fs::metadata(&dump.path).map(|m| m.len()).unwrap_or(0);
        let path = dump.path.clone();
        let names_job = Some(Job::spawn(ctx, tr("имена 1С из выгрузки"), move |_| dt::names(&path)));
        let selected = dump.tables.iter().position(|t| t.rows > 0);
        let d2 = dump.clone();
        let refs_job = Some(Job::spawn(ctx, tr("ссылки выгрузки"), move |_| dt::refs(&d2)));
        let dump = Arc::new(dump);
        let d3 = dump.clone();
        let odd_job = Some(Job::spawn(ctx, tr("проверка строк выгрузки"), move |_| dt::shapes(&d3)));
        let mut v = DtView {
            titles: Arc::new(Vec::new()),
            dump,
            size,
            names: None,
            names_job,
            refs: None,
            refs_job,
            odd: None,
            odd_job,
            only_odd: false,
            filter: String::new(),
            all: false,
            folded: HashSet::new(),
            lines: None,
            selected: None,
            page: 0,
            rows: None,
            rows_job: None,
            heads: Vec::new(),
            cells: Vec::new(),
            ref_cols: Vec::new(),
            built_for: (false, false),
            row_filter: String::new(),
            kept: None,
            record: None,
            cf_job: None,
            open_cf: None,
            close: false,
            tabbed: false,
            said: None,
            hidden: HashMap::new(),
            vis: Vec::new(),
            cols_open: false,
            cols_anchor: Rect::NOTHING,
            trail: Trail::default(),
            want_record: None,
            kids: HashMap::new(),
            sections: None,
            links: None,
        };
        v.retitle();
        if let Some(i) = selected {
            v.select(ctx, i, 0);
        }
        v
    }

    /// Work still going on in the background.
    pub fn busy(&self) -> bool {
        self.names_job.is_some()
            || self.refs_job.is_some()
            || self.rows_job.is_some()
            || self.odd_job.is_some()
            || self.cf_job.is_some()
            || self.kids.values().any(|k| matches!(k, Kids::Reading(_)))
    }

    fn select(&mut self, ctx: &egui::Context, i: usize, page: usize) {
        self.selected = Some(i);
        self.page = page;
        self.rows = None;
        self.cells.clear();
        self.kept = None;
        self.record = None;
        self.want_record = None;
        self.cols_open = false;
        let d = self.dump.clone();
        self.rows_job = Some(Job::spawn(ctx, tr("строки таблицы"), move |_| dt::rows(&d, i, page * PAGE, PAGE)));
    }

    /// Opens a record: its table and page (read in the background unless shown), and chooses its row.
    fn open_spot(&mut self, ctx: &egui::Context, s: Spot) {
        if s.table >= self.dump.tables.len() {
            return;
        }
        self.row_filter.clear();
        self.kept = None;
        if self.selected == Some(s.table) && self.page == s.page() && self.rows.is_some() {
            self.record = Some(s.within());
            return;
        }
        self.select(ctx, s.table, s.page());
        self.want_record = Some(s.within());
    }

    /// Follows a reference of the card: the current record is remembered for «Назад».
    fn follow(&mut self, ctx: &egui::Context, to: Spot) {
        if let (Some(t), Some(r)) = (self.selected, self.record) {
            self.trail.push(Spot { table: t, row: self.page * PAGE + r });
        }
        self.open_spot(ctx, to);
    }

    /// Starts reading the tabular sections of table `t` once (nothing to read: an empty list).
    fn want_kids(&mut self, ctx: &egui::Context, t: usize) {
        if self.kids.contains_key(&t) {
            return;
        }
        let k = if dt::subtables(&self.dump, t).is_empty() {
            Kids::Ready(Arc::new(Vec::new()))
        } else {
            let d = self.dump.clone();
            Kids::Reading(Job::spawn(ctx, tr("табличные части"), move |_| dt::children(&d, t)))
        };
        self.kids.insert(t, k);
    }

    fn raw_table(&self, i: usize) -> String {
        let t = &self.dump.tables[i];
        if t.parent.is_empty() {
            format!("_{}", t.name)
        } else {
            format!("_{}_{}", t.parent, t.name)
        }
    }

    fn retitle(&mut self) {
        let t: Vec<String> = (0..self.dump.tables.len())
            .map(|i| {
                let raw = self.raw_table(i);
                self.names.as_ref().and_then(|n| n.table_title(&raw)).unwrap_or_else(|| raw.trim_start_matches('_').to_string())
            })
            .collect();
        self.titles = Arc::new(t);
        self.lines = None;
    }

    fn poll(&mut self, toasts: &mut kit::Toasts, ctx: &egui::Context) {
        if let Some(r) = self.names_job.as_mut().and_then(Job::poll) {
            self.names_job = None;
            // without DBNames the tables keep their storage names
            if let Ok(m) = r {
                self.names = Some(Arc::new(m));
                self.retitle();
            }
        }
        if let Some(r) = self.refs_job.as_mut().and_then(Job::poll) {
            self.refs_job = None;
            if let Ok(m) = r {
                self.refs = Some(Arc::new(m));
            }
        }
        if let Some(r) = self.odd_job.as_mut().and_then(Job::poll) {
            self.odd_job = None;
            // without the check nothing is marked
            self.odd = Some(r.map(|v| v.into_iter().filter(|(_, _, odd)| *odd > 0).map(|(i, _, _)| i).collect()).unwrap_or_default());
        }
        if let Some(r) = self.rows_job.as_mut().and_then(Job::poll) {
            self.rows_job = None;
            match r {
                Ok(r) => {
                    self.record = self.want_record.take().filter(|w| *w < r.rows.len());
                    self.rows = Some(r);
                    self.built_for = (false, false);
                    self.cells.clear();
                }
                Err(e) => toasts.push(ctx, kit::Tone::Bad, tr("Строки не прочитаны"), format!("{e:#}")),
            }
        }
        if let Some(r) = self.cf_job.as_mut().and_then(|(_, j)| j.poll()) {
            let (open, _) = self.cf_job.take().unwrap();
            match r {
                Ok(p) if open => self.open_cf = Some(p),
                Ok(p) => toasts.push(ctx, kit::Tone::Ok, tr("Конфигурация сохранена"), p.display().to_string()),
                Err(e) => toasts.push(ctx, kit::Tone::Bad, tr("Конфигурация не сохранена"), format!("{e:#}")),
            }
        }
        for k in self.kids.values_mut() {
            if let Kids::Reading(j) = k {
                if let Some(r) = j.poll() {
                    *k = match r {
                        Ok(c) => Kids::Ready(Arc::new(c)),
                        Err(e) => Kids::Failed(format!("{e:#}")),
                    };
                }
            }
        }
        self.build_cells();
    }

    /// Column titles and cells of the page, once per page and per arrival of names or references.
    fn build_cells(&mut self) {
        let Some(rows) = &self.rows else { return };
        let key = (self.names.is_some(), self.refs.is_some());
        if !self.cells.is_empty() && self.built_for == key {
            return;
        }
        self.built_for = key;
        let names = self.names.clone();
        self.heads = rows
            .fields
            .iter()
            .map(|f| names.as_ref().and_then(|n| n.field_caption(&dt::raw_field(f))).unwrap_or_else(|| f.name.clone()))
            .collect();
        let n = self.heads.len().max(rows.rows.iter().map(Vec::len).max().unwrap_or(0));
        self.heads.resize(n, String::new());
        self.ref_cols = (0..n).map(|c| rows.fields.get(c).is_some_and(|f| f.kind == 'R')).collect();
        let refs = self.refs.clone();
        let titles = self.titles.clone();
        // a reference by name: «Номенклатура: Товар 1» (the last part of the table's 1C name)
        let shown = |c: usize, v: &str| -> String {
            match (rows.fields.get(c).map(|f| f.kind), &refs) {
                (Some('R'), Some(m)) => match m.get(v) {
                    Some((t, _, w)) => {
                        let tn = titles.get(*t).map(|s| s.rsplit('.').next().unwrap_or("").to_string()).unwrap_or_default();
                        if w.is_empty() { tn } else { format!("{tn}: {w}") }
                    }
                    None if v.chars().all(|c| c == '0') => String::new(),
                    None => v.to_string(),
                },
                _ => v.to_string(),
            }
        };
        self.cells = rows.rows.iter().map(|r| (0..n).map(|c| shown(c, r.get(c).map(String::as_str).unwrap_or(""))).collect()).collect();
        self.kept = None;
        self.revis();
    }

    /// The columns shown, after the page or the choice of columns changed.
    fn revis(&mut self) {
        let n = self.heads.len();
        self.vis = visible_cols(n, self.selected.and_then(|t| self.hidden.get(&t)));
    }

    fn save_cf(&mut self, ctx: &egui::Context, out: PathBuf, open: bool) {
        let src = self.dump.path.clone();
        self.cf_job = Some((
            open,
            Job::spawn(ctx, tr("конфигурация из выгрузки"), move |_| {
                if let Some(d) = out.parent() {
                    std::fs::create_dir_all(d)?;
                }
                dt::save_cf(&src, false, &out)?;
                Ok(out)
            }),
        ));
    }

    pub fn show(&mut self, ui: &mut egui::Ui, l: &Look, fx: &Fx, toasts: &mut kit::Toasts) {
        let ctx = ui.ctx().clone();
        self.poll(toasts, &ctx);
        let full = ui.available_rect_before_wrap();
        let strip = Rect::from_min_size(full.min, vec2(full.width(), 60.0));
        self.strip(ui, l, fx, strip);
        let body = Rect::from_min_max(pos2(full.left(), strip.bottom() + S3), full.max);
        let side_w = (body.width() * 0.24).clamp(240.0, 340.0);
        let card_w = (body.width() * 0.24).clamp(240.0, 340.0);
        let side = Rect::from_min_size(body.min, vec2(side_w, body.height()));
        let card = Rect::from_min_max(pos2(body.right() - card_w, body.top()), body.max);
        let main = Rect::from_min_max(pos2(side.right() + S3, body.top()), pos2(card.left() - S3, body.bottom()));
        for r in [side, main, card] {
            kit::panel(ui.painter(), fx, r);
        }
        let inner = |ui: &mut egui::Ui, r: Rect| {
            let mut c = ui.new_child(UiBuilder::new().max_rect(r.shrink(S4)).layout(egui::Layout::top_down(egui::Align::Min)));
            c.set_clip_rect(r.shrink(2.0).intersect(ui.clip_rect()));
            c
        };
        let mut u = inner(ui, side);
        self.tables(&mut u, l);
        let mut u = inner(ui, main);
        self.rows_page(&mut u, l, fx);
        let mut u = inner(ui, card);
        self.card(&mut u, l);
        if let Some((tone, title, text)) = self.said.take() {
            toasts.push(&ctx, tone, title, text);
        }
    }

    /// The strip: name, compatibility, path · size · tables · records, and the actions.
    fn strip(&mut self, ui: &mut egui::Ui, l: &Look, fx: &Fx, r: Rect) {
        let ctx = ui.ctx().clone();
        kit::panel(ui.painter(), fx, r);
        let d = self.dump.clone();
        let has_cf = d.folder("Config").is_some_and(|f| !f.files.is_empty());
        let mut u = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(S4, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let name = d.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        u.label(RichText::new(name).font(kit::medium(theme::T_BODY)).color(l.text));
        if let Some(c) = d.compatibility_text() {
            kit::chip(&mut u, &format!("1C {c}"), l.text3);
        }
        let facts = [
            kit::bytes(self.size),
            trf("{} таблиц", &[&kit::num(d.tables.len() as u64)]),
            trf("{} записей", &[&kit::num(d.rows())]),
        ]
        .join(" · ");
        let busy = self.cf_job.is_some();
        // the buttons first (right to left), the facts take what is left
        let right = Rect::from_min_max(pos2(r.left() + r.width() * 0.45, r.top()), r.max - vec2(S4, 0.0));
        let mut b = ui.new_child(UiBuilder::new().max_rect(right).layout(egui::Layout::right_to_left(egui::Align::Center)));
        if !self.tabbed && kit::btn(tr("Закрыть")).show(&mut b).clicked() {
            self.close = true;
        }
        if kit::btn(tr("Сохранить .cf")).icon(icons::DOWNLOAD).enabled(has_cf && !busy).tip(tr("Конфигурация этой выгрузки в файл .cf")).show(&mut b).clicked() {
            let stem = d.path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if let Some(out) = rfd::FileDialog::new().set_file_name(format!("{stem}.cf")).add_filter("cf", &["cf"]).save_file() {
                self.save_cf(&ctx, out, false);
            }
        }
        if kit::btn(tr("Конфигурация в «Чтение базы»")).icon(icons::BOOK_OPEN).enabled(has_cf && !busy).tip(tr("Открыть конфигурацию выгрузки как исходники")).show(&mut b).clicked() {
            let out = crate::unpack_dir(&d.path).with_extension("cf");
            self.save_cf(&ctx, out, true);
        }
        if busy {
            b.spinner();
        }
        let room = (b.min_rect().left() - u.cursor().left() - S3).max(40.0);
        u.allocate_ui_with_layout(vec2(room, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(facts).font(kit::sans(theme::T_SMALL)).color(l.text3)).truncate()).on_hover_text(d.path.display().to_string());
        });
    }

    /// The tables, grouped by kind; only the visible lines are drawn.
    fn tables(&mut self, ui: &mut egui::Ui, l: &Look) {
        let ctx = ui.ctx().clone();
        let w = ui.available_width();
        kit::search(ui, Id::NULL.with("dt-filter"), &mut self.filter, tr("Таблица или объект"), w);
        ui.add_space(S2);
        kit::toggle_row(ui, tr("Пустые таблицы"), None, &mut self.all);
        let odd = self.odd.clone().unwrap_or_default();
        let key = format!("{}|{}|{}|{:?}|{}", self.filter, self.all, self.only_odd, self.folded.iter().collect::<std::collections::BTreeSet<_>>(), self.titles.len() + self.names.is_some() as usize);
        if self.lines.as_ref().is_none_or(|(k, _)| *k != key) {
            let names: Vec<&str> = self.dump.tables.iter().map(|t| t.name.as_str()).collect();
            let rows: Vec<u64> = self.dump.tables.iter().map(|t| t.rows).collect();
            let only = self.only_odd.then_some(odd.as_slice());
            self.lines = Some((key, Arc::new(build_lines(&self.titles, &names, &rows, self.all, &self.filter, only, &self.folded))));
        }
        let lines = self.lines.as_ref().map(|(_, v)| v.clone()).unwrap_or_default();
        // the note of a partly read dump takes the bottom of the column
        let note_h = if odd.is_empty() { 0.0 } else { 92.0 };
        let list_h = (ui.available_height() - note_h - S2).max(LINE_H);
        if lines.is_empty() {
            ui.add_space(S3);
            let t = if self.filter.is_empty() { tr("Нет таблиц с данными") } else { tr("Ничего не найдено — измените отбор") };
            ui.label(RichText::new(t).font(kit::sans(theme::T_SMALL)).color(l.text3));
        }
        let mut pick = None;
        let mut fold = None;
        egui::ScrollArea::vertical().id_salt("dt-tables").max_height(list_h).auto_shrink([false, true]).show_rows(ui, LINE_H, lines.len(), |ui, range| {
            for line in &lines[range] {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_H), Sense::click());
                let p = ui.painter();
                match line {
                    Line::Group { key, label, tables, open } => {
                        if resp.hovered() {
                            p.rect_filled(r, 6.0, theme::alpha(l.text, 0.05));
                        }
                        let g = if *open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
                        kit::icon(p, pos2(r.left() + 10.0, r.center().y), g, 13.0, l.text3);
                        kit::line(p, r.left() + 24.0, r.center().y, label, kit::medium(theme::T_SMALL), l.text, r.width() - 80.0);
                        kit::line_right(p, r.right() - 6.0, r.center().y, &kit::num(*tables as u64), kit::sans(theme::T_META), l.text3);
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            fold = Some(key.clone());
                        }
                    }
                    Line::Table { index, title, rows } => {
                        let on = self.selected == Some(*index);
                        if on {
                            p.rect_filled(r, 6.0, l.selected());
                        } else if resp.hovered() {
                            p.rect_filled(r, 6.0, theme::alpha(l.text, 0.05));
                        }
                        let bad = odd.contains(index);
                        let nw = kit::line_right(p, r.right() - 6.0, r.center().y, &kit::num(*rows), kit::sans(theme::T_META), l.text3);
                        let x = r.left() + 24.0;
                        if bad {
                            kit::icon(p, pos2(r.left() + 12.0, r.center().y), icons::TRIANGLE_ALERT, 12.0, l.warn);
                        }
                        kit::line(p, x, r.center().y, title, kit::sans(theme::T_SMALL), if on { l.accent } else { l.text2 }, r.width() - 36.0 - nw);
                        let tip = format!("{}\n{}", self.titles[*index], self.dump.tables[*index].name);
                        if kit::tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), &tip).clicked() {
                            pick = Some(*index);
                        }
                    }
                }
            }
        });
        if let Some(k) = fold {
            if !self.folded.remove(&k) {
                self.folded.insert(k);
            }
        }
        if let Some(i) = pick {
            // a table chosen by hand starts a new way: nothing to go back to
            self.trail.clear();
            self.select(&ctx, i, 0);
        }
        if !odd.is_empty() {
            // partly read: what was not read by its fields, the rest is shown
            let top = ui.max_rect().bottom() - note_h;
            let r = Rect::from_min_max(pos2(ui.max_rect().left(), top), ui.max_rect().max);
            let p = ui.painter();
            p.rect_filled(r, 8.0, theme::alpha(l.warn, 0.10));
            kit::icon(p, pos2(r.left() + 16.0, r.top() + 18.0), icons::TRIANGLE_ALERT, 14.0, l.warn);
            kit::line(p, r.left() + 32.0, r.top() + 18.0, &trf("Таблиц прочитано не полностью: {}", &[&odd.len()]), kit::medium(theme::T_SMALL), l.text, r.width() - 40.0);
            let shown = self.dump.tables.iter().filter(|t| t.rows > 0).count().saturating_sub(odd.len());
            kit::line(p, r.left() + 32.0, r.top() + 38.0, tr("строки не по описанию полей — показаны как есть"), kit::sans(theme::T_META), l.text3, r.width() - 40.0);
            kit::line(p, r.left() + 32.0, r.top() + 54.0, &trf("остальные показаны: {}", &[&kit::num(shown as u64)]), kit::sans(theme::T_META), l.text3, r.width() - 40.0);
            let mut b = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left() + 28.0, r.bottom() - 30.0), r.max)).layout(egui::Layout::left_to_right(egui::Align::Center)));
            let label = if self.only_odd { tr("Показать все") } else { tr("Показать") };
            if kit::btn(label).small().ghost().show(&mut b).clicked() {
                self.only_odd = !self.only_odd;
            }
        }
    }

    /// The rows of the chosen table: title, filter, the table (visible rows only), pages.
    fn rows_page(&mut self, ui: &mut egui::Ui, l: &Look, fx: &Fx) {
        let ctx = ui.ctx().clone();
        let col = ui.max_rect();
        let d = self.dump.clone();
        let Some(i) = self.selected else {
            let r = ui.max_rect();
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, tr("Выберите таблицу слева"), kit::sans(theme::T_SMALL), l.text3);
            return;
        };
        let t = &d.tables[i];
        let pages = (t.rows as usize).div_ceil(PAGE).max(1);
        // title and CSV
        let mut csv = false;
        let n_cols = self.heads.len();
        let some_hidden = self.vis.len() < n_cols;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.add(egui::Label::new(RichText::new(&self.titles[i]).font(kit::medium(theme::T_BODY)).color(l.text)).truncate());
                ui.label(RichText::new(trf("{} записей · таблица {}", &[&kit::num(t.rows), &self.raw_table(i)])).font(kit::sans(theme::T_META)).color(l.text3));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::btn("CSV").icon(icons::DOWNLOAD).small().enabled(!self.cells.is_empty()).tip(tr("Строки этой страницы в CSV (с учётом отбора)")).show(ui).clicked() {
                    csv = true;
                }
                let label = if some_hidden { trf("Колонки {}/{}", &[&self.vis.len(), &n_cols]) } else { tr("Колонки").to_string() };
                let r = kit::btn(&label).icon(icons::COLUMNS_3).small().on(some_hidden).enabled(n_cols > 0).tip(tr("Какие поля показывать в таблице")).show(ui);
                if r.clicked() {
                    self.cols_open = !self.cols_open;
                }
                self.cols_anchor = r.rect;
            });
        });
        self.columns(&ctx, fx, i);
        ui.add_space(S2);
        let w = ui.available_width();
        kit::search(ui, Id::NULL.with("dt-rows-filter"), &mut self.row_filter, tr("Отбор по любому полю"), w);
        ui.add_space(S2);
        let Some(rows) = &self.rows else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(tr("Читаются строки…")).font(kit::sans(theme::T_SMALL)).color(l.text3));
            });
            return;
        };
        let odd = rows.odd;
        if self.kept.as_ref().is_none_or(|(k, _)| *k != self.row_filter) {
            self.kept = Some((self.row_filter.clone(), filter_rows(&self.cells, &self.row_filter)));
        }
        let kept = self.kept.as_ref().map(|(_, v)| v.clone()).unwrap_or_default();
        if csv {
            let stem = format!("{}-{}", t.name, self.page + 1);
            if let Some(out) = rfd::FileDialog::new().set_file_name(format!("{stem}.csv")).add_filter("CSV", &["csv"]).save_file() {
                self.said = Some(match std::fs::write(&out, to_csv(&self.heads, &self.cells, &kept, &self.vis)) {
                    Ok(()) => (kit::Tone::Ok, tr("Строки сохранены в CSV"), out.display().to_string()),
                    Err(e) => (kit::Tone::Bad, tr("CSV не сохранён"), format!("{}\n{e}", out.display())),
                });
            }
        }
        let foot_h = 40.0;
        let table_h = (ui.available_height() - foot_h).max(60.0);
        if self.cells.is_empty() {
            ui.label(RichText::new(tr("Таблица пуста")).font(kit::sans(theme::T_SMALL)).color(l.text3));
        } else if kept.is_empty() {
            ui.label(RichText::new(trf("На этой странице нет строк с «{}»", &[&self.row_filter])).font(kit::sans(theme::T_SMALL)).color(l.text3));
        } else {
            let vis = self.vis.clone();
            let mut clicked = None;
            ui.allocate_ui(vec2(ui.available_width(), table_h), |ui| {
                // many fields: the table scrolls sideways inside its column
                egui::ScrollArea::horizontal().id_salt(("dt-rows-x", i)).auto_shrink([false, true]).show(ui, |ui| {
                let mut tb = egui_extras::TableBuilder::new(ui).id_salt(("dt-rows", i, self.page, &vis)).striped(false).sense(Sense::click()).max_scroll_height(table_h - 28.0).auto_shrink([false, false]);
                for _ in 0..vis.len() {
                    tb = tb.column(egui_extras::Column::initial(140.0).at_least(40.0).resizable(true).clip(true));
                }
                tb.header(26.0, |mut h| {
                    for head in vis.iter().map(|c| &self.heads[*c]) {
                        h.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(head).font(kit::medium(theme::T_META)).color(l.text3)).truncate());
                        });
                    }
                })
                .body(|body| {
                    body.rows(28.0, kept.len(), |mut row| {
                        let ri = kept[row.index()];
                        row.set_selected(self.record == Some(ri));
                        let r = &self.cells[ri];
                        for &c in &vis {
                            row.col(|ui| {
                                let v = r.get(c).map(String::as_str).unwrap_or("");
                                ui.add(egui::Label::new(RichText::new(v).font(kit::sans(theme::T_SMALL)).color(l.text)).truncate().selectable(false));
                            });
                        }
                        if row.response().clicked() {
                            clicked = Some(ri);
                        }
                    });
                });
                });
            });
            if let Some(ri) = clicked {
                self.record = Some(ri);
            }
        }
        // the foot: what is shown and the pages
        let foot = Rect::from_min_max(pos2(col.left(), col.bottom() - foot_h + 6.0), col.max);
        ui.painter().hline(foot.x_range(), foot.top() - 4.0, egui::Stroke::new(1.0, l.line));
        let from = self.page * PAGE + 1;
        let to = (self.page * PAGE + rows.rows.len()).max(from.saturating_sub(1));
        let mut note = trf("Показаны {}–{} из {}", &[&kit::num(from as u64), &kit::num(to as u64), &kit::num(t.rows)]);
        if odd > 0 {
            note += &format!(" · {}", trf("не по описанию полей: {}", &[&odd]));
        }
        kit::line(ui.painter(), foot.left(), foot.center().y, &note, kit::sans(theme::T_META), l.text3, foot.width() * 0.5);
        let mut go = None;
        let mut f = ui.new_child(UiBuilder::new().max_rect(foot).layout(egui::Layout::right_to_left(egui::Align::Center)));
        {
            let f = &mut f;
            if kit::icon_btn(icons::CHEVRON_RIGHT, tr("Следующая страница")).small().enabled(self.page + 1 < pages).show(f).clicked() {
                go = Some(self.page + 1);
            }
            for p in page_buttons(self.page, pages).into_iter().rev() {
                match p {
                    Some(p) => {
                        if kit::btn(&(p + 1).to_string()).small().on(p == self.page).ghost().show(f).clicked() && p != self.page {
                            go = Some(p);
                        }
                    }
                    None => {
                        f.label(RichText::new("…").color(l.text3));
                    }
                }
            }
            if kit::icon_btn(icons::CHEVRON_LEFT, tr("Предыдущая страница")).small().enabled(self.page > 0).show(f).clicked() {
                go = Some(self.page - 1);
            }
        }
        if let Some(p) = go {
            self.select(&ctx, i, p);
        }
    }

    /// The choice of columns under «Колонки»: «Все» shows every column, a line shows or hides one.
    fn columns(&mut self, ctx: &egui::Context, fx: &Fx, table: usize) {
        let mut open = self.cols_open;
        let mut changed = false;
        let heads = &self.heads;
        let hidden = self.hidden.entry(table).or_default();
        kit::popover(ctx, fx, Id::NULL.with(("dt-cols", table)), &mut open, self.cols_anchor, true, 280.0, |ui| {
            if kit::menu_item(ui, Some(icons::EYE), tr("Все"), None).clicked() && !hidden.is_empty() {
                hidden.clear();
                changed = true;
            }
            ui.separator();
            egui::ScrollArea::vertical().id_salt("dt-cols-list").max_height(360.0).show(ui, |ui| {
                for (c, h) in heads.iter().enumerate() {
                    let label = if h.is_empty() { trf("Поле {}", &[&(c + 1)]) } else { h.clone() };
                    if kit::menu_item(ui, None, &label, Some(!hidden.contains(&c))).clicked() {
                        toggle_col(hidden, heads.len(), c);
                        changed = true;
                    }
                }
            });
            false
        });
        self.cols_open = open;
        if changed {
            self.revis();
        }
    }

    /// The card of the chosen record: every field with its 1C caption; references by the name of their record
    /// (a click opens that record, the arrow comes back); then the tabular sections of the record.
    fn card(&mut self, ui: &mut egui::Ui, l: &Look) {
        let ctx = ui.ctx().clone();
        let mut back = false;
        ui.horizontal(|ui| {
            if !self.trail.is_empty() && kit::icon_btn(icons::ARROW_LEFT, tr("Назад к записи, откуда пришли")).small().show(ui).clicked() {
                back = true;
            }
            ui.label(RichText::new(tr("Карточка записи")).font(kit::sans(theme::T_META)).color(l.text3));
        });
        if back {
            if let Some(s) = self.trail.back() {
                self.open_spot(&ctx, s);
            }
            return;
        }
        let Some(ri) = self.record.filter(|r| *r < self.cells.len()) else {
            ui.add_space(S2);
            let t = if self.want_record.is_some() { tr("Открывается запись…") } else { tr("Щёлкните строку таблицы — здесь будут все её поля.") };
            ui.add(egui::Label::new(RichText::new(t).font(kit::sans(theme::T_SMALL)).color(l.text3)).wrap());
            return;
        };
        let Some(table) = self.selected else { return };
        self.want_kids(&ctx, table);
        self.build_card(table, ri);
        let r = &self.cells[ri];
        // the title: the description, else the code, else the number of the row
        let pick = |want: &[&str]| self.heads.iter().position(|h| want.contains(&h.as_str())).and_then(|c| r.get(c)).filter(|v| !v.is_empty());
        let title = pick(&["Наименование", "Description", "_Description"])
            .or_else(|| pick(&["Код", "Code", "_Code", "Номер", "Number", "_Number"]))
            .cloned()
            .unwrap_or_else(|| trf("Строка {}", &[&(self.page * PAGE + ri + 1)]));
        ui.add(egui::Label::new(RichText::new(title).font(kit::medium(theme::T_BODY)).color(l.text)).truncate());
        ui.add_space(S2);
        let key_w = (ui.available_width() * 0.42).max(80.0);
        let links = self.links.as_ref().map(|(_, v)| v.as_slice()).unwrap_or_default();
        let sections = self.sections.as_ref().map(|(_, v)| v.clone());
        let reading = matches!(self.kids.get(&table), Some(Kids::Reading(_)));
        let failed = match self.kids.get(&table) {
            Some(Kids::Failed(e)) => Some(e.as_str()),
            _ => None,
        };
        let mut go = None;
        egui::ScrollArea::vertical().id_salt("dt-card").max_height(ui.available_height() - 44.0).auto_shrink([false, true]).show(ui, |ui| {
            for (c, h) in self.heads.iter().enumerate() {
                let v = r.get(c).map(String::as_str).unwrap_or("");
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(key_w, 20.0), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                        ui.set_width(key_w);
                        ui.add(egui::Label::new(RichText::new(h).font(kit::sans(theme::T_SMALL)).color(l.text3)).truncate());
                    });
                    let color = if self.ref_cols.get(c).copied().unwrap_or(false) { l.accent } else { l.text };
                    let shown = if v.is_empty() { "—" } else { v };
                    match links.get(c).copied().flatten() {
                        Some(to) if !v.is_empty() => {
                            let resp = ui.add(egui::Label::new(RichText::new(shown).font(kit::sans(theme::T_SMALL)).color(color).underline()).wrap().sense(Sense::click()));
                            if kit::tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), tr("Открыть эту запись")).clicked() {
                                go = Some(to);
                            }
                        }
                        _ => {
                            ui.add(egui::Label::new(RichText::new(shown).font(kit::sans(theme::T_SMALL)).color(color)).wrap());
                        }
                    }
                });
                ui.add_space(2.0);
            }
            // the tabular sections of the record
            if reading {
                ui.add_space(S2);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(tr("Читаются табличные части…")).font(kit::sans(theme::T_META)).color(l.text3));
                });
            } else if let Some(e) = failed {
                ui.add_space(S2);
                ui.add(egui::Label::new(RichText::new(trf("Табличные части не прочитаны: {}", &[&e])).font(kit::sans(theme::T_META)).color(l.bad)).wrap());
            }
            for sec in sections.iter().flat_map(|v| v.iter()) {
                ui.add_space(S2);
                ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), egui::Stroke::new(1.0, l.line));
                ui.add_space(S2);
                ui.add(egui::Label::new(RichText::new(trf("Табличная часть «{}» · {}", &[&sec.title, &sec.count])).font(kit::sans(theme::T_META)).color(l.text3)).truncate());
                if sec.count == 0 {
                    ui.label(RichText::new(tr("нет строк")).font(kit::sans(theme::T_SMALL)).color(l.text3));
                }
                for (line, tip) in &sec.lines {
                    let resp = ui.add(egui::Label::new(RichText::new(line).font(kit::sans(theme::T_SMALL)).color(l.text)).truncate());
                    kit::tip(resp, tip);
                }
                if sec.count > sec.lines.len() {
                    ui.label(RichText::new(trf("и ещё {}", &[&(sec.count - sec.lines.len())])).font(kit::sans(theme::T_META)).color(l.text3));
                }
            }
        });
        let foot = Rect::from_min_max(pos2(ui.max_rect().left(), ui.max_rect().bottom() - 36.0), ui.max_rect().max);
        let mut f = ui.new_child(UiBuilder::new().max_rect(foot).layout(egui::Layout::top_down(egui::Align::Min)));
        f.add(egui::Label::new(RichText::new(tr("Ссылки показаны именем записи; щелчок — открыть её карточку.")).font(kit::sans(theme::T_META)).color(l.text3)).wrap());
        if let Some(to) = go {
            self.follow(&ctx, to);
        }
    }

    /// What the card shows besides the cells, once per record and per arrival of references, names and
    /// tabular sections: where each reference leads, and the rows of the record's tabular sections.
    fn build_card(&mut self, table: usize, ri: usize) {
        let Some(rows) = &self.rows else { return };
        let has_refs = self.refs.is_some();
        let lk = (table, self.page, ri, has_refs);
        if self.links.as_ref().is_none_or(|(k, _)| *k != lk) {
            let raw = rows.rows.get(ri);
            let v: Vec<Option<Spot>> = (0..self.heads.len())
                .map(|c| {
                    let is_ref = rows.fields.get(c).is_some_and(|f| f.kind == 'R' && f.name != "ID");
                    let val = raw.and_then(|r| r.get(c))?;
                    if !is_ref {
                        return None;
                    }
                    self.refs.as_ref().and_then(|m| ref_spot(m, val))
                })
                .collect();
            self.links = Some((lk, v));
        }
        let kids = match self.kids.get(&table) {
            Some(Kids::Ready(k)) => Some(k.clone()),
            _ => None,
        };
        let sk = (table, self.page, ri, kids.is_some(), self.names.is_some() && has_refs);
        if self.sections.as_ref().is_some_and(|(k, _)| *k == sk) {
            return;
        }
        let mut out = Vec::new();
        let id = rows.fields.iter().position(|f| f.name == "ID" && f.kind == 'R').and_then(|c| rows.rows.get(ri)?.get(c));
        if let (Some(kids), Some(id)) = (&kids, id) {
            for (sub, index) in kids.iter() {
                let t = &self.dump.tables[*sub];
                let title = self.titles.get(*sub).map(|s| s.rsplit('.').next().unwrap_or("").to_string()).unwrap_or_else(|| t.name.clone());
                let found = index.get(id).map(Vec::as_slice).unwrap_or_default();
                let from = body_start(&t.fields);
                let cap = |f: &dt::Field| self.names.as_ref().and_then(|n| n.field_caption(&dt::raw_field(f))).unwrap_or_else(|| f.name.clone());
                let shown = |f: &dt::Field, v: &str| -> String {
                    match (f.kind, &self.refs) {
                        ('R', Some(m)) => match m.get(v) {
                            Some((_, _, w)) => w.clone(),
                            None if v.chars().all(|c| c == '0') => String::new(),
                            None => v.to_string(),
                        },
                        _ => v.to_string(),
                    }
                };
                let lines = found
                    .iter()
                    .take(SECTION_ROWS)
                    .map(|r| {
                        let vals: Vec<(String, String)> = t.fields.iter().enumerate().skip(from).map(|(c, f)| (cap(f), shown(f, r.get(c).map(String::as_str).unwrap_or("")))).collect();
                        let line = vals.iter().map(|(_, v)| v.as_str()).filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" · ");
                        let tip = vals.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n");
                        (line, tip)
                    })
                    .collect();
                out.push(Section { title, count: found.len(), lines });
            }
        }
        self.sections = Some((sk, Arc::new(out)));
    }
}

/// The page buttons: the first, the last, the current and its neighbours; None is a gap «…».
pub fn page_buttons(page: usize, pages: usize) -> Vec<Option<usize>> {
    if pages <= 7 {
        return (0..pages).map(Some).collect();
    }
    let mut v = vec![Some(0)];
    let from = page.saturating_sub(1).max(1);
    let to = (page + 1).min(pages - 2);
    if from > 1 {
        v.push(None);
    }
    for p in from..=to {
        v.push(Some(p));
    }
    if to < pages - 2 {
        v.push(None);
    }
    v.push(Some(pages - 1));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_tables_by_kind() {
        let titles: Vec<String> = ["Справочник.Товары", "Справочник.Склады", "Документ.Заказ", "Config", "Справочник.Товары.Штрихкоды"].map(String::from).to_vec();
        let names = ["Reference1", "Reference2", "Document3", "Config", "Reference1_VT4"];
        let rows = [10, 0, 5, 3, 2];
        let none = HashSet::new();
        let v = build_lines(&titles, &names, &rows, false, "", None, &none);
        let groups: Vec<&str> = v.iter().filter_map(|l| if let Line::Group { key, .. } = l { Some(key.as_str()) } else { None }).collect();
        assert_eq!(groups, ["Справочник", "Документ", ""], "1C order, service tables last");
        // empty tables are left out unless asked for
        assert!(!v.iter().any(|l| matches!(l, Line::Table { index: 1, .. })));
        assert!(matches!(&v[1], Line::Table { index: 0, title, .. } if title == "Товары"));
        let all = build_lines(&titles, &names, &rows, true, "", None, &none);
        assert!(all.iter().any(|l| matches!(l, Line::Table { index: 1, .. })));
        // a folded group keeps its line only
        let folded: HashSet<String> = ["Справочник".to_string()].into();
        let f = build_lines(&titles, &names, &rows, false, "", None, &folded);
        assert!(matches!(&f[0], Line::Group { open: false, tables: 2, .. }));
        assert!(matches!(&f[1], Line::Group { .. }));
        // the filter finds by 1C title and storage name, and opens folded groups
        let s = build_lines(&titles, &names, &rows, false, "document3", None, &folded);
        assert_eq!(s.len(), 2);
        // only the partly read tables
        let o = build_lines(&titles, &names, &rows, false, "", Some(&[3]), &none);
        assert_eq!(o.len(), 2);
    }

    #[test]
    fn filters_rows_and_writes_csv() {
        let cells = vec![vec!["00-1".to_string(), "Товар \"А\"".to_string()], vec!["00-2".into(), "Услуга".into()]];
        assert_eq!(filter_rows(&cells, ""), [0, 1]);
        assert_eq!(filter_rows(&cells, "  услуга "), [1]);
        let heads = ["Код".to_string(), "Наименование".to_string()];
        let csv = to_csv(&heads, &cells, &[0], &[0, 1]);
        assert_eq!(csv, "\u{feff}\"Код\";\"Наименование\"\n\"00-1\";\"Товар \"\"А\"\"\"\n");
        // hidden columns are not written
        assert_eq!(to_csv(&heads, &cells, &[1], &[1]), "\u{feff}\"Наименование\"\n\"Услуга\"\n");
    }

    #[test]
    fn page_buttons_keep_ends_and_neighbours() {
        assert_eq!(page_buttons(0, 3), [Some(0), Some(1), Some(2)]);
        assert_eq!(page_buttons(0, 241), [Some(0), Some(1), None, Some(240)]);
        assert_eq!(page_buttons(100, 241), [Some(0), None, Some(99), Some(100), Some(101), None, Some(240)]);
        assert_eq!(page_buttons(240, 241), [Some(0), None, Some(239), Some(240)]);
    }

    #[test]
    fn column_choice_keeps_one_and_resets() {
        let mut h = HashSet::new();
        assert_eq!(visible_cols(3, None), [0, 1, 2]);
        toggle_col(&mut h, 3, 1);
        assert_eq!(visible_cols(3, Some(&h)), [0, 2]);
        toggle_col(&mut h, 3, 0);
        assert_eq!(visible_cols(3, Some(&h)), [2]);
        // the last shown column stays
        toggle_col(&mut h, 3, 2);
        assert_eq!(visible_cols(3, Some(&h)), [2]);
        // a hidden column comes back; a column past the end is not hidden
        toggle_col(&mut h, 3, 0);
        toggle_col(&mut h, 3, 7);
        assert_eq!(visible_cols(3, Some(&h)), [0, 2]);
        // «Все»
        h.clear();
        assert_eq!(visible_cols(3, Some(&h)), [0, 1, 2]);
    }

    #[test]
    fn references_lead_to_records_and_back() {
        let mut refs = dt::Refs::new();
        refs.insert("ab".repeat(16), (4, 431, "Склад 1".into()));
        let to = ref_spot(&refs, &"ab".repeat(16)).unwrap();
        assert_eq!(to, Spot { table: 4, row: 431 });
        assert_eq!((to.page(), to.within()), (2, 31));
        assert!(ref_spot(&refs, &"0".repeat(32)).is_none());
        let mut t = Trail::default();
        let a = Spot { table: 1, row: 5 };
        let b = Spot { table: 4, row: 431 };
        t.push(a);
        t.push(a);
        t.push(b);
        assert_eq!(t.back(), Some(b));
        assert_eq!(t.back(), Some(a));
        assert!(t.back().is_none() && t.is_empty());
        for row in 0..150 {
            t.push(Spot { table: 0, row });
        }
        assert_eq!(t.spots.len(), Trail::MAX);
        assert_eq!(t.back(), Some(Spot { table: 0, row: 149 }));
    }

    #[test]
    fn section_rows_start_after_the_owner_fields() {
        let f = |n: &str| dt::Field { name: n.into(), kind: 'S', len: 0, prec: 0, nullable: false, types: Vec::new(), with_table: false };
        assert_eq!(body_start(&[f("Reference1_ID"), f("Fld9"), f("KeyField"), f("LineNo"), f("Fld10")]), 3);
        assert_eq!(body_start(&[f("Reference1_ID"), f("Fld10")]), 1);
        assert_eq!(body_start(&[]), 0);
    }
}
