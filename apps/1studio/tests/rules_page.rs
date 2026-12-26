//! «Проверка кода» → «Правила»: what the page adds to a check.
use onestudio::sec_rules::Rules;
use std::path::Path;

#[test]
fn nothing_added_by_default() {
    let r = Rules::default();
    assert!(!r.full_bsl_ls);
    assert!(r.check_args(Path::new("/nowhere")).is_empty());
}

#[test]
fn bsl_ls_checkbox_needs_the_program() {
    let mut r = Rules::default();
    r.full_bsl_ls = true;
    // a path that is not a file: not found, so the check runs without BSL LS
    assert_eq!(r.bsl_ls("/nowhere/bsl-language-server"), None);
    assert!(r.check_args(Path::new("/nowhere")).is_empty());
    // a program that is there: the check gets --bsl-ls with its path
    let exe = std::env::current_exe().unwrap();
    let given = exe.display().to_string();
    assert_eq!(r.bsl_ls(&given), Some(exe.clone()));
    assert_eq!(r.check_args(Path::new("/nowhere")), vec!["--bsl-ls".to_string(), "--bsl-ls-path".into(), given]);
}
