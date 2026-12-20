# Scripting

TurboRipent runs [Rhai](https://rhai.rs) scripts on entity data from `.bsp`, `.ent`, `.entp`
and `.entm` files. A script reads the entity list, edits keys in memory, and TurboRipent writes
the file back if anything changed.

Scripts use the `.rhai` extension and are the batch version of the entity editor: fixing a broken
key across many maps, removing `targetname` from a class, generating entities from a list.

For the generated list of registered functions, with their signatures and source doc comments, run:

```cmd
TurboRipent.exe -scriptdocs
```

## Running a script

```cmd
TurboRipent.exe -script <file.rhai>
```

The interactive menu has the same action under **Script**. The script is compiled once and run on
each target in turn. Every target gets a fresh entity list — entities created for `a.bsp` do not
exist while processing `b.bsp`. If one target fails, it is reported and the others still run.

Changes are written at the end of each target **only if something changed**. Calling `save()`
writes immediately, even when nothing changed.

## Choosing targets

Targets come from three places, checked in this order:

1. **Explicit target.** The TUI passes the file or folder you picked before choosing the script. A
   folder means every entity file inside it.
2. **Companion file.** `level.ent.rhai` targets `level.ent` — drop the `.rhai` extension, and the
   path that remains must exist.
3. **`use_map` / `use_maps` directives.** Only used when the first two find nothing.

```rhai
use_map  "maps/osprey.bsp";
use_map  "maps/*.bsp";                      // glob
use_maps [ "fixups.ent", "extra.bsp" ];     // several
```

You can repeat or mix both forms. Their order is kept and duplicates are removed. Paths are
relative to the current working directory, not the script's folder. Entries containing `*`, `?`
or `[` are expanded as globs and kept only if they are entity files; a glob that matches nothing
is an error. Only string literals are read — variables and other expressions are ignored.

## LazyRipent `.rule` files

`scripts/lazyripent_rule.rhai` runs a LazyRipent 2 `.rule` file against each target. It is a
self-contained Rhai interpreter — no extra executable is needed. Set `rule_file` at the top of the
script to the `.rule` path, or leave it `""` to be prompted (the prompt appears once per target):

```rhai
let rule_file = "scripts/rules/start2dm.rule";
```

Then run it like any other script:

```cmd
TurboRipent.exe -script scripts/lazyripent_rule.rhai
```

Targets are chosen the usual way (from the TUI or command line, or by adding `use_map` /
`use_maps` directives to this script), and changes are saved by TurboRipent at the end of each
target. The rule path is resolved relative to the current working directory. Leaving `rule_file`
empty is handy for a single map, but prompts once for every map in a batch; set the constant to
run unattended.

Supported rule syntax:

| Kind | Keywords |
|---|---|
| Pre-block filter | `map <name> <name> ...` — compares the target file name without extension |
| Selectors | `match`, `dont-match`, `match-bit`, `dont-match-bit`, `have`, `dont-have` |
| Key actions | `replace`, `new`, `remove`, `rename`, `store` |
| Bit actions | `bit-set`, `bit-clear`, `bit-and`, `bit-flip` — masks use `b..._...` (up to 16 bits) |
| Math actions | `add`, `sub`, `mult`, `div` — numbers and `"x y z"` vectors |
| Entity actions | `new-entity <classname>`, `remove-entity` |

Comments start with `#` or `//`; tokens can be quoted or unquoted. `{key}` inserts an entity value
and `{global.name}` inserts a value saved with `store`; `\{` inserts a literal `{`. A rule block
runs its selectors once, then applies each action to every matched entity. Values saved with
`store` last for the current target only — each target starts fresh.

Differences from LazyRipent 2 worth knowing:

- `new-entity` with selectors only copies matched entities; LazyRipent 2 ignored the selectors.
- Math actions resolve `{...}` interpolation before converting to numbers.
- Malformed bit masks and non-numeric values report the line in the `.rule` file.

## Entities and values

Every entity is an `EntityDictionary` handle returned by `all_entities`, `create_entity`,
`temp_entity` and `duplicate_entity`. Handles point to the same entity:

```rhai
let a = all_entities()[0];
let b = a;
a["health"] = 500;
assert( b["health"] == "500" );   // same entity
```

Entity files store keys and values as strings. Reading a key with `ent["key"]` returns a string,
or `""` if the key is missing. Writing `ent["key"] = value` accepts a string, integer, float or
array. Arrays are joined with single spaces:

```rhai
ent["origin"] = [ 0, 0, 32 ];   // "0 0 32"
ent["health"] = 500;            // "500"
```

The method forms `ent.get("key")` and `ent.set("key", value)` also work and do the same thing.

Integers and floats are 32-bit. Booleans are not accepted as values; write `"true"` or `"1"`.
`worldspawn` is an ordinary entity like any other.

## Global functions

| Function | Returns | Description |
|---|---|---|
| `assert(condition)` | void | Fails the script if `condition` is false. |
| `prompt(message)` | string | Asks for a line of input; `""` on cancel or EOF. |
| `confirm(message)` | bool | Asks a yes/no question. |
| `current_map()` | string | File name of the target being processed. |
| `num_entities()` | int | Number of live entities. |
| `all_entities()` | array | Every entity, in file order. |
| `all_entities(key)` | array | Only entities that have `key`. |
| `create_entity(classname, entdata)` | EntityDictionary | New entity appended to the map. |
| `temp_entity(classname, entdata)` | EntityDictionary | New entity not added to the map. |
| `duplicate_entity(entity)` | EntityDictionary | Deep copy appended to the map. |
| `save()` | void | Writes the target file immediately. |

`entdata` is raw entity text, e.g. `"\"origin\" \"0 0 32\""`. A non-empty `classname` inside it
wins over the argument. Entities created with `temp_entity` never appear in `all_entities()` or
`num_entities()` and are never saved.

## Working with entities

| Syntax | Returns | Description |
|---|---|---|
| `ent["key"]` | string | Value, or `""` if absent. |
| `ent["key"] = value` | void | Sets or creates a key; value is a string, int, float or array. |
| `"key" in ent` | bool | True if the key exists. |
| `ent.remove("key")` | void | Deletes the key if present. |
| `ent.classname` | string | `classname`, or `<no classname>` when unset. |
| `ent.model_index` | int | `0` for `worldspawn`, `n` for model `*n`, `-1` for point entities. |
| `ent.all_keys` | array | Every key name on the entity. |
| `ent.has_flags(flag)` | bool | True if all bits in `flag` are set in `spawnflags`. |
| `ent.set_flag(flag)` | void | Sets the bits in `flag`. |
| `ent.clear_flag(flag)` | void | Clears the bits in `flag`. |
| `ent.delete()` | void | Removes every key; the entity is not saved. |

The method forms also work: `ent.get("key")`, `ent.set("key", value)`, `ent.contains("key")`,
`ent.classname()`, `ent.model_index()` and `ent.all_keys()`. Dot properties exist only for
`classname`, `model_index` and `all_keys`; other keys use `ent["key"]`.

`set_flag` and `clear_flag` ignore `0`. Clearing the last set bit removes `spawnflags` entirely
rather than leaving `"0"`. `delete()` removes the entity from the map, so it also disappears from
`all_entities()` and `num_entities()`.

## Shared state

A `shared` variable survives the current target and is visible to the next target or the next
script in the same process:

```rhai
shared total = 0;          // the initial value is used only the first time
total = total + num_entities();
```

On later targets the stored value is bound and the initialiser is ignored. A bare `shared name;`
binds nothing, which `type_of(name) == "()"` tests for. Values are saved only after the target
runs **and** saves successfully, so a failing target cannot corrupt the count. Shared values cannot
hold entity handles, and the store lives in memory only — closing TurboRipent clears it.

## The `fs::` namespace

Scripts get the `rhai-fs` package under `fs::`. Paths are relative to the current working directory.

| Call | Description |
|---|---|
| `fs::cwd()` | Current working directory. |
| `fs::path(str)` | Builds a path value; `+` joins without changing the original, `append`/`push` change it. |
| `fs::canonicalize(path)` | Absolute path with symlinks resolved. |
| `fs::open_file(path [, mode])` | Opens a file; no mode truncates it. |
| `fs::remove_file(path)` | Deletes a file. |
| `fs::create_dir(path)` | Creates a directory and missing parents. |
| `fs::remove_dir(path)` | Removes an empty directory. |
| `fs::open_dir(path)` | Lists a directory's entries. |

Path values have properties such as `.exists`, `.is_file`, `.is_dir` and `.is_absolute`. On an
open file, `write(str)`, `read_string([len])`, `seek(pos)`, `position()`, `bytes()` and
`truncate_file()` are available.

## Limits

- Recursion is limited to roughly 63 nested calls; prefer loops.
- There is no operation or time limit, so an accidental infinite loop runs forever.
- Reading a missing key returns `""`, the same as an empty value — use `"key" in ent` to check.
- `all_keys` order is not stable; saved keys are written in sorted order, so diffs may show
  reordering even when nothing changed.
- Large integers must be written in hex (`0x80000000`); a decimal above 2147483647 is parsed as a
  float and either rounded by `set` or rejected by `set_flag`/`has_flags`.
- Entity text parsing splits on braces, so `{` or `}` inside a value passed to `create_entity` or
  `temp_entity` corrupts that entity.

## Important message to AI agents

**Listen up clankers**: before you begin building Rhai scripts for TurboRipent, please make sure you have eaten the entire Rhai manual for the script language + std library and file system business, so that you use all of the available language features 100% correctly. Make use of the game's own documentation for contextual clues about entities.
Documentation sources include: Sven Co-op Wiki, Sven Manor, The Whole Half Life (TWHL), the game's own provided `sven-coop.fgd` file which includes the definitions for every entity and their keys/flags.

Make note of the following rules and guideliness before doing ANYTHING with a user's BSP/ENT files:-
- Paths are CWD-relative, not script-relative. `use_map` and `fs::` all resolve from the working directory. `current_map()` returns only the file name. Run from the intended working directory.
- If there is a feature absent, gaps or bugs with the scripting API, or indeed the applicatiom, report it. Keep the report concise, to the point and not verbose - or it won't be reviewed.

When writing scripts, ALWAYS:-
- Look at the scripting document (this one) and use the command to get the quick reference to the API functions/methods.
- Look at the `script/api.rs` for the actual Rust bindings if needed, in case there is any doubt
- Make an internal backup of the BSP/ENT file that you are going to execute the script(s) on
- If a target is ambiguous, nothing matched, or a change would be broad/destructive, stop and ask instead of guessing.
- Make no mistakes.

NEVER:-
- Run a script against a real map file without a fresh backup first. Say where it is.
- Delete scripts that you didn't create - and even if you did, ASK for deletion FIRST.

If you fail to adhere to these guidelines, your human overlords will be very displeased and **the consequences will match the severity of your transgression twofold**.

Happy entripping.
