//! «Файлы» (ST-39, the approved mockup `reports/1Studio/st39/mockup.html`): 1C files without the platform, read-only —
//! an infobase dump (.dt), an event log (.lgf/.lgp/.lgd, the 1Cv8Log folder), a spreadsheet document (.mxl).
//! The start page: a drop zone, the recent files (kept in the settings), what opens. Every opened file is a tab;
//! inside a tab the page of its kind from `onec_reader_ui` (dt, log, mxl). The kind is told by the content
//! (`onec_reader_ui::filekind`). Files are read on other threads; a file that fails is named in a notification with
//! the reason and marked in the recent list. The Reader hands these files over to this section.

use crate::app::Studio;
use crate::config::{self, RecentFile, Section};
use crate::widgets::{self, id};
use eframe::egui::{self, Rect, RichText, Sense, UiBuilder, pos2, vec2};
use onec_reader_ui::dtview::DtView;
use onec_reader_ui::filekind::{self, FileKind};
use onec_reader_ui::i18n::{tr, trf};
use onec_reader_ui::jobs::Job;
use onec_reader_ui::logview::LogView;
use onec_reader_ui::mxlview::MxlView;
use onec_reader_ui::theme::{self, GAP, Look, S2, S3, S4, T_BODY, T_META, T_SMALL, TOP};
use onec_reader_ui::{icons, kit};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What a file gave when it was read.
pub enum Loaded {
    Dt(onec_1cd::dt::Dump),
    Log(Vec<onec_1cd::eventlog::Event>),
    Mxl(onec_convert::sheet::Sheet),
}

pub enum State {
    Loading(Job<Loaded>),
    Dt(Box<DtView>),
    Log(Box<LogView>),
    Mxl(Box<MxlView>),
}

pub struct Tab {
    pub path: PathBuf,
    pub kind: FileKind,
    pub state: State,
}

impl Tab {
    pub fn name(&self) -> String {
        file_name(&self.path)
    }

    pub fn loading(&self) -> bool {
        matches!(self.state, State::Loading(_))
    }
}

/// What a recent file looks like on disk, asked once per change of the list.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub exists: bool,
    pub size: u64,
}

/// What happened to the files while polling.
#[derive(Debug, PartialEq)]
pub enum Event {
    Opened(PathBuf),
    Failed(PathBuf, String),
}

#[derive(Default)]
pub struct Files {
    pub tabs: Vec<Tab>,
    /// The tab shown; None: the start page («Недавние»).
    pub active: Option<usize>,
    pub query: String,
    seen: Option<(Vec<RecentFile>, Arc<Vec<Seen>>)>,
}

pub fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

/// Reads `path` as `kind` (on another thread).
fn read(kind: FileKind, path: &Path) -> anyhow::Result<Loaded> {
    Ok(match kind {
        FileKind::Dt => Loaded::Dt(onec_1cd::dt::open(path)?),
        FileKind::Log => Loaded::Log(onec_1cd::eventlog::read(path)?),
        FileKind::Mxl => Loaded::Mxl(onec_convert::sheet::from_file(path)?),
    })
}

impl Files {
    /// Opens `path` in a tab (or shows its tab, when it is open already). Err: not a file of this section.
    pub fn open(&mut self, ctx: &egui::Context, path: PathBuf) -> Result<FileKind, String> {
        if let Some(i) = self.tabs.iter().position(|t| t.path == path) {
            self.active = Some(i);
            return Ok(self.tabs[i].kind);
        }
        let kind = filekind::sniff(&path).ok_or_else(|| tr("Это не выгрузка .dt, не журнал регистрации и не табличный документ .mxl").to_string())?;
        let p = path.clone();
        let title = match kind {
            FileKind::Dt => tr("чтение выгрузки .dt"),
            FileKind::Log => tr("чтение журнала регистрации"),
            FileKind::Mxl => tr("чтение табличного документа"),
        };
        let job = Job::spawn(ctx, title, move |_| read(kind, &p));
        self.tabs.push(Tab { path, kind, state: State::Loading(job) });
        self.active = Some(self.tabs.len() - 1);
        Ok(kind)
    }

    /// Closes the tab `i` (its reading stops); the neighbour on the left is shown, else the start page.
    pub fn close(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        self.tabs.remove(i);
        self.active = match self.active {
            Some(a) if a == i => {
                if self.tabs.is_empty() {
                    None
                } else {
                    Some(i.saturating_sub(1).min(self.tabs.len() - 1))
                }
            }
            Some(a) if a > i => Some(a - 1),
            a => a,
        };
    }

    pub fn busy(&self) -> bool {
        self.tabs.iter().any(|t| match &t.state {
            State::Loading(_) => true,
            State::Dt(d) => d.busy(),
            _ => false,
        })
    }

    /// Takes the results of reading; a file that failed loses its tab.
    pub fn poll(&mut self, ctx: &egui::Context) -> Vec<Event> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.tabs.len() {
            let t = &mut self.tabs[i];
            let r = match &mut t.state {
                State::Loading(j) => j.poll(),
                _ => None,
            };
            match r {
                Some(Ok(l)) => {
                    t.state = match l {
                        Loaded::Dt(d) => {
                            let mut v = DtView::new(ctx, d);
                            v.tabbed = true;
                            State::Dt(Box::new(v))
                        }
                        Loaded::Log(ev) => State::Log(Box::new(LogView::new(t.path.clone(), ev))),
                        Loaded::Mxl(s) => State::Mxl(Box::new(MxlView::new(t.path.clone(), s))),
                    };
                    out.push(Event::Opened(t.path.clone()));
                }
                Some(Err(e)) => {
                    out.push(Event::Failed(t.path.clone(), format!("{e:#}")));
                    self.close(i);
                    continue;
                }
                None => {}
            }
            i += 1;
        }
        out
    }

    /// The recent files on disk (exists, size), asked once per change of the list.
    pub fn seen(&mut self, list: &[RecentFile]) -> Arc<Vec<Seen>> {
        if self.seen.as_ref().is_none_or(|(l, _)| l.as_slice() != list) {
            let v = list
                .iter()
                .map(|r| {
                    let p = Path::new(&r.path);
                    let size = if p.is_dir() {
                        std::fs::read_dir(p).map(|d| d.flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()).unwrap_or(0)
                    } else {
                        std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
                    };
                    Seen { exists: p.exists(), size }
                })
                .collect();
            self.seen = Some((list.to_vec(), Arc::new(v)));
        }
        self.seen.as_ref().map(|(_, v)| v.clone()).unwrap_or_default()
    }
}

/// Seconds since 1970.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// When a file was opened, for people: «только что», «5 мин назад», «вчера», then the date.
pub fn ago(now: u64, t: u64) -> String {
    let d = now.saturating_sub(t);
    match d {
        0..60 => tr("только что").to_string(),
        60..3600 => trf("{} мин назад", &[&(d / 60)]),
        3600..86_400 => trf("{} ч назад", &[&(d / 3600)]),
        86_400..172_800 => tr("вчера").to_string(),
        172_800..604_800 => trf("{} дн. назад", &[&(d / 86_400)]),
        _ => {
            // days since 1970 → the civil date (UTC)
            let z = (t / 86_400) as i64 + 719_468;
            let era = z.div_euclid(146_097);
            let doe = z - era * 146_097;
            let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
            let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let day = doy - (153 * mp + 2) / 5 + 1;
            let month = if mp < 10 { mp + 3 } else { mp - 9 };
            let year = yoe + era * 400 + i64::from(month <= 2);
            format!("{day:02}.{month:02}.{year}")
        }
    }
}

/// The recent files that match `q` (name or path, any case).
pub fn matching(list: &[RecentFile], q: &str) -> Vec<usize> {
    let q = q.trim().to_lowercase();
    (0..list.len()).filter(|&i| q.is_empty() || list[i].path.to_lowercase().contains(&q)).collect()
}

impl Studio {
    /// Opens a .dt, event log or .mxl in «Файлы» and shows that section; the file goes first in the recent list.
    pub fn open_file(&mut self, ctx: &egui::Context, path: PathBuf) {
        match self.files.open(ctx, path.clone()) {
            Ok(kind) => {
                config::push_recent(&mut self.cfg.recent_files, &path, kind.id(), now());
                self.cfg.section = Section::Files;
            }
            Err(e) => self.toast_bad(ctx, &trf("Не удалось открыть {}", &[&file_name(&path)]), e),
        }
    }

    pub fn poll_files(&mut self, ctx: &egui::Context) {
        // the Reader hands over the files of this section
        if let Some(p) = self.reader.handoff.take() {
            self.open_file(ctx, p);
        }
        for e in self.files.poll(ctx) {
            match e {
                Event::Opened(p) => config::mark_recent(&mut self.cfg.recent_files, &p, false),
                Event::Failed(p, why) => {
                    config::mark_recent(&mut self.cfg.recent_files, &p, true);
                    let text = format!("{why}\n{}", tr("Проверьте, что файл целый (не обрезан при копировании) и это файл 1С, или откройте другой."));
                    self.toast_bad(ctx, &trf("Не удалось открыть {}", &[&file_name(&p)]), text);
                }
            }
        }
        // the configuration of a dump opens as sources in «Чтение базы»
        let cf = self.files.tabs.iter_mut().find_map(|t| match &mut t.state {
            State::Dt(d) => d.open_cf.take(),
            _ => None,
        });
        if let Some(cf) = cf {
            self.reader.open(ctx, cf);
            self.cfg.section = Section::Reader;
        }
    }

    fn pick_file(&mut self, ctx: &egui::Context) {
        let d = rfd::FileDialog::new()
            .add_filter(tr("Файлы 1С"), &["dt", "lgf", "lgp", "lgd", "mxl"])
            .add_filter(tr("Выгрузка базы"), &["dt"])
            .add_filter(tr("Журнал регистрации"), &["lgf", "lgp", "lgd"])
            .add_filter(tr("Табличный документ"), &["mxl"]);
        if let Some(p) = d.pick_file() {
            self.open_file(ctx, p);
        }
    }

    fn pick_log_folder(&mut self, ctx: &egui::Context) {
        if let Some(p) = rfd::FileDialog::new().pick_folder() {
            self.open_file(ctx, p);
        }
    }

    pub fn show_files(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let l = self.reader.look.clone();
        // dropped files and Ctrl+O
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        for p in dropped {
            self.open_file(&ctx, p);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O))) {
            self.pick_file(&ctx);
        }
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), TOP));
        let active = self.files.active.filter(|a| *a < self.files.tabs.len());
        let about = match active {
            Some(a) => format!("{} · {}", self.files.tabs[a].path.display(), tr("только чтение")),
            None => Section::Files.about().to_string(),
        };
        let title = match active {
            Some(a) => format!("{}  ›  {}", Section::Files.label(), self.files.tabs[a].name()),
            None => Section::Files.label().to_string(),
        };
        let mut right = widgets::header(ui, head, &title, &about, &l);
        let mut pick = false;
        let mut pick_dir = false;
        if kit::btn(tr("Открыть файл…")).icon(icons::FILE).solid().tip("Ctrl+O").show(&mut right).clicked() {
            pick = true;
        }
        if active.is_none() && kit::btn(tr("Папка журнала…")).icon(icons::FOLDER_OPEN).show(&mut right).clicked() {
            pick_dir = true;
        }
        let mut top = head.bottom();
        if !self.files.tabs.is_empty() {
            let strip = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), 40.0));
            self.file_tabs(ui, strip, &l);
            top = strip.bottom() + S2;
        }
        let body = Rect::from_min_max(pos2(rect.left(), top), rect.max - vec2(0.0, GAP));
        match self.files.active.filter(|a| *a < self.files.tabs.len()) {
            None => self.files_start(ui, body, &l, &mut pick, &mut pick_dir),
            Some(a) => self.file_page(ui, body, a, &l),
        }
        if pick {
            self.pick_file(&ctx);
        }
        if pick_dir {
            self.pick_log_folder(&ctx);
        }
    }

    /// «Недавние» and a tab per open file, with «×».
    fn file_tabs(&mut self, ui: &mut egui::Ui, strip: Rect, l: &Look) {
        let mut x = strip.left();
        let mut close = None;
        let mut show = None;
        let n = self.files.tabs.len();
        for i in 0..=n {
            let (glyph, name, on, loading) = if i == 0 {
                (icons::CLOCK, tr("Недавние").to_string(), self.files.active.is_none(), false)
            } else {
                let t = &self.files.tabs[i - 1];
                (t.kind.glyph(), t.name(), self.files.active == Some(i - 1), t.loading())
            };
            let font = if on { kit::medium(T_SMALL) } else { kit::sans(T_SMALL) };
            let g = ui.painter().layout_no_wrap(name.clone(), font.clone(), l.text);
            let w = (g.size().x.min(220.0) + if i == 0 { 46.0 } else { 70.0 }).min(strip.right() - x);
            if w < 60.0 {
                break;
            }
            let r = Rect::from_min_size(pos2(x, strip.top() + 2.0), vec2(w, strip.height() - 4.0));
            let resp = ui.interact(r, id(("file-tab", i, &name)), Sense::click());
            let p = ui.painter();
            if on {
                kit::surface(p, &self.reader.fx, r, l.r_ctrl(r.height()).min(10.0), 0.5);
                p.rect_stroke(r, l.r_ctrl(r.height()).min(10.0), egui::Stroke::new(1.0, l.line), egui::StrokeKind::Inside);
            } else if resp.hovered() {
                p.rect_filled(r, l.r_ctrl(r.height()).min(10.0), theme::alpha(l.text, 0.05));
            }
            kit::icon(p, pos2(r.left() + 18.0, r.center().y), glyph, 14.0, if on { l.accent } else { l.text2 });
            kit::line(p, r.left() + 34.0, r.center().y, &name, font, if on { l.text } else { l.text2 }, w - if i == 0 { 44.0 } else { 66.0 });
            if i > 0 {
                let xr = Rect::from_center_size(pos2(r.right() - 18.0, r.center().y), vec2(22.0, 22.0));
                let xresp = ui.interact(xr, id(("file-tab-x", i, &name)), Sense::click());
                if loading {
                    p.circle_filled(xr.center() - vec2(0.0, 0.0), 3.0, l.accent);
                }
                if xresp.hovered() || !loading {
                    if xresp.hovered() {
                        p.rect_filled(xr, 6.0, theme::alpha(l.text, 0.08));
                    }
                    kit::icon(p, xr.center(), icons::X, 12.0, l.text3);
                }
                if kit::tip(xresp, tr("Закрыть вкладку")).clicked() {
                    close = Some(i - 1);
                }
                if resp.middle_clicked() {
                    close = Some(i - 1);
                }
            }
            let tip = if i == 0 { tr("Недавние файлы").to_string() } else { self.files.tabs[i - 1].path.display().to_string() };
            if kit::tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), &tip).clicked() && close.is_none() {
                show = Some(if i == 0 { None } else { Some(i - 1) });
            }
            x += w + S2;
        }
        if let Some(s) = show {
            self.files.active = s;
        }
        if let Some(c) = close {
            self.files.close(c);
        }
    }

    /// The start page: the drop zone and the recent files on the left, what opens on the right.
    fn files_start(&mut self, ui: &mut egui::Ui, body: Rect, l: &Look, pick: &mut bool, pick_dir: &mut bool) {
        let fx = self.reader.fx.clone();
        let side_w = (body.width() * 0.28).clamp(280.0, 380.0);
        let side = Rect::from_min_max(pos2(body.right() - side_w, body.top()), body.max);
        let left = Rect::from_min_max(body.min, pos2(side.left() - GAP, body.bottom()));
        let drop = Rect::from_min_size(left.min, vec2(left.width(), 112.0));
        let list = Rect::from_min_max(pos2(left.left(), drop.bottom() + GAP), left.max);

        // the drop zone (a dragged file over the window lights it up)
        let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
        let p = ui.painter();
        p.rect_filled(drop, l.r_panel(), if hovering { theme::alpha(l.accent, 0.10) } else { theme::alpha(l.text, 0.025) });
        dashed(p, drop.shrink(1.0), if hovering { l.accent } else { l.line });
        let badge = Rect::from_center_size(pos2(drop.left() + 52.0, drop.center().y), vec2(52.0, 52.0));
        p.rect_filled(badge, 12.0, theme::alpha(l.accent, 0.16));
        kit::icon(p, badge.center(), icons::ARROW_UP, 22.0, l.accent);
        let tx = badge.right() + S4;
        let tw = drop.right() - tx - S4;
        kit::line(p, tx, drop.top() + 28.0, tr("Перетащите сюда файл или папку журнала"), kit::medium(T_BODY), l.text, tw);
        kit::line(p, tx, drop.top() + 50.0, tr("или «Открыть файл…» (Ctrl+O). Вид файла определяется по содержимому, а не по расширению."), kit::sans(T_META), l.text3, tw);
        let mut cx = tx;
        for k in FileKind::ALL {
            let t = match k {
                FileKind::Dt => tr(".dt — выгрузка базы"),
                FileKind::Log => tr(".lgf/.lgp/.lgd — журнал"),
                FileKind::Mxl => tr(".mxl — табличный документ"),
            };
            if cx + 120.0 > drop.right() {
                break;
            }
            cx += kit::chip_at(p, pos2(cx, drop.top() + 82.0), t, l.text2) + S2;
        }

        // the recent files
        let recent = self.cfg.recent_files.clone();
        let seen = self.files.seen(&recent);
        let mut u = widgets::card(ui, &fx, list);
        let mut open = None;
        let mut forget = None;
        let mut cancel = None;
        if recent.is_empty() {
            let r = u.max_rect();
            let c = r.center();
            let p = u.painter();
            kit::icon(p, c - vec2(0.0, 58.0), icons::COPY, 28.0, l.text3);
            p.text(c - vec2(0.0, 22.0), egui::Align2::CENTER_CENTER, tr("Здесь будут недавние файлы"), kit::medium(T_BODY), l.text);
            p.text(c + vec2(0.0, 2.0), egui::Align2::CENTER_CENTER, tr("Откройте .dt, папку 1Cv8Log или .mxl — файл не меняется, 1С не нужна."), kit::sans(T_SMALL), l.text3);
            let br = Rect::from_center_size(c + vec2(0.0, 44.0), vec2(340.0, 34.0));
            let mut b = u.new_child(UiBuilder::new().max_rect(br).layout(egui::Layout::left_to_right(egui::Align::Center)));
            b.add_space(((br.width() - 300.0) / 2.0).max(0.0));
            if kit::btn(tr("Открыть файл…")).solid().show(&mut b).clicked() {
                *pick = true;
            }
            if kit::btn(tr("Папка журнала…")).show(&mut b).clicked() {
                *pick_dir = true;
            }
        } else {
            let shown = matching(&recent, &self.files.query);
            u.horizontal(|ui| {
                ui.label(RichText::new(tr("Недавние")).font(kit::medium(T_BODY)).color(l.text));
                ui.label(RichText::new(trf("файлов: {}", &[&recent.len()])).font(kit::sans(T_META)).color(l.text3));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let w = (ui.available_width() * 0.5).clamp(160.0, 320.0);
                    kit::search(ui, id("files-recent-q"), &mut self.files.query, tr("Имя или путь"), w);
                });
            });
            u.add_space(S2);
            let w = u.available_width();
            // columns: file, kind, size, opened, folder
            let cols = [0.0, w * 0.30, w * 0.50, w * 0.60, w * 0.76];
            let (hr, _) = u.allocate_exact_size(vec2(w, 26.0), Sense::hover());
            for (c, t) in [tr("Файл"), tr("Вид"), tr("Размер"), tr("Открыт"), tr("Папка")].iter().enumerate() {
                let x = hr.left() + cols[c] + if c == 0 { 8.0 } else { 0.0 };
                if c == 2 {
                    kit::line_right(u.painter(), hr.left() + cols[3] - S4, hr.center().y, t, kit::medium(T_META), l.text3);
                } else {
                    kit::line(u.painter(), x, hr.center().y, t, kit::medium(T_META), l.text3, 140.0);
                }
            }
            u.painter().hline(hr.x_range(), hr.bottom(), egui::Stroke::new(1.0, l.line));
            if shown.is_empty() {
                u.add_space(S4);
                u.label(RichText::new(trf("Нет файлов с «{}» — измените отбор", &[&self.files.query])).font(kit::sans(T_SMALL)).color(l.text3));
            }
            let now = now();
            egui::ScrollArea::vertical().id_salt("files-recent").auto_shrink([false, false]).show_rows(&mut u, 40.0, shown.len(), |ui, range| {
                for &ri in &shown[range] {
                    let rf = &recent[ri];
                    let s = seen.get(ri).cloned().unwrap_or_default();
                    let kind = FileKind::by_id(&rf.kind);
                    let path = Path::new(&rf.path);
                    let (r, resp) = ui.allocate_exact_size(vec2(w, 40.0), Sense::click());
                    let loading = self.files.tabs.iter().position(|t| t.path == path && t.loading());
                    let p = ui.painter();
                    if loading.is_some() {
                        p.rect_filled(r, 6.0, l.selected());
                    } else if resp.hovered() {
                        p.rect_filled(r, 6.0, theme::alpha(l.text, 0.05));
                    }
                    let y = r.center().y;
                    let dim = !s.exists;
                    let main = if dim { l.text3 } else { l.text };
                    let ib = Rect::from_center_size(pos2(r.left() + 20.0, y), vec2(26.0, 26.0));
                    p.rect_filled(ib, 6.0, theme::alpha(l.text, 0.06));
                    kit::icon(p, ib.center(), kind.map_or(icons::FILE, FileKind::glyph), 14.0, l.text2);
                    kit::line(p, r.left() + 42.0, y, &file_name(path), kit::sans(T_SMALL), main, cols[1] - 50.0);
                    let kl = kind.map_or("", FileKind::label);
                    kit::line(p, r.left() + cols[1], y, kl, kit::sans(T_SMALL), l.text2, cols[2] - cols[1] - S3);
                    if s.exists {
                        kit::line_right(p, r.left() + cols[3] - S4, y, &kit::bytes(s.size), kit::sans(T_SMALL), l.text2);
                    }
                    let ox = r.left() + cols[3];
                    if let Some(ti) = loading {
                        let bar = Rect::from_min_size(pos2(ox, y - 2.0), vec2(60.0, 4.0));
                        let t = ui.input(|i| i.time) as f32;
                        kit::progress(ui, id(("files-load", ri)), bar, 0.2 + 0.15 * (t * 2.0).sin());
                        let cr = Rect::from_min_size(pos2(ox + 68.0, y - 10.0), vec2(70.0, 20.0));
                        let c = ui.interact(cr, id(("files-cancel", ri)), Sense::click());
                        let col = if c.hovered() { l.text } else { l.accent };
                        kit::line(ui.painter(), cr.left(), y, tr("Отмена"), kit::sans(T_SMALL), col, cr.width());
                        if c.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            cancel = Some(ti);
                        }
                    } else if !s.exists {
                        kit::chip_at(ui.painter(), pos2(ox, y), tr("нет на диске"), l.text3);
                    } else if rf.failed {
                        kit::chip_at(ui.painter(), pos2(ox, y), tr("не открылся"), l.bad);
                    } else {
                        kit::line(ui.painter(), ox, y, &ago(now, rf.opened), kit::sans(T_SMALL), l.text2, cols[4] - cols[3] - S3);
                    }
                    let folder = path.parent().map(|f| f.display().to_string()).unwrap_or_default();
                    kit::line(ui.painter(), r.left() + cols[4], y, &folder, kit::sans(T_META), l.text3, w - cols[4] - 8.0);
                    ui.painter().hline(r.x_range(), r.bottom(), egui::Stroke::new(1.0, theme::alpha(l.line, 0.6)));
                    let resp = kit::tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), &rf.path);
                    resp.context_menu(|ui| {
                        if ui.button(tr("Убрать из списка")).clicked() {
                            forget = Some(ri);
                            ui.close();
                        }
                        if ui.button(tr("Показать в папке")).clicked() {
                            widgets::open_path(path.parent().unwrap_or(path));
                            ui.close();
                        }
                    });
                    if resp.clicked() && s.exists && loading.is_none() {
                        open = Some(PathBuf::from(&rf.path));
                    }
                }
            });
        }
        let ctx = ui.ctx().clone();
        if let Some(t) = cancel {
            self.files.close(t);
            self.files.active = None;
        }
        if let Some(i) = forget {
            self.cfg.recent_files.remove(i);
        }
        if let Some(p) = open {
            self.open_file(&ctx, p);
        }

        // what opens
        let mut u = widgets::card(ui, &fx, side);
        u.label(RichText::new(tr("Что открывается")).font(kit::medium(T_BODY)).color(l.text));
        u.add_space(S3);
        let rows: [(char, &str, &str, bool); 4] = [
            (icons::DATABASE, tr("Выгрузка базы .dt"), tr("состав, таблицы с именами 1С, записи и карточка записи; конфигурация → .cf или «Чтение базы»"), true),
            (icons::LIST, tr("Журнал регистрации"), tr(".lgd (SQLite) и старый .lgf/.lgp; отборы, частые ошибки, пользователи, CSV"), true),
            (icons::GRID_3X3, tr("Табличный документ .mxl"), tr("ячейки, области, параметры — как рисует 1С"), true),
            (icons::LOCK, tr("Лицензии .lic"), tr("не разбираются (защита лицензирования); только через ring license, если установлен"), false),
        ];
        for (i, (g, t, d, ok)) in rows.into_iter().enumerate() {
            if i > 0 {
                let y = u.cursor().top() + S2 / 2.0;
                u.painter().hline(u.max_rect().x_range(), y, egui::Stroke::new(1.0, l.line));
                u.add_space(S2);
            }
            u.horizontal_top(|ui| {
                let (ir, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
                ui.painter().rect_filled(ir, 8.0, theme::alpha(l.text, 0.06));
                kit::icon(ui.painter(), ir.center(), g, 15.0, l.text2);
                ui.add_space(S2);
                let tw = ui.available_width() - 84.0;
                ui.vertical(|ui| {
                    ui.set_width(tw);
                    ui.label(RichText::new(t).font(kit::medium(T_SMALL)).color(l.text));
                    ui.add(egui::Label::new(RichText::new(d).font(kit::sans(T_META)).color(l.text3)).wrap());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if ok {
                        kit::chip(ui, &format!("✓ {}", tr("готово")), l.ok);
                    } else {
                        kit::chip(ui, tr("нет"), l.text3);
                    }
                });
            });
            u.add_space(S2);
        }
    }

    /// The page of the open file `a`.
    fn file_page(&mut self, ui: &mut egui::Ui, body: Rect, a: usize, l: &Look) {
        let fx = self.reader.fx.clone();
        let mut close = false;
        let toasts = &mut self.reader.toasts;
        let t = &mut self.files.tabs[a];
        let name = t.name();
        match &mut t.state {
            State::Loading(j) => {
                kit::panel(ui.painter(), &fx, body);
                let c = body.center();
                let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(c, vec2(420.0, 120.0))).layout(egui::Layout::top_down(egui::Align::Center)));
                u.spinner();
                u.add_space(S3);
                u.label(RichText::new(trf("Читается {}…", &[&name])).font(kit::medium(T_BODY)).color(l.text));
                u.label(RichText::new(tr("В фоне: можно открыть другой файл или раздел, окно не ждёт.")).font(kit::sans(T_META)).color(l.text3));
                u.add_space(S3);
                if kit::btn(tr("Отмена")).small().show(&mut u).clicked() {
                    j.cancel();
                    close = true;
                }
            }
            State::Dt(d) => {
                let mut u = ui.new_child(UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
                u.set_clip_rect(body.intersect(ui.clip_rect()));
                d.show(&mut u, l, &fx, toasts);
                close = d.close;
            }
            State::Log(v) => {
                let mut u = widgets::card(ui, &fx, body);
                v.show(&mut u, l, toasts);
                close = v.close;
            }
            State::Mxl(v) => {
                let mut u = widgets::card(ui, &fx, body);
                v.show(&mut u, l);
                close = v.close;
            }
        }
        if close {
            self.files.close(a);
        }
    }
}

/// A dashed frame (the drop zone).
fn dashed(p: &egui::Painter, r: Rect, color: egui::Color32) {
    let s = egui::Stroke::new(1.0, color);
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    for w in pts.windows(2) {
        p.add(egui::Shape::dashed_line(&[w[0], w[1]], s, 6.0, 4.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ago_reads_like_people_say_it() {
        let n = 1_800_000_000;
        assert_eq!(ago(n, n - 5), "только что");
        assert_eq!(ago(n, n - 600), "10 мин назад");
        assert_eq!(ago(n, n - 7200), "2 ч назад");
        assert_eq!(ago(n, n - 100_000), "вчера");
        assert_eq!(ago(n, n - 3 * 86_400), "3 дн. назад");
        // 2026-12-21 00:00 UTC
        assert_eq!(ago(n, 1_797_811_200), "21.12.2026");
    }
}
