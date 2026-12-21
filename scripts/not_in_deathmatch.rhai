/* not_in_deathmatch.rhai
    Clears the NOT_IN_DEATHMATCH flag from all brush entities that have it.
    This is a legacy flag remnant that was used in the original Half-Life SDK to prevent certain brush entities from appearing in deathmatch.
    In Sven Co-op this legacy feature remains and will cause entities to always be removed.
*/

const NOT_IN_DEATHMATCH = 2048;

const affected =
[
    "trigger_once",
    "trigger_multiple",
    "func_door",
    "func_door_rotating",
    "func_wall",
    "func_illusionary"
];

for ent in all_entities()
{
    if !("classname" in ent) || !(ent["classname"] in affected)
    {
        continue;
    }

    if ent.has_flags( NOT_IN_DEATHMATCH )
    {
        ent.clear_flag( NOT_IN_DEATHMATCH )
    }
}

