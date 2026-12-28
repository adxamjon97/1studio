# Есть локализованный текст для всех заявленных в конфигурации языков (MultilingualStringHasAllDeclaredLanguages)

| Уровень | Тип | Важность | По умолчанию | Источник |
| :-- | :-- | :-- | :-- | :-- |
| **error** | ERROR | MINOR | включено | BSL LS |

## Описание

НСтр в мультиязычной конфигурации имеет разные фрагменты для разных языков.
Если запустить сеанс под кодом языка, которого нет в строке передаваемой в NStr то она вернет пустую строку.

## Источники

- [требования по локализации](https://its.1c.ru/db/v8std/content/763/hdoc)

---

Текст правила: [BSL Language Server](https://github.com/1c-syntax/bsl-language-server/blob/develop/docs/diagnostics/MultilingualStringHasAllDeclaredLanguages.md), LGPL-3.0, © 1c-syntax. Реализация в edtconv: `bsl-check` (Rust).
