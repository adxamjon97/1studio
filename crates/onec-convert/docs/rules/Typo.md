# Опечатка (Typo)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **warning** | CODE_SMELL | INFO | включено | BSL LS |

Параметры BSL LS: `minWordLength` = `3`, `userWordsToIgnore` = `None`, `caseInsensitive` = `None`

## Описание

<!-- Описание диагностики заполняется вручную. Необходимо понятным языком описать смысл и схему работу -->
Проверка орфографических ошибок осуществляется с помощью [LanguageTool](https://languagetool.org/ru/). Проверяемые строки разбиваются по camelCase 
и проверяются на соответствие во встроенном словаре.

## Источники

<!-- Необходимо указывать ссылки на все источники, из которых почерпнута информация для создания диагностики -->

* Полезная информация: [Русский язык для всех](http://gramota.ru/)
* [Страница LanguageTool](https://languagetool.org/ru/)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/Typo.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
