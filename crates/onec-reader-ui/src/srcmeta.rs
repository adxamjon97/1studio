//! studio (ST-18): what the Reader shows of an object and of a form of sources — a Designer XML dump
//! (`Catalogs/Товары.xml`, `Forms/Ф/Ext/Form.xml`) or a 1C:EDT project (`Catalogs/Товары/Товары.mdo`,
//! `Forms/Ф/Form.form`): the properties of the object, its attributes with types, tabular sections, forms; the
//! elements of a form with their properties and handlers. Read only, in a background job; nothing here draws.
use crate::i18n::tr;
use anyhow::{anyhow, bail, Result};
use onec_1cd::forms::{Element, Kind};
use onec_convert::xmltree::{self, Element as X};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// An attribute, a column of a tabular section, a dimension, a resource, a value of an enumeration.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Field {
    pub name: String,
    pub synonym: String,
    pub comment: String,
    /// «Строка(25)», «Справочник.Контрагенты, Число(15,2)»; empty for a value of an enumeration.
    pub typ: String,
    /// Filling is checked: «Проверка заполнения» = «Выдавать ошибку».
    pub check: bool,
}

/// A tabular section with its columns.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Section {
    pub name: String,
    pub synonym: String,
    pub comment: String,
    pub columns: Vec<Field>,
}

/// A property of the object as it is written: its name in the XML spelling (`CodeLength`; EDT's `codeLength`
/// is spelled the same) and its value (lists joined with «, »).
#[derive(Debug, Clone, PartialEq)]
pub struct Prop {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Object {
    /// The type of metadata in XML: `Catalog`, `Document`…
    pub kind: String,
    pub name: String,
    pub synonym: String,
    pub comment: String,
    /// Properties the Reader has a name for, in the order of [`KNOWN`].
    pub props: Vec<Prop>,
    /// The rest of the simple properties, shown as they are written in the file.
    pub other: Vec<Prop>,
    pub attributes: Vec<Field>,
    pub tabular: Vec<Section>,
    pub dimensions: Vec<Field>,
    pub resources: Vec<Field>,
    pub values: Vec<Field>,
    /// Forms of the object, and the main ones of them (object, list, choice…).
    pub forms: Vec<String>,
    pub main_forms: Vec<String>,
    /// The file it was read from, and whether it is a project of EDT.
    pub file: PathBuf,
    pub edt: bool,
}

/// The file describing an object of the sources under `dir` (the dump or the EDT project): `<Папка>/<Имя>.xml`,
/// `src/<Папка>/<Имя>/<Имя>.mdo`, or the `<Имя>.xml` of an external data processor or report.
pub fn object_file(dir: &Path, class: &str, object: &str) -> Option<PathBuf> {
    let root = onec_1cd::sources::root(dir);
    let mut cands = Vec::new();
    for (_, folder, cl) in onec_1cd::sources::CLASSES {
        if *cl == class {
            cands.push(root.join(folder).join(format!("{object}.xml")));
            cands.push(root.join(folder).join(object).join(format!("{object}.mdo")));
        }
    }
    cands.push(dir.join(format!("{object}.xml")));
    cands.into_iter().find(|p| p.is_file())
}

/// The description of the form whose module is `module` (a .bsl): `…/Ext/Form.xml` of a dump, `Form.form` of EDT.
pub fn form_file(module: &Path) -> Option<PathBuf> {
    let dir = module.parent()?;
    let edt = dir.join("Form.form");
    if edt.is_file() {
        return Some(edt);
    }
    // the dump: Forms/Ф/Ext/Form/Module.bsl → Forms/Ф/Ext/Form.xml
    let xml = dir.parent()?.join("Form.xml");
    xml.is_file().then_some(xml)
}

fn read(path: &Path) -> Result<X> {
    let b = std::fs::read(path).map_err(|e| anyhow!("{}: {e}", path.display()))?;
    let text = String::from_utf8_lossy(&b);
    let root = xmltree::parse(&text)?;
    // the reader of the converter forgives a file cut short; a viewer should say it is
    let tail = text.trim_end();
    if !(tail.ends_with(&format!("</{}>", root.name)) || tail.ends_with("/>") && root.children.is_empty()) {
        bail!("{}", tr("файл обрывается: XML не закончен"));
    }
    Ok(root)
}

/// Reads the object described in `path` (.xml of a dump or .mdo of EDT).
pub fn read_object(path: &Path) -> Result<Object> {
    let root = read(path)?;
    let edt = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mdo"));
    let mut o = if edt { object_from_mdo(&root)? } else { object_from_xml(&root)? };
    o.file = path.to_path_buf();
    o.edt = edt;
    Ok(o)
}

/// The text of a localized string: `<v8:item><v8:lang>ru</v8:lang><v8:content>…` (dump) or
/// `<key>ru</key><value>…</value>` (EDT, several such elements); Russian first, else the first one.
fn localized(items: &[&X]) -> String {
    let mut first = None;
    for it in items {
        let (lang, text) = if let Some(c) = it.kid("content") {
            (it.kid_text("lang").unwrap_or(""), c.text.trim())
        } else if let Some(v) = it.kid("value") {
            (it.kid_text("key").unwrap_or(""), v.text.trim())
        } else {
            continue;
        };
        if lang == "ru" {
            return text.to_string();
        }
        first.get_or_insert(text.to_string());
    }
    first.unwrap_or_default()
}

fn xml_text(e: Option<&X>) -> String {
    match e {
        Some(e) if e.children.is_empty() => e.text.trim().to_string(),
        Some(e) => localized(&e.children.iter().filter(|c| c.local == "item").collect::<Vec<_>>()),
        None => String::new(),
    }
}

fn edt_text(parent: &X, local: &str) -> String {
    let items: Vec<&X> = parent.kids_named(local).collect();
    if items.iter().any(|i| i.kid("value").is_some()) {
        return localized(&items);
    }
    items.first().map(|i| i.text.trim().to_string()).unwrap_or_default()
}

/// «CatalogRef.Контрагенты» → «Справочник.Контрагенты»; types of the platform by their names in 1C.
fn ref_word(t: &str) -> String {
    let t = t.rsplit_once(':').map_or(t, |x| x.1);
    let (head, rest) = t.split_once('.').unwrap_or((t, ""));
    let word = match head {
        "CatalogRef" | "Catalog" => "Справочник",
        "DocumentRef" | "Document" => "Документ",
        "EnumRef" | "Enum" => "Перечисление",
        "ChartOfCharacteristicTypesRef" | "ChartOfCharacteristicTypes" => "ПланВидовХарактеристик",
        "ChartOfAccountsRef" | "ChartOfAccounts" => "ПланСчетов",
        "ChartOfCalculationTypesRef" | "ChartOfCalculationTypes" => "ПланВидовРасчета",
        "ExchangePlanRef" | "ExchangePlan" => "ПланОбмена",
        "BusinessProcessRef" | "BusinessProcess" => "БизнесПроцесс",
        "TaskRef" | "Task" => "Задача",
        "DefinedType" => "ОпределяемыйТип",
        "Characteristic" => "Характеристика",
        "InformationRegister" => "РегистрСведений",
        "AccumulationRegister" => "РегистрНакопления",
        "AccountingRegister" => "РегистрБухгалтерии",
        "CalculationRegister" => "РегистрРасчета",
        "Report" => "Отчет",
        "DataProcessor" => "Обработка",
        "Constant" => "Константа",
        "CommonModule" => "ОбщийМодуль",
        "Subsystem" => "Подсистема",
        "string" | "String" => "Строка",
        "decimal" | "Number" => "Число",
        "boolean" | "Boolean" => "Булево",
        "dateTime" | "Date" => "Дата",
        "ValueStorage" => "ХранилищеЗначения",
        "UUID" => "УникальныйИдентификатор",
        "StandardPeriod" => "СтандартныйПериод",
        "StandardBeginningDate" => "СтандартнаяДатаНачала",
        "ValueTable" => "ТаблицаЗначений",
        "ValueTree" => "ДеревоЗначений",
        "ValueList" => "СписокЗначений",
        "DynamicList" => "ДинамическийСписок",
        "AnyRef" => "ЛюбаяСсылка",
        _ => return t.to_string(),
    };
    if rest.is_empty() {
        word.to_string()
    } else {
        format!("{word}.{rest}")
    }
}

/// The standard attributes in Russian: «Description» → «Наименование».
fn standard_word(s: &str) -> &str {
    match s {
        "Description" => "Наименование",
        "Code" => "Код",
        "Number" => "Номер",
        "Date" => "Дата",
        "Owner" => "Владелец",
        "Parent" => "Родитель",
        "Ref" => "Ссылка",
        "DeletionMark" => "ПометкаУдаления",
        "Posted" => "Проведен",
        "Period" => "Период",
        "Recorder" => "Регистратор",
        other => other,
    }
}

/// A reference to metadata as people read it: «Catalog.Товары.StandardAttribute.Description» → «Наименование»,
/// «Catalog.Товары.Attribute.Артикул» → «Артикул», «Catalog.Товары.Form.ФормаЭлемента» → «ФормаЭлемента»,
/// «Catalog.Контрагенты» → «Справочник.Контрагенты».
pub fn pretty_ref(r: &str) -> String {
    let parts: Vec<&str> = r.trim().split('.').collect();
    if parts.len() >= 4 {
        let last = parts[parts.len() - 1];
        return match parts[parts.len() - 2] {
            "StandardAttribute" => standard_word(last).to_string(),
            _ => last.to_string(),
        };
    }
    ref_word(r.trim())
}

/// The type of an attribute: `<Type>` of a dump or `<type>` of EDT.
fn type_text(t: &X) -> String {
    let q = |name: &str, sub: &str| -> Option<String> {
        t.kid(name).and_then(|k| k.kid_text(sub)).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    };
    let mut out = Vec::new();
    for k in &t.children {
        if !matches!(k.local.as_str(), "Type" | "TypeSet" | "types") {
            continue;
        }
        let raw = k.text.trim();
        let name = raw.rsplit_once(':').map_or(raw, |x| x.1);
        let s = match name {
            "string" | "String" => {
                let len = q("StringQualifiers", "Length").or_else(|| q("stringQualifiers", "length"));
                match len.as_deref() {
                    None | Some("0") => "Строка".to_string(),
                    Some(n) => "Строка(".to_string() + n + ")",
                }
            }
            "decimal" | "Number" => {
                let d = q("NumberQualifiers", "Digits").or_else(|| q("numberQualifiers", "precision"));
                let f = q("NumberQualifiers", "FractionDigits").or_else(|| q("numberQualifiers", "scale"));
                match (d, f.as_deref()) {
                    (Some(d), None | Some("0")) => "Число(".to_string() + &d + ")",
                    (Some(d), Some(f)) => "Число(".to_string() + &d + "," + f + ")",
                    _ => "Число".to_string(),
                }
            }
            "dateTime" | "Date" => {
                match q("DateQualifiers", "DateFractions").or_else(|| q("dateQualifiers", "dateFractions")).as_deref() {
                    Some("DateTime") => "Дата и время".to_string(),
                    Some("Time") => "Время".to_string(),
                    _ => "Дата".to_string(),
                }
            }
            _ => ref_word(raw),
        };
        out.push(s);
    }
    out.join(", ")
}

/// Properties that are not simple values or are shown elsewhere.
const SKIP: &[&str] = &[
    "Name", "Synonym", "Comment", "StandardAttributes", "Characteristics", "StandardTabularSections",
    "ProducedTypes", "InternalInfo", "Attributes", "TabularSections", "Forms", "Commands", "Templates", "Dimensions",
    "Resources", "EnumValues", "AccountingFlags", "ExtDimensionAccountingFlags", "AddressingAttributes", "Columns",
    "Uuid", "Help",
];

/// The properties the Reader names, in the order it shows them.
pub const KNOWN: &[&str] = &[
    "Hierarchical", "HierarchyType", "LimitLevelCount", "LevelCount", "FoldersOnTop", "Owners", "SubordinationUse",
    "CodeLength", "CodeType", "CodeAllowedLength", "CodeSeries", "DescriptionLength", "NumberType", "NumberLength",
    "NumberAllowedLength", "NumberPeriodicity", "CheckUnique", "Autonumbering", "DefaultPresentation", "InputByString",
    "Posting", "RealTimePosting", "RegisterRecordsDeletion", "RegisterRecordsWritingOnPost", "PostInPrivilegedMode",
    "UnpostInPrivilegedMode", "RegisterRecords", "BasedOn", "InformationRegisterPeriodicity", "WriteMode",
    "RegisterType", "MainFilterOnPeriod", "EditType", "CreateOnInput", "DataLockControlMode", "FullTextSearch",
    "DataHistory", "UseStandardCommands", "IncludeHelpInContents", "ObjectPresentation", "ListPresentation",
    "Explanation", "MainDataCompositionSchema", "DefaultObjectForm", "DefaultListForm", "DefaultChoiceForm",
    "DefaultFolderForm", "DefaultFolderChoiceForm", "DefaultRecordForm", "DefaultForm", "DefaultSettingsForm",
    "DefaultVariantForm", "AuxiliaryForm",
];

/// Main forms: their values are names of forms of the object.
fn is_form_prop(key: &str) -> bool {
    key.starts_with("Default") && key.ends_with("Form") || key == "AuxiliaryForm"
}

/// The name of a property in the window, translated; None for one the Reader has no name for.
pub fn prop_title(key: &str) -> Option<&'static str> {
    Some(match key {
        "Hierarchical" => tr("Иерархический"),
        "HierarchyType" => tr("Вид иерархии"),
        "LimitLevelCount" => tr("Ограничение количества уровней"),
        "LevelCount" => tr("Количество уровней"),
        "FoldersOnTop" => tr("Группы сверху"),
        "Owners" => tr("Владельцы"),
        "SubordinationUse" => tr("Использование подчинения"),
        "CodeLength" => tr("Длина кода"),
        "CodeType" => tr("Тип кода"),
        "CodeAllowedLength" => tr("Допустимая длина кода"),
        "CodeSeries" => tr("Серии кодов"),
        "DescriptionLength" => tr("Длина наименования"),
        "NumberType" => tr("Тип номера"),
        "NumberLength" => tr("Длина номера"),
        "NumberAllowedLength" => tr("Допустимая длина номера"),
        "NumberPeriodicity" => tr("Периодичность номера"),
        "CheckUnique" => tr("Контроль уникальности"),
        "Autonumbering" => tr("Автонумерация"),
        "DefaultPresentation" => tr("Основное представление"),
        "InputByString" => tr("Ввод по строке"),
        "Posting" => tr("Проведение"),
        "RealTimePosting" => tr("Оперативное проведение"),
        "RegisterRecordsDeletion" => tr("Удаление движений"),
        "RegisterRecordsWritingOnPost" => tr("Запись движений при проведении"),
        "PostInPrivilegedMode" => tr("Проведение в привилегированном режиме"),
        "UnpostInPrivilegedMode" => tr("Отмена проведения в привилегированном режиме"),
        "RegisterRecords" => tr("Движения"),
        "BasedOn" => tr("Ввод на основании"),
        "InformationRegisterPeriodicity" => tr("Периодичность"),
        "WriteMode" => tr("Режим записи"),
        "RegisterType" => tr("Вид регистра"),
        "MainFilterOnPeriod" => tr("Основной отбор по периоду"),
        "EditType" => tr("Способ редактирования"),
        "CreateOnInput" => tr("Создание при вводе"),
        "DataLockControlMode" => tr("Режим управления блокировкой"),
        "FullTextSearch" => tr("Полнотекстовый поиск"),
        "DataHistory" => tr("История данных"),
        "UseStandardCommands" => tr("Стандартные команды"),
        "IncludeHelpInContents" => tr("Включать в содержание справки"),
        "ObjectPresentation" => tr("Представление объекта"),
        "ListPresentation" => tr("Представление списка"),
        "Explanation" => tr("Пояснение"),
        "MainDataCompositionSchema" => tr("Основная схема компоновки"),
        "DefaultObjectForm" => tr("Основная форма объекта"),
        "DefaultListForm" => tr("Основная форма списка"),
        "DefaultChoiceForm" => tr("Основная форма для выбора"),
        "DefaultFolderForm" => tr("Основная форма группы"),
        "DefaultFolderChoiceForm" => tr("Основная форма выбора группы"),
        "DefaultRecordForm" => tr("Основная форма записи"),
        "DefaultForm" => tr("Основная форма"),
        "DefaultSettingsForm" => tr("Основная форма настроек"),
        "DefaultVariantForm" => tr("Основная форма варианта"),
        "AuxiliaryForm" => tr("Вспомогательная форма"),
        _ => return None,
    })
}

/// A value of a property in the window: «true» → «Да», «HierarchyFoldersAndItems» → «Групп и элементов»;
/// values the Reader does not know are shown as written.
pub fn prop_value(v: &str) -> String {
    let t = match v {
        "true" => tr("Да"),
        "false" => tr("Нет"),
        "HierarchyFoldersAndItems" => tr("Групп и элементов"),
        "HierarchyOfItems" => tr("Элементов"),
        "AsDescription" => tr("В виде наименования"),
        "AsCode" => tr("В виде кода"),
        "AsNumber" => tr("В виде номера"),
        "String" => tr("Строковый"),
        "Number" => tr("Числовой"),
        "Variable" => tr("Переменная"),
        "Fixed" => tr("Фиксированная"),
        "WholeCatalog" => tr("Во всем справочнике"),
        "WithinSubordination" => tr("В пределах подчинения"),
        "WithinOwnerSubordination" => tr("В пределах подчинения владельцу"),
        "ToItems" => tr("Элементам"),
        "ToFolders" => tr("Группам"),
        "ToFoldersAndItems" => tr("Группам и элементам"),
        "Nonperiodical" => tr("Непериодический"),
        "Second" => tr("В пределах секунды"),
        "Day" => tr("В пределах дня"),
        "Month" => tr("В пределах месяца"),
        "Quarter" => tr("В пределах квартала"),
        "Year" => tr("В пределах года"),
        "RecorderPosition" => tr("По позиции регистратора"),
        "Allow" => tr("Разрешить"),
        "Deny" => tr("Запретить"),
        "AutoDelete" => tr("Удалять автоматически"),
        "AutoDeleteOnUnpost" => tr("Удалять автоматически при отмене проведения"),
        "WriteSelected" => tr("Записывать выбранные"),
        "WriteModified" => tr("Записывать измененные"),
        "RecorderSubordinate" => tr("Подчинение регистратору"),
        "Independent" => tr("Независимый"),
        "Balance" => tr("Остатки"),
        "Turnovers" => tr("Обороты"),
        "Managed" => tr("Управляемый"),
        "Automatic" => tr("Автоматический"),
        "AutomaticAndManaged" => tr("Автоматический и управляемый"),
        "Use" => tr("Использовать"),
        "DontUse" => tr("Не использовать"),
        "Auto" => tr("Авто"),
        "InDialog" => tr("В диалоге"),
        "InList" => tr("В списке"),
        "BothWays" => tr("Обоими способами"),
        _ => return v.to_string(),
    };
    t.to_string()
}

/// A property element: its key in the XML spelling and its value, or None when it is not a simple value.
fn simple(e: &X, xml: bool) -> Option<(String, String)> {
    let mut key = e.local.clone();
    if let Some(c) = key.get(..1) {
        key = c.to_uppercase() + &key[1..];
    }
    if SKIP.contains(&key.as_str()) {
        return None;
    }
    if e.children.is_empty() {
        let v = e.text.trim();
        if v.is_empty() || e.attr("nil") == Some("true") {
            return None;
        }
        return Some((key, v.to_string()));
    }
    // a localized string
    if e.children.iter().any(|c| c.local == "item" && c.kid("content").is_some()) || e.kid("value").is_some() && e.kid("key").is_some() {
        let v = if xml { xml_text(Some(e)) } else { localized(&[e]) };
        return (!v.is_empty()).then_some((key, v));
    }
    // a list of references: <Owners><xr:Item>Catalog.X</xr:Item></Owners>, <InputByString><xr:Field>…
    if e.children.iter().all(|c| c.children.is_empty()) {
        let v: Vec<String> = e.children.iter().map(|c| pretty_ref(&c.text)).filter(|s| !s.is_empty()).collect();
        return (!v.is_empty()).then_some((key, v.join(", ")));
    }
    None
}

fn add_prop(o: &mut Object, key: String, value: String) {
    let value = if is_form_prop(&key) || value.contains('.') && !value.contains(' ') {
        value.split(", ").map(pretty_ref).collect::<Vec<_>>().join(", ")
    } else {
        value
    };
    if is_form_prop(&key) && !value.is_empty() {
        o.main_forms.push(value.clone());
    }
    let list = if KNOWN.contains(&key.as_str()) { &mut o.props } else { &mut o.other };
    // EDT repeats an element for every item of a list: <owners>…</owners><owners>…</owners>
    match list.iter_mut().find(|p| p.key == key) {
        Some(p) => {
            p.value.push_str(", ");
            p.value.push_str(&value);
        }
        None => list.push(Prop { key, value }),
    }
}

fn finish(o: &mut Object) {
    o.props.sort_by_key(|p| KNOWN.iter().position(|k| *k == p.key));
}

fn xml_field(e: &X) -> Field {
    let p = e.kid("Properties");
    let g = |n: &str| xml_text(p.and_then(|p| p.kid(n)));
    Field {
        name: g("Name"),
        synonym: g("Synonym"),
        comment: g("Comment"),
        typ: p.and_then(|p| p.kid("Type")).map(type_text).unwrap_or_default(),
        check: g("FillChecking") == "ShowError",
    }
}

/// An object of a Designer XML dump: `<MetaDataObject><Catalog><Properties>…<ChildObjects>…`.
pub fn object_from_xml(root: &X) -> Result<Object> {
    let Some(me) = root.children.iter().find(|c| c.kid("Properties").is_some()) else {
        bail!("{}", tr("в файле нет описания объекта (Properties)"))
    };
    let props = me.kid("Properties").expect("checked");
    let mut o = Object {
        kind: me.local.clone(),
        name: xml_text(props.kid("Name")),
        synonym: xml_text(props.kid("Synonym")),
        comment: xml_text(props.kid("Comment")),
        ..Object::default()
    };
    if o.name.is_empty() {
        bail!("{}", tr("в описании объекта нет имени"));
    }
    for p in &props.children {
        if let Some((k, v)) = simple(p, true) {
            add_prop(&mut o, k, v);
        }
    }
    if let Some(ch) = me.kid("ChildObjects") {
        for c in &ch.children {
            match c.local.as_str() {
                "Attribute" | "AddressingAttribute" => o.attributes.push(xml_field(c)),
                "Dimension" => o.dimensions.push(xml_field(c)),
                "Resource" => o.resources.push(xml_field(c)),
                "EnumValue" => o.values.push(xml_field(c)),
                "TabularSection" => {
                    let f = xml_field(c);
                    let columns = c
                        .kid("ChildObjects")
                        .map(|k| k.kids_named("Attribute").map(xml_field).collect())
                        .unwrap_or_default();
                    o.tabular.push(Section { name: f.name, synonym: f.synonym, comment: f.comment, columns });
                }
                "Form" => o.forms.push(c.text.trim().to_string()),
                _ => {}
            }
        }
    }
    finish(&mut o);
    Ok(o)
}

fn mdo_field(e: &X) -> Field {
    Field {
        name: edt_text(e, "name"),
        synonym: edt_text(e, "synonym"),
        comment: edt_text(e, "comment"),
        typ: e.kid("type").map(type_text).unwrap_or_default(),
        check: edt_text(e, "fillChecking") == "ShowError",
    }
}

/// An object of a 1C:EDT project: `<mdclass:Catalog><name>…<attributes>…</mdclass:Catalog>`.
pub fn object_from_mdo(root: &X) -> Result<Object> {
    let mut o = Object {
        kind: root.local.clone(),
        name: edt_text(root, "name"),
        synonym: edt_text(root, "synonym"),
        comment: edt_text(root, "comment"),
        ..Object::default()
    };
    if o.name.is_empty() {
        bail!("{}", tr("в описании объекта нет имени"));
    }
    for c in &root.children {
        match c.local.as_str() {
            "attributes" | "addressingAttributes" => o.attributes.push(mdo_field(c)),
            "dimensions" => o.dimensions.push(mdo_field(c)),
            "resources" => o.resources.push(mdo_field(c)),
            "enumValues" => o.values.push(mdo_field(c)),
            "tabularSections" => {
                let f = mdo_field(c);
                o.tabular.push(Section {
                    name: f.name,
                    synonym: f.synonym,
                    comment: f.comment,
                    columns: c.kids_named("attributes").map(mdo_field).collect(),
                });
            }
            "forms" => {
                let n = if c.children.is_empty() { pretty_ref(&c.text) } else { edt_text(c, "name") };
                if !n.is_empty() {
                    o.forms.push(n);
                }
            }
            "synonym" => {}
            _ => {
                if let Some((k, v)) = simple(c, false) {
                    add_prop(&mut o, k, v);
                }
            }
        }
    }
    finish(&mut o);
    Ok(o)
}

// ---------- forms ----------

/// A property of an element of a form, named in the window by [`el_prop_title`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ElProp {
    Kind,
    Title,
    DataPath,
    Visible,
    Enabled,
    ReadOnly,
    Group,
    Command,
}

pub fn el_prop_title(p: ElProp) -> &'static str {
    match p {
        ElProp::Kind => tr("Вид"),
        ElProp::Title => tr("Заголовок"),
        ElProp::DataPath => tr("Путь к данным"),
        ElProp::Visible => tr("Видимость"),
        ElProp::Enabled => tr("Доступность"),
        ElProp::ReadOnly => tr("Только просмотр"),
        ElProp::Group => tr("Группировка"),
        ElProp::Command => tr("Команда"),
    }
}

/// What is known of one element of a form beyond its place in the sketch.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ElInfo {
    /// The element in 1C words: «ПолеВвода», «ПолеHTMLДокумента», «Таблица».
    pub type_word: String,
    /// The sketch cannot draw it (HTML, charts, spreadsheet documents…): only its place is shown.
    pub stub: bool,
    /// Properties as written (values of switches as `true`/`false`, see [`prop_value`]).
    pub props: Vec<(ElProp, String)>,
    /// Events with their handlers: («ПриИзменении», «ТоварыПриИзменении»).
    pub events: Vec<(String, String)>,
}

/// A form of the sources: elements for the sketch, what is known of each, the handlers of the form.
#[derive(Debug, Clone, Default)]
pub struct Form {
    pub els: Vec<Element>,
    pub info: HashMap<String, ElInfo>,
    pub events: Vec<(String, String)>,
    pub title: String,
    pub file: PathBuf,
    pub edt: bool,
}

impl Form {
    /// Elements of the tree, the command bar of the form included.
    pub fn count(&self) -> usize {
        fn n(e: &[Element]) -> usize {
            e.iter().map(|x| 1 + n(&x.children)).sum()
        }
        n(&self.els)
    }
}

/// Events in the words of 1C: «OnChange» → «ПриИзменении»; others as written.
pub fn event_word(e: &str) -> String {
    match e {
        "OnChange" => "ПриИзменении",
        "StartChoice" => "НачалоВыбора",
        "ChoiceProcessing" => "ОбработкаВыбора",
        "Clearing" => "Очистка",
        "AutoComplete" => "АвтоПодбор",
        "TextEditEnd" => "ОкончаниеВводаТекста",
        "Opening" => "Открытие",
        "Click" => "Нажатие",
        "Selection" => "Выбор",
        "OnActivateRow" => "ПриАктивизацииСтроки",
        "OnActivateCell" => "ПриАктивизацииПоля",
        "BeforeAddRow" => "ПередНачаломДобавления",
        "BeforeDeleteRow" => "ПередУдалением",
        "AfterDeleteRow" => "ПослеУдаления",
        "OnStartEdit" => "ПриНачалеРедактирования",
        "OnEditEnd" => "ПриОкончанииРедактирования",
        "BeforeEditEnd" => "ПередОкончаниемРедактирования",
        "OnCurrentPageChange" => "ПриСменеСтраницы",
        "OnCreateAtServer" => "ПриСозданииНаСервере",
        "OnOpen" => "ПриОткрытии",
        "BeforeClose" => "ПередЗакрытием",
        "OnClose" => "ПриЗакрытии",
        "BeforeWrite" => "ПередЗаписью",
        "AfterWrite" => "ПослеЗаписи",
        "BeforeWriteAtServer" => "ПередЗаписьюНаСервере",
        "OnWriteAtServer" => "ПриЗаписиНаСервере",
        "AfterWriteAtServer" => "ПослеЗаписиНаСервере",
        "OnReadAtServer" => "ПриЧтенииНаСервере",
        "NotificationProcessing" => "ОбработкаОповещения",
        "FillCheckProcessingAtServer" => "ОбработкаПроверкиЗаполненияНаСервере",
        "OnLoadDataFromSettingsAtServer" => "ПриЗагрузкеДанныхИзНастроекНаСервере",
        "URLProcessing" => "ОбработкаНавигационнойСсылки",
        "DocumentComplete" => "ДокументСформирован",
        "OnClick" => "ПриНажатии",
        other => other,
    }
    .to_string()
}

/// An element by its tag in the dump (EDT's types are brought to the same tags): its kind for the sketch, its
/// name in 1C, and whether only its place is drawn.
fn kind_of(tag: &str, group: &str, button: &str) -> (Kind, &'static str, bool) {
    let horizontal = matches!(group, "Horizontal" | "AlwaysHorizontal" | "HorizontalIfPossible");
    let k = |k: Kind, w: &'static str| (k, w, false);
    match tag {
        "UsualGroup" => k(Kind::Group { horizontal }, "ОбычнаяГруппа"),
        "ColumnGroup" => k(Kind::Group { horizontal }, "ГруппаКолонок"),
        "Pages" => k(Kind::Pages, "Страницы"),
        "Page" => k(Kind::Page, "Страница"),
        "CommandBar" | "AutoCommandBar" => k(Kind::CommandBar, "КоманднаяПанель"),
        "Popup" => k(Kind::Submenu, "Подменю"),
        "ButtonGroup" => k(Kind::ButtonGroup, "ГруппаКнопок"),
        "InputField" => k(Kind::Input, "ПолеВвода"),
        "LabelField" => k(Kind::Label, "ПолеНадписи"),
        "CheckBoxField" => k(Kind::Check, "ПолеФлажка"),
        "RadioButtonField" => k(Kind::Radio, "ПолеПереключателя"),
        "PictureField" => k(Kind::Picture, "ПолеКартинки"),
        "LabelDecoration" => k(Kind::Text, "Надпись"),
        "PictureDecoration" => k(Kind::Image, "Картинка"),
        "Table" => k(Kind::Table, "Таблица"),
        "Button" if button.contains("Hyperlink") => k(Kind::Hyperlink, "Гиперссылка"),
        "Button" => k(Kind::Button, "Кнопка"),
        "HTMLDocumentField" => (Kind::OtherField, "ПолеHTMLДокумента", true),
        "SpreadSheetDocumentField" => (Kind::OtherField, "ПолеТабличногоДокумента", true),
        "TextDocumentField" => (Kind::OtherField, "ПолеТекстовогоДокумента", true),
        "FormattedDocumentField" => (Kind::OtherField, "ПолеФорматированногоДокумента", true),
        "PDFDocumentField" => (Kind::OtherField, "ПолеPDFДокумента", true),
        "ChartField" => (Kind::OtherField, "ПолеДиаграммы", true),
        "GanttChartField" => (Kind::OtherField, "ПолеДиаграммыГанта", true),
        "DendrogramField" => (Kind::OtherField, "ПолеДендрограммы", true),
        "GraphicalSchemaField" => (Kind::OtherField, "ПолеГрафическойСхемы", true),
        "GeographicalSchemaField" => (Kind::OtherField, "ПолеГеографическойСхемы", true),
        "PlannerField" => (Kind::OtherField, "ПолеПланировщика", true),
        "CalendarField" => (Kind::OtherField, "ПолеКалендаря", true),
        "PeriodField" => (Kind::OtherField, "ПолеПериода", true),
        "TrackBarField" => (Kind::OtherField, "ПолеПолосыРегулирования", true),
        "ProgressBarField" => (Kind::OtherField, "ПолеИндикатора", true),
        _ if tag.ends_with("Field") => (Kind::OtherField, "Поле", true),
        _ => (Kind::Unknown, "Элемент", false),
    }
}

/// Tags that are parts of other elements, not elements of the tree.
fn auxiliary(tag: &str) -> bool {
    matches!(
        tag,
        "ContextMenu" | "ExtendedTooltip" | "SearchStringAddition" | "ViewStatusAddition" | "SearchControlAddition"
    )
}

struct Raw<'a> {
    tag: String,
    button: String,
    group: String,
    name: String,
    title: String,
    props: Vec<(ElProp, String)>,
    events: Vec<(String, String)>,
    kids: Vec<&'a X>,
}

fn build(r: Raw, info: &mut HashMap<String, ElInfo>, children: Vec<Element>) -> Element {
    let (kind, word, stub) = kind_of(&r.tag, &r.group, &r.button);
    let mut props = vec![(ElProp::Kind, word.to_string())];
    if !r.title.is_empty() {
        props.push((ElProp::Title, r.title.clone()));
    }
    props.extend(r.props);
    info.insert(r.name.clone(), ElInfo { type_word: word.to_string(), stub, props, events: r.events });
    Element { kind, name: r.name, title: r.title, children }
}

fn xml_raw(e: &X) -> Option<Raw<'_>> {
    let name = e.attr("name")?.to_string();
    let mut r = Raw {
        tag: e.local.clone(),
        button: e.kid_text("Type").unwrap_or("").to_string(),
        group: e.kid_text("Group").unwrap_or("").to_string(),
        title: xml_text(e.kid("Title")),
        name,
        props: Vec::new(),
        events: Vec::new(),
        kids: Vec::new(),
    };
    for (tag, p) in [
        ("DataPath", ElProp::DataPath),
        ("Visible", ElProp::Visible),
        ("Enabled", ElProp::Enabled),
        ("ReadOnly", ElProp::ReadOnly),
        ("Group", ElProp::Group),
        ("CommandName", ElProp::Command),
    ] {
        if let Some(v) = e.kid_text(tag).map(str::trim).filter(|v| !v.is_empty()) {
            r.props.push((p, v.to_string()));
        }
    }
    if let Some(ev) = e.kid("Events") {
        r.events = ev.kids_named("Event").map(|x| (event_word(x.attr("name").unwrap_or("")), x.text.trim().to_string())).collect();
    }
    if let Some(ch) = e.kid("ChildItems") {
        r.kids = ch.children.iter().filter(|c| !auxiliary(&c.local)).collect();
    }
    Some(r)
}

fn xml_element(e: &X, info: &mut HashMap<String, ElInfo>) -> Option<Element> {
    let mut r = xml_raw(e)?;
    let kids = std::mem::take(&mut r.kids);
    let children = kids.into_iter().filter_map(|c| xml_element(c, info)).collect();
    Some(build(r, info, children))
}

/// A managed form of a Designer XML dump (`Form.xml`).
pub fn form_from_xml(root: &X) -> Result<Form> {
    if root.local != "Form" {
        bail!("{}", tr("это не описание управляемой формы"));
    }
    let mut f = Form { title: xml_text(root.kid("Title")), ..Form::default() };
    if let Some(bar) = root.kid("AutoCommandBar") {
        if let Some(e) = xml_element(bar, &mut f.info) {
            f.els.push(e);
        }
    }
    if let Some(ch) = root.kid("ChildItems") {
        for c in ch.children.iter().filter(|c| !auxiliary(&c.local)) {
            if let Some(e) = xml_element(c, &mut f.info) {
                f.els.push(e);
            }
        }
    }
    if let Some(ev) = root.kid("Events") {
        f.events = ev.kids_named("Event").map(|x| (event_word(x.attr("name").unwrap_or("")), x.text.trim().to_string())).collect();
    }
    Ok(f)
}

fn edt_raw(e: &X) -> Option<Raw<'_>> {
    let name = edt_text(e, "name");
    if name.is_empty() {
        return None;
    }
    let xsi = e.attr("type").unwrap_or("");
    let xsi = xsi.rsplit_once(':').map_or(xsi, |x| x.1);
    let typ = edt_text(e, "type");
    let tag = match xsi {
        "FormGroup" | "FormField" => typ.clone(),
        "Decoration" if typ == "Picture" => "PictureDecoration".to_string(),
        "Decoration" => "LabelDecoration".to_string(),
        "Button" => "Button".to_string(),
        "Table" => "Table".to_string(),
        "" if e.local == "autoCommandBar" => "AutoCommandBar".to_string(),
        other => other.to_string(),
    };
    let mut r = Raw {
        tag,
        button: if xsi == "Button" { typ } else { String::new() },
        group: e.kid("extInfo").map(|x| edt_text(x, "group")).unwrap_or_default(),
        title: edt_text(e, "title"),
        name,
        props: Vec::new(),
        events: e
            .kids_named("handlers")
            .map(|h| (event_word(&edt_text(h, "event")), edt_text(h, "name")))
            .collect(),
        kids: e.kids_named("items").collect(),
    };
    if let Some(d) = e.kid("dataPath") {
        let v = edt_text(d, "segments");
        if !v.is_empty() {
            r.props.push((ElProp::DataPath, v));
        }
    }
    for (tag, p) in [("visible", ElProp::Visible), ("enabled", ElProp::Enabled), ("readOnly", ElProp::ReadOnly), ("commandName", ElProp::Command)] {
        let v = edt_text(e, tag);
        if !v.is_empty() {
            r.props.push((p, v));
        }
    }
    if !r.group.is_empty() {
        r.props.push((ElProp::Group, r.group.clone()));
    }
    Some(r)
}

fn edt_element(e: &X, info: &mut HashMap<String, ElInfo>) -> Option<Element> {
    let mut r = edt_raw(e)?;
    let kids = std::mem::take(&mut r.kids);
    let children = kids.into_iter().filter_map(|c| edt_element(c, info)).collect();
    Some(build(r, info, children))
}

/// A managed form of a 1C:EDT project (`Form.form`).
pub fn form_from_edt(root: &X) -> Result<Form> {
    if root.local != "Form" {
        bail!("{}", tr("это не описание управляемой формы"));
    }
    let mut f = Form { title: edt_text(root, "title"), ..Form::default() };
    if let Some(bar) = root.kid("autoCommandBar") {
        if let Some(e) = edt_element(bar, &mut f.info) {
            f.els.push(e);
        }
    }
    for c in root.kids_named("items") {
        if let Some(e) = edt_element(c, &mut f.info) {
            f.els.push(e);
        }
    }
    f.events = root.kids_named("handlers").map(|h| (event_word(&edt_text(h, "event")), edt_text(h, "name"))).collect();
    Ok(f)
}

/// Reads the form described in `path` (Form.xml of a dump or Form.form of EDT).
pub fn read_form(path: &Path) -> Result<Form> {
    let root = read(path)?;
    let edt = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("form"));
    let mut f = if edt { form_from_edt(&root)? } else { form_from_xml(&root)? };
    f.file = path.to_path_buf();
    f.edt = edt;
    Ok(f)
}

/// What the sources are, for the head of the window: «XML-выгрузка · 8.3.24» or «Проект EDT · 8.3.24» (the
/// compatibility mode, when it is set). Reads only the start of the configuration's description.
pub fn source_kind(dir: &Path) -> String {
    let root = onec_1cd::sources::root(dir);
    let edt = root != dir || dir.join(".project").is_file();
    let file = if edt { root.join("Configuration").join("Configuration.mdo") } else { dir.join("Configuration.xml") };
    let mut head = String::new();
    if let Ok(f) = std::fs::File::open(&file) {
        use std::io::Read;
        let mut buf = vec![0u8; 256 * 1024];
        let n = f.take(256 * 1024).read(&mut buf).unwrap_or(0);
        head = String::from_utf8_lossy(&buf[..n]).into_owned();
    }
    let tag = if edt { "<compatibilityMode>" } else { "<CompatibilityMode>" };
    let ver = head
        .split_once(tag)
        .and_then(|(_, r)| r.split_once('<'))
        .map(|(v, _)| v.trim().trim_start_matches("Version").replace('_', "."))
        .filter(|v| !v.is_empty() && v != "DontUse");
    let what = if edt { tr("Проект EDT") } else { tr("XML-выгрузка") };
    match ver {
        Some(v) => format!("{what} · {v}"),
        None => what.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg83() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/cfg83")
    }

    #[test]
    fn object_of_an_xml_dump() {
        let d = cfg83();
        let p = object_file(&d, "Документы", "ЗаказКлиента").unwrap();
        let o = read_object(&p).unwrap();
        assert_eq!((o.kind.as_str(), o.name.as_str(), o.edt), ("Document", "ЗаказКлиента", false));
        let a = o.attributes.iter().find(|a| a.name == "Контрагент").unwrap();
        assert_eq!(a.typ, "Справочник.Контрагенты");
        let q = o.attributes.iter().find(|a| a.name == "Количество").unwrap();
        assert_eq!(q.typ, "Число(15,3)");
        assert!(o.props.iter().any(|p| p.key == "NumberLength" && p.value == "11"));
        // the known ones in the order of KNOWN
        let pos = |k: &str| o.props.iter().position(|p| p.key == k);
        assert!(pos("NumberType") < pos("NumberLength"));
        let c = read_object(&object_file(&d, "Справочники", "Номенклатура").unwrap()).unwrap();
        assert_eq!(c.kind, "Catalog");
        assert!(c.props.iter().any(|p| p.key == "CodeLength" && p.value == "9"));
        assert!(c.props.iter().any(|p| p.key == "Hierarchical" && p.value == "false"));
        let r = read_object(&object_file(&d, "РегистрыНакопления", "Продажи").unwrap()).unwrap();
        assert!(!r.dimensions.is_empty() && !r.resources.is_empty(), "{r:?}");
        let f = read_object(&object_file(&d, "Обработки", "ПримерыЭлементов").unwrap()).unwrap();
        assert_eq!(f.forms, ["Форма"]);
    }

    #[test]
    fn object_with_tabular_sections_and_checks_from_xml() {
        let x = r#"<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config">
<Catalog uuid="1"><Properties><Name>Товары</Name><Synonym><v8:item><v8:lang>ru</v8:lang><v8:content>Товары</v8:content></v8:item></Synonym><Comment/>
<Hierarchical>true</Hierarchical><CodeLength>11</CodeLength><DataLockFields/><ChoiceHistoryOnInput>Auto</ChoiceHistoryOnInput>
<InputByString><xr:Field>Catalog.Товары.StandardAttribute.Description</xr:Field><xr:Field>Catalog.Товары.Attribute.Артикул</xr:Field></InputByString>
<DefaultObjectForm>Catalog.Товары.Form.ФормаЭлемента</DefaultObjectForm></Properties>
<ChildObjects>
<Attribute uuid="2"><Properties><Name>Артикул</Name><Synonym/><Comment/><Type><v8:Type>xs:string</v8:Type><v8:StringQualifiers><v8:Length>25</v8:Length></v8:StringQualifiers></Type><FillChecking>ShowError</FillChecking></Properties></Attribute>
<Attribute uuid="3"><Properties><Name>Описание</Name><Type><v8:Type>xs:string</v8:Type><v8:StringQualifiers><v8:Length>0</v8:Length></v8:StringQualifiers></Type><FillChecking>DontCheck</FillChecking></Properties></Attribute>
<TabularSection uuid="4"><Properties><Name>Штрихкоды</Name></Properties><ChildObjects>
<Attribute uuid="5"><Properties><Name>Штрихкод</Name><Type><v8:Type>xs:string</v8:Type><v8:StringQualifiers><v8:Length>50</v8:Length></v8:StringQualifiers></Type></Properties></Attribute>
</ChildObjects></TabularSection>
<Form>ФормаЭлемента</Form><Form>ФормаСписка</Form>
</ChildObjects></Catalog></MetaDataObject>"#;
        let o = object_from_xml(&xmltree::parse(x).unwrap()).unwrap();
        assert_eq!(o.attributes[0], Field { name: "Артикул".into(), typ: "Строка(25)".into(), check: true, ..Field::default() });
        assert_eq!(o.attributes[1].typ, "Строка");
        assert!(!o.attributes[1].check);
        assert_eq!(o.tabular[0].name, "Штрихкоды");
        assert_eq!(o.tabular[0].columns[0].typ, "Строка(50)");
        assert_eq!(o.forms, ["ФормаЭлемента", "ФормаСписка"]);
        assert_eq!(o.main_forms, ["ФормаЭлемента"]);
        assert!(o.props.iter().any(|p| p.key == "InputByString" && p.value == "Наименование, Артикул"));
        assert!(o.other.iter().any(|p| p.key == "ChoiceHistoryOnInput"));
        assert!(!o.other.iter().any(|p| p.key == "DataLockFields"), "empty properties are left out");
    }

    #[test]
    fn object_of_an_edt_project() {
        let x = r#"<?xml version="1.0" encoding="UTF-8"?>
<mdclass:Catalog xmlns:mdclass="http://g5.1c.ru/v8/dt/metadata/mdclass" uuid="1">
  <producedTypes><objectType typeId="1" valueTypeId="2"/></producedTypes>
  <name>Товары</name>
  <synonym><key>en</key><value>Goods</value></synonym>
  <synonym><key>ru</key><value>Товары</value></synonym>
  <hierarchical>true</hierarchical>
  <owners>Catalog.Контрагенты</owners>
  <owners>Catalog.Склады</owners>
  <codeLength>11</codeLength>
  <defaultObjectForm>Catalog.Товары.Form.ФормаЭлемента</defaultObjectForm>
  <attributes uuid="2">
    <name>Вес</name>
    <type><types>Number</types><numberQualifiers><precision>15</precision><scale>3</scale></numberQualifiers></type>
    <fillChecking>ShowError</fillChecking>
  </attributes>
  <attributes uuid="3">
    <name>Производитель</name>
    <type><types>CatalogRef.Контрагенты</types></type>
  </attributes>
  <tabularSections uuid="4">
    <name>Характеристики</name>
    <attributes uuid="5"><name>Значение</name><type><types>String</types><types>Date</types><dateQualifiers><dateFractions>DateTime</dateFractions></dateQualifiers></type></attributes>
  </tabularSections>
  <forms uuid="6"><name>ФормаЭлемента</name></forms>
</mdclass:Catalog>"#;
        let o = object_from_mdo(&xmltree::parse(x).unwrap()).unwrap();
        assert_eq!((o.kind.as_str(), o.synonym.as_str()), ("Catalog", "Товары"));
        assert_eq!(o.attributes[0].typ, "Число(15,3)");
        assert!(o.attributes[0].check);
        assert_eq!(o.attributes[1].typ, "Справочник.Контрагенты");
        assert_eq!(o.tabular[0].columns[0].typ, "Строка, Дата и время");
        assert_eq!(o.forms, ["ФормаЭлемента"]);
        assert_eq!(o.main_forms, ["ФормаЭлемента"]);
        let p = |k: &str| o.props.iter().find(|p| p.key == k).map(|p| p.value.clone());
        assert_eq!(p("Owners").as_deref(), Some("Справочник.Контрагенты, Справочник.Склады"));
        assert_eq!(p("CodeLength").as_deref(), Some("11"));
        assert_eq!(p("Hierarchical").as_deref(), Some("true"));
    }

    #[test]
    fn a_broken_file_says_why() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("Продажи.xml");
        std::fs::write(&p, "<MetaDataObject><Report><Properties><Name>Продажи</Name></Properties>").unwrap();
        assert!(read_object(&p).is_err());
        std::fs::write(&p, "<MetaDataObject><Report/></MetaDataObject>").unwrap();
        assert!(read_object(&p).is_err());
        // cut in the middle: the beginning reads, but the file is not whole
        let whole = std::fs::read_to_string(cfg83().join("Reports/ПрайсЛист.xml")).unwrap();
        std::fs::write(&p, &whole[..whole.char_indices().nth(whole.chars().count() / 2).unwrap().0]).unwrap();
        let e = read_object(&p).unwrap_err().to_string();
        assert!(e.contains(tr("файл обрывается: XML не закончен")) || e.contains("XML"), "{e}");
    }

    fn walk<'a>(e: &'a [Element], out: &mut Vec<&'a Element>) {
        for x in e {
            out.push(x);
            walk(&x.children, out);
        }
    }

    #[test]
    fn form_of_an_xml_dump() {
        let m = cfg83().join("DataProcessors/ПримерыЭлементов/Forms/Форма/Ext/Form/Module.bsl");
        let p = form_file(&m).unwrap();
        assert!(p.ends_with("Ext/Form.xml"));
        let f = read_form(&p).unwrap();
        assert_eq!(f.els[0].kind, Kind::CommandBar);
        let mut all = Vec::new();
        walk(&f.els, &mut all);
        let t = all.iter().find(|e| e.name == "Товары").unwrap();
        assert_eq!(t.kind, Kind::Table);
        assert!(t.children.iter().any(|c| c.name == "ТоварыНоменклатура"));
        assert!(!all.iter().any(|e| e.name.ends_with("КонтекстноеМеню") || e.name.ends_with("СтрокаПоиска")));
        assert!(matches!(all.iter().find(|e| e.name == "Страницы").unwrap().kind, Kind::Pages));
        let i = &f.info["Наименование"];
        assert_eq!(i.type_word, "ПолеВвода");
        assert!(i.props.iter().any(|(k, _)| *k == ElProp::DataPath));
        assert!(f.events.iter().any(|(e, _)| e == "ПриСозданииНаСервере"));
        let u = &f.info["Уровень"];
        assert!(u.stub, "a track bar is not drawn, only its place");
        assert_eq!(f.count(), all.len());
    }

    #[test]
    fn form_of_an_edt_project() {
        let x = r#"<?xml version="1.0" encoding="UTF-8"?>
<form:Form xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:form="http://g5.1c.ru/v8/dt/form">
  <items xsi:type="form:FormGroup">
    <name>ГруппаШапка</name><id>1</id>
    <title><key>ru</key><value>Шапка</value></title>
    <items xsi:type="form:FormField">
      <name>Номер</name><id>2</id><visible>true</visible>
      <dataPath xsi:type="form:DataPath"><segments>Объект.Номер</segments></dataPath>
      <contextMenu><name>НомерКонтекстноеМеню</name><id>3</id></contextMenu>
      <extendedTooltip><name>НомерРасширеннаяПодсказка</name><id>4</id><type>Label</type></extendedTooltip>
      <handlers><event>OnChange</event><name>НомерПриИзменении</name></handlers>
      <type>InputField</type>
    </items>
    <items xsi:type="form:FormField">
      <name>Подсказка</name><id>5</id>
      <type>HTMLDocumentField</type>
    </items>
    <items xsi:type="form:Button">
      <name>Подбор</name><id>6</id>
      <type>Hyperlink</type>
      <commandName>Form.Command.Подбор</commandName>
    </items>
    <type>UsualGroup</type>
    <extInfo xsi:type="form:UsualGroupExtInfo"><group>AlwaysHorizontal</group></extInfo>
  </items>
  <items xsi:type="form:Table">
    <name>Товары</name><id>7</id>
    <items xsi:type="form:FormField"><name>ТоварыСумма</name><id>8</id><type>InputField</type></items>
  </items>
  <items xsi:type="form:Decoration"><name>Картинка1</name><id>9</id><type>Picture</type></items>
  <autoCommandBar><name>ФормаКоманднаяПанель</name><id>-1</id></autoCommandBar>
  <handlers><event>OnOpen</event><name>ПриОткрытии</name></handlers>
</form:Form>"#;
        let f = form_from_edt(&xmltree::parse(x).unwrap()).unwrap();
        assert_eq!(f.els[0].kind, Kind::CommandBar);
        let g = &f.els[1];
        assert_eq!((g.kind.clone(), g.title.as_str()), (Kind::Group { horizontal: true }, "Шапка"));
        assert_eq!(g.children.len(), 3, "context menus and tooltips are not elements");
        assert_eq!(g.children[0].kind, Kind::Input);
        assert_eq!(g.children[1].kind, Kind::OtherField);
        assert_eq!(g.children[2].kind, Kind::Hyperlink);
        assert_eq!(f.els[2].kind, Kind::Table);
        assert_eq!(f.els[3].kind, Kind::Image);
        let n = &f.info["Номер"];
        assert_eq!(n.events, [("ПриИзменении".to_string(), "НомерПриИзменении".to_string())]);
        assert!(n.props.contains(&(ElProp::DataPath, "Объект.Номер".to_string())));
        assert!(f.info["Подсказка"].stub);
        assert_eq!(f.info["Подсказка"].type_word, "ПолеHTMLДокумента");
        assert_eq!(f.events, [("ПриОткрытии".to_string(), "ПриОткрытии".to_string())]);
    }

    #[test]
    fn files_of_an_edt_project_are_found() {
        let d = tempfile::tempdir().unwrap();
        let e = d.path();
        std::fs::write(e.join(".project"), "").unwrap();
        let obj = e.join("src/Catalogs/Товары");
        std::fs::create_dir_all(obj.join("Forms/ФормаЭлемента")).unwrap();
        std::fs::write(obj.join("Товары.mdo"), "<mdclass:Catalog xmlns:mdclass=\"x\"><name>Товары</name></mdclass:Catalog>").unwrap();
        std::fs::write(obj.join("Forms/ФормаЭлемента/Module.bsl"), "").unwrap();
        std::fs::write(obj.join("Forms/ФормаЭлемента/Form.form"), "<form:Form xmlns:form=\"f\"/>").unwrap();
        std::fs::create_dir_all(e.join("src/Configuration")).unwrap();
        std::fs::write(e.join("src/Configuration/Configuration.mdo"), "<x><compatibilityMode>8.3.24</compatibilityMode></x>").unwrap();
        let p = object_file(e, "Справочники", "Товары").unwrap();
        assert!(read_object(&p).unwrap().edt);
        let f = form_file(&obj.join("Forms/ФормаЭлемента/Module.bsl")).unwrap();
        assert!(read_form(&f).unwrap().edt);
        assert!(source_kind(e).ends_with("8.3.24"));
        assert!(source_kind(&cfg83()).starts_with(tr("XML-выгрузка")));
    }

    #[test]
    fn references_read_as_people_say_them() {
        assert_eq!(pretty_ref("Catalog.Товары.StandardAttribute.Code"), "Код");
        assert_eq!(pretty_ref("Document.Заказ.Form.ФормаДокумента"), "ФормаДокумента");
        assert_eq!(pretty_ref("Catalog.Контрагенты"), "Справочник.Контрагенты");
        assert_eq!(prop_value("true"), tr("Да"));
        assert_eq!(prop_value("НечтоСвоё"), "НечтоСвоё");
    }
}
