//! studio (ST-18): the Reader on sources (XML dump or EDT project) shows an object as in the Designer — its main
//! properties, attributes with types and filling checks, tabular sections, forms and modules — and a form as a
//! sketch with the tree of its elements and the properties of the chosen one on the right. Read only; the files are
//! read by background jobs ([`crate::srcmeta`]) and kept until another object or form is chosen.
use crate::code::FormMode;
use crate::i18n::{tr, trf};
use crate::jobs::Job;
use crate::kit;
use crate::srcmeta::{self, ElProp};
use crate::theme::{self, alpha, Look, S2, S3, S4};
use crate::{icons, App};
use eframe::egui::{self, pos2, vec2, Rect, RichText, Sense, Stroke, StrokeKind};
use onec_1cd::bsl::{Block, BlockKind};
use onec_1cd::forms::{Element, Kind};
use onec_1cd::modules::Module;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const ROW_H: f32 = 28.0;

/// Names with their values: properties of an element as the window shows them.
type Pairs = Vec<(String, String)>;

/// The object being shown: its key, and what was read of it or why it could not be.
pub type SrcObject = ((String, String), Result<Arc<srcmeta::Object>, String>);

/// «12.07.2026» from a time of a file.
fn day(t: std::time::SystemTime) -> Option<String> {
    let secs = t.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    // days to a civil date (H. Hinnant)
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    Some(format!("{d:02}.{m:02}.{y}"))
}

/// studio (ST-18): what «В редакторе» asks 1Studio to open: the folder of the sources, the file, and whether the
/// form is shown first (a module of a form).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToEditor {
    pub root: PathBuf,
    pub file: PathBuf,
    pub form: bool,
}

/// What «В редакторе» opens for an object: its object module, else its manager module, else another module of its
/// own that is not a form's, else its description (`xml`: the .xml of the dump or the .mdo of EDT).
pub fn object_target(xml: &Path, mods: &[Module], own: &[usize]) -> PathBuf {
    let own = || own.iter().filter_map(|&i| mods.get(i));
    let kind = |k: &str| own().find(|m| m.kind == k);
    kind("Модуль объекта")
        .or_else(|| kind("Модуль менеджера"))
        .or_else(|| own().find(|m| !is_form(m)))
        .map_or_else(|| xml.to_path_buf(), |m| PathBuf::from(&m.file))
}

/// What «В редакторе» opens for a module: its file; the module of a form opens with the form shown.
pub fn module_target(m: &Module) -> (PathBuf, bool) {
    (PathBuf::from(&m.file), is_form(m))
}

fn is_form(m: &Module) -> bool {
    m.kind.starts_with("Форма ") || m.kind == "Модуль формы"
}

/// Opens a file with the program the system has for it (the Reader alone has no editor of its own).
fn open_with_system(path: &Path) {
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(opener).arg(path).spawn();
}

/// The path of `file` under the sources, with forward slashes.
fn rel(dir: &Path, file: &Path) -> String {
    file.strip_prefix(dir).unwrap_or(file).to_string_lossy().replace('\\', "/")
}

/// A title over a block: «Реквизиты  8».
fn head(ui: &mut egui::Ui, l: &Look, title: &str, count: Option<usize>, extra: Option<&str>) {
    ui.horizontal(|ui| {
        ui.add(egui::Label::new(RichText::new(title).font(kit::medium(theme::T_SMALL)).color(l.text2)).truncate());
        if let Some(n) = count {
            ui.label(RichText::new(kit::num(n as u64)).font(kit::mono(11.5)).color(l.text3));
        }
        if let Some(e) = extra {
            ui.label(RichText::new(e).font(kit::sans(theme::T_META)).color(l.text3));
        }
    });
    ui.add_space(6.0);
}

/// A row of a table drawn as hairline-separated columns: (text, font, colour) at fractions of the width.
fn row(ui: &mut egui::Ui, l: &Look, cells: &[(&str, egui::FontId, egui::Color32, f32)], sense: Sense) -> egui::Response {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, ROW_H), sense);
    let p = ui.painter();
    if resp.hovered() && sense.senses_click() {
        p.rect_filled(r, 4.0, alpha(l.text, 0.05));
    }
    let mut x = r.left();
    for (k, (text, font, color, frac)) in cells.iter().enumerate() {
        let cw = if k + 1 == cells.len() { r.right() - x } else { w * frac };
        kit::line(p, x, r.center().y, text, font.clone(), *color, cw - 10.0);
        x += cw;
    }
    kit::hairline(p, r.x_range(), r.bottom() - 0.5, l);
    resp
}

/// A note with an icon in a dashed frame: what the Reader cannot show, or how it read the file.
pub fn note(ui: &mut egui::Ui, l: &Look, icon: char, tint: egui::Color32, title: &str, text: &str) {
    let w = ui.available_width();
    let galley = ui.painter().layout(
        text.to_string(),
        kit::sans(theme::T_SMALL),
        l.text2,
        w - 56.0,
    );
    let tg = ui.painter().layout(title.to_string(), kit::medium(theme::T_SMALL), l.text, w - 56.0);
    let h = tg.size().y + galley.size().y + 4.0 + 2.0 * S3;
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 8.0, alpha(tint, 0.06));
    dashed(p, r, alpha(tint, 0.45));
    kit::icon(p, pos2(r.left() + 20.0, r.top() + S3 + 9.0), icon, 15.0, tint);
    let top = r.top() + S3;
    p.galley(pos2(r.left() + 40.0, top), tg.clone(), l.text);
    p.galley(pos2(r.left() + 40.0, top + tg.size().y + 4.0), galley, l.text2);
}

/// A dashed frame around `r`.
pub fn dashed(p: &egui::Painter, r: Rect, color: egui::Color32) {
    let s = Stroke::new(1.0, color);
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(egui::Shape::dashed_line(&pts, s, 5.0, 4.0));
}

impl App {
    /// «В редакторе»: inside 1Studio the file goes to its «Редактор» ([`App::to_editor`]) and the answer is true;
    /// the Reader alone answers false.
    pub fn hand_to_editor(&mut self, root: PathBuf, file: PathBuf, form: bool) -> bool {
        if !self.embedded {
            return false;
        }
        self.to_editor = Some(ToEditor { root, file, form });
        true
    }

    /// The button «В редакторе» of a head (laid out right to left): the file goes to «Редактор» of 1Studio, or
    /// the Reader alone opens it with the system.
    pub fn editor_button(&mut self, ui: &mut egui::Ui, file: PathBuf, form: bool) {
        let Some(db) = self.db.clone() else { return };
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let tip = if self.embedded {
            trf("Открыть {} в разделе «Редактор», чтобы править", &[&name])
        } else {
            trf("Открыть {} программой системы", &[&name])
        };
        if kit::btn(tr("В редакторе")).icon(icons::BRACES).small().tip(&tip).show(ui).clicked() && !self.hand_to_editor(db.path.clone(), file.clone(), form) {
            open_with_system(&file);
        }
    }

    /// studio: the page of an object of the sources; false when it has no file of its own (then what is known
    /// of it by name is shown).
    pub fn source_object_page(&mut self, ui: &mut egui::Ui, class: &str, object: &str, own: &[usize]) -> bool {
        let ctx = ui.ctx().clone();
        let l = self.look.clone();
        let Some(db) = self.db.clone() else { return false };
        let key = (class.to_string(), object.to_string());
        // the result of the reading
        if let Some((k, job)) = self.code.src_obj_job.as_mut() {
            if let Some(r) = job.poll() {
                let k = k.clone();
                let r = r.map(Arc::new).map_err(|e| format!("{e:#}"));
                match &r {
                    Err(e) => {
                        self.code.src_bad.insert(k.clone(), e.clone());
                    }
                    Ok(_) => {
                        self.code.src_bad.remove(&k);
                    }
                }
                self.code.src_obj = Some((k, r));
                self.code.src_obj_job = None;
            }
        }
        let have = self.code.src_obj.as_ref().is_some_and(|(k, _)| *k == key);
        let running = self.code.src_obj_job.as_ref().is_some_and(|(k, _)| *k == key);
        if !have && !running {
            let Some(file) = srcmeta::object_file(&db.path, class, object) else {
                return false;
            };
            self.code.src_std = false;
            self.code.src_other = false;
            self.code.src_open_ts.clear();
            self.code.src_obj_job = Some((key.clone(), Job::spawn(&ctx, tr("чтение описания объекта"), move |_| srcmeta::read_object(&file))));
        }
        let (icon, tint) = crate::code::class_mark(class);
        let o = match self.code.src_obj.as_ref().filter(|(k, _)| *k == key).map(|(_, r)| r.clone()) {
            Some(Ok(o)) => o,
            Some(Err(e)) => {
                // the XML that is not read can still be put right in «Редактор»
                let mods = self.code.modules.clone().unwrap_or_default();
                let edit = srcmeta::object_file(&db.path, class, object).map(|x| object_target(&x, &mods, own));
                self.object_head(ui, &l, icon, tint, &format!("{class}.{object}"), "", edit);
                ui.add_space(S4);
                note(ui, &l, icons::CIRCLE_ALERT, l.bad, tr("XML не читается"), &trf("{}. Модули объекта по-прежнему открываются в дереве слева.", &[&e]));
                return true;
            }
            None => {
                self.object_head(ui, &l, icon, tint, &format!("{class}.{object}"), "", None);
                ui.add_space(S4);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(tr("Читаю описание объекта…")).font(kit::sans(theme::T_SMALL)).color(l.text2));
                });
                return true;
            }
        };
        let title = match srcmeta::pretty_ref(&format!("{}.{}", o.kind, o.name)) {
            t if t.starts_with(&o.kind) => format!("{class}.{}", o.name),
            t => t,
        };
        let mut sub = rel(&db.path, &o.file);
        if let Some(d) = std::fs::metadata(&o.file).ok().and_then(|m| m.modified().ok()).and_then(day) {
            sub = trf("{} · изменён {}", &[&sub, &d]);
        }
        let mods = self.code.modules.clone().unwrap_or_default();
        self.object_head(ui, &l, icon, tint, &title, &sub, Some(object_target(&o.file, &mods, own)));
        ui.add_space(S3);
        let mut open: Option<(usize, FormMode)> = None;
        let mut toggles: (bool, bool) = (false, false);
        let mut ts_toggle: Option<String> = None;
        let subsystems: Vec<String> = self
            .meta
            .clone()
            .map(|meta| {
                let key = format!("{class}.{object}");
                meta.subsystem_paths()
                    .into_iter()
                    .filter(|(p, _)| meta.find(p).is_some_and(|s| s.content.contains(&key)))
                    .map(|(p, _)| p)
                    .collect()
            })
            .unwrap_or_default();
        let wide = ui.available_width() >= 720.0;
        egui::ScrollArea::vertical().id_salt(("src-object", class, object)).auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let w = ui.available_width();
            let left_w = if wide { (w - S6()) * 0.48 } else { w };
            // the main properties on the left; what the object holds — attributes, tabular sections, forms and
            // modules — on the right, so the forms stay in sight however long the list of properties is
            let left = |ui: &mut egui::Ui, toggles: &mut (bool, bool)| {
                ui.set_width(left_w);
                self.main_props(ui, &l, &o, &subsystems, toggles);
            };
            let right = |ui: &mut egui::Ui, open: &mut Option<(usize, FormMode)>, toggles: &mut (bool, bool), ts_toggle: &mut Option<String>| {
                ui.set_width(if wide { w - left_w - S6() } else { w });
                self.fields_block(ui, &l, &o, class, toggles, ts_toggle);
                ui.add_space(S4);
                head(ui, &l, tr("Формы и модули"), None, None);
                self.forms_and_modules(ui, &o, &mods, own, open);
            };
            if wide {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| left(ui, &mut toggles));
                    ui.add_space(S6());
                    ui.vertical(|ui| right(ui, &mut open, &mut toggles, &mut ts_toggle));
                });
            } else {
                left(ui, &mut toggles);
                ui.add_space(S4);
                right(ui, &mut open, &mut toggles, &mut ts_toggle);
            }
            if !o.other.is_empty() && self.code.src_other {
                ui.add_space(S4);
                let keys: Vec<&str> = o.other.iter().map(|p| p.key.as_str()).collect();
                let shown: String = keys.iter().take(6).copied().collect::<Vec<_>>().join(", ");
                let more = if keys.len() > 6 { "…" } else { "" };
                note(
                    ui,
                    &l,
                    icons::INFO,
                    l.accent,
                    &trf("Свойств показано как в XML: {}", &[&keys.len()]),
                    &trf("{}{}: их русских названий пока нет в справочнике свойств Читателя.", &[&shown, &more]),
                );
            }
        });
        if toggles.0 {
            self.code.src_std = !self.code.src_std;
        }
        if toggles.1 {
            self.code.src_other = !self.code.src_other;
        }
        if let Some(t) = ts_toggle {
            if !self.code.src_open_ts.remove(&t) {
                self.code.src_open_ts.insert(t);
            }
        }
        if let Some((i, mode)) = open {
            self.code_go(i, 0, false);
            self.code.form_mode = mode;
        }
        true
    }

    /// The head of an object: the mark of its class, its name, the file it comes from.
    /// `edit`: the file «В редакторе» opens, at the right.
    #[allow(clippy::too_many_arguments)]
    fn object_head(&mut self, ui: &mut egui::Ui, l: &Look, icon: char, tint: egui::Color32, title: &str, sub: &str, edit: Option<PathBuf>) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
            ui.painter().rect_filled(r, 9.0, alpha(tint, 0.16));
            kit::icon(ui.painter(), r.center(), icon, 18.0, tint);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new(title).font(kit::medium(theme::T_TITLE)).color(l.text));
                if !sub.is_empty() {
                    ui.label(RichText::new(sub).font(kit::sans(theme::T_META)).color(l.text3));
                }
            });
            if let Some(file) = edit {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.editor_button(ui, file, false));
            }
        });
    }

    /// «Основные»: name, synonym, comment, the named properties, the subsystems; the rest behind a link.
    fn main_props(&self, ui: &mut egui::Ui, l: &Look, o: &srcmeta::Object, subsystems: &[String], toggles: &mut (bool, bool)) {
        head(ui, l, tr("Основные"), None, None);
        let k_font = kit::sans(theme::T_SMALL);
        let v_font = kit::sans(theme::T_SMALL);
        let dash = "—".to_string();
        let mut rows: Vec<(String, String)> = vec![
            (tr("Имя").into(), o.name.clone()),
            (tr("Синоним").into(), if o.synonym.is_empty() { dash.clone() } else { o.synonym.clone() }),
            (tr("Комментарий").into(), if o.comment.is_empty() { dash.clone() } else { o.comment.clone() }),
        ];
        for p in &o.props {
            let title = srcmeta::prop_title(&p.key).unwrap_or(&p.key);
            let value = p.value.split(", ").map(srcmeta::prop_value).collect::<Vec<_>>().join(", ");
            rows.push((title.to_string(), value));
        }
        rows.push((tr("Подсистемы").into(), if subsystems.is_empty() { dash.clone() } else { subsystems.join(", ") }));
        for (k, v) in &rows {
            let r = row(ui, l, &[(k, k_font.clone(), l.text2, 0.52), (v, v_font.clone(), l.text, 0.48)], Sense::hover());
            if v.chars().count() > 26 || k.chars().count() > 24 {
                kit::tip(r, &format!("{k}: {v}"));
            }
        }
        if self.code.src_other {
            for p in &o.other {
                let value = p.value.split(", ").map(srcmeta::prop_value).collect::<Vec<_>>().join(", ");
                row(ui, l, &[(&p.key, kit::mono(12.0), l.text3, 0.52), (&value, v_font.clone(), l.text2, 0.48)], Sense::hover());
            }
        }
        if !o.other.is_empty() {
            ui.add_space(4.0);
            let text = if self.code.src_other {
                tr("скрыть свойства без русского названия").to_string()
            } else {
                trf("ещё {} свойств — как в XML", &[&o.other.len()])
            };
            if ui.link(RichText::new(text).font(kit::sans(theme::T_META)).color(l.accent)).clicked() {
                toggles.1 = true;
            }
        }
    }

    /// Chips of the forms (the main one marked) and of the modules of the object; a click opens it.
    fn forms_and_modules(&self, ui: &mut egui::Ui, o: &srcmeta::Object, mods: &[onec_1cd::modules::Module], own: &[usize], open: &mut Option<(usize, FormMode)>) {
        let l = &self.look;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for f in &o.forms {
                let module = own.iter().copied().find(|&i| mods[i].kind.strip_prefix("Форма ") == Some(f.as_str()));
                let main = o.main_forms.iter().any(|m| m == f);
                let label = if main { trf("{} · основная", &[f]) } else { f.clone() };
                let b = kit::btn(&label).icon(icons::LAYOUT_GRID).small().enabled(module.is_some());
                let b = if module.is_none() { b.tip(tr("У формы нет модуля: в Читателе она пока не открывается")) } else { b.tip(tr("Открыть эскиз формы")) };
                if b.show(ui).clicked() {
                    if let Some(i) = module {
                        *open = Some((i, FormMode::Form));
                    }
                }
            }
            for &i in own {
                let m = &mods[i];
                if m.kind.starts_with("Форма ") {
                    continue;
                }
                if kit::btn(&m.kind).icon(icons::BRACES).small().show(ui).clicked() {
                    *open = Some((i, FormMode::Code));
                }
            }
            if o.forms.is_empty() && own.is_empty() {
                ui.label(RichText::new(tr("У объекта нет форм и модулей.")).font(kit::sans(theme::T_SMALL)).color(l.text2));
            }
        });
    }

    /// Attributes (standard ones behind a link), tabular sections, dimensions, resources, values.
    fn fields_block(&self, ui: &mut egui::Ui, l: &Look, o: &srcmeta::Object, class: &str, toggles: &mut (bool, bool), ts_toggle: &mut Option<String>) {
        let std = onec_1cd::objects::standard(class);
        let fields = |ui: &mut egui::Ui, title: &str, items: &[srcmeta::Field], std: &[(&str, &str)], toggles: &mut (bool, bool)| {
            ui.horizontal(|ui| {
                let extra = (!std.is_empty() && !self.code.src_std).then(|| tr("стандартные скрыты"));
                head(ui, l, title, Some(items.len()), extra);
                if !std.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let t = if self.code.src_std { tr("скрыть стандартные") } else { tr("показать стандартные") };
                        if ui.link(RichText::new(t).font(kit::sans(theme::T_META)).color(l.accent)).clicked() {
                            toggles.0 = true;
                        }
                    });
                }
            });
            let small = kit::sans(theme::T_META);
            if items.is_empty() && !self.code.src_std {
                ui.label(RichText::new(tr("Своих реквизитов нет.")).font(kit::sans(theme::T_SMALL)).color(l.text2));
                return;
            }
            row(ui, l, &[(tr("Имя"), small.clone(), l.text3, 0.36), (tr("Тип"), small.clone(), l.text3, 0.46), (tr("Проверка"), small, l.text3, 0.18)], Sense::hover());
            if self.code.src_std {
                for (n, t) in std {
                    row(ui, l, &[(n, kit::sans(theme::T_SMALL), l.text3, 0.36), (t, kit::sans(theme::T_SMALL), l.text3, 0.46), ("—", kit::sans(theme::T_SMALL), l.text3, 0.18)], Sense::hover());
                }
            }
            for f in items {
                let r = row(ui, l, &[(&f.name, kit::medium(theme::T_SMALL), l.text, 0.36), (&f.typ, kit::sans(theme::T_SMALL), l.text2, 0.46), ("", kit::sans(theme::T_SMALL), l.text3, 0.18)], Sense::hover());
                // the check: a chip, or a dash
                let x = r.rect.left() + r.rect.width() * 0.82;
                if f.check {
                    kit::chip_at(ui.painter(), pos2(x, r.rect.center().y), tr("ошибка"), l.warn);
                } else {
                    kit::line(ui.painter(), x, r.rect.center().y, "—", kit::sans(theme::T_SMALL), l.text3, 20.0);
                }
                let mut tip = String::new();
                if !f.synonym.is_empty() && f.synonym != f.name {
                    tip = f.synonym.clone();
                }
                if !f.comment.is_empty() {
                    tip = if tip.is_empty() { f.comment.clone() } else { format!("{tip}\n{}", f.comment) };
                }
                if f.check {
                    tip = if tip.is_empty() { tr("Проверка заполнения: выдавать ошибку").to_string() } else { format!("{tip}\n{}", tr("Проверка заполнения: выдавать ошибку")) };
                }
                if f.typ.chars().count() > 28 {
                    tip = if tip.is_empty() { f.typ.clone() } else { format!("{tip}\n{}", f.typ) };
                }
                if !tip.is_empty() {
                    kit::tip(r, &tip);
                }
            }
        };
        let has_attrs = !o.attributes.is_empty() || !std.is_empty() || (o.dimensions.is_empty() && o.resources.is_empty() && o.values.is_empty());
        if !o.dimensions.is_empty() {
            fields(ui, tr("Измерения"), &o.dimensions, &[], toggles);
            ui.add_space(S4);
        }
        if !o.resources.is_empty() {
            fields(ui, tr("Ресурсы"), &o.resources, &[], toggles);
            ui.add_space(S4);
        }
        if has_attrs {
            fields(ui, tr("Реквизиты"), &o.attributes, std, toggles);
        }
        if !o.values.is_empty() {
            ui.add_space(S4);
            head(ui, l, tr("Значения"), Some(o.values.len()), None);
            for v in &o.values {
                row(ui, l, &[(&v.name, kit::medium(theme::T_SMALL), l.text, 0.45), (&v.synonym, kit::sans(theme::T_SMALL), l.text2, 0.55)], Sense::hover());
            }
        }
        if !o.tabular.is_empty() {
            ui.add_space(S4);
            head(ui, l, tr("Табличные части"), Some(o.tabular.len()), None);
            for t in &o.tabular {
                let open = self.code.src_open_ts.contains(&t.name);
                let summary = t.columns.iter().map(|c| format!("{}: {}", c.name, c.typ)).collect::<Vec<_>>().join(" · ");
                let r = row(ui, l, &[(&t.name, kit::medium(theme::T_SMALL), l.text, 0.36), (&summary, kit::sans(theme::T_SMALL), l.text2, 0.64)], Sense::click());
                let r = kit::tip(r, if open { tr("Свернуть колонки") } else { tr("Показать колонки") }).on_hover_cursor(egui::CursorIcon::PointingHand);
                if r.clicked() {
                    *ts_toggle = Some(t.name.clone());
                }
                if open {
                    for c in &t.columns {
                        let name = format!("    {}", c.name);
                        row(ui, l, &[(&name, kit::sans(theme::T_SMALL), l.text2, 0.36), (&c.typ, kit::sans(theme::T_SMALL), l.text3, 0.46), (if c.check { tr("ошибка") } else { "—" }, kit::sans(theme::T_META), l.text3, 0.18)], Sense::hover());
                    }
                }
            }
        }
    }

    // ---------- forms ----------

    /// Starts reading the form of module `i` of the sources, or takes what was read: the elements go to the
    /// layout every view of the form uses, the rest stays for the column of the tree and the properties.
    pub fn src_form_poll(&mut self, ctx: &egui::Context, i: usize, module: &onec_1cd::modules::Module) {
        if let Some((k, job)) = self.code.src_form_job.as_mut() {
            if let Some(r) = job.poll() {
                let k = *k;
                self.code.src_form_job = None;
                let r = r.map(Arc::new).map_err(|e| format!("{e:#}"));
                self.code.form = Some((k, r.as_ref().map(|f| Arc::new(f.els.clone())).map_err(Clone::clone)));
                self.code.pages.clear();
                self.code.src_form = Some((k, r));
            }
        }
        let have = self.code.src_form.as_ref().is_some_and(|(k, _)| *k == i);
        let running = self.code.src_form_job.as_ref().is_some_and(|(k, _)| *k == i);
        if have || running {
            return;
        }
        self.code.form_sel = None;
        self.code.form_tree_closed.clear();
        match srcmeta::form_file(Path::new(&module.file)) {
            Some(file) => {
                self.code.src_form_job = Some((i, Job::spawn(ctx, tr("чтение формы"), move |_| srcmeta::read_form(&file))));
            }
            None => {
                let e = tr("рядом с модулем нет описания формы (Form.xml или Form.form)").to_string();
                self.code.form = Some((i, Err(e.clone())));
                self.code.src_form = Some((i, Err(e)));
            }
        }
    }

    /// The form of the sources being shown, when it was read.
    pub fn src_form_of(&self, i: usize) -> Option<Arc<srcmeta::Form>> {
        match &self.code.src_form {
            Some((k, Ok(f))) if *k == i => Some(f.clone()),
            _ => None,
        }
    }

    /// The column right of the sketch: the tree of elements and the properties of the chosen one (or the events
    /// of the form); a handler opens its method in the module.
    pub fn form_side(&mut self, ui: &mut egui::Ui, f: &srcmeta::Form, blocks: &[Block], rect: Rect) {
        let l = self.look.clone();
        let tree_h = (rect.height() * 0.52).max(180.0);
        let tree_r = Rect::from_min_size(rect.min, vec2(rect.width(), tree_h));
        let props_r = Rect::from_min_max(pos2(rect.left(), tree_r.bottom() + S3), rect.max);
        let mut pick: Option<String> = None;
        let mut fold: Option<String> = None;
        let mut go: Option<String> = None;
        for (r, top) in [(tree_r, true), (props_r, false)] {
            ui.painter().rect_filled(r, l.r_card().min(10.0), alpha(l.text, 0.03));
            ui.painter().rect_stroke(r, l.r_card().min(10.0), Stroke::new(1.0, l.hair), StrokeKind::Inside);
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(S3)).layout(egui::Layout::top_down(egui::Align::Min)));
            inner.set_clip_rect(r.shrink(2.0));
            if top {
                head(&mut inner, &l, tr("Элементы"), Some(f.count()), None);
                egui::ScrollArea::vertical().id_salt("src-form-tree").auto_shrink(false).show(&mut inner, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    self.tree_rows(ui, &l, f, &f.els, 0, &mut pick, &mut fold);
                });
            } else {
                egui::ScrollArea::vertical().id_salt("src-form-props").auto_shrink(false).show(&mut inner, |ui| {
                    self.element_props(ui, &l, f, &mut go);
                });
            }
        }
        if let Some(p) = pick {
            self.code.form_sel = Some(p);
        }
        if let Some(k) = fold {
            if !self.code.form_tree_closed.remove(&k) {
                self.code.form_tree_closed.insert(k);
            }
        }
        if let Some(name) = go {
            match blocks.iter().find(|b| matches!(b.kind, BlockKind::Procedure | BlockKind::Function) && b.name.eq_ignore_ascii_case(&name)) {
                Some(b) => {
                    self.code.form_mode = FormMode::Code;
                    self.code.scroll_to = Some(b.start);
                    self.code.pending_flash(b.start);
                }
                None => self.toasts.push(
                    ui.ctx(),
                    kit::Tone::Info,
                    trf("Обработчик «{}»", &[&name]),
                    tr("В модуле формы нет такого метода"),
                ),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn tree_rows(&self, ui: &mut egui::Ui, l: &Look, f: &srcmeta::Form, els: &[Element], depth: usize, pick: &mut Option<String>, fold: &mut Option<String>) {
        for e in els {
            let info = f.info.get(&e.name);
            let stub = info.is_some_and(|i| i.stub);
            let has_kids = !e.children.is_empty();
            let open = !self.code.form_tree_closed.contains(&e.name);
            let on = self.code.form_sel.as_deref() == Some(e.name.as_str());
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
            let p = ui.painter();
            if on {
                p.rect_filled(r, 6.0, l.selected());
            } else if resp.hovered() {
                p.rect_filled(r, 6.0, alpha(l.text, 0.05));
            }
            let mut x = r.left() + 4.0 + depth as f32 * 14.0;
            let y = r.center().y;
            if has_kids {
                kit::icon(p, pos2(x + 6.0, y), if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, 11.0, l.text3);
            }
            x += 16.0;
            let glyph = if stub {
                icons::TRIANGLE_ALERT
            } else {
                match e.kind {
                    Kind::Table => icons::TABLE_2,
                    Kind::Pages | Kind::Page => icons::FOLDER,
                    Kind::Group { .. } => icons::LAYERS,
                    Kind::CommandBar | Kind::ButtonGroup | Kind::Submenu | Kind::Button | Kind::Hyperlink => icons::MOUSE_POINTER_CLICK,
                    Kind::Picture | Kind::Image => icons::IMAGE,
                    Kind::Check | Kind::Radio => icons::TOGGLE_LEFT,
                    _ => icons::TYPE,
                }
            };
            let color = if stub { l.warn } else if on { l.text } else { l.text2 };
            kit::icon(p, pos2(x + 6.0, y), glyph, 12.0, if stub { l.warn } else { l.text3 });
            x += 18.0;
            let hint = info.map(|i| i.type_word.as_str()).unwrap_or("");
            let hint_w = if stub || e.kind == Kind::Table { kit::line_right(p, r.right() - 6.0, y, hint, kit::sans(theme::T_META), l.text3) + 10.0 } else { 0.0 };
            kit::line(p, x, y, &e.name, kit::sans(theme::T_SMALL), color, r.right() - x - hint_w - 6.0);
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                let on_arrow = has_kids && resp.interact_pointer_pos().is_some_and(|q| q.x < r.left() + 20.0 + depth as f32 * 14.0);
                if on_arrow {
                    *fold = Some(e.name.clone());
                } else {
                    *pick = Some(e.name.clone());
                }
            }
            if has_kids && open {
                self.tree_rows(ui, l, f, &e.children, depth + 1, pick, fold);
            }
        }
    }

    fn element_props(&self, ui: &mut egui::Ui, l: &Look, f: &srcmeta::Form, go: &mut Option<String>) {
        let sel = self.code.form_sel.as_ref().and_then(|n| f.info.get(n).map(|i| (n, i)));
        let (title, props, events): (String, Pairs, &[(String, String)]) = match sel {
            Some((n, i)) => (
                trf("Свойства элемента «{}»", &[n]),
                i.props
                    .iter()
                    .map(|(k, v)| {
                        let v = match k {
                            ElProp::Visible | ElProp::Enabled | ElProp::ReadOnly | ElProp::Group => srcmeta::prop_value(v),
                            _ => v.clone(),
                        };
                        (srcmeta::el_prop_title(*k).to_string(), v)
                    })
                    .collect(),
                &i.events,
            ),
            None => (tr("События формы").to_string(), Vec::new(), &f.events),
        };
        head(ui, l, &title, None, None);
        for (k, v) in &props {
            let r = row(ui, l, &[(k, kit::sans(theme::T_SMALL), l.text2, 0.5), (v, kit::sans(theme::T_SMALL), l.text, 0.5)], Sense::hover());
            kit::tip(r, &format!("{k}: {v}"));
        }
        for (ev, handler) in events {
            // the event over its handler: both names are long
            let w = ui.available_width();
            let (r, _) = ui.allocate_exact_size(vec2(w, ROW_H + 18.0), Sense::hover());
            kit::line(ui.painter(), r.left(), r.top() + 12.0, ev, kit::sans(theme::T_META), l.text3, w);
            let link = ui.put(
                Rect::from_min_size(pos2(r.left(), r.top() + 22.0), vec2(w, 20.0)),
                egui::Label::new(RichText::new(handler).font(kit::sans(theme::T_SMALL)).color(l.accent).underline()).truncate().sense(Sense::click()),
            );
            if link.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr("Открыть обработчик в модуле формы")).clicked() {
                *go = Some(handler.clone());
            }
            kit::hairline(ui.painter(), r.x_range(), r.bottom() - 0.5, l);
        }
        if sel.is_none() {
            if events.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(tr("У формы нет обработчиков событий.")).font(kit::sans(theme::T_SMALL)).color(l.text2));
            }
            ui.add_space(S2);
            ui.label(RichText::new(tr("Выберите элемент в дереве или на эскизе, чтобы увидеть его свойства.")).font(kit::sans(theme::T_META)).color(l.text3));
        } else if props.is_empty() && events.is_empty() {
            ui.label(RichText::new(tr("Свойства элемента не заданы.")).font(kit::sans(theme::T_SMALL)).color(l.text2));
        }
    }
}

#[allow(non_snake_case)]
fn S6() -> f32 {
    theme::S6
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg83() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/cfg83")
    }

    /// The file «В редакторе» opens, by what the object has: the object module first, then the manager module,
    /// then another module of its own; a form's module never stands for the object; no module — its XML.
    #[test]
    fn editor_target_per_object_kind() {
        let dir = cfg83();
        let mods = onec_1cd::sources::modules(&dir).unwrap();
        let target = |class: &str, object: &str| {
            let own: Vec<usize> = (0..mods.len()).filter(|&i| mods[i].class == class && mods[i].object == object).collect();
            let xml = srcmeta::object_file(&dir, class, object).expect(object);
            rel(&dir, &object_target(&xml, &mods, &own))
        };
        // both modules: the object's
        assert_eq!(target("Обработки", "ПримерыЭлементов"), "DataProcessors/ПримерыЭлементов/Ext/ObjectModule.bsl");
        assert_eq!(target("Справочники", "Номенклатура"), "Catalogs/Номенклатура/Ext/ObjectModule.bsl");
        // a register: the module of its record set
        assert_eq!(target("РегистрыНакопления", "Продажи"), "AccumulationRegisters/Продажи/Ext/RecordSetModule.bsl");
        // no module: the description of the object
        assert_eq!(target("ОбщиеКартинки", "РазделНСИ"), "CommonPictures/РазделНСИ.xml");

        let m = |class: &str, object: &str, kind: &str| Module { class: class.into(), object: object.into(), kind: kind.into(), file: format!("/s/{object}/{kind}.bsl"), entry: String::new(), owner: String::new() };
        let mods = vec![m("Справочники", "Т", "Форма ФормаЭлемента"), m("Справочники", "Т", "Модуль менеджера"), m("ОбщиеФормы", "Звонок", "Модуль формы")];
        // only forms: the XML; the manager module before the XML
        assert_eq!(object_target(Path::new("/s/Т.xml"), &mods, &[0]), PathBuf::from("/s/Т.xml"));
        assert_eq!(object_target(Path::new("/s/Т.xml"), &mods, &[0, 1]), PathBuf::from("/s/Т/Модуль менеджера.bsl"));
        // a module of a form (of an object or a common one) opens with the form shown
        assert!(module_target(&mods[0]).1 && module_target(&mods[2]).1 && !module_target(&mods[1]).1);
        assert_eq!(module_target(&mods[1]).0, PathBuf::from("/s/Т/Модуль менеджера.bsl"));
    }

    /// «В редакторе» hands the file to 1Studio; the Reader alone keeps it (and opens it with the system).
    #[test]
    fn editor_button_hands_over_in_studio_only() {
        let (root, file) = (cfg83(), cfg83().join("Catalogs/Номенклатура/Ext/ObjectModule.bsl"));
        let mut app = App::new(Default::default(), Default::default());
        assert!(!app.hand_to_editor(root.clone(), file.clone(), false));
        assert!(app.to_editor.is_none());
        app.embedded = true;
        assert!(app.hand_to_editor(root.clone(), file.clone(), true));
        assert_eq!(app.to_editor.take(), Some(ToEditor { root, file, form: true }));
        // the hand-over of files to «Файлы» is another one
        assert!(app.handoff.is_none());
    }
}
