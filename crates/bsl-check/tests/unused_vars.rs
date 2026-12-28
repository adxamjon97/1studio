//! UnusedLocalVariable as BSL LS reports it on real code: a loop variable, a region with the variable's
//! name, a module variable hidden by a parameter, a form's attributes and properties.
use andoza::bsl_text;
use bsl_check::{rules, Module};

fn names(path: &str, text: &str) -> Vec<String> {
    let m = Module::parse(path, text);
    let r = rules::find("UnusedLocalVariable").unwrap();
    (r.check)(&m, r).into_iter().map(|d| d.message.rsplit(' ').next().unwrap().to_string()).collect()
}

#[test]
fn as_bsl_ls() {
    let text = bsl_text! {
        |#Область А
        |Перем Автозапуск;
        |Перем Б;
        |#КонецОбласти
        |#Область Автозапуск
        |Процедура П1()
        |  Автозапуск = Истина;
        |  Для Номер = 1 По 3 Цикл
        |    Сообщить(1);
        |  КонецЦикла;
        |  Для Н = 1 По 3 Цикл
        |    Сообщить(Н);
        |  КонецЦикла;
        |  Б = 1;
        |КонецПроцедуры
        |#КонецОбласти
        |Процедура П2(Б)
        |  Сообщить(Б);
        |КонецПроцедуры
        |
    };
    assert_eq!(names("m.bsl", text), ["Автозапуск", "Б", "Номер"]);
}

#[test]
fn form_attributes_and_properties() {
    let dir = std::env::temp_dir().join(format!("bslcheck-form-{}", std::process::id()));
    let f = dir.join("DataProcessors/Д/Forms/Форма");
    std::fs::create_dir_all(&f).unwrap();
    std::fs::write(f.join("Form.form"), "<form>\n  <attributes>\n    <name>Склад</name>\n  </attributes>\n</form>\n").unwrap();
    let module = f.join("Module.bsl");
    let text = bsl_text! {
        |Процедура П()
        |  Склад = 1;
        |  Заголовок = "х";
        |  Лишняя = 2;
        |КонецПроцедуры
        |
    };
    assert_eq!(names(&module.to_string_lossy(), text), ["Лишняя"]);
    std::fs::remove_dir_all(&dir).ok();
}
