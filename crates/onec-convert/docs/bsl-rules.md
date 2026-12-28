# Правила BSL LS (= правила SonarQube для 1С): каталог для edtconv

Источник: BSL Language Server 1.0.7 (аннотации `@DiagnosticMetadata`/`@DiagnosticParameter`
и названия из `*_ru.properties` в jar). Это ровно то, что SonarQube показывает как правила 1С: плагин
sonar-bsl-plugin-community регистрирует диагностики BSL LS как свои правила. Машиночитаемо - `data/bsl-rules.json`
(ключ, названия ru/en, тип, важность, теги, минуты на исправление, включено ли по умолчанию, параметры).
Код правил BSL LS - LGPL-3.0: правила
`bsl-check` перенесены с него и остаются под LGPL-3.0 (`crates/bsl-check/NOTICE.md`), ключи и параметры - те же.

> Каталог составлен 07.12.2026, «Порядок переноса» и «Уровень» - план того времени: правила уже перенесены.

## Сводка: 186 правил

| Тип | Кол-во |
|---|---:|
| CODE_SMELL (дефект кода) | 110 |
| ERROR (ошибка) | 61 |
| SECURITY_HOTSPOT | 8 |
| VULNERABILITY (уязвимость) | 7 |

Что нужно edtconv, чтобы проверять правило («уровень»):

| Уровень | Правил | Что нужно |
|---|---:|---|
| 1 текст/токены | 20 | строки и лексемы модуля (длина строки, запрещённые слова, символы) |
| 2 синтаксическое дерево | 101 | парсер BSL (дерево модуля, методы, выражения) |
| 3 запросы | 15 | парсер языка запросов 1С внутри строк |
| 4 метаданные | 50 | модель метаданных конфигурации (объекты, общие модули, формы) - у edtconv она уже есть |

Уровень - оценка по базовому классу правила в BSL LS и его ссылкам на метаданные: для части правил уровня 1 на
деле нужно дерево (например, DeprecatedMethodCall), уточняется при переносе. Выключены по умолчанию - 14; с параметрами - 51. Порядок переноса в edtconv: 1 → 2 → 4 → 3.

## Все правила

| Ключ | Название | Тип | Важность | Теги | Уровень | По умолч. | Параметры |
|---|---|---|---|---|---|---|---|
| BadWords | Запрещенные слова | CODE_SMELL | MAJOR | design | 1 текст/токены | нет | badWords=, findInComments=true |
| CanonicalSpellingKeywords | Каноническое написание ключевых слов | CODE_SMELL | INFO | standard | 1 текст/токены | да |  |
| CommentedCode | Закомментированный фрагмент кода | CODE_SMELL | MINOR | standard,badpractice | 1 текст/токены | да | threshold=0.9, exclusionPrefixes=None |
| ConsecutiveEmptyLines | Подряд идущие пустые строки | CODE_SMELL | INFO | badpractice | 1 текст/токены | да | allowedEmptyLinesCount=1 |
| CrazyMultilineString | Безумные многострочные литералы | CODE_SMELL | MAJOR | badpractice,suspicious,unpredictable | 1 текст/токены | да |  |
| DeprecatedMethodCall | Устаревшие методы не должны использоваться | CODE_SMELL | MINOR | deprecated,design | 1 текст/токены | да |  |
| EventHandlerInvalidSignature | Несоответствие сигнатуры обработчика события | ERROR | MAJOR | suspicious,standard | 1 текст/токены | да |  |
| GlobalContextMethodCollision8312 | Конфликт имен методов с методами глобального контекста | ERROR | BLOCKER | error,unpredictable | 1 текст/токены | да |  |
| IncorrectLineBreak | Неправильный перенос выражения | CODE_SMELL | INFO | standard,badpractice | 1 текст/токены | да | checkFirstSymbol=true, listOfIncorrectFirstSymbol=None, checkLastSymbol=true, listOfIncorrectLastSymbol=ИЛИ|И|OR|AND|\\+|-|/|%|\\* |
| InvalidCharacterInFile | Недопустимый символ | ERROR | MAJOR | error,standard,unpredictable | 1 текст/токены | да |  |
| LatinAndCyrillicSymbolInWord | Смешивание латинских и кириллических символов в одном идентификаторе | CODE_SMELL | MINOR | brainoverload,suspicious | 1 текст/токены | да | excludeWords=ЧтениеXML, ЧтениеJSON, ЗаписьXML, ЗаписьJSON, ComОбъект, ФабрикаXDTO, ОбъектXDTO, СоединениеFTP, HTTPСоединение, HTTPЗапрос, HTTPСервисОтвет, SMSСообщение, WSПрокси, allowTrailingPartsInAnotherLanguage=true |
| LineLength | Ограничение на длину строки | CODE_SMELL | MINOR | standard,badpractice | 1 текст/токены | да | maxLineLength=120, checkMethodDescription=true, excludeTrailingComments=false |
| MissingSpace | Пропущены пробелы слева или справа от операторов `+ - * / = % < > <> <= >=`, от ключевых слов, а так же справа от `,` и `;` | CODE_SMELL | INFO | badpractice | 1 текст/токены | да | listForCheckLeft=, listForCheckRight=, ;, listForCheckLeftAndRight=+ - * / = % < > <> <= >=, checkSpaceToRightOfUnary=false, allowMultipleCommas=false |
| RewriteMethodParameter | Перезапись параметров метода | CODE_SMELL | MAJOR | suspicious | 1 текст/токены | да |  |
| SpaceAtStartComment | Пробел в начале комментария | CODE_SMELL | INFO | standard | 1 текст/токены | да | commentsAnnotation=None, useStrictValidation=true |
| TransferringParametersBetweenClientAndServer | Передача параметров между клиентом и сервером | CODE_SMELL | MAJOR | badpractice,performance,standard | 1 текст/токены | да | cachedValueNames= |
| Typo | Опечатка | CODE_SMELL | INFO | badpractice | 1 текст/токены | да | minWordLength=3, userWordsToIgnore=None, caseInsensitive=None |
| UnavailableMemberCall | Использование метода/свойства, недоступного в целевой версии платформы | ERROR | MAJOR | suspicious | 1 текст/токены | да |  |
| UsingServiceTag | Использование служебных тегов | CODE_SMELL | INFO | badpractice | 1 текст/токены | да | serviceTags=None |
| YoLetterUsage | Использование буквы "ё" в текстах модулей | CODE_SMELL | INFO | standard | 1 текст/токены | да |  |
| AllFunctionPathMustHaveReturn | Все возможные пути выполнения функции должны содержать оператор Возврат | CODE_SMELL | MAJOR | unpredictable,badpractice,suspicious | 2 синтаксическое дерево | да | loopsExecutedAtLeastOnce=true, ignoreMissingElseOnExit=false |
| AssignToReadOnlyProperty | Присвоение значения свойству, доступному только для чтения | ERROR | MAJOR | suspicious | 2 синтаксическое дерево | да |  |
| BadExceptionCategory | Недопустимая категория исключений | CODE_SMELL | INFO | badpractice | 2 синтаксическое дерево | да |  |
| BeginTransactionBeforeTryCatch | Нарушение правил работы с транзакциями для метода 'НачатьТранзакцию' | ERROR | MAJOR | standard | 2 синтаксическое дерево | да |  |
| CodeBlockBeforeSub | Определения методов должны размещаться перед операторами тела модуля | ERROR | BLOCKER | error | 2 синтаксическое дерево | да |  |
| CognitiveComplexity | Когнитивная сложность | CODE_SMELL | CRITICAL | brainoverload | 2 синтаксическое дерево | да | complexityThreshold=15, checkModuleBody=true |
| CommitTransactionOutsideTryCatch | Нарушение правил работы с транзакциями для метода 'ЗафиксироватьТранзакцию' | ERROR | MAJOR | standard | 2 синтаксическое дерево | да |  |
| CommonModuleAssign | Присвоение общему модулю | ERROR | BLOCKER | error | 2 синтаксическое дерево | да |  |
| CompareWithBoolean | Сравнение с булевой константой | CODE_SMELL | MINOR | clumsy,suspicious | 2 синтаксическое дерево | да |  |
| CreateQueryInCycle | Выполнение запроса в цикле | ERROR | CRITICAL | performance | 2 синтаксическое дерево | да |  |
| CyclomaticComplexity | Цикломатическая сложность | CODE_SMELL | CRITICAL | brainoverload | 2 синтаксическое дерево | да | complexityThreshold=20, checkModuleBody=true |
| DeletingCollectionItem | Удаление элемента при обходе коллекции посредством оператора "Для каждого ... Из ... Цикл" | ERROR | MAJOR | standard,error | 2 синтаксическое дерево | да |  |
| DeprecatedAttributes8312 | Устаревшие объекты платформы 8.3.12 | CODE_SMELL | INFO | deprecated | 2 синтаксическое дерево | да |  |
| DeprecatedCurrentDate | Использование устаревшего метода "ТекущаяДата" | ERROR | MAJOR | standard,deprecated,unpredictable | 2 синтаксическое дерево | да |  |
| DeprecatedFind | Использование устаревшего метода "Найти" | CODE_SMELL | MINOR | deprecated | 2 синтаксическое дерево | да |  |
| DeprecatedMessage | Ограничение на использование устаревшего метода "Сообщить" | CODE_SMELL | MINOR | standard,deprecated | 2 синтаксическое дерево | да |  |
| DeprecatedTypeManagedForm | Устаревшее использование типа "УправляемаяФорма" | CODE_SMELL | INFO | standard,deprecated | 2 синтаксическое дерево | да |  |
| DisableSafeMode | Отключение безопасного режима | VULNERABILITY | MAJOR | suspicious | 2 синтаксическое дерево | да |  |
| DoubleNegatives | Двойные отрицания | CODE_SMELL | MAJOR | brainoverload,badpractice | 2 синтаксическое дерево | да |  |
| DuplicateRegion | Повторяющиеся разделы модуля | CODE_SMELL | INFO | standard | 2 синтаксическое дерево | да |  |
| DuplicateStringLiteral | Повторное использование строкового литерала | CODE_SMELL | MINOR | badpractice | 2 синтаксическое дерево | да | allowedNumberCopies=2, analyzeFile=false, caseSensitive=false, minTextLength=5 |
| DuplicatedInsertionIntoCollection | Повторное добавление/вставка значений в коллекцию | CODE_SMELL | MAJOR | brainoverload,suspicious,badpractice | 2 синтаксическое дерево | да | isAllowedMethodADD=true |
| EmptyCodeBlock | Пустой блок кода | CODE_SMELL | MAJOR | badpractice,suspicious | 2 синтаксическое дерево | да | commentAsCode=false |
| EmptyRegion | Область не должна быть пустой | CODE_SMELL | INFO | standard | 2 синтаксическое дерево | да |  |
| EmptyStatement | Пустой оператор | CODE_SMELL | INFO | badpractice | 2 синтаксическое дерево | да |  |
| ExportVariables | Запрет экспортных глобальных переменных модуля | CODE_SMELL | MAJOR | standard,design,unpredictable | 2 синтаксическое дерево | да |  |
| ExternalAppStarting | Запуск внешних приложений | SECURITY_HOTSPOT | MAJOR | suspicious | 2 синтаксическое дерево | да | checkGotoUrl=false, userPatternString=КомандаСистемы|System|ЗапуститьСистему|RunSystem|ЗапуститьПриложение|RunApp|НачатьЗапускПриложения|BeginRunningApplication|ЗапуститьПриложениеАсинх|RunAppAsync|ЗапуститьПрограмму|ОткрытьПроводник|ОткрытьФайл |
| ExtraCommas | Запятые без указания параметра в конце вызова метода | CODE_SMELL | MAJOR | standard,badpractice | 2 синтаксическое дерево | да |  |
| FileSystemAccess | Доступ к файловой системе | VULNERABILITY | MAJOR | suspicious | 2 синтаксическое дерево | нет | globalMethods=ЗначениеВФайл|ValueToFile|КопироватьФайл|FileCopy|ОбъединитьФайлы|MergeFiles|ПереместитьФайл|MoveFile|РазделитьФайл|SplitFile|СоздатьКаталог|CreateDirectory|УдалитьФайлы|DeleteFiles|КаталогПрограммы|BinDir|КаталогВременныхФайлов|TempFilesDir|КаталогДокументов|DocumentsDir|РабочийКаталогДанныхПользователя|UserDataWorkDir|НачатьПодключениеРасширенияРаботыСФайлами|BeginAttachingFileSystemExtension|НачатьУстановкуРасширенияРаботыСФайлами|BeginInstallFileSystemExtension|УстановитьРасширениеРаботыСФайлами|InstallFileSystemExtension|УстановитьРасширениеРаботыСФайламиАсинх|InstallFileSystemExtensionAsync|ПодключитьРасширениеРаботыСФайламиАсинх|AttachFileSystemExtensionAsync|КаталогВременныхФайловАсинх|TempFilesDirAsync|КаталогДокументовАсинх|DocumentsDirAsync|НачатьПолучениеКаталогаВременныхФайлов|BeginGettingTempFilesDir|НачатьПолучениеКаталогаДокументов|BeginGettingDocumentsDir|НачатьПолучениеРабочегоКаталогаДанныхПользователя|BeginGettingUserDataWorkDir|РабочийКаталогДанныхПользователяАсинх|UserDataWorkDirAsync|КопироватьФайлАсинх|CopyFileAsync|НайтиФайлыАсинх|FindFilesAsync|НачатьКопированиеФайла|BeginCopyingFile|НачатьПеремещениеФайла|BeginMovingFile|НачатьПоискФайлов|BeginFindingFiles|НачатьСозданиеДвоичныхДанныхИзФайла|BeginCreateBinaryDataFromFile|НачатьСозданиеКаталога|BeginCreatingDirectory|НачатьУдалениеФайлов|BeginDeletingFiles|ПереместитьФайлАсинх|MoveFileAsync|СоздатьДвоичныеДанныеИзФайлаАсинх|CreateBinaryDataFromFileAsync|СоздатьКаталогАсинх|CreateDirectoryAsync|УдалитьФайлыАсинх|DeleteFilesAsync, newExpression=File|Файл|xBase|HTMLWriter|ЗаписьHTML|HTMLReader|ЧтениеHTML|FastInfosetReader|ЧтениеFastInfoset|FastInfosetWriter|ЗаписьFastInfoset|XSLTransform|ПреобразованиеXSL|ZipFileWriter|ЗаписьZipФайла|ZipFileReader|ЧтениеZipФайла|TextReader|ЧтениеТекста|TextWriter|ЗаписьТекста|TextExtraction|ИзвлечениеТекста|BinaryData|ДвоичныеДанные|FileStream|ФайловыйПоток|FileStreamsManager|МенеджерФайловыхПотоков|DataWriter|ЗаписьДанных|DataReader|ЧтениеДанных |
| FormDataToValue | Использование метода ДанныеФормыВЗначение | CODE_SMELL | INFO | badpractice | 2 синтаксическое дерево | да |  |
| FunctionNameStartsWithGet | Имя функции не должно начинаться с "Получить" | CODE_SMELL | INFO | standard | 2 синтаксическое дерево | нет |  |
| FunctionOutParameter | Исходящий параметр функции | CODE_SMELL | MAJOR | design | 2 синтаксическое дерево | нет |  |
| FunctionReturnsSamePrimitive | Функция всегда возвращает одно и то же примитивное значение | ERROR | MAJOR | design,badpractice | 2 синтаксическое дерево | да | skipAttachable=true, caseSensitiveForString=false |
| FunctionShouldHaveReturn | Функция должна содержать возврат | ERROR | MAJOR | suspicious,unpredictable | 2 синтаксическое дерево | да |  |
| GetFormMethod | Использование метода ПолучитьФорму | ERROR | MAJOR | error | 2 синтаксическое дерево | да |  |
| IdenticalExpressions | Одинаковые выражения слева и справа от "foo" оператора | ERROR | MAJOR | suspicious | 2 синтаксическое дерево | да | popularDivisors=60, 1024 |
| IfConditionComplexity | Использование сложных выражений в условии оператора "Если" | CODE_SMELL | MINOR | brainoverload | 2 синтаксическое дерево | да | maxIfConditionComplexity=3 |
| IfElseDuplicatedCodeBlock | Повторяющиеся блоки кода в синтаксической конструкции Если...Тогда...ИначеЕсли... | CODE_SMELL | MINOR | suspicious | 2 синтаксическое дерево | да |  |
| IfElseDuplicatedCondition | Повторяющиеся условия в синтаксической конструкции Если...Тогда...ИначеЕсли... | CODE_SMELL | MAJOR | suspicious | 2 синтаксическое дерево | да |  |
| IfElseIfEndsWithElse | Использование синтаксической конструкции Если...Тогда...ИначеЕсли... | CODE_SMELL | MAJOR | badpractice | 2 синтаксическое дерево | да |  |
| IncorrectUseOfStrTemplate | Неверное использование "СтрШаблон" | ERROR | BLOCKER | brainoverload,suspicious,unpredictable | 2 синтаксическое дерево | да |  |
| InternetAccess | Обращение к Интернет-ресурсам | VULNERABILITY | MAJOR | suspicious | 2 синтаксическое дерево | нет |  |
| IsInRoleMethod | Использование метода РольДоступна | CODE_SMELL | MAJOR | error | 2 синтаксическое дерево | да |  |
| MagicDate | Магические даты | CODE_SMELL | MINOR | badpractice,brainoverload | 2 синтаксическое дерево | да | authorizedDates=00010101,00010101000000,000101010000 |
| MagicNumber | Магические числа | CODE_SMELL | MINOR | badpractice | 2 синтаксическое дерево | да | authorizedNumbers=-1,0,1, allowMagicIndexes=true |
| MethodSize | Ограничение на размер метода | CODE_SMELL | MAJOR | badpractice | 2 синтаксическое дерево | да | maxMethodSize=200 |
| MissedRequiredParameter | Пропущен обязательный параметр метода | ERROR | MAJOR | error | 2 синтаксическое дерево | да |  |
| MissingCodeTryCatchEx | Конструкция "Попытка...Исключение...КонецПопытки" не содержит кода в исключении | ERROR | MAJOR | standard,badpractice | 2 синтаксическое дерево | да | commentAsCode=false |
| MissingParameterDescription | Отсутствует описание параметров метода | CODE_SMELL | MAJOR | standard,badpractice | 2 синтаксическое дерево | да |  |
| MissingReturnedValueDescription | Отсутствует описание возвращаемого значения функции | CODE_SMELL | MAJOR | standard,badpractice | 2 синтаксическое дерево | да | allowShortDescriptionReturnValues=true |
| MissingTempStorageDeletion | Отсутствует удаление данных из временного хранилища после использования | CODE_SMELL | CRITICAL | standard,performance,badpractice | 2 синтаксическое дерево | нет |  |
| MissingTemporaryFileDeletion | Отсутствует удаление временного файла после использования | ERROR | MAJOR | badpractice,standard | 2 синтаксическое дерево | да | searchDeleteFileMethod=УдалитьФайлы|DeleteFiles|НачатьУдалениеФайлов|BeginDeletingFiles|ПереместитьФайл|MoveFile|УдалитьФайлыАсинх|DeleteFilesAsync|ПереместитьФайлАсинх|MoveFileAsync |
| MissingVariablesDescription | Все объявления переменных должны иметь описание | CODE_SMELL | MINOR | standard | 2 синтаксическое дерево | да |  |
| MultilingualStringHasAllDeclaredLanguages | Есть локализованный текст для всех заявленных в конфигурации языков | ERROR | MINOR | error,localize | 2 синтаксическое дерево | да |  |
| MultilingualStringUsingWithTemplate | Частично локализованный текст используется в функции СтрШаблон | ERROR | MAJOR | error,localize | 2 синтаксическое дерево | да |  |
| NestedConstructorsInStructureDeclaration | Использование конструкторов с параметрами при объявлении структуры | CODE_SMELL | MINOR | badpractice,brainoverload | 2 синтаксическое дерево | да |  |
| NestedFunctionInParameters | Инициализация параметров методов и конструкторов вызовом вложенных методов | CODE_SMELL | MINOR | standard,brainoverload,badpractice | 2 синтаксическое дерево | да | allowOneliner=true, allowedMethodNames=НСтр,NStr,ПредопределенноеЗначение,PredefinedValue |
| NestedStatements | Управляющие конструкции не должны быть вложены слишком глубоко | CODE_SMELL | CRITICAL | badpractice,brainoverload | 2 синтаксическое дерево | да | maxAllowedLevel=4 |
| NestedTernaryOperator | Вложенный тернарный оператор | CODE_SMELL | MAJOR | brainoverload | 2 синтаксическое дерево | да |  |
| NonExportMethodsInApiRegion | Неэкспортные методы в областях ПрограммныйИнтерфейс и СлужебныйПрограммныйИнтерфейс | CODE_SMELL | MAJOR | standard | 2 синтаксическое дерево | да | skipAnnotatedMethods=false |
| NumberOfOptionalParams | Ограничение на количество не обязательных параметров метода | CODE_SMELL | MINOR | standard,brainoverload | 2 синтаксическое дерево | да | maxOptionalParamsCount=3 |
| NumberOfParams | Ограничение на количество параметров метода | CODE_SMELL | MINOR | standard,brainoverload | 2 синтаксическое дерево | да | maxParamsCount=7 |
| NumberOfValuesInStructureConstructor | Ограничение на количество значений свойств, передаваемых в конструктор структуры | CODE_SMELL | MINOR | standard,brainoverload | 2 синтаксическое дерево | да | maxValuesCount=3 |
| OSUsersMethod | Использование метода ПользователиОС | SECURITY_HOTSPOT | CRITICAL | suspicious | 2 синтаксическое дерево | да |  |
| OneStatementPerLine | Одно выражение в одной строке | CODE_SMELL | MINOR | standard,design | 2 синтаксическое дерево | да |  |
| OrderOfParams | Порядок параметров метода | CODE_SMELL | MAJOR | standard,design | 2 синтаксическое дерево | да |  |
| PairingBrokenTransaction | Нарушение парности использования методов "НачатьТранзакцию()" и "ЗафиксироватьТранзакцию()" / "ОтменитьТранзакцию()" | ERROR | MAJOR | standard | 2 синтаксическое дерево | да |  |
| ParseError | Ошибка разбора исходного кода | ERROR | CRITICAL | error | 2 синтаксическое дерево | да |  |
| ProcedureReturnsValue | Процедура не должна возвращать значение | ERROR | BLOCKER | error | 2 синтаксическое дерево | да |  |
| PublicMethodsDescription | Все методы программного интерфейса должны иметь описание | CODE_SMELL | INFO | standard,brainoverload,badpractice | 2 синтаксическое дерево | да | checkAllRegion=false |
| ReservedParameterNames | Зарезервированные имена параметров | CODE_SMELL | MAJOR | standard,badpractice | 2 синтаксическое дерево | да | reservedWords=None |
| SelfAssign | Присвоение переменной самой себе | ERROR | MAJOR | suspicious | 2 синтаксическое дерево | да |  |
| SelfInsertion | Вставка коллекции в саму себя | ERROR | MAJOR | standard,unpredictable,performance | 2 синтаксическое дерево | да |  |
| SemicolonPresence | Выражение должно заканчиваться символом ";" | CODE_SMELL | MINOR | standard,badpractice | 2 синтаксическое дерево | да |  |
| SetPrivilegedMode | Использование привилегированного режима | SECURITY_HOTSPOT | MAJOR | suspicious | 2 синтаксическое дерево | да |  |
| SeveralCompilerDirectives | Ошибочное указание нескольких директив компиляции | ERROR | CRITICAL | unpredictable,error | 2 синтаксическое дерево | да |  |
| StyleElementConstructors | Конструктор элемента стиля | ERROR | MINOR | standard,badpractice | 2 синтаксическое дерево | да |  |
| TempFilesDir | Вызов функции КаталогВременныхФайлов() | CODE_SMELL | MAJOR | standard,badpractice | 2 синтаксическое дерево | да |  |
| TernaryOperatorUsage | Использование тернарного оператора | CODE_SMELL | MINOR | brainoverload | 2 синтаксическое дерево | нет |  |
| TooManyReturns | Метод не должен содержать много возвратов | CODE_SMELL | MINOR | brainoverload | 2 синтаксическое дерево | нет | maxReturnsCount=3 |
| TryNumber | Приведение к числу в попытке | CODE_SMELL | MAJOR | standard | 2 синтаксическое дерево | да |  |
| UnaryPlusInConcatenation | Унарный плюс в конкатенации строк | ERROR | BLOCKER | suspicious,brainoverload | 2 синтаксическое дерево | да |  |
| UnknownMember | Обращение к неизвестному методу или свойству | ERROR | MAJOR | suspicious | 2 синтаксическое дерево | нет |  |
| UnknownPreprocessorSymbol | Неизвестный символ препроцессора | ERROR | CRITICAL | standard,error | 2 синтаксическое дерево | да |  |
| UnreachableCode | Недостижимый код | ERROR | MINOR | design,suspicious | 2 синтаксическое дерево | да |  |
| UnsafeSafeModeMethodCall | Небезопасное использование функции БезопасныйРежим() | ERROR | BLOCKER | deprecated,error | 2 синтаксическое дерево | да |  |
| UnusedParameters | Неиспользуемый параметр | CODE_SMELL | MAJOR | design,unused | 2 синтаксическое дерево | да |  |
| UsageWriteLogEvent | Неверное использование метода "ЗаписьЖурналаРегистрации" | CODE_SMELL | INFO | standard,badpractice | 2 синтаксическое дерево | да |  |
| UseLessForEach | Бесполезный перебор коллекции | ERROR | CRITICAL | clumsy | 2 синтаксическое дерево | да |  |
| UseSystemInformation | Использование системной информации | SECURITY_HOTSPOT | CRITICAL | suspicious | 2 синтаксическое дерево | нет |  |
| UselessTernaryOperator | Бесполезный тернарный оператор | CODE_SMELL | INFO | badpractice,suspicious | 2 синтаксическое дерево | да |  |
| UsingCancelParameter | Работа с параметром "Отказ" | CODE_SMELL | MAJOR | standard,badpractice | 2 синтаксическое дерево | да |  |
| UsingExternalCodeTools | Использование возможностей выполнения внешнего кода | SECURITY_HOTSPOT | CRITICAL | standard,design | 2 синтаксическое дерево | да |  |
| UsingFindElementByString | Использование методов "НайтиПоНаименованию", "НайтиПоКоду" и "НайтиПоНомеру" | CODE_SMELL | MAJOR | standard,badpractice,performance | 2 синтаксическое дерево | да |  |
| UsingGoto | Оператор "Перейти" не должен использоваться | CODE_SMELL | CRITICAL | standard,badpractice | 2 синтаксическое дерево | да |  |
| UsingHardcodeNetworkAddress | Хранение ip-адресов в коде | VULNERABILITY | CRITICAL | standard | 2 синтаксическое дерево | да | searchWordsExclusion=Верси|Version|ЗапуститьПриложение|RunApp|Пространств|Namespace|Драйвер|Driver, searchPopularVersionExclusion=None |
| UsingHardcodePath | Хранение путей к файлам в коде | ERROR | CRITICAL | standard | 2 синтаксическое дерево | да | searchWordsStdPathsUnix=bin|boot|dev|etc|home|lib|lost\\+found|misc|mnt|media|opt|proc|root|run|sbin|tmp|usr|var |
| UsingHardcodeSecretInformation | Хранение конфиденциальной информации в коде | VULNERABILITY | CRITICAL | standard | 2 синтаксическое дерево | да | searchWords=Пароль|Password |
| UsingObjectNotAvailableUnix | Использование объектов недоступных в Unix системах | ERROR | CRITICAL | standard,lockinos | 2 синтаксическое дерево | да |  |
| WrongUseFunctionProceedWithCall | Некорректное использование функции ПродолжитьВызов() | ERROR | BLOCKER | error,suspicious | 2 синтаксическое дерево | да |  |
| WrongUseOfRollbackTransactionMethod | Некорректное использование метода ОтменитьТранзакцию() | ERROR | CRITICAL | standard | 2 синтаксическое дерево | да |  |
| AssignAliasFieldsInQuery | Назначение псевдонимов выбранным полям в запросе | CODE_SMELL | MAJOR | standard,sql,badpractice | 3 запросы | да |  |
| FieldsFromJoinsWithoutIsNull | Отсутствие проверки на NULL для полей из присоединяемых таблиц | ERROR | CRITICAL | sql,suspicious,unpredictable | 3 запросы | нет |  |
| FullOuterJoinQuery | Использование конструкции "ПОЛНОЕ ВНЕШНЕЕ СОЕДИНЕНИЕ" в запросах | CODE_SMELL | MAJOR | sql,standard,performance | 3 запросы | да |  |
| IncorrectUseLikeInQuery | Некорректное использование 'ПОДОБНО' | ERROR | MAJOR | standard,sql,unpredictable | 3 запросы | да |  |
| JoinWithSubQuery | Соединение с вложенными запросами | CODE_SMELL | MAJOR | sql,standard,performance | 3 запросы | да |  |
| JoinWithVirtualTable | Соединение с виртуальными таблицами | CODE_SMELL | MAJOR | sql,standard,performance | 3 запросы | да |  |
| LogicalOrInJoinQuerySection | Логическое 'ИЛИ' в соединениях запроса | CODE_SMELL | MAJOR | sql,performance,unpredictable | 3 запросы | да |  |
| LogicalOrInTheWhereSectionOfQuery | Использование логического "ИЛИ" в секции "ГДЕ" запроса | CODE_SMELL | MAJOR | sql,performance,standard | 3 запросы | да |  |
| MultilineStringInQuery | Многострочный литерал в запросе | ERROR | CRITICAL | badpractice,suspicious,unpredictable | 3 запросы | да |  |
| QueryNestedFieldsByDot | Разыменование ссылочных полей запроса через точку | CODE_SMELL | MAJOR | standard,sql,performance | 3 запросы | да |  |
| QueryParseError | Ошибка разбора текста запроса | CODE_SMELL | MAJOR | standard,sql,badpractice | 3 запросы | да |  |
| SelectTopWithoutOrderBy | Использование 'ВЫБРАТЬ ПЕРВЫЕ' без 'УПОРЯДОЧИТЬ ПО' | CODE_SMELL | MAJOR | standard,sql,suspicious | 3 запросы | да | skipSelectTopOne=true |
| UnionAll | Использование ключевого слова "ОБЪЕДИНИТЬ" в запросах | CODE_SMELL | MINOR | standard,sql,performance | 3 запросы | да |  |
| UsingLikeInQuery | Использование 'ПОДОБНО' в запросе | ERROR | MAJOR | sql,unpredictable | 3 запросы | нет |  |
| VirtualTableCallWithoutParameters | Обращение к виртуальной таблице без параметров | ERROR | MAJOR | sql,standard,performance | 3 запросы | да |  |
| CachedPublic | Кеширование программного интерфейса | CODE_SMELL | MAJOR | standard,design | 4 метаданные | да |  |
| CodeAfterAsyncCall | После вызова асинхронного метода есть строки кода | CODE_SMELL | MAJOR | suspicious | 4 метаданные | нет |  |
| CodeOutOfRegion | Код расположен вне области | CODE_SMELL | INFO | standard | 4 метаданные | да | checkUnknownModuleType=false |
| CommandModuleExportMethods | Экспортные методы в модулях команд и общих команд | CODE_SMELL | INFO | standard,clumsy | 4 метаданные | да |  |
| CommonModuleInvalidType | Общий модуль недопустимого типа | ERROR | MAJOR | standard,unpredictable,design | 4 метаданные | да |  |
| CommonModuleMissingAPI | Общий модуль должен иметь программный интерфейс | CODE_SMELL | MINOR | brainoverload,suspicious | 4 метаданные | да |  |
| CommonModuleNameCached | Пропущен постфикс "ПовтИсп" | CODE_SMELL | MAJOR | standard,badpractice,unpredictable | 4 метаданные | да |  |
| CommonModuleNameClient | Пропущен постфикс "Клиент" | CODE_SMELL | MINOR | standard,badpractice,unpredictable | 4 метаданные | да |  |
| CommonModuleNameClientServer | Пропущен постфикс "КлиентСервер" | CODE_SMELL | MAJOR | standard,badpractice,unpredictable | 4 метаданные | да |  |
| CommonModuleNameFullAccess | Пропущен постфикс "ПолныеПрава" | SECURITY_HOTSPOT | MAJOR | standard,badpractice,unpredictable | 4 метаданные | да |  |
| CommonModuleNameGlobal | Пропущен постфикс "Глобальный" | CODE_SMELL | MAJOR | standard,badpractice,brainoverload | 4 метаданные | да |  |
| CommonModuleNameGlobalClient | Глобальный модуль с постфиксом "Клиент" | CODE_SMELL | MAJOR | standard | 4 метаданные | да |  |
| CommonModuleNameServerCall | Пропущен постфикс "ВызовСервера" | CODE_SMELL | MINOR | standard,badpractice,unpredictable | 4 метаданные | да |  |
| CommonModuleNameWords | Нерекомендуемое имя общего модуля | CODE_SMELL | INFO | standard | 4 метаданные | да | words=процедуры|procedures|функции|functions|обработчики|handlers|модуль|module|функциональность|functionality |
| CommonModuleVariables | Объявление переменных в общем модуле | ERROR | CRITICAL | standard,design | 4 метаданные | да |  |
| CompilationDirectiveLost | Директивы компиляции методов | CODE_SMELL | MAJOR | standard,unpredictable | 4 метаданные | да |  |
| CompilationDirectiveNeedLess | Лишняя директива компиляции | CODE_SMELL | MAJOR | clumsy,standard,unpredictable | 4 метаданные | да |  |
| DataExchangeLoading | Отсутствует проверка признака ОбменДанными.Загрузка в обработчике событий объекта | ERROR | CRITICAL | standard,badpractice,unpredictable | 4 метаданные | да | findFirst=false |
| DenyIncompleteValues | Запрет незаполненных значений у измерений регистров | CODE_SMELL | MAJOR | badpractice | 4 метаданные | нет |  |
| EventHandlerOutsideEventRegion | Обработчик события вне стандартной области | CODE_SMELL | INFO | standard | 4 метаданные | да |  |
| ExcessiveAutoTestCheck | Избыточная проверка параметра АвтоТест | CODE_SMELL | MINOR | standard,deprecated | 4 метаданные | да |  |
| ExecuteExternalCode | Выполнение произвольного кода на сервере | VULNERABILITY | CRITICAL | error,standard | 4 метаданные | да |  |
| ExecuteExternalCodeInCommonModule | Выполнение произвольного кода в общем модуле на сервере | SECURITY_HOTSPOT | CRITICAL | badpractice,standard | 4 метаданные | да |  |
| ForbiddenMetadataName | Объекту метаданных присвоено запрещенное имя | ERROR | BLOCKER | standard,sql,design | 4 метаданные | да |  |
| MetadataObjectNameLength | Имена объектов метаданных не должны превышать допустимой длины наименования | ERROR | MAJOR | standard | 4 метаданные | да | maxMetadataObjectNameLength=80 |
| MissingCommonModuleMethod | Обращение к отсутствующему методу общего модуля | ERROR | BLOCKER | error | 4 метаданные | да |  |
| MissingEventSubscriptionHandler | Отсутствует обработчик подписки на событие | ERROR | BLOCKER | error | 4 метаданные | да |  |
| NonStandardRegion | Нестандартные разделы модуля | CODE_SMELL | INFO | standard | 4 метаданные | да |  |
| OrdinaryAppSupport | Поддержка обычного приложения | CODE_SMELL | MAJOR | standard,unpredictable | 4 метаданные | да |  |
| PrivilegedModuleMethodCall | Обращение к методам привилегированных модулей | SECURITY_HOTSPOT | MAJOR | suspicious | 4 метаданные | да | validateNestedCalls=true |
| ProtectedModule | Защищенные модули | CODE_SMELL | MAJOR | badpractice,suspicious | 4 метаданные | да |  |
| QueryToMissingMetadata | Обращение к несуществующим метаданным в запросе | ERROR | BLOCKER | suspicious,sql | 4 метаданные | да |  |
| RedundantAccessToObject | Избыточное обращение к объекту | CODE_SMELL | INFO | standard,clumsy | 4 метаданные | да | checkObjectModule=true, checkFormModule=true, checkRecordSetModule=true |
| RefOveruse | Избыточное использование "Ссылка" в запросе | CODE_SMELL | MAJOR | sql,performance | 4 метаданные | да |  |
| SameMetadataObjectAndChildNames | Совпадает имя объекта метаданного и его дочернего | ERROR | CRITICAL | standard,sql,design | 4 метаданные | да |  |
| ScheduledJobHandler | Обработчик регламентного задания | ERROR | CRITICAL | error | 4 метаданные | да |  |
| ServerCallsInFormEvents | Серверные вызовы в событиях форм | ERROR | CRITICAL | design | 4 метаданные | да |  |
| ServerSideExportFormMethod | Серверный экспортный метод формы | ERROR | BLOCKER | error,unpredictable,suspicious | 4 метаданные | да |  |
| SetPermissionsForNewObjects | Флажок «Устанавливать права для новых объектов» должен быть установлен только у роли ПолныеПрава | VULNERABILITY | CRITICAL | standard,badpractice,design | 4 метаданные | да | namesFullAccessRole=FullAccess,ПолныеПрава |
| ThisObjectAssign | Присвоение значения свойству ЭтотОбъект | ERROR | BLOCKER | error | 4 метаданные | да |  |
| TimeoutsInExternalResources | Таймауты при работе с внешними ресурсами | ERROR | CRITICAL | unpredictable,standard | 4 метаданные | да | analyzeInternetMailProfileZeroTimeout=true |
| UnsafeFindByCode | Небезопасное использование метода НайтиПоКоду() | CODE_SMELL | MAJOR | design,suspicious | 4 метаданные | да |  |
| UnusedLocalMethod | Неиспользуемый локальный метод | CODE_SMELL | MAJOR | standard,suspicious,unused | 4 метаданные | да | attachableMethodPrefixes=подключаемый_,attachable_, checkObjectModule=false |
| UnusedLocalVariable | Неиспользуемая локальная переменная | CODE_SMELL | MAJOR | brainoverload,badpractice,unused | 4 метаданные | да |  |
| UsingModalWindows | Использование модальных окон | CODE_SMELL | MAJOR | standard | 4 метаданные | да | forceModalityMode=false |
| UsingSynchronousCalls | Использование синхронных вызовов | CODE_SMELL | MAJOR | standard | 4 метаданные | да |  |
| UsingThisForm | Использование устаревшего свойства "ЭтаФорма" | CODE_SMELL | MINOR | standard,deprecated | 4 метаданные | да |  |
| WrongDataPathForFormElements | У полей формы не указан путь к данным | ERROR | CRITICAL | unpredictable | 4 метаданные | да |  |
| WrongHttpServiceHandler | Неверно задан обработчик метода http-сервиса | ERROR | CRITICAL | suspicious,error | 4 метаданные | да |  |
| WrongWebServiceHandler | Неверно задан обработчик операции web-сервиса | ERROR | CRITICAL | suspicious,error | 4 метаданные | да |  |
