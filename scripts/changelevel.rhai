/*
    changelevel.rhai
    ================
    Makes trigger_changelevel keep inventory, points the change sprite at the
    Sven Co-op sprite, and turns info_landmark into a visible env_sprite.
*/

let all = all_entities();

for ent in all
{
    switch ent["classname"]
    {
        "trigger_changelevel" =>
        {
            ent["keep_inventory"] = "1";
            ent.remove( "landmark" );
            ent.remove( "changedelay" );
        },
        "info_landmark" =>
        {
            ent["renderamt"] = "255";
            ent["rendermode"] = "4";
            ent["scale"] = "0.25";
            ent["framerate"] = "10.0";
            ent["angles"] = "0 0 0";
            ent["rendercolor"] = "0 0 0";
            ent["model"] = "sprites/level_change.spr";
            ent.remove( "targetname" );
            ent["classname"] = "env_sprite";
        }
    }
}
