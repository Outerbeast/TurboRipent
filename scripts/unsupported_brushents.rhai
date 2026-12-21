/* unsupported_brushents.rhai
    This script replaces HL specific brush entities with placeholder trigger_once entities for SC.
    trigger_endsection is replaced with a game_end entity and a trigger_once entity.
*/
let all = all_entities();

for ent in all
{
    if !("classname" in ent)
    {
        continue;
    }

    let old_classname = ent["classname"];

    switch old_classname
    {
        "trigger_autosave" =>
        {
            ent["classname"] = "trigger_once";
            ent["targetname"] = "gaben";
            ent["$s_was"] = old_classname;
        },
        "trigger_transition" =>
        {
            ent["classname"] = "trigger_once";
            ent["targetname"] = "gaben";
            ent["$s_was"] = old_classname;
        },
        "trigger_endsection" =>
        {
            let new_ent = duplicate_entity( ent );

            new_ent["model"] = ent["model"];
            new_ent["targetname"] = "gaben";
            ent["$s_was"] = old_classname;
            new_ent["classname"] = "trigger_once";

            ent.remove( "section" );
            ent["classname"] = "game_end";
            ent.remove( "model" );
        }
    }
}
