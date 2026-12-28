use andoza::bsl_text;
use bsl_check::parse_errors;

fn codes(src: &str) -> Vec<&'static str> {
    parse_errors(src).into_iter().map(|d| d.code).collect()
}

#[test]
fn clean_module() {
    assert!(codes(bsl_text! {
        |Процедура П()
        |  А = 1;
        |КонецПроцедуры
        |
    }).is_empty());
}

#[test]
fn parse_error() {
    assert_eq!(codes(bsl_text! {
        |Процедура П()
        |  Если А Тогда
        |КонецПроцедуры
        |
    }), ["ParseError"]);
}
