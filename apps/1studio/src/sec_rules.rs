//! «Проверка кода» → «Правила» (ST-15, the approved mockup `reports/1Studio/st15/mockup.html`): the switch
//! «Отчёт | Правила» in the header of the check opens it. On the left - the project's own JSON rules of
//! `.edtconv/rules` (a switch each, its examples passed N/M or the JSON error with its line), the built-in rules
//! of bsl-check and the card of BSL Language Server (the checkbox «Полная проверка BSL LS» for the next checks,
//! «BSL LS не найден» with «Указать путь…»). On the right - the editor of one rule in the `edtconv` format: key,
//! name, level, modules, how it searches (parse tree or regular expression), the message, the examples «должно
//! найти / не должно найти» with the result of each, «Проверить правило», «Сохранить», «Форма | JSON», the tree
//! of an example and the node kinds. A new rule starts from the template.
//!
//! Files are written only by «Сохранить» (and by the switch of a rule, which changes only its `enabled`), only
//! into the project's `.edtconv/rules`, at once (`api::rules::save`); a new rule never replaces a file. Reading
//! the folder and checking the examples run on other threads.

use crate::app::Studio;
use crate::widgets::{self, id};
use eframe::egui::{self, Color32, Rect, Sense, pos2, vec2};
use onec_convert::api::rules::{self as rf, BuiltinRule, ExampleResult, How, JsonError, RuleError, RuleFile, RuleForm, SaveError};
use onec_reader_ui::editor::{Palette, colored};
use onec_reader_ui::fx::Fx;
use onec_reader_ui::i18n::{tr, trf};
use onec_reader_ui::theme::{self, GAP, Look, T_BODY, T_META, T_SMALL};
use onec_reader_ui::{icons, kit};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

/// What the user clicked while the editor holds unsaved changes.
#[derive(Clone, Debug, PartialEq)]
enum Target {
    File(PathBuf),
    New,
}

type Tested = (String, Result<Vec<ExampleResult>, RuleError>);

/// The editor of one rule.
struct Editor {
    /// The file (none: a new rule, not saved yet).
    file: Option<PathBuf>,
    /// The JSON the form is written over (fields the form does not show stay).
    base: Value,
    form: RuleForm,
    json_tab: bool,
    json: String,
    json_err: Option<JsonError>,
    /// The text as in the file, and the same through the form: «изменено» is a difference from both.
    orig_text: String,
    orig_form: String,
    /// The last check of the examples: the text checked and the result; the running one.
    test: Option<Tested>,
    testing: Option<Receiver<Tested>>,
    module_menu: bool,
}

impl Editor {
    fn open(f: &RuleFile) -> Editor {
        let base = rf::parse_json(&f.text).ok();
        let form = f.form.clone().unwrap_or_else(|| RuleForm::from_value(&Value::Null));
        let orig_form = base.as_ref().map(|b| form.to_text(b)).unwrap_or_default();
        Editor {
            file: Some(f.path.clone()),
            json_tab: base.is_none(),
            json: f.text.clone(),
            json_err: rf::parse_json(&f.text).err(),
            base: base.unwrap_or(Value::Null),
            form,
            orig_text: f.text.clone(),
            orig_form,
            test: Some((f.text.clone(), f.error.clone().map_or_else(|| Ok(f.examples.clone()), Err))),
            testing: None,
            module_menu: false,
        }
    }

    fn new_rule(key: &str) -> Editor {
        let form = RuleForm::template(key);
        Editor {
            file: None,
            base: Value::Null,
            json: form.to_text(&Value::Null),
            form,
            json_tab: false,
            json_err: None,
            orig_text: String::new(),
            orig_form: String::new(),
            test: None,
            testing: None,
            module_menu: false,
        }
    }

    /// The text that «Сохранить» writes.
    fn text(&self) -> String {
        if self.json_tab { self.json.clone() } else { self.form.to_text(&self.base) }
    }

    fn modified(&self) -> bool {
        let t = self.text();
        self.file.is_none() || !(same_json(&t, &self.orig_text) || same_json(&t, &self.orig_form))
    }

    /// The rule changed after its last check of the examples.
    fn stale(&self) -> bool {
        self.test.as_ref().is_none_or(|(t, _)| !(same_json(t, &self.text()) || (same_json(t, &self.orig_text) && !self.modified())))
    }

    fn file_name(&self) -> String {
        match &self.file {
            Some(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            None => rf::file_name_for(&self.key()),
        }
    }

    fn key(&self) -> String {
        if self.json_tab {
            rf::parse_json(&self.json).ok().and_then(|v| v.get("key").and_then(Value::as_str).map(String::from)).unwrap_or_default()
        } else {
            self.form.key.clone()
        }
    }

    /// Checks the rule on its examples on another thread.
    fn start_test(&mut self, ctx: &egui::Context) {
        let text = self.text();
        let name = PathBuf::from(self.file_name());
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = rf::check_text(&text, &name);
            let _ = tx.send((text, r));
            ctx.request_repaint();
        });
        self.testing = Some(rx);
    }

    /// Form → JSON or back; false when the JSON does not parse (the tab stays).
    fn switch_tab(&mut self, json: bool) -> bool {
        if json == self.json_tab {
            return true;
        }
        if json {
            self.json = self.form.to_text(&self.base);
            self.json_err = None;
            self.json_tab = true;
            return true;
        }
        match rf::parse_json(&self.json) {
            Ok(v) => {
                self.form = RuleForm::from_value(&v);
                self.base = v;
                self.json_err = None;
                self.json_tab = false;
                true
            }
            Err(e) => {
                self.json_err = Some(e);
                false
            }
        }
    }
}

pub struct Rules {
    /// The project chosen with «Выбрать папку…» (none: the folder of what is checked).
    pub project: Option<PathBuf>,
    dir: PathBuf,
    dir_exists: bool,
    dir_for: Option<PathBuf>,
    files: Vec<RuleFile>,
    loading: Option<Receiver<Vec<RuleFile>>>,
    builtin: Option<Vec<BuiltinRule>>,
    own_open: bool,
    builtin_open: bool,
    query: String,
    ed: Option<Editor>,
    pending: Option<Target>,
    /// BSL Language Server: the path it was looked for with, and where it is.
    bsl_ls: Option<(String, Option<PathBuf>)>,
    /// «Полная проверка BSL LS»: the next checks run BSL Language Server too.
    pub full_bsl_ls: bool,
    tree_open: bool,
    kinds_open: bool,
    tree: String,
    kinds_query: String,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            project: None,
            dir: PathBuf::new(),
            dir_exists: false,
            dir_for: None,
            files: vec![],
            loading: None,
            builtin: None,
            own_open: true,
            builtin_open: false,
            query: String::new(),
            ed: None,
            pending: None,
            bsl_ls: None,
            full_bsl_ls: false,
            tree_open: false,
            kinds_open: false,
            tree: String::new(),
            kinds_query: String::new(),
        }
    }
}

impl Rules {
    /// The arguments the check adds: BSL LS when its checkbox is on and it is found, and the rules folder when
    /// it is not the one above the checked path.
    pub fn check_args(&self, checked: &Path) -> Vec<String> {
        let mut a = Vec::new();
        if self.full_bsl_ls
            && let Some((_, Some(bin))) = &self.bsl_ls
        {
            a.extend(["--bsl-ls".to_string(), "--bsl-ls-path".into(), bin.display().to_string()]);
        }
        if self.project.is_some() && self.dir_exists && rf::rules_dir(checked).0 != self.dir {
            a.extend(["--plugin-rules".to_string(), self.dir.display().to_string()]);
        }
        a
    }

    /// The BSL LS of the settings (empty: looked for), found once per path.
    pub fn bsl_ls(&mut self, given: &str) -> Option<PathBuf> {
        if self.bsl_ls.as_ref().is_none_or(|(g, _)| g != given) {
            let found = rf::find_bsl_ls(Some(Path::new(given.trim())).filter(|p| !p.as_os_str().is_empty()));
            self.bsl_ls = Some((given.to_string(), found));
        }
        self.bsl_ls.as_ref().and_then(|(_, f)| f.clone())
    }

    /// The folder of `project`; read again when it changed.
    fn follow(&mut self, project: Option<PathBuf>, ctx: &egui::Context) {
        if project == self.dir_for {
            return;
        }
        self.dir_for = project.clone();
        self.files.clear();
        match project {
            Some(p) => {
                (self.dir, self.dir_exists) = rf::rules_dir(&p);
                self.reload(ctx);
            }
            None => {
                self.dir = PathBuf::new();
                self.dir_exists = false;
            }
        }
    }

    fn reload(&mut self, ctx: &egui::Context) {
        self.dir_exists = self.dir.is_dir();
        let dir = self.dir.clone();
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(rf::load_files(&dir));
            ctx.request_repaint();
        });
        self.loading = Some(rx);
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.loading
            && let Ok(files) = rx.try_recv()
        {
            self.files = files;
            self.loading = None;
        }
        if let Some(ed) = &mut self.ed
            && let Some(rx) = &ed.testing
            && let Ok(t) = rx.try_recv()
        {
            ed.test = Some(t);
            ed.testing = None;
        }
        if self.loading.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Opens a rule, or keeps the click for the question about unsaved changes.
    fn go(&mut self, t: Target, ctx: &egui::Context) {
        if self.ed.as_ref().is_some_and(Editor::modified) && self.ed.as_ref().and_then(|e| e.file.clone()).map(Target::File) != Some(t.clone()) {
            self.pending = Some(t);
            return;
        }
        self.open(t, ctx);
    }

    fn open(&mut self, t: Target, ctx: &egui::Context) {
        self.pending = None;
        self.tree_open = false;
        match t {
            Target::File(p) => {
                if let Some(f) = self.files.iter().find(|f| f.path == p) {
                    self.ed = Some(Editor::open(f));
                }
            }
            Target::New => {
                let mut key = tr("НовоеПравило").to_string();
                let mut n = 1;
                while self.dir.join(rf::file_name_for(&key)).exists() || self.files.iter().any(|f| f.form.as_ref().is_some_and(|x| x.key == key)) {
                    n += 1;
                    key = format!("{}{n}", tr("НовоеПравило"));
                }
                let mut ed = Editor::new_rule(&key);
                ed.start_test(ctx);
                self.ed = Some(ed);
            }
        }
    }

    /// «Сохранить»: the editor's text into its file.
    fn save(&mut self, ctx: &egui::Context) -> Result<String, String> {
        let Some(ed) = &mut self.ed else { return Err(String::new()) };
        let text = ed.text();
        let name = ed.file_name();
        let path = rf::save(&self.dir, &name, &text, ed.file.is_some()).map_err(|e| save_error(&e))?;
        if let Ok(v) = rf::parse_json(&text) {
            ed.form = RuleForm::from_value(&v);
            ed.orig_form = ed.form.to_text(&v);
            ed.base = v;
        }
        ed.orig_text = text;
        ed.file = Some(path);
        ed.start_test(ctx);
        self.reload(ctx);
        Ok(name)
    }

    /// The switch of a rule in the list: the open editor of that rule with changes takes it as a change; otherwise
    /// only `enabled` of the file is written.
    fn switch(&mut self, i: usize, on: bool, ctx: &egui::Context) -> Result<(), String> {
        let path = self.files[i].path.clone();
        if let Some(ed) = &mut self.ed
            && ed.file.as_ref() == Some(&path)
            && (ed.modified() || ed.json_tab)
        {
            ed.form.enabled = on;
            if ed.json_tab
                && let Ok(mut v) = rf::parse_json(&ed.json)
                && let Some(m) = v.as_object_mut()
            {
                if on {
                    m.remove("enabled");
                } else {
                    m.insert("enabled".into(), Value::Bool(false));
                }
                ed.json = rf::text_of(&v);
            }
            return Ok(());
        }
        rf::set_enabled(&path, on).map_err(|e| save_error(&e))?;
        let f = rf::read_file(&path);
        if let Some(ed) = &mut self.ed
            && ed.file.as_ref() == Some(&path)
        {
            *ed = Editor::open(&f);
        }
        self.files[i] = f;
        let _ = ctx;
        Ok(())
    }
}

/// The same text, or the same JSON written differently (the form writes a file in its own layout).
fn same_json(a: &str, b: &str) -> bool {
    a == b || matches!((rf::parse_json(a), rf::parse_json(b)), (Ok(x), Ok(y)) if x == y)
}

fn save_error(e: &SaveError) -> String {
    match e {
        SaveError::NotRulesDir => tr("Правила пишутся только в папку .edtconv/rules проекта").to_string(),
        SaveError::BadName => tr("Имя файла правила — только ИМЯ.json").to_string(),
        SaveError::Exists(n) => trf("Файл {} уже есть: дайте правилу другой ключ", &[n]),
        SaveError::Json(e) => json_error(e),
        SaveError::Io(e) => e.clone(),
    }
}

fn json_error(e: &JsonError) -> String {
    trf("не JSON: строка {}, столбец {}: {}", &[&e.line, &e.column, &e.message])
}

fn rule_error(e: &RuleError) -> String {
    match e {
        RuleError::Json(j) => json_error(j),
        RuleError::Rule(s) => s.clone(),
    }
}

/// The module kinds by their names in the configurator.
fn module_name(k: &str) -> &'static str {
    match k {
        "Common" => tr("Общий модуль"),
        "Object" => tr("Модуль объекта"),
        "Manager" => tr("Модуль менеджера"),
        "Form" => tr("Модуль формы"),
        "RecordSet" => tr("Модуль набора записей"),
        "Command" => tr("Модуль команды"),
        "ManagedApplication" => tr("Модуль управляемого приложения"),
        "OrdinaryApplication" => tr("Модуль обычного приложения"),
        "Session" => tr("Модуль сеанса"),
        "ExternalConnection" => tr("Модуль внешнего соединения"),
        "ValueManager" => tr("Модуль менеджера значения"),
        "HttpService" => tr("Модуль HTTP-сервиса"),
        "WebService" => tr("Модуль веб-сервиса"),
        _ => tr("Неизвестный вид модуля"),
    }
}

/// A pill with an optional icon at the right edge `right`, centred on `y`; returns its left edge.
fn badge(p: &egui::Painter, l: &Look, right: f32, y: f32, glyph: Option<char>, text: &str, color: Color32) -> f32 {
    let g = p.layout_no_wrap(text.to_string(), kit::medium(T_META), color);
    let iw = if glyph.is_some() { 18.0 } else { 0.0 };
    let w = g.size().x + iw + 20.0;
    let rect = Rect::from_min_max(pos2(right - w, y - 12.0), pos2(right, y + 12.0));
    p.rect_filled(rect, l.r_ctrl(24.0).min(12.0), theme::alpha(color, 0.14));
    if let Some(c) = glyph {
        kit::icon(p, pos2(rect.left() + 10.0 + 7.0, y), c, 13.0, color);
    }
    p.galley(pos2(rect.left() + 10.0 + iw, (y - g.size().y / 2.0).round()), g, color);
    rect.left()
}

fn label(ui: &mut egui::Ui, l: &Look, text: &str) {
    ui.label(egui::RichText::new(text).font(kit::sans(T_META)).color(l.text2));
}

fn link(ui: &mut egui::Ui, l: &Look, text: &str) -> egui::Response {
    ui.add(egui::Label::new(egui::RichText::new(text).font(kit::sans(T_META)).color(l.accent).underline()).sense(Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A one-line field across the width.
fn field(ui: &mut egui::Ui, value: &mut String, mono: bool) -> egui::Response {
    let font = if mono { kit::mono(13.0) } else { kit::sans(T_SMALL) };
    ui.add(egui::TextEdit::singleline(value).font(font).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(10, 7)))
}

/// A box of code with line numbers: BSL in colours (`bsl`), or a query/JSON in plain mono. `marks`: lines (from 1)
/// to tint with `mark`. Returns true when the text changed.
#[allow(clippy::too_many_arguments)]
fn code_box(ui: &mut egui::Ui, l: &Look, pal: &Palette, key: impl std::hash::Hash + std::fmt::Debug, text: &mut String, rows: usize, bsl: bool, marks: &[usize], mark: Color32) -> bool {
    let font = kit::mono(12.5);
    let row_h = ui.fonts_mut(|f| f.row_height(&font));
    let lines = text.split('\n').count().max(rows);
    let mut changed = false;
    egui::Frame::NONE.fill(theme::alpha(l.text, if l.dark() { 0.04 } else { 0.03 })).stroke(egui::Stroke::new(1.0, l.hair)).corner_radius(8.0).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
        let w = ui.available_width();
        ui.set_width(w);
        // long lines scroll inside the box instead of widening the column
        egui::ScrollArea::horizontal().id_salt(("rule-code-scroll", &key)).auto_shrink([false, true]).max_width(w).show(ui, |ui| ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let nums: String = (1..=lines).map(|n| n.to_string()).collect::<Vec<_>>().join("\n");
            let (nr, _) = ui.allocate_exact_size(vec2(22.0, row_h * lines as f32 + 4.0), Sense::hover());
            ui.painter().text(pos2(nr.right(), nr.top() + 2.0), egui::Align2::RIGHT_TOP, nums, font.clone(), l.text3);
            let bg = ui.painter().add(egui::Shape::Noop);
            let mut layouter = |ui: &egui::Ui, t: &dyn egui::TextBuffer, _w: f32| {
                let job = if bsl {
                    colored(t.as_str(), pal, &font)
                } else {
                    let mut j = egui::text::LayoutJob::simple(t.as_str().to_string(), font.clone(), l.text, f32::INFINITY);
                    j.wrap.max_width = f32::INFINITY;
                    j
                };
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let out = egui::TextEdit::multiline(text)
                .id(id(("rule-code", &key)))
                .code_editor()
                .font(font.clone())
                .desired_rows(rows)
                .desired_width(f32::INFINITY)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::symmetric(0, 2))
                .layouter(&mut layouter)
                .show(ui);
            changed = out.response.changed();
            let top = out.galley_pos.y;
            let shapes: Vec<egui::Shape> = marks
                .iter()
                .map(|&n| {
                    let y = top + (n.saturating_sub(1)) as f32 * row_h;
                    egui::Shape::rect_filled(Rect::from_min_max(pos2(nr.left() - 8.0, y), pos2(out.response.rect.right() + 8.0, y + row_h)), 0.0, theme::alpha(mark, 0.16))
                })
                .collect();
            ui.painter().set(bg, egui::Shape::Vec(shapes));
        }));
    });
    changed
}

/// A tinted box with an icon and text (the result of a test, a warning).
fn banner(ui: &mut egui::Ui, color: Color32, glyph: char, add: impl FnOnce(&mut egui::Ui)) {
    let w = ui.available_width();
    egui::Frame::NONE.fill(theme::alpha(color, 0.12)).stroke(egui::Stroke::new(1.0, theme::alpha(color, 0.35))).corner_radius(10.0).inner_margin(12.0).show(ui, |ui| {
        ui.set_width(w - 24.0);
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            kit::icon(ui.painter(), r.center(), glyph, 15.0, color);
            ui.vertical(add);
        });
    });
}

impl Studio {
    /// The rules page in `body` (under the header of «Проверка кода»).
    pub fn show_rules(&mut self, ui: &mut egui::Ui, body: Rect) {
        let ctx = ui.ctx().clone();
        let l = self.reader.look.clone();
        let fx = self.reader.fx.clone();
        let pal = Palette::of(&self.reader.settings, &l);
        let checked = self.check.path.trim().to_string();
        let project = self.check.rules.project.clone().or_else(|| (!checked.is_empty()).then(|| PathBuf::from(&checked)));
        let bsl_path = self.cfg.bsl_ls_path.clone();
        let r = &mut self.check.rules;
        r.follow(project.clone(), &ctx);
        r.poll(&ctx);
        let found = r.bsl_ls(&bsl_path);

        let left_w = (body.width() * 0.42).clamp(380.0, 560.0);
        let left = Rect::from_min_max(body.min, pos2(body.left() + left_w, body.bottom()));
        let right = Rect::from_min_max(pos2(left.right() + GAP, body.top()), body.max);
        let mut toasts: Vec<(bool, String, String)> = Vec::new();
        let mut pick_bsl = false;

        // ---- the list ----
        let mut u = widgets::card(ui, &fx, left);
        if project.is_none() {
            widgets::empty(&mut u, left, icons::BRACES, tr("Выберите проект"), tr("Свои правила лежат в его папке .edtconv/rules"));
            let at = Rect::from_center_size(left.center() + vec2(0.0, 64.0), vec2(180.0, 32.0));
            if u.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| kit::btn(tr("Выбрать папку…")).icon(icons::FOLDER_OPEN).show(ui)).inner.clicked() {
                pick_project(r);
            }
        } else {
            u.horizontal(|ui| {
                let w = ui.available_width() - 110.0;
                kit::search(ui, id("rules-q"), &mut r.query, tr("Ключ или название"), w);
                if kit::btn(tr("Новое")).icon(icons::PLUS).tip(tr("Новое правило из шаблона")).show(ui).clicked() {
                    r.go(Target::New, &ctx);
                }
            });
            u.add_space(6.0);
            u.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(egui::RichText::new(tr("Папка:")).font(kit::sans(T_META)).color(l.text3));
                ui.add(egui::Label::new(egui::RichText::new(r.dir.display().to_string()).font(kit::mono(11.5)).color(l.text2)).truncate());
                if r.dir_exists && link(ui, &l, tr("открыть")).clicked() {
                    widgets::open_path(&r.dir);
                }
                if link(ui, &l, tr("другая папка…")).on_hover_text(tr("Правила другого проекта")).clicked() {
                    pick_project(r);
                }
            });
            u.add_space(6.0);
            egui::ScrollArea::vertical().id_salt("rules-list").auto_shrink([false, false]).max_height(u.available_height() - 4.0).show(&mut u, |ui| {
                own_rules(ui, &l, r, &ctx, &mut toasts);
                ui.add_space(4.0);
                builtin_rules(ui, &l, r);
                ui.add_space(12.0);
                bsl_ls_card(ui, &l, r, found.as_deref(), &mut pick_bsl, &ctx);
                ui.add_space(8.0);
                ui.add(egui::Label::new(egui::RichText::new(tr("Ключ, уровень и включение попадают в отчёт и в JSON для SonarQube так же, как у встроенных правил.")).font(kit::sans(T_META)).color(l.text3)).wrap());
            });
        }

        // ---- the editor ----
        let mut o = widgets::card(ui, &fx, right);
        if r.ed.is_none() {
            widgets::empty(&mut o, right, icons::BRACES, tr("Выберите правило"), tr("Или создайте новое из шаблона: поиск, сообщение и примеры"));
        } else {
            editor(&mut o, &l, &fx, &pal, r, &ctx, &mut toasts);
        }

        if pick_bsl
            && let Some(p) = rfd::FileDialog::new().set_title(tr("Программа BSL Language Server")).pick_file()
        {
            self.cfg.bsl_ls_path = p.display().to_string();
            self.check.rules.bsl_ls = None;
        }
        for (ok, title, text) in toasts {
            if ok {
                self.toast_ok(&ctx, &title, text);
            } else {
                self.toast_bad(&ctx, &title, text);
            }
        }
    }
}

fn pick_project(r: &mut Rules) {
    if let Some(p) = rfd::FileDialog::new().set_title(tr("Папка проекта со своими правилами")).pick_folder() {
        r.project = Some(p);
    }
}

/// «Свои правила»: the header that folds, the rows, or the empty state.
fn own_rules(ui: &mut egui::Ui, l: &Look, r: &mut Rules, ctx: &egui::Context, toasts: &mut Vec<(bool, String, String)>) {
    let on = r.files.iter().filter(|f| f.enabled()).count();
    let sub = trf("файлов: {} · включено: {}", &[&r.files.len(), &on]);
    if group_head(ui, l, tr("Свои правила"), &sub, r.own_open) {
        r.own_open = !r.own_open;
    }
    if !r.own_open {
        return;
    }
    if r.loading.is_some() && r.files.is_empty() {
        ui.add(egui::Spinner::new().size(14.0).color(l.text3));
        return;
    }
    if r.files.is_empty() {
        ui.add_space(6.0);
        let w = ui.available_width();
        egui::Frame::NONE.stroke(egui::Stroke::new(1.0, l.line)).corner_radius(12.0).inner_margin(14.0).show(ui, |ui| {
            ui.set_width(w - 28.0);
            ui.horizontal_top(|ui| {
                let (g, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                kit::icon(ui.painter(), g.center(), icons::BRACES, 16.0, l.text3);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(tr("Своих правил пока нет")).font(kit::medium(T_SMALL)).color(l.text));
                    ui.add(egui::Label::new(egui::RichText::new(tr("Правило — один JSON-файл: поиск по дереву разбора или регулярным выражением, с примерами.")).font(kit::sans(T_META)).color(l.text2)).wrap());
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if kit::btn(tr("Создать из шаблона")).solid().small().show(ui).clicked() {
                            r.go(Target::New, ctx);
                        }
                        if kit::btn(tr("Выбрать папку…")).small().show(ui).clicked() {
                            pick_project(r);
                        }
                    });
                });
            });
        });
        return;
    }
    let q = r.query.trim().to_lowercase();
    let open_file = r.ed.as_ref().and_then(|e| e.file.clone());
    let mut click = None;
    let mut toggled = None;
    for (i, f) in r.files.iter().enumerate() {
        let title = f.form.as_ref().map(|x| x.key.clone()).filter(|k| !k.is_empty()).unwrap_or_else(|| f.file_name());
        let name = f.form.as_ref().map(|x| x.name.clone()).unwrap_or_default();
        if !q.is_empty() && !title.to_lowercase().contains(&q) && !name.to_lowercase().contains(&q) {
            continue;
        }
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
        let selected = open_file.as_ref() == Some(&f.path);
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, 0.0, l.selected());
            p.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0.0, l.accent);
        } else if resp.hovered() {
            p.rect_filled(rect, 0.0, l.hover());
        }
        kit::hairline(p, rect.x_range(), rect.bottom(), l);
        let (right_txt, glyph, color) = match (&f.error, f.passed()) {
            (Some(_), _) => (tr("ошибка").to_string(), None, l.bad),
            (None, (_, 0)) => (tr("нет примеров").to_string(), None, l.text3),
            (None, (ok, all)) if ok == all => (format!("{ok}/{all}"), Some(icons::CHECK), l.ok),
            (None, (ok, all)) => (format!("{ok}/{all}"), Some(icons::X), l.bad),
        };
        let bx = badge(p, l, rect.right() - 8.0, rect.center().y, glyph, &right_txt, color);
        let tx = rect.left() + 66.0;
        let tw = (bx - 10.0 - tx).max(40.0);
        kit::line(p, tx, rect.center().y - 9.0, &title, kit::medium(T_SMALL), if f.enabled() { l.text } else { l.text2 }, tw);
        let (sub, sc) = match &f.error {
            Some(e) => (rule_error(e), l.bad),
            None => {
                let how = match f.form.as_ref().map(|x| x.how) {
                    Some(How::Regex) => tr("регулярное выражение"),
                    _ => tr("дерево разбора"),
                };
                (if name.is_empty() { how.to_string() } else { format!("{name} · {how}") }, l.text3)
            }
        };
        kit::line(p, tx, rect.center().y + 10.0, &sub, kit::sans(T_META), sc, tw);
        let mut on = f.enabled();
        let tr_rect = Rect::from_center_size(pos2(rect.left() + 33.0, rect.center().y), vec2(46.0, 26.0));
        let t = ui.put(tr_rect, |ui: &mut egui::Ui| {
            ui.add_enabled_ui(f.error.is_none(), |ui| kit::skin(l).toggle(ui, &mut on)).inner
        });
        let t = if f.error.is_some() { t.on_disabled_hover_text(tr("Правило с ошибкой не включается: откройте его и поправьте")) } else { t.on_hover_text(tr("Включить или выключить правило (сохраняется сразу)")) };
        if t.changed() {
            toggled = Some((i, on));
        } else if resp.clicked() {
            click = Some(f.path.clone());
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    if let Some((i, on)) = toggled
        && let Err(e) = r.switch(i, on, ctx)
    {
        toasts.push((false, tr("Не удалось сохранить").to_string(), e));
    }
    if let Some(p) = click {
        r.go(Target::File(p), ctx);
    }
}

/// The header of a group: chevron, title, a quieter count on the right. Returns the click.
fn group_head(ui: &mut egui::Ui, l: &Look, title: &str, sub: &str, open: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 6.0, l.hover());
    }
    kit::icon(p, pos2(rect.left() + 12.0, rect.center().y), if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, 14.0, l.text2);
    let w = kit::line_right(p, rect.right() - 8.0, rect.center().y, sub, kit::sans(T_META), l.text3);
    kit::line(p, rect.left() + 30.0, rect.center().y, title, kit::medium(T_SMALL), l.text, rect.width() - w - 50.0);
    kit::hairline(p, rect.x_range(), rect.bottom(), l);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// «Встроенные (bsl-check)»: read only, folded at first.
fn builtin_rules(ui: &mut egui::Ui, l: &Look, r: &mut Rules) {
    let all = r.builtin.get_or_insert_with(rf::builtin);
    let on = all.iter().filter(|b| b.default_on).count();
    let sub = trf("правил: {} · включено: {}", &[&all.len(), &on]);
    if group_head(ui, l, tr("Встроенные (bsl-check)"), &sub, r.builtin_open) {
        r.builtin_open = !r.builtin_open;
    }
    if !r.builtin_open {
        return;
    }
    let q = r.query.trim().to_lowercase();
    let rows: Vec<&BuiltinRule> = all.iter().filter(|b| q.is_empty() || b.key.to_lowercase().contains(&q) || b.name.to_lowercase().contains(&q)).collect();
    ui.label(egui::RichText::new(tr("Включаются и выключаются в .bsl-language-server.json проекта")).font(kit::sans(T_META)).color(l.text3));
    for b in rows {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let p = ui.painter();
        let color = if b.error { l.bad } else { l.warn };
        p.circle_filled(pos2(rect.left() + 12.0, rect.center().y), 3.5, if b.default_on { color } else { l.text3 });
        let w = kit::line(p, rect.left() + 24.0, rect.center().y, b.key, kit::mono(11.5), if b.default_on { l.text } else { l.text3 }, rect.width() * 0.45);
        kit::line(p, rect.left() + 34.0 + w, rect.center().y, &b.name, kit::sans(T_META), l.text3, rect.width() - w - 44.0);
        if resp.hovered() {
            resp.on_hover_text(format!(
                "{} · {}",
                if b.error { tr("Ошибка") } else { tr("Предупреждение") },
                if b.default_on { tr("включено по умолчанию") } else { tr("выключено по умолчанию") }
            ));
        }
    }
}

/// The card of BSL Language Server: the checkbox for the next checks, or «не найден» with «Указать путь…».
fn bsl_ls_card(ui: &mut egui::Ui, l: &Look, r: &mut Rules, found: Option<&Path>, pick: &mut bool, ctx: &egui::Context) {
    let w = ui.available_width();
    egui::Frame::NONE.fill(theme::alpha(l.text, 0.03)).stroke(egui::Stroke::new(1.0, l.hair)).corner_radius(12.0).inner_margin(14.0).show(ui, |ui| {
        ui.set_width(w - 28.0);
        ui.horizontal_top(|ui| {
            let mut on = r.full_bsl_ls && found.is_some();
            let t = ui.add_enabled_ui(found.is_some(), |ui| kit::skin(l).toggle(ui, &mut on)).inner;
            if t.changed() {
                r.full_bsl_ls = on;
            }
            t.on_disabled_hover_text(tr("Сначала укажите программу BSL LS"));
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(tr("Полная проверка BSL LS")).font(kit::medium(T_BODY)).color(l.text));
                ui.add(egui::Label::new(egui::RichText::new(tr("Ещё все правила BSL Language Server в следующей проверке; нужна Java, проверка медленнее")).font(kit::sans(T_META)).color(l.text2)).wrap());
            });
        });
        ui.add_space(8.0);
        match found {
            Some(p) => {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    kit::icon(ui.painter(), ui.cursor().left_center() + vec2(7.0, 8.0), icons::CHECK, 13.0, l.ok);
                    ui.add_space(16.0);
                    ui.add(egui::Label::new(egui::RichText::new(p.display().to_string()).font(kit::mono(11.5)).color(l.text2)).truncate());
                    if link(ui, l, tr("другой путь…")).clicked() {
                        *pick = true;
                    }
                });
            }
            None => banner(ui, l.warn, icons::TRIANGLE_ALERT, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(tr("BSL LS не найден — флажок недоступен, пока не указан путь к программе.")).font(kit::sans(T_SMALL)).color(l.text)).wrap());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if kit::btn(tr("Указать путь…")).small().show(ui).clicked() {
                        *pick = true;
                    }
                    if link(ui, l, tr("Как установить")).on_hover_text(tr("Страница выпусков BSL Language Server")).clicked() {
                        ctx.open_url(egui::OpenUrl::new_tab("https://github.com/1c-syntax/bsl-language-server/releases"));
                    }
                });
            }),
        }
    });
}

/// The editor of the open rule.
fn editor(o: &mut egui::Ui, l: &Look, fx: &Fx, pal: &Palette, r: &mut Rules, ctx: &egui::Context, toasts: &mut Vec<(bool, String, String)>) {
    let mut save = false;
    let mut test = false;
    let mut tree_anchor = None;
    let mut kinds_anchor = None;
    {
        let ed = r.ed.as_mut().expect("editor");
        // the header: the key, the file and «изменено»; Форма | JSON, Проверить правило, Сохранить
        o.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 420.0).max(160.0));
                let key = ed.key();
                ui.add(egui::Label::new(egui::RichText::new(if key.is_empty() { ed.file_name() } else { key }).font(kit::medium(T_BODY + 2.0)).color(l.text)).truncate());
                let mut sub = ed.file_name();
                if ed.file.is_none() {
                    sub = format!("{sub} · {}", tr("новое, не сохранено"));
                } else if ed.modified() {
                    sub = format!("{sub} · {}", tr("изменено"));
                }
                ui.add(egui::Label::new(egui::RichText::new(sub).font(kit::sans(T_META)).color(l.text3)).truncate());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::btn(tr("Сохранить")).icon(icons::SAVE).solid().enabled(ed.modified()).tip(tr("Записать правило в его файл (Ctrl+S)")).show(ui).clicked() {
                    save = true;
                }
                if kit::btn(tr("Проверить правило")).icon(icons::SHIELD_CHECK).tip(tr("Проверить правило на его примерах")).show(ui).clicked() {
                    test = true;
                }
                let mut tab = ed.json_tab;
                if kit::segmented(ui, id("rule-tab"), &mut tab, &[(false, tr("Форма")), (true, "JSON")]) && !ed.switch_tab(tab) {
                    toasts.push((false, tr("JSON не разобран").to_string(), ed.json_err.as_ref().map(json_error).unwrap_or_default()));
                }
            });
        });
        if o.ctx().input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) && ed.modified() {
            save = true;
        }
        o.add_space(10.0);

        // unsaved changes and another rule clicked
        if let Some(t) = r.pending.clone() {
            let mut choice = None;
            banner(o, l.warn, icons::CIRCLE_ALERT, |ui| {
                ui.label(egui::RichText::new(tr("Изменения правила не сохранены")).font(kit::medium(T_SMALL)).color(l.text));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if kit::btn(tr("Сохранить")).small().solid().show(ui).clicked() {
                        choice = Some(0);
                    }
                    if kit::btn(tr("Не сохранять")).small().show(ui).clicked() {
                        choice = Some(1);
                    }
                    if kit::btn(tr("Отмена")).small().ghost().show(ui).clicked() {
                        choice = Some(2);
                    }
                });
            });
            o.add_space(8.0);
            match choice {
                Some(0) => {
                    // after saving, the list is read again; the rule is opened from the file
                    save = true;
                    r.pending = Some(t);
                }
                Some(1) => r.open(t, ctx),
                Some(2) => r.pending = None,
                _ => {}
            }
        }
    }

    let ed = r.ed.as_mut().expect("editor");
    let mut changed = false;
    egui::ScrollArea::vertical().id_salt("rule-editor").auto_shrink([false, false]).show(o, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        if ed.json_tab {
            changed |= code_box(ui, l, pal, "json", &mut ed.json, 24, false, &ed.json_err.as_ref().map(|e| vec![e.line]).unwrap_or_default(), l.bad);
            if let Some(e) = &ed.json_err {
                ui.label(egui::RichText::new(json_error(e)).font(kit::sans(T_SMALL)).color(l.bad));
            }
        } else {
            form(ui, l, fx, ed, pal, &mut changed, &mut tree_anchor, &mut kinds_anchor);
        }
        ui.add_space(8.0);
        // a JSON error is shown under the text already
        if !(ed.json_tab && ed.json_err.is_some()) {
            result(ui, l, ed);
        }
    });
    if changed && ed.json_tab {
        ed.json_err = rf::parse_json(&ed.json).err();
    }
    if test {
        ed.start_test(ctx);
    }
    if let Some(a) = tree_anchor {
        let code = ed.form.bad.first().cloned().unwrap_or_default();
        r.tree = rf::tree_text(&code);
        r.tree_open = true;
        r.kinds_open = false;
        ctx.data_mut(|d| d.insert_temp(id("rule-tree-a"), a));
    }
    if let Some(a) = kinds_anchor {
        r.kinds_open = true;
        r.tree_open = false;
        ctx.data_mut(|d| d.insert_temp(id("rule-kinds-a"), a));
    }
    if save {
        match r.save(ctx) {
            Ok(name) => {
                toasts.push((true, tr("Правило сохранено").to_string(), name));
                if let Some(t) = r.pending.take() {
                    // the file just saved is read by the list on another thread: open the other one when it is there
                    if let Target::File(p) = &t {
                        let f = rf::read_file(p);
                        r.ed = Some(Editor::open(&f));
                    } else {
                        r.open(t, ctx);
                    }
                }
            }
            Err(e) => {
                r.pending = None;
                toasts.push((false, tr("Не удалось сохранить").to_string(), e));
            }
        }
    }
    // the tree of the first bad example and the node kinds, in floating cards
    let a: Option<Rect> = ctx.data(|d| d.get_temp(id("rule-tree-a")));
    if let Some(a) = a {
        let text = r.tree.clone();
        kit::popover(ctx, fx, id("rule-tree"), &mut r.tree_open, a, true, 560.0, |ui| {
            ui.label(egui::RichText::new(tr("Дерево разбора первого плохого примера")).font(kit::medium(T_SMALL)).color(l.text));
            egui::ScrollArea::both().max_height(380.0).show(ui, |ui| {
                ui.label(egui::RichText::new(&text).font(kit::mono(11.5)).color(l.text2));
            });
            false
        });
    }
    let a: Option<Rect> = ctx.data(|d| d.get_temp(id("rule-kinds-a")));
    if let Some(a) = a {
        let q = &mut r.kinds_query;
        kit::popover(ctx, fx, id("rule-kinds"), &mut r.kinds_open, a, true, 360.0, |ui| {
            kit::search(ui, id("rule-kinds-q"), q, tr("Вид узла"), 336.0);
            let ql = q.to_lowercase();
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for k in rf::node_kinds().iter().filter(|k| ql.is_empty() || k.contains(&ql)) {
                    ui.label(egui::RichText::new(k).font(kit::mono(11.5)).color(l.text2));
                }
            });
            false
        });
    }
}

/// The form of a rule.
#[allow(clippy::too_many_arguments)]
fn form(ui: &mut egui::Ui, l: &Look, fx: &Fx, ed: &mut Editor, pal: &Palette, changed: &mut bool, tree_anchor: &mut Option<Rect>, kinds_anchor: &mut Option<Rect>) {
    let f = &mut ed.form;
    let mut menu_anchor = None;
    ui.columns(2, |c| {
        label(&mut c[0], l, tr("Ключ"));
        *changed |= field(&mut c[0], &mut f.key, false).on_hover_text(tr("Только буквы, цифры и _; так правило называется в отчёте")).changed();
        label(&mut c[1], l, tr("Название"));
        *changed |= field(&mut c[1], &mut f.name, false).changed();
    });
    ui.add_space(4.0);
    ui.columns(2, |c| {
        label(&mut c[0], l, tr("Уровень"));
        *changed |= kit::segmented(&mut c[0], id("rule-level"), &mut f.error, &[(true, tr("Ошибка")), (false, tr("Предупреждение"))]);
        label(&mut c[1], l, tr("Модули (пусто — все)"));
        c[1].horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let mut drop = None;
            for (i, m) in f.modules.iter().enumerate() {
                if kit::btn(module_name(m)).small().icon(icons::X).tip(tr("Убрать")).show(ui).clicked() {
                    drop = Some(i);
                }
            }
            if let Some(i) = drop {
                f.modules.remove(i);
                *changed = true;
            }
            let r = kit::btn(tr("добавить")).small().ghost().icon(icons::PLUS).show(ui);
            if r.clicked() {
                ed.module_menu = !ed.module_menu;
            }
            menu_anchor = Some(r.rect);
        });
    });
    if let Some(a) = menu_anchor {
        let mods = &mut f.modules;
        kit::popover(ui.ctx(), fx, id("rule-mod-menu"), &mut ed.module_menu, a, false, 280.0, |ui| {
            let mut close = false;
            for k in rf::MODULE_KINDS {
                if !mods.iter().any(|m| m == k) && kit::menu_item(ui, None, module_name(k), None).clicked() {
                    mods.push(k.to_string());
                    *changed = true;
                    close = true;
                }
            }
            close
        });
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        label(ui, l, tr("Как искать"));
        ui.add_space(8.0);
        *changed |= kit::segmented(ui, id("rule-how"), &mut f.how, &[(How::Query, tr("Дерево разбора")), (How::Regex, tr("Регулярное выражение"))]);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if f.how == How::Query {
                let k = link(ui, l, tr("Виды узлов")).on_hover_text(tr("Все виды узлов грамматики BSL"));
                if k.clicked() {
                    *kinds_anchor = Some(k.rect);
                }
                let t = link(ui, l, tr("Дерево примера")).on_hover_text(tr("Дерево разбора первого плохого примера: по нему пишется запрос"));
                if t.clicked() {
                    *tree_anchor = Some(t.rect);
                }
            }
        });
    });
    *changed |= code_box(ui, l, pal, "pattern", &mut f.pattern, 4, false, &[], l.bad);
    if f.how == How::Query {
        ui.label(egui::RichText::new(tr("Найденный узел помечается @hit; другие захваты (@name) можно вставить в сообщение")).font(kit::sans(T_META)).color(l.text3));
    }
    ui.add_space(6.0);
    label(ui, l, tr("Сообщение — {text}: найденный текст, {имя}: текст захвата @имя"));
    *changed |= field(ui, &mut f.message, false).changed();
    ui.add_space(8.0);

    // the examples: the result of the last check against each
    let stale = ed.stale();
    let results: Vec<ExampleResult> = match ed.test.as_ref().map(|(_, r)| r) {
        Some(Ok(v)) => v.clone(),
        _ => vec![],
    };
    let f = &mut ed.form;
    ui.columns(2, |c| {
        for (col, bad) in [(0usize, true), (1usize, false)] {
            let ui = &mut c[col];
            label(ui, l, if bad { tr("Должно найти — плохой код") } else { tr("Не должно найти — хороший код") });
            let list = if bad { &mut f.bad } else { &mut f.good };
            let mut drop = None;
            for (i, code) in list.iter_mut().enumerate() {
                let res = results.iter().find(|e| e.bad == bad && e.index == i);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(trf("Пример {}", &[&(i + 1)])).font(kit::sans(T_SMALL)).color(l.text2));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kit::icon_btn(icons::X, tr("Убрать пример")).small().show(ui).clicked() {
                            drop = Some(i);
                        }
                        if let Some(e) = res {
                            let (text, glyph, color) = match (e.bad, e.found.len()) {
                                (true, 0) => (tr("не найдено").to_string(), icons::X, l.bad),
                                (true, n) => (trf("найдено {}", &[&n]), icons::CHECK, l.ok),
                                (false, 0) => (tr("чисто").to_string(), icons::CHECK, l.ok),
                                (false, _) => (trf("найдено в строке {}", &[&e.found[0].0]), icons::X, l.bad),
                            };
                            let (rect, _) = ui.allocate_exact_size(vec2(150.0, 24.0), Sense::hover());
                            badge(ui.painter(), l, rect.right(), rect.center().y, Some(glyph), &text, if stale { l.text3 } else { color });
                        }
                    });
                });
                let marks: Vec<usize> = res.map(|e| e.found.iter().map(|(n, _)| *n).collect()).unwrap_or_default();
                *changed |= code_box(ui, l, pal, ("ex", bad, i), code, 2, true, &marks, if bad { l.ok } else { l.bad });
                ui.add_space(4.0);
            }
            if let Some(i) = drop {
                list.remove(i);
                *changed = true;
            }
            if kit::btn(tr("пример")).small().ghost().icon(icons::PLUS).show(ui).clicked() {
                list.push(String::new());
                *changed = true;
            }
        }
    });
}

/// The result of the last check of the examples, one line with what to fix.
fn result(ui: &mut egui::Ui, l: &Look, ed: &Editor) {
    if ed.testing.is_some() {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(14.0).color(l.text3));
            ui.label(egui::RichText::new(tr("Проверяю примеры…")).font(kit::sans(T_SMALL)).color(l.text2));
        });
        return;
    }
    let Some((_, res)) = &ed.test else { return };
    let stale = ed.stale();
    match res {
        Err(e) => banner(ui, l.bad, icons::CIRCLE_ALERT, |ui| {
            ui.label(egui::RichText::new(tr("Правило не загружается")).font(kit::medium(T_SMALL)).color(l.text));
            ui.add(egui::Label::new(egui::RichText::new(rule_error(e)).font(kit::sans(T_SMALL)).color(l.text)).wrap());
        }),
        Ok(ex) if ex.is_empty() => banner(ui, l.warn, icons::INFO, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(tr("Примеров нет: добавьте плохой и хороший код, чтобы правило проверяло себя.")).font(kit::sans(T_SMALL)).color(l.text)).wrap());
        }),
        Ok(ex) => {
            let ok = ex.iter().filter(|e| e.pass()).count();
            let all_ok = ok == ex.len();
            banner(ui, if all_ok { l.ok } else { l.bad }, if all_ok { icons::CHECK } else { icons::CIRCLE_ALERT }, |ui| {
                let head = if all_ok { trf("Все примеры прошли: {} из {}.", &[&ok, &ex.len()]) } else { trf("{} из {} примеров прошли.", &[&ok, &ex.len()]) };
                ui.label(egui::RichText::new(head).font(kit::medium(T_SMALL)).color(l.text));
                for e in ex.iter().filter(|e| !e.pass()) {
                    let t = if e.bad {
                        trf("Плохой пример {} не найден: поправьте поиск или сам пример.", &[&(e.index + 1)])
                    } else {
                        trf("Хороший пример {} найден в строке {}: {}", &[&(e.index + 1), &e.found[0].0, &e.found[0].1])
                    };
                    ui.add(egui::Label::new(egui::RichText::new(t).font(kit::sans(T_SMALL)).color(l.text)).wrap());
                }
                if stale {
                    ui.label(egui::RichText::new(tr("Правило изменено после проверки: нажмите «Проверить правило»")).font(kit::sans(T_META)).color(l.text3));
                }
            });
        }
    }
}
