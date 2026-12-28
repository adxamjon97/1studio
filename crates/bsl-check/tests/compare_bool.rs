//! CompareWithBoolean as BSL LS sees types: a module variable set only to Булево, a parameter described as Булево.
use andoza::bsl_text;
use bsl_check::{rules, Module};

#[test]
fn module_variable_and_described_parameter() {
    let text = bsl_text! {
        |Перем Загружена;
        |
        |Процедура П1()
        |  Загружена = Истина;
        |КонецПроцедуры
        |
        |Процедура П2()
        |  Если Загружена <> Истина Тогда
        |    Возврат;
        |  КонецЕсли;
        |КонецПроцедуры
        |
        |// Параметры:
        |//   Флаг - Булево - признак
        |//   Любое - Произвольный - что угодно
        |Процедура П3(Флаг, Любое) Экспорт
        |  А = Флаг = Истина;
        |  Б = Любое = Истина;
        |КонецПроцедуры
        |
    };
    let m = Module::parse("m.bsl", text);
    let r = rules::find("CompareWithBoolean").unwrap();
    let lines: Vec<usize> = (r.check)(&m, r).into_iter().map(|d| d.range.0 .0).collect();
    assert_eq!(lines, [7, 16]);
}
