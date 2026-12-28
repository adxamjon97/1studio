# Запрещенные слова (BadWords)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | MAJOR | выключено | BSL LS |

Параметры BSL LS: `badWords` = ``, `findInComments` = `true`

## Описание

В тексте модулей не должны встречаться запрещенные слова.
Список запрещенных слов задается регулярным выражением.
Поиск производится без учета регистра символов.

**Примеры настройки:**

"редиска|лопух|экзистенциальность"

"ло(х|шара|шпед)"

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/BadWords.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
