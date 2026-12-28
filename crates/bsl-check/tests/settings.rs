//! Settings from .bsl-language-server.json change the rules (own process: the settings are global).
use andoza::bsl_text;
use bsl_check::settings::{set, Settings};
use bsl_check::Module;

#[test]
fn parameters_and_switches_apply() {
    let text = bsl_text! {
        |Процедура А(П1, П2, П3)
        |  X = 1;
        |  X = 2;
        |  X = 3;
        |  X = 4;
        |КонецПроцедуры
        |
    };
    let keys = |only: &[&str]| -> Vec<String> {
        let only: Vec<String> = only.iter().map(|s| s.to_string()).collect();
        bsl_check::check(&Module::parse("m.bsl", text), &only).into_iter().map(|d| d.code.to_string()).collect()
    };
    assert!(!keys(&["MethodSize", "NumberOfParams"]).iter().any(|k| k == "MethodSize" || k == "NumberOfParams"));
    set(Settings::from_json(r#"{"diagnostics":{"parameters":{"MethodSize":{"maxMethodSize":2},"NumberOfParams":{"maxParamsCount":"2"}}}}"#).unwrap());
    let k = keys(&["MethodSize", "NumberOfParams"]);
    assert!(k.iter().any(|k| k == "MethodSize") && k.iter().any(|k| k == "NumberOfParams"), "{k:?}");
    // off by the settings: not in the default run
    set(Settings::from_json(r#"{"diagnostics":{"parameters":{"MethodSize":false,"NumberOfParams":{"maxParamsCount":2}}}}"#).unwrap());
    let k = keys(&[]);
    assert!(!k.iter().any(|k| k == "MethodSize") && k.iter().any(|k| k == "NumberOfParams"), "{k:?}");
}
