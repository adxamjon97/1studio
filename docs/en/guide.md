# start | Getting started
1Studio puts running 1C infobases, downloading releases, converting sources, reading infobases without 1C and checking code in one window. Anything that changes files asks first; infobases are opened read-only.
## The window
- The menu on the left: a click on the 1Studio mark folds it to icons and back. The state is remembered.
- «Settings» is at the bottom of the menu: the settings of every section are there, the code editor of «Read infobase» included.
- The «Theme» button at the bottom of the menu: catalog style, dark or light, Minimal mode.
## Language
- Russian, English and Uzbek (new Latin: ö, ğ, ş, ç). Switch it in «Settings» → «Language»; the choice is saved.
## Command line
- `1studio <file>` opens a .1CD, .cf, .cfe, .epf, .erf or a folder of sources in «Read infobase».
- `--section bases|releases|convert|reader|check|guide|settings` opens a section.
## MCP for AI agents
- `1studio-cli mcp` is one MCP server (stdio) for the whole program: infobases and their launch, configuration dumps (metadata, modules, forms, code search), BSL checks, the converter, .1CD infobases and releases.
- Reading tools change nothing. Tools that write (`convert`, `onecd_save_cf`, `onecd_export_table`) write only to a new absolute path the user named and never overwrite; the .1CD file itself is never written.
- Releases are read from the cache and from this computer: reading the site again and downloading stay with `1studio-cli release`, as they need your portal login.

# bases | Infobases
The list of infobases, as in the 1C launcher: the same ibases.v8i, the same groups and launch parameters.
## Launching
- «1C:Enterprise» — the client set for the infobase (a double click does the same).
- «Thin client» — always 1cv8c. If the chosen platform has none, you get a message; the thick client is not started instead.
- «Designer» — DESIGNER mode.
- «1C:EDT» — opens the newest 1C:EDT found with this infobase's workspace. The first time, pick a workspace from the known ones or set a folder; it is remembered and the cross forgets it.
## Other
- «Open in Read infobase» — tables and code of a file infobase without 1C.
- «New infobase» adds an existing one or creates an empty file infobase.
- «Remove from the list» does not touch the infobase files.

# releases | Download
Releases from releases.1c.ru: platform, 1C:EDT, configurations. The catalog comes from the cache; the site is asked only on a button.
## The catalog tree
- Kind → family → product → versions. A click on a product unfolds its versions; a click on a version shows its files on the right.
- Searching unfolds the whole tree; the button next to the search folds it.
- «Versions from the site» under a product refreshes its versions.
## Files of a version
- Tick files and press «Download»: it resumes from where it stopped (.part) and can be cancelled.
- A configuration can be «Installed into templates» — 1cv8.efd unpacked into the 1C templates folder.
- Sign in with «Sign in»; the password is kept only if «remember» is ticked.

# convert | Conversion
Turns 1C sources from one form into another without 1C and without 1C:EDT (our own converter, edtconv).
## Choosing the direction
- At the top, «From»: cards of formats (.cf, .cfe, .epf, .erf, XML dump, EDT project).
- Below, «Into»: only the directions the converter can do. Directions still in development are marked «soon».
- The bar on top shows the choice: [from] → [into].
## Running
- Set the source file or folder and the result folder, press «Convert». The work runs in the background; the window does not freeze.

# reader | Read infobase
Viewing 1C without 1C, read-only: file infobases .1CD, and also .cf, .cfe, .epf, .erf, XML dumps (Configuration.xml) and 1C:EDT projects.
## What can be opened
- «Open file…» — .1CD, .cf, .cfe, .epf, .erf. Containers are first unpacked to XML (into the user's cache); the file itself is not changed.
- «Open folder…» — an XML dump or an EDT project. Sources have no tables: the code opens right away.
- A .dt dump, an event log and a .mxl spreadsheet open in the «Files» section: «Base reader» hands them over there.
## Configuration code
- A tree as in the Designer: every object, roles, subsystems, common attributes and scheduled jobs included; each class has its own mark.
- Subsystem filter: the list above the tree, or a click on a subsystem in the tree. What the subsystem and those under it hold is shown.
- A click on a module opens it and shows its regions and methods; the arrow folds them. A method folded in the tree is folded in the text too. «Fold all procedures and functions» and «Unfold all» are above the text.
## Objects and forms of sources
- A click on an object of an XML dump or an EDT project shows it as in the Designer, read from its `.xml` or `.mdo`: the main properties in Russian (the rest as written in XML, behind a link), attributes with types and the filling check, tabular sections (a click shows the columns), forms and modules to open. Standard attributes are hidden; «show standard» lists them.
- A form opens as a sketch from `Form.xml` (dump) or `Form.form` (EDT); on the right are the tree of its elements and the properties of the chosen one, and its event handlers are links into the form module. An element is chosen in the tree or with a click on the sketch. Elements the sketch cannot draw (HTML field, charts, spreadsheet documents) keep their place in a dashed frame. The «In the editor» button opens the object for changes in the «Editor» section: its module, its form, or its XML when it has no modules.
- The head shows what was opened: «XML dump» or «EDT project» with the compatibility mode. An object whose file does not read turns red in the tree, the reason is in its tooltip.
## Checking
- Code is checked with our rules (bsl-check, the same as edtconv check), without Java or an external BSL LS.
- The MCP server for AI agents (`1studio-cli mcp`, tool `check_code`) uses the same check; BSL LS (Java) only when asked with `bsl_ls: true`, its findings merged in.
- After «Magic», «Align» and fixes the check runs again, and line numbers of the remarks are updated.
- Modules with `//@strict-types` get their descriptions checked: types of parameters and of the returned value.

# files | Files
1C files without the platform, read-only: an infobase dump .dt, the event log (.lgd, the old .lgf/.lgp, the 1Cv8Log folder) and a spreadsheet document .mxl. The file is not changed, 1C is not needed.
## How to open
- «Open file…» (Ctrl+O), «Log folder…» or drop a file on the window. The kind of a file is told by its content (the dump signature, MOXCEL, 1CV8LOG), not by its extension.
- Every open file has its own tab; the «Recent» tab goes back to the list. The same file is not opened twice: its tab is shown.
- Recent files are kept in the settings: name, kind, size, when opened, folder. Filter by name or path; right click — «Remove from the list», «Show in folder».
## States
- A large file is read in the background: its recent row shows a bar and «Cancel», the window does not wait.
- A file that did not open is named in a notification with the reason and what to do; in the recent list it is marked «did not open».
- If some tables of a dump do not match their field description, a note appears on the left: how many tables, «Show» lists only them; the rest is shown as usual.
## Dump .dt
- At the top: name, compatibility mode, size, number of tables and records; «Configuration in «Base reader»» opens the dump's configuration as sources, «Save .cf» writes it to a file.
- Left: tables by 1C kind (catalogs, documents, registers, service tables), groups fold; «Empty tables» shows tables without rows too.
- Middle: rows, 200 per page, a filter by any field of the page, «CSV» saves the rows and columns shown. «Columns» hides and brings back fields of the table («All» shows them all); the choice is kept for each table until the window closes.
- Right: the card of the chosen row — every field, references by the record's name. A click on a reference opens its record (table and row) in the same tab; the back arrow returns to the record before.
- Below the fields: the tabular sections of the record with their rows (up to 50, the rest counted). The rows of all tabular sections of a table are read once in the background when a record of it is first opened, with a spinner meanwhile; after that records of this table show them at once.
## Event log and spreadsheet
- Event log: filters by dates, user, event, text and level, summary, frequent errors, users, events, CSV.
- Spreadsheet document: cells, merges, fonts and borders as in 1C, parameters in brackets, named areas at the side.

# editor | Editor
A workspace as in 1C:EDT: a folder of projects that are edited as sources and built into .cf, .cfe, .epf and .erf by our converter — no 1C platform, ibcmd or Java.
## Projects
- A project is a folder of the workspace: a Designer XML dump (configuration, extension, external data processor or report) or a 1C:EDT project. Folders of a `v8project.yaml` (source-set) become projects too.
- The workspace is `~/1c-workspace` by default; pick another folder with the folder button above the tree.
- «Create a project from a file» (the button above the tree, or «Create project» in «Read infobase») unpacks a .cf, .cfe, .epf or .erf into a new folder of the workspace.
## Editing
- Click a module to open it in a tab. Ctrl+S writes it to the sources (the BOM and line ends are kept), Ctrl+W closes the tab, Ctrl+Z / Ctrl+Shift+Z undo and redo.
- Ctrl+F finds and replaces (with or without case), Ctrl+P searches objects and modules.
- As you type, the module is checked (bsl-check): the remarks are below, their lines are underlined; click a remark to go to its line. On the right: the procedures and functions of the module.
## Completion and help
- The completion list opens by itself after a dot and after two letters, or with Ctrl+Space: variables and procedures of the module, common modules of the project and their export methods, metadata objects (`Справочники.` — catalogs of the project, `Справочники.Товары.` — methods of the manager), methods and properties of a type for a variable `= Новый Тип`, the global context and keywords. ↑↓ choose, Enter or Tab insert, Esc closes. English names of the platform are found too (`StrTe` → `StrTemplate`).
- Attributes of objects: after a value of an object of the project the list shows its attributes with types and its tabular sections (first, then the platform's methods). The type follows the chain and variables: `Заказ = Документы.Заказ.СоздатьДокумент();` → `Заказ.` (attributes, `Товары`, `Записать`…), `Заказ.Контрагент.` (the catalog's attributes), `Стр = Заказ.Товары.Добавить();` and `Для Каждого Стр Из Заказ.Товары Цикл` → `Стр.` (the columns of the tabular section). In a form module — `Объект.`, in an object module — `ЭтотОбъект.` and attributes without a dot. Attributes are read from an XML dump and from EDT (`.mdo`).
- Inside the brackets of a call a hint of parameters is shown over the line: which parameter it is and what it means.
- F1 on a word: an own procedure — go to it (in a common module too); a method or type of the platform — a help window (syntax, parameters, description).
- The help comes from the installed 1C platform (the newest `shcntx_ru.hbk`); it is not shipped with 1Studio. Without a platform, completion uses only the module and the project.
## As in «Read infobase»
- The same colours (schemes «Reader», «Designer», «Vivid», «Own»), rainbow brackets and indents, spaces as dots and tabs as arrows — all are turned on in «Settings» (the sliders button above the text leads there).
- The arrows left of the line numbers fold procedures, functions, regions, ifs and loops; «⋯ N» after a line tells how many lines are hidden, a click opens them. The buttons above the text fold all procedures and open everything. Editing with folded blocks changes only what is shown: a hidden block is deleted only when its whole line is selected.
- «Format» (the magic wand) sets indents and spaces by the rules of the settings; Ctrl+Z undoes it.
## Form
- A form module has «Module» and «Form» above the text. «Form» shows the elements of Form.xml as a tree and a sketch of the form, as in «Read infobase».
- The chosen element can get another title and visibility. The buttons above the tree move it up and down among its siblings, add a label or a group after it, and delete it with everything inside; Ctrl+Z / Ctrl+Y undo and redo.
- «＋ Field» lists the attributes of the form and of its object not on the form yet: a boolean becomes a check box, the rest an input field; the data path, context menu and tooltip are set for you. «＋ Button» adds a button for a form command.
- The «Attributes» list under the tree: drag an attribute onto the sketch (it goes after the element under the pointer, which is outlined) or onto a row of the tree; a click puts it after the chosen element. A tabular section of the object and a value table of the form become a table with all its columns; for a table already there the missing columns are offered, and they go inside it (`ТоварыЦена`).
- Forms of EDT projects (`Form.form`) are edited the same way: on save our converter writes the form back to Form.form; without edits the file stays as it was.
- «Properties» of the chosen element follow its kind (read only, width, title location, grouping…); «×» puts the default back.
- «Events» of an element, and of the form when nothing is chosen. «to code →» goes to the procedure, «＋ create» sets the event in the form and adds a procedure at the end of the module (&AtClient or &AtServer, with the event's parameters).
- Form «Commands»: «to code →», a button for the command, a new command with its procedure in the module.
- Ctrl+S writes both the module and the form (Form.xml or Form.form); «Build project» builds with the new form.
## Query builder
- Ctrl+Shift+Q (or the table button above the text): with the cursor in a query text the builder opens that query, on an empty line a new one.
- On the left are the tables of the configuration (catalogs, documents and their tabular sections, registers and their virtual tables) with fields and types; for a processor, the tables of a configuration of the workspace. Double-click a table to add it, a field to add the field. The second table is left-joined by the field that refers to it.
- Fields get a total (Sum, Count…) and a name; «СГРУППИРОВАТЬ ПО» is built for you. Joins, conditions, order and the text are on their tabs; the text follows every change.
- «Insert into module» puts the text in place of the old one (lines with «|»), on an empty line as a whole statement. Batches, ПОМЕСТИТЬ, ОБЪЕДИНИТЬ, ИТОГИ, ИМЕЮЩИЕ and nested queries are not opened: edit them in the text.
## Changes (git)
- When the project is in a git repository, the header has «Changes N»: the files of the project changed since the last commit (M changed, A new, D deleted), and a dot at the project in the tree.
- A click on a file shows its difference from the last commit: old and new line numbers, added lines green, removed red; a click on a line of a module, or «to module →», opens the module there.
- Check boxes choose what goes to the commit; «Commit» runs git add and git commit with the message. «Revert file» (asks first) puts the file back as in the last commit. The program does not push.
## Build
- «Build project» (Ctrl+B) first writes the changed modules of the project, then builds the file into `<workspace>/build/<project folder>`.
- «Load into a base…» puts the built .cf or .cfe into a file base of the «Bases» list without Designer (the platform's ibcmd). The window names the base, the platform and what changes: a configuration replaces the base's configuration, an extension replaces the extension of its name (or is added); then the database is updated. By default a copy of `1Cv8.1CD` is made beside it first (`1Cv8.1CD.<date-time>.bak`): that is the way back. The base must be closed in 1C. Server bases are updated in Designer; an external processor or report is opened in 1C with «File → Open».

# check | Code check
Checks .bsl files and whole projects with the rules of edtconv check: errors and warnings, an HTML report.
## How to check
- Set a file, an XML dump folder or an EDT project and press «Check». The time it will take is estimated first.
- At the top, three counters: «Errors», «Warnings», «Style and hints»; a click on a counter leaves only its findings, another click shows all. Below, three tabs of one filter:
  - «By rule» (opens first): rule, severity, findings, share and modules; a click on a rule shows its findings; «Export to JSON» saves the table to a file;
  - «By module»: each module with its errors, warnings and style; a click shows the module's findings;
  - «Findings»: a search by file, rule and text, a rule picker, a subsystem picker (for a dump or an EDT project with subsystems; a subsystem takes the ones nested in it too), the findings grouped by module in pages of 200 (100 or 500 at the bottom right). The filters that are on show above the list; «×» removes one, «Reset all» all of them.
- A click on a finding opens the module on the right at its line; F8 goes to the next finding, Shift+F8 to the previous one; «Open in editor» opens the file in the system's editor. The report is read and filtered off the window's thread: the 387 000 findings of a large configuration do not slow the window down.
## Rules
- The switch «Report | Rules» in the header opens the rules page. Own rules are JSON files in the project's .edtconv/rules (of what is checked, or of the folder chosen with «another folder…»); the check picks them up itself, nothing is rebuilt.
- In the list an own rule has a switch (it changes only `enabled` in the file), the result of its examples (3/3, 3/4) or the JSON error with its line. A rule with an error cannot be switched on until it is fixed.
- The rule editor: key, name, level, modules (empty — all), «How to search» — the parse tree (a tree-sitter query, the found node marked `@hit`) or a regular expression, the message (`{text}` — the found text, `{name}` — capture `@name`), examples «must find» and «must not find». «Example tree» shows the tree of the first bad example, «Node kinds» every BSL node kind. The «JSON» tab is the same file as text.
- «Check rule» runs it on its examples and marks each «found», «not found» or «clean», with what to fix below. «Save» (Ctrl+S) writes the whole file, only into .edtconv/rules; without «Save» the file does not change, and a new rule never replaces another file. «New» and «Create from template» start from the template. The format: docs/rules/plugins.md (`edtconv rules new|test|tree|node-kinds`).
- «Built-in (bsl-check)» lists the rules that need no Java; they are switched on and off in the project's .bsl-language-server.json.
- «Full BSL LS check» is a checkbox for the next checks: every BSL Language Server rule too (needs Java, slower). When the program is not found (`BSL_LS`, PATH, the VS Code extension) the checkbox is off: «Set path…».
- Strict typing (`//@strict-types`): the types of expressions are inferred as EDT does — platform types and functions (Russian and English names), configuration objects, form modules (attributes, `ThisForm`, `Items`, form properties without `ThisForm.`), query columns with their types (temporary tables and `UNION` of the batch, a query text built from string variables in the method); unknown types are not checked. Details: [strict-types.md](../strict-types.md) (in Russian).

# settings | Settings
Every setting of the application in one place; changes apply at once and are saved.
## Parts of the settings
- «Language» — Russian, English, Uzbek.
- «Appearance» — theme, dark or light.
- «Launching 1C» — user, 1C window mode, dark 1C on Linux.
- «Infobases and platforms» — the infobase list file and platform folders.
- «Code editor (Read infobase)» — font, line length, automatic check.
- «Releases», «Portable mode», «About».
## Where the files are kept
- All settings and data of 1Studio are in one folder: Linux `~/.config/1studio`, Windows `%APPDATA%\1studio`, macOS `~/Library/Application Support/1studio`.
- In portable mode the folder is `data/1studio` next to the program; the folder is also turned on by `1studio.portable` or a `data` folder.
- Inside: `settings.json` — the window; `reader/` — «Read infobase»; `data/releases/` — releases (login, catalog, downloads); `data/convert/` — conversion speeds; `cache/` — cache, made again when deleted.
- On the first start the files of the older apps (`1C_Loader`, `1C_Launcher`, `1C_Reader`, `1C_Converter`, `1C_Studio`) are copied into this folder once; the old files are not changed or deleted.
