# TurboRipent
![alt text](https://github.com/Outerbeast/TurboRipent/blob/main/menu_preview.png?raw=true)
Turbocharged entity ripping
## Features
A standalone TUI application for extracting, importing, and editing BSP entity data. This is designed to be a direct replacement for the standard Ripent.exe provided by the GoldSrc compile tools via ZHLT/VHLT.
Includes a basic entity editor for quick edits.

- Extraction and importing entity (`.ent`) files
- Split extraction/import of point entities and brush entities (`.entp`/`.entm`)
- Entity repair — re-parses and re-serialises entity data, fixing corruption
- Scripting — batch entity edits with the built-in [Rhai](https://rhai.rs) API, see [Scripting](SCRIPTING.md)
- Editor mode for interactive quick edits.
- BSP entity statistics (`.log`)

Importing also automatically fixes any corruption in the entity data and discards references to brush models that don't exist in the target BSP.

## Installation

### Windows

Clone or download the repository. You can launch the executable via left-click or from the terminal.

### Linux

```sh
git clone https://github.com/Outerbeast/TurboRipent.git
cd TurboRipent
./install.sh
```

This installs to `~/.local/bin` and adds the desktop entries and icon, so TurboRipent
appears in your application menu/launcher. Install elsewhere with
`PREFIX=/usr/local sudo ./install.sh`.

Re-run `install.sh` to update - or download the latest Linux executable and replace the executable file.

Once installed it runs from any directory, and with no file arguments it works on the folder you
launched it from.

Prebuilt binaries are also available on the
[Releases](https://github.com/Outerbeast/TurboRipent/releases) page.

## Usage

### Interactive Menu
Launching the application without arguments will display an interactive menu with the following options:
- **Extract** — Extract an entity list (`.ent`) from a BSP file
- **Import** — Import an entity list (`.ent`) into a BSP file
- **Split Extract** — Extract separate `.entp` (point entities) and `.entm` (brush entities)
- **Split Import** — Import `.entp`/`.entm` files into a BSP (both files required)
- **Repair** — Re-parse and re-serialise entity data, fixing corruption
- **Stats** — Display BSP entity statistics (can save as `.log`)
- **Script** — Run a `.rhai` script against one or multiple BSP/ENT files
- **Editor** — Open the graphical entity editor for a BSP or ENT file
- **Help** — Show usage information
- **Exit** — Close TurboRipent

You can change an option by pressing the Up/Down keys and selecting via Enter/Spacebar.

After selecting an option you will be instructed to provide the necessary files and paths, which you can drag into the window or enter manually.

### Quick Extract/Import
Drag files onto the executable (or pass them as CLI arguments):

- **.bsp** - Extract entity data as a `.ent` file
- **.ent** - Import entity data into the corresponding `.bsp` (the `.ent` file is then deleted)
- **.entp / .entm** - Import split entity data into the corresponding `.bsp` (both files deleted after import)

Example:

`level.bsp` -> `level.ent` (extract)
`level.ent` -> Deleted after successful import, fails if `level.bsp` is missing.
`level.entp` OR `level.ent` -> Deleted after successful import, fails if `level.bsp` is missing or if one of the brush/point entity pair is missing

### Terminal Editor

![alt text](https://github.com/Outerbeast/TurboRipent/blob/main/editor_preview.png?raw=true)

The editor is a simple graphical interface for viewing and editing entities within a BSP or ENT file. <br>Please note: there is no FGD support. The editor is intended to be used to make quick edits and assumes you know what you're doing with regards to entity keys and the flags needing to be set. If you want a proper entity editor that includes FGD support, use [bspguy](https://github.com/wootguy/bspguy).


To launch the editor:
`TurboRipent.exe -edit <file>` (or `-editor`/`-gui`) to launch the terminal editor.
Running `-edit` with no file prompts for the BSP/ENT to open.
You may also drag a BSP or ENT file onto `TurboRipent-Editor.cmd`.

### Entity List
All entities are listed by classname on the left panel. Selecting one displays its key/value pairs and set Entity flags (`spawnflags`). Below the entity list is a search box that you can filter entities in the list that have a key or value matching the search query.

### Entity Properties
The Properties panel on the right shows the keyvalues for the selected entity.
Clicking "➕" will add a new blank keyvalue row which you can add your key and value you want

Clicking on "❌" will delete an existing keyvalue row.

### Entity Flags
The Flags panel shows a number of flag boxes that can be (un)checked by clicking on them. This corresponds to the `spawnflags` key up in the Entity Properties. To know which flags to set for your entity, refer to the FGD file or the entity docs.

### Buttons
- 🆕`Create` — Creates a new entity with classname `new_entity`
- 🖨️`Clone` — Duplicates the selected entity
- 🗑️`Delete` — Removes the selected entity
- 📋`Copy` — Copies the selected entity to the clipboard as `!!EPAIRS`
- 📥`Paste` — Merges an entity from the clipboard into the selected entity
- ↩️`Undo` - Reverts a change done to an entity
- ↪️`Redo` - Restores a change done to an entity
- 💾`Save` — Saves changes and exits the editor

The status line at the bottom of the editor reports the result of the last action.

Note: Closing the editor via `X` in the title bar will exit **without saving any changes**, keep this in mind.

### Scripting

```cmd
TurboRipent.exe -script <file.rhai>
```

A `.rhai` script can read and edit the entity data of a `.bsp`/`.ent` file — useful for batch
changes across many maps, or anything too repetitive for the editor.

A script named after a file that sits next to it operates on that file, so `dm_hell.ent.rhai`
targets `dm_hell.ent`. Otherwise name the targets inside the script:

```rhai
use_maps [ "maps/abandoned.bsp", "maps/osprey.ent" ];

for ent in all_entities()
{
    if ent.classname() == "func_door" && !("speed" in ent)
    {
        ent["speed"] = 100;
    }
}
```

The file is written back only if the script changed something.



### Command Line Arguments

| Argument | Description |
|----------|-------------|
| *(none)* | Launch the interactive TUI menu |
| `-help` / `-usage` / `-h` / `-?` / `--help` / `--usage` | Show usage information and exit |
| `-stats` / `-info` / `--stats` / `--info` `<file>` | Show BSP entity statistics |
| `-extract` / `-export` / `-e` / `--extract` / `--export` `<file>` | Extract entity data from a `.bsp` or import from `.ent`/`.entp`/`.entm` based on file extension |
| `-import` / `-i` / `--import` `<file>` | Import entity data into a `.bsp` from `.ent`/`.entp`/`.entm` |
| `-splitextract` / `-splitexport` / `-se` / `--split-extract` / `--splitextract` / `--splitexport` `<file>` | Extract split `.entp` (point entities) and `.entm` (brush entities) from a BSP |
| `-splitimport` / `-si` / `--split-import` / `--splitimport` `<file>` | Import split `.entp`/`.entm` files into a `.bsp` (both files required) |
| `-repair` / `-parse` / `-r` / `--repair` / `--parse` `<file>` | Re-parse and re-serialise entity data, fixing corruption |
| `-script` / `--script` `<file.rhai>` | Run a script against entity data — see [Scripting](SCRIPTING.md) |
| `-scriptdocs` / `--scriptdocs` / `-script-docs` / `--script-docs` | Show the script API reference |
| `-edit` / `-editor` / `-gui` / `--edit` / `--editor` / `--gui` `<file>` | Open the terminal entity editor |
| `<file1>` `<file2>` `...` | Quick mode — auto-detect action based on file extension (see [Quick Extract/Import](#quick-extractimport)) |

## Building from Source

### Prerequisites

- [Rust toolchain](https://rustup.rs/) installed

### Build Instructions
1. [Download](https://github.com/Outerbeast/TurboRipent/archive/refs/heads/main.zip) or clone the repository:

```cmd
git clone https://github.com/Outerbeast/TurboRipent.git
cd TurboRipent
```
2. Build using the script:
- Double-click `build.cmd` or run it manually:
```
build.cmd
```

Alternatively, build directly with Cargo:
```
cargo build --release
```

The executable will be generated in `target/release/TurboRipent.exe`.

## License
See [LICENSE](LICENSE) for details.

## Feedback & Issues
If you have feedback or encounter issues, please open an issue on [GitHub Issues](https://github.com/Outerbeast/TurboRipent/issues).

---

Thank you for using TurboRipent!

### Credits
- **Outerbeast** - Author
- **Garompa** - Testing and feedback

Terminal menu powered by:-
- crossterm
- dialoguer

Editor powered by [Cursive](https://github.com/gyscos/cursive) with the crossterm backend.
