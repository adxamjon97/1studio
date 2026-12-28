# Проверка кода BSL в edtconv

`edtconv check` проверяет модули 1С без Java и платформы. Правила те же, что у BSL Language Server (BSL LS) 1.0.7, плюс свои.

## Откуда правила

- **sonar-bsl-plugin-community** - плагин SonarQube. Своих правил у него нет: он показывает диагностики BSL LS как правила Sonar или
  берёт готовый отчёт BSL LS в формате json (`sonar.bsl.languageserver.reportPaths`).
- **BSL LS** - программа на Java, LGPL-3.0. Правила `crates/bsl-check` перенесены с неё, поэтому у этого крейта та же лицензия
  (`crates/bsl-check/NOTICE.md`).

## Что совместимо

- Ключи правил, их параметры и тексты - как у BSL LS (`ParseError`, `CreateQueryInCycle` и другие).
- Настройки читаются из `.bsl-language-server.json`: режим, включение правил и параметры.
- Подавление в коде: `// BSLLS:<Ключ>-off` и `// BSLLS:<Ключ>-on`.
- Отчёт `--json` - в формате json BSL LS, его принимает SonarQube.
- `--bsl-ls` дополнительно запускает BSL LS как внешнюю программу и объединяет отчёты.

## Как устроено

| Что | Где |
|---|---|
| Правила по дереву модуля (tree-sitter-bsl) | `crates/bsl-check/src/rules/` |
| Правила по строкам и лексемам | `src/check/rules.rs`, `src/check/lexer.rs` |
| Сложность методов, запросы в цикле | `src/check/methods.rs` |
| Состав конфигурации, повтор uuid | `src/check/structure.rs` |
| Метаданные для правил: режим совместимости, флаги общих модулей | `crates/bsl-check/src/config.rs` |
| Описания для `edtconv rules show` | [rules/](rules/README.md), собирает `tools/gen-rule-docs.py` |
| Свои правила JSON | [rules/plugins.md](rules/plugins.md) |

## Как проверяется совпадение с BSL LS

Тестовые модули BSL LS лежат в `crates/bsl-check/tests/bslls/`, ожидаемые места - в `crates/bsl-check/tests/bslls-expected.json`. Их
извлекает из Java-тестов `tools/bslls-oracle.py`.

- Когнитивная сложность считается как в BSL LS: +1 и +вложенность за условие, цикл, `Исключение`, `?(`; +1 за `ИначеЕсли`, `Иначе`,
  `Перейти`, рекурсию и каждую последовательность одинаковых `И`/`ИЛИ`.
- Длина строки считается до конца последней лексемы, табуляция - один знак.
- Каталог всех правил BSL LS - [bsl-rules.md](bsl-rules.md), проверки 1C:EDT - [edt-checks.md](edt-checks.md).
