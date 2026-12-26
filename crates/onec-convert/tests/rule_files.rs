//! Own JSON rules as files (1studio «Правила»): load and save round trip, examples checked, broken JSON with
//! its line, the template, old rule files, and writes kept inside `.edtconv/rules`.
use onec_convert::api::rules::{self, How, RuleError, RuleForm, SaveError};
use std::path::{Path, PathBuf};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edtconv-rules-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn old_rules() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/plugin-rules")
}

#[test]
fn template_passes_its_examples() {
    let f = RuleForm::template("MyRule");
    assert_eq!(f.key, "MyRule");
    assert_eq!(f.how, How::Query);
    assert!(f.enabled && !f.error);
    let ex = rules::check_text(&f.to_text(&serde_json::Value::Null), Path::new("MyRule.json")).unwrap();
    assert_eq!(ex.len(), 2);
    assert!(ex.iter().all(|e| e.pass()), "{ex:?}");
}

#[test]
fn examples_found_and_not_found() {
    let mut f = RuleForm::template("NoMessage");
    f.how = How::Regex;
    f.pattern = r"(?i)\bсообщить\(".into();
    f.bad = vec!["Сообщить(1);".into(), "А = 1;".into()];
    f.good = vec!["А = 2;".into(), "Сообщить(2);".into()];
    let ex = rules::check_text(&f.to_text(&serde_json::Value::Null), Path::new("x.json")).unwrap();
    let pass: Vec<(bool, usize, bool)> = ex.iter().map(|e| (e.bad, e.index, e.pass())).collect();
    assert_eq!(pass, vec![(true, 0, true), (true, 1, false), (false, 0, true), (false, 1, false)]);
    assert_eq!(ex[0].found.len(), 1);
    assert_eq!(ex[0].found[0].0, 1);
    assert_eq!(ex[3].found[0].0, 1);
}

#[test]
fn round_trip_keeps_unknown_fields() {
    let dir = tmp("trip").join(".edtconv/rules");
    let text = std::fs::read_to_string(old_rules().join("PrivilegedModeOn.json")).unwrap();
    rules::save(&dir, "PrivilegedModeOn.json", &text, false).unwrap();
    let files = rules::load_files(&dir);
    assert_eq!(files.len(), 1);
    let f = &files[0];
    assert!(f.error.is_none(), "{:?}", f.error);
    assert_eq!(f.passed(), (3, 3));
    let form = f.form.clone().unwrap();
    assert_eq!(form.modules, vec!["Form", "Object", "Manager"]);
    // the form written back over the file is the same JSON (severity, a single bad example kept as read)
    let base = rules::parse_json(&f.text).unwrap();
    let again = form.to_value(&base);
    assert_eq!(again["severity"], "CRITICAL");
    assert_eq!(again["key"], base["key"]);
    assert_eq!(again["query"], base["query"]);
    assert_eq!(RuleForm::from_value(&again), form);
    // a changed field is saved; the rest stays
    let mut changed = form.clone();
    changed.message = "Новое сообщение: {name}".into();
    rules::save(&dir, "PrivilegedModeOn.json", &changed.to_text(&base), true).unwrap();
    let back = &rules::load_files(&dir)[0];
    assert_eq!(back.form.as_ref().unwrap().message, "Новое сообщение: {name}");
    assert!(back.text.contains("\"description\""));
    // changing the level drops type/severity of the old level
    changed.error = true;
    let v = changed.to_value(&base);
    assert_eq!(v["level"], "error");
    assert!(v.get("severity").is_none());
}

#[test]
fn switch_off_and_on() {
    let dir = tmp("switch").join(".edtconv/rules");
    let f = RuleForm::template("Sw");
    let path = rules::save(&dir, "Sw.json", &f.to_text(&serde_json::Value::Null), false).unwrap();
    rules::set_enabled(&path, false).unwrap();
    let r = &rules::load_files(&dir)[0];
    assert!(!r.enabled());
    assert!(r.text.contains("\"enabled\": false"));
    rules::set_enabled(&path, true).unwrap();
    assert!(rules::load_files(&dir)[0].enabled());
}

#[test]
fn broken_json_has_its_line() {
    let dir = tmp("broken").join(".edtconv/rules");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Bad.json"), "{\n  \"key\": \"Bad\",\n  \"level\": \"warning\"\n  \"message\": \"x\"\n}\n").unwrap();
    std::fs::write(dir.join("NoQuery.json"), "{\"key\": \"NoQuery\", \"message\": \"x\"}").unwrap();
    let files = rules::load_files(&dir);
    assert_eq!(files.len(), 2);
    match &files[0].error {
        Some(RuleError::Json(e)) => {
            assert_eq!(e.line, 4);
            assert!(!e.message.contains(" at line "), "{}", e.message);
        }
        e => panic!("{e:?}"),
    }
    assert!(files[0].form.is_none() && !files[0].enabled());
    assert!(matches!(&files[1].error, Some(RuleError::Rule(e)) if e.contains("query")));
    assert!(files[1].form.is_some());
    // the check of the CLI gives the line too
    let e = bsl_check_line(&files[0].text);
    assert!(e.contains("строка 4"), "{e}");
}

fn bsl_check_line(text: &str) -> String {
    rules::check_text(text, Path::new("Bad.json")).unwrap_err().to_string()
}

#[test]
fn old_rule_files_still_load() {
    let files = rules::load_files(&old_rules());
    assert_eq!(files.len(), 3);
    for f in &files {
        assert!(f.error.is_none(), "{}: {:?}", f.file_name(), f.error);
        let (ok, all) = f.passed();
        assert!(all > 0 && ok == all, "{}", f.file_name());
    }
}

#[test]
fn writes_only_into_rules_folder_and_never_over_another_file() {
    let root = tmp("safe");
    let text = RuleForm::template("A").to_text(&serde_json::Value::Null);
    assert_eq!(rules::save(&root, "A.json", &text, false), Err(SaveError::NotRulesDir));
    let dir = root.join(".edtconv/rules");
    assert_eq!(rules::save(&dir, "../A.json", &text, false), Err(SaveError::BadName));
    assert_eq!(rules::save(&dir, "A.txt", &text, false), Err(SaveError::BadName));
    assert!(matches!(rules::save(&dir, "A.json", "{", false), Err(SaveError::Json(_))));
    rules::save(&dir, "A.json", &text, false).unwrap();
    assert_eq!(rules::save(&dir, "A.json", &text, false), Err(SaveError::Exists("A.json".into())));
    assert!(rules::save(&dir, "A.json", &text, true).is_ok());
    // no temporary files left
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, vec!["A.json"]);
}

#[test]
fn empty_optional_fields_are_not_added() {
    let base = rules::parse_json(r#"{"key": "K", "message": "m", "regex": "x"}"#).unwrap();
    let v = RuleForm::from_value(&base).to_value(&base);
    assert!(v.get("description").is_none() && v.get("modules").is_none() && v.get("name").is_none());
    assert_eq!(v["regex"], "x");
}

#[test]
fn rules_folder_of_a_project() {
    let root = tmp("dir");
    let (d, exists) = rules::rules_dir(&root);
    assert!(!exists && d.ends_with(".edtconv/rules"));
    std::fs::create_dir_all(root.join(".edtconv/rules")).unwrap();
    std::fs::create_dir_all(root.join("src/CommonModules")).unwrap();
    let (d2, exists) = rules::rules_dir(&root.join("src/CommonModules"));
    assert!(exists && d2.ends_with(".edtconv/rules"));
    assert_eq!(rules::file_name_for("Моё правило"), "Моё_правило.json");
}

#[test]
fn tree_and_builtin() {
    let t = rules::tree_text("Сообщить(1);");
    assert!(t.contains("method_call"), "{t}");
    assert!(rules::builtin().len() > 50);
    assert!(rules::node_kinds().contains(&"method_call".to_string()));
}
