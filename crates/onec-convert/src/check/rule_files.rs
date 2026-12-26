//! A project's own JSON rules as files (1studio «Проверка кода» → «Правила»): read every file of
//! `.edtconv/rules` with its state (broken JSON with the line, a rule that does not load, its examples checked),
//! the editor form of one rule and back to JSON (fields the form does not know are kept), and writing a file -
//! only inside a `.edtconv/rules` folder, all at once (a temporary file renamed over it), never over another file.
use bsl_check::plugin::{self, ExampleResult, JsonError, PluginRule};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// The module kinds a rule can be limited to, in the order the editor offers them.
pub const MODULE_KINDS: [&str; 13] = [
    "Common",
    "Object",
    "Manager",
    "Form",
    "RecordSet",
    "Command",
    "ManagedApplication",
    "OrdinaryApplication",
    "Session",
    "ExternalConnection",
    "ValueManager",
    "HttpService",
    "WebService",
];

/// How a rule finds code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// A tree-sitter query over the parse tree (`query`).
    Query,
    /// A regular expression over the text (`regex`).
    Regex,
}

/// The fields of a rule the editor shows. `enabled` and the examples are the file's own; `type`, `severity`
/// and anything else stay in the file as they were.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleForm {
    pub key: String,
    pub name: String,
    pub description: String,
    /// `level`: error (true) or warning.
    pub error: bool,
    pub modules: Vec<String>,
    pub how: How,
    /// The query or the regular expression.
    pub pattern: String,
    /// `capture`: the node that is the finding (empty: `hit`, or the first capture).
    pub capture: String,
    pub message: String,
    pub enabled: bool,
    /// `examples.bad`: code the rule must find something in; `examples.good`: code it must leave alone.
    pub bad: Vec<String>,
    pub good: Vec<String>,
}

fn strings(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => vec![],
    }
}

impl RuleForm {
    /// The form of a rule's JSON (missing fields empty; a broken rule still opens).
    pub fn from_value(v: &Value) -> RuleForm {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let ex = v.get("examples");
        let (how, pattern) = match (v.get("regex").and_then(Value::as_str), v.get("query").and_then(Value::as_str)) {
            (Some(r), None) => (How::Regex, r.to_string()),
            (_, q) => (How::Query, q.unwrap_or_default().to_string()),
        };
        RuleForm {
            key: s("key"),
            name: s("name"),
            description: s("description"),
            error: s("level") == "error",
            modules: strings(v.get("modules")),
            how,
            pattern,
            capture: s("capture"),
            message: s("message"),
            enabled: v.get("enabled").and_then(Value::as_bool).unwrap_or(true),
            bad: strings(ex.and_then(|e| e.get("bad"))),
            good: strings(ex.and_then(|e| e.get("good"))),
        }
    }

    /// A new rule from the template (`rules new`).
    pub fn template(key: &str) -> RuleForm {
        RuleForm::from_value(&plugin::template(key))
    }

    /// The form written over `base` (the file as it was; `Value::Null` for a new one): the form's fields are
    /// set in their places, the others are kept. When the level changes, `type` and `severity` of the old
    /// level go (they would override it).
    pub fn to_value(&self, base: &Value) -> Value {
        let mut m: Map<String, Value> = match base {
            Value::Object(m) => m.clone(),
            _ => Map::new(),
        };
        let level = if self.error { "error" } else { "warning" };
        if m.get("level").and_then(Value::as_str).unwrap_or("warning") != level {
            m.remove("type");
            m.remove("severity");
        }
        // optional fields that are empty are not added to a file that does not have them
        let mut set = |k: &str, v: Value, empty: bool| {
            if !empty || m.contains_key(k) {
                m.insert(k.to_string(), v);
            }
        };
        set("key", json!(self.key), false);
        set("name", json!(self.name), self.name.is_empty());
        set("description", json!(self.description), self.description.is_empty());
        set("level", json!(level), false);
        set("message", json!(self.message), false);
        set("modules", json!(self.modules), self.modules.is_empty());
        let (on, off) = match self.how {
            How::Query => ("query", "regex"),
            How::Regex => ("regex", "query"),
        };
        m.remove(off);
        m.insert(on.to_string(), json!(self.pattern));
        if self.capture.trim().is_empty() {
            m.remove("capture");
        } else {
            m.insert("capture".into(), json!(self.capture.trim()));
        }
        if self.enabled {
            m.remove("enabled");
        } else {
            m.insert("enabled".into(), json!(false));
        }
        m.insert("examples".into(), json!({"bad": self.bad, "good": self.good}));
        Value::Object(m)
    }

    /// The file's text: `to_value` as indented JSON.
    pub fn to_text(&self, base: &Value) -> String {
        text_of(&self.to_value(base))
    }
}

/// Indented JSON with a newline at the end, as rule files are written.
pub fn text_of(v: &Value) -> String {
    let mut s = serde_json::to_string_pretty(v).unwrap_or_default();
    s.push('\n');
    s
}

/// Why a rule file is not a working rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleError {
    /// Not JSON: line, column, why.
    Json(JsonError),
    /// JSON, but not a rule (a field is missing or wrong, the query does not compile…).
    Rule(String),
}

impl std::fmt::Display for RuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RuleError::Json(e) => e.fmt(f),
            RuleError::Rule(e) => f.write_str(e),
        }
    }
}

/// A rule's text checked: the rule loads, and each of its examples is found or left alone as it should be.
pub fn check_text(text: &str, file: &Path) -> Result<Vec<ExampleResult>, RuleError> {
    plugin::parse_json(text).map_err(RuleError::Json)?;
    let rule = PluginRule::parse(text, file).map_err(RuleError::Rule)?;
    Ok(rule.run_examples())
}

/// One file of the rules folder.
#[derive(Clone, Debug)]
pub struct RuleFile {
    pub path: PathBuf,
    pub text: String,
    /// The form of its JSON (none when it is not JSON).
    pub form: Option<RuleForm>,
    /// The examples checked (empty when the rule does not load).
    pub examples: Vec<ExampleResult>,
    pub error: Option<RuleError>,
}

impl RuleFile {
    pub fn file_name(&self) -> String {
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// The examples that pass, of all.
    pub fn passed(&self) -> (usize, usize) {
        (self.examples.iter().filter(|e| e.pass()).count(), self.examples.len())
    }

    /// On in the check: it loads and is not switched off.
    pub fn enabled(&self) -> bool {
        self.error.is_none() && self.form.as_ref().is_some_and(|f| f.enabled)
    }
}

/// Reads one file.
pub fn read_file(path: &Path) -> RuleFile {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => return RuleFile { path: path.to_path_buf(), text: String::new(), form: None, examples: vec![], error: Some(RuleError::Rule(e.to_string())) },
    };
    let form = plugin::parse_json(&text).ok().map(|v| RuleForm::from_value(&v));
    let (examples, error) = match check_text(&text, path) {
        Ok(e) => (e, None),
        Err(e) => (vec![], Some(e)),
    };
    RuleFile { path: path.to_path_buf(), text, form, examples, error }
}

/// Every `*.json` of the folder, by name (a missing folder: none).
pub fn load_files(dir: &Path) -> Vec<RuleFile> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    files.iter().map(|f| read_file(f)).collect()
}

/// The rules folder of a project (or of what is checked in it): `.edtconv/rules` there or in a folder above;
/// when there is none, where it would be made (next to the checked folder or file). `true`: it exists.
pub fn rules_dir(project: &Path) -> (PathBuf, bool) {
    if let Some(d) = plugin::find_dir(project) {
        return (d, true);
    }
    let base = if project.is_file() { project.parent().unwrap_or(project) } else { project };
    (base.join(".edtconv").join("rules"), false)
}

/// The file name for a rule key: `KEY.json` (anything but letters, digits and _ becomes _).
pub fn file_name_for(key: &str) -> String {
    let k: String = key.trim().chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }).collect();
    format!("{}.json", if k.is_empty() { "rule" } else { &k })
}

/// Why a rule file was not written.
#[derive(Debug, PartialEq, Eq)]
pub enum SaveError {
    /// The folder is not a `.edtconv/rules` folder.
    NotRulesDir,
    /// The name is not a plain `*.json` file name.
    BadName,
    /// A new rule would replace a file that is already there.
    Exists(String),
    /// The text is not JSON.
    Json(JsonError),
    Io(String),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::NotRulesDir => f.write_str("правила пишутся только в папку .edtconv/rules"),
            SaveError::BadName => f.write_str("имя файла правила: только NAME.json"),
            SaveError::Exists(n) => write!(f, "файл {n} уже есть"),
            SaveError::Json(e) => e.fmt(f),
            SaveError::Io(e) => f.write_str(e),
        }
    }
}

/// Is `dir` a `.edtconv/rules` folder?
pub fn is_rules_dir(dir: &Path) -> bool {
    dir.file_name().is_some_and(|n| n == "rules") && dir.parent().and_then(Path::file_name).is_some_and(|n| n == ".edtconv")
}

/// Writes a rule's text to `dir/name` at once (the folder is made). `replace`: the file being edited may be
/// replaced; a new rule never replaces a file. The text must be JSON (a rule that does not load yet is written:
/// the list shows why).
pub fn save(dir: &Path, name: &str, text: &str, replace: bool) -> Result<PathBuf, SaveError> {
    if !is_rules_dir(dir) {
        return Err(SaveError::NotRulesDir);
    }
    let plain = Path::new(name).file_name().is_some_and(|n| n == name) && name.ends_with(".json") && name.len() > 5 && !name.starts_with('.');
    if !plain {
        return Err(SaveError::BadName);
    }
    plugin::parse_json(text).map_err(SaveError::Json)?;
    let path = dir.join(name);
    if !replace && path.exists() {
        return Err(SaveError::Exists(name.to_string()));
    }
    onec_core::fsutil::write_atomic(&path, text.as_bytes()).map_err(|e| SaveError::Io(e.to_string()))?;
    Ok(path)
}

/// Switches a rule file on or off (`enabled`), the rest of the file as it was.
pub fn set_enabled(path: &Path, on: bool) -> Result<(), SaveError> {
    let dir = path.parent().ok_or(SaveError::BadName)?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or(SaveError::BadName)?;
    let text = std::fs::read_to_string(path).map_err(|e| SaveError::Io(e.to_string()))?;
    let mut v = plugin::parse_json(&text).map_err(SaveError::Json)?;
    let Some(m) = v.as_object_mut() else { return Err(SaveError::Io("not an object".into())) };
    if on {
        m.remove("enabled");
    } else {
        m.insert("enabled".into(), json!(false));
    }
    save(dir, &name, &text_of(&v), true).map(|_| ())
}

/// A built-in rule (bsl-check and our own): key, name, error or not, on by default.
#[derive(Clone, Debug)]
pub struct BuiltinRule {
    pub key: &'static str,
    pub name: String,
    pub error: bool,
    pub default_on: bool,
}

/// Every built-in rule, by key.
pub fn builtin() -> Vec<BuiltinRule> {
    let mut v: Vec<BuiltinRule> = super::all_rules()
        .into_iter()
        .filter(|r| r.source != "plugin")
        .map(|r| BuiltinRule { key: r.key, error: matches!(bsl_check::Level::of(r.kind, r.severity), bsl_check::Level::Error), default_on: r.default_on, name: r.name })
        .collect();
    v.sort_by(|a, b| a.key.cmp(b.key));
    v.dedup_by(|a, b| a.key == b.key);
    v
}

/// BSL Language Server: the given program if it is a file, else where `check --bsl-ls` finds it.
pub fn find_bsl_ls(given: Option<&Path>) -> Option<PathBuf> {
    match given.filter(|p| !p.as_os_str().is_empty()) {
        Some(p) => p.is_file().then(|| p.to_path_buf()),
        None => super::bslls::find(None).ok(),
    }
}
