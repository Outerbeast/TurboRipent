/* start2dm.rhai
    Converts singleplayer/co-op spawns and transition triggers for deathmatch.
*/
for ent in all_entities()
{
    if !("classname" in ent)
    {
        continue;
    }

    switch ent["classname"]
    {
        "info_player_start" | "info_player_dm2" =>
        {
            ent["classname"] = "info_player_deathmatch";
        },
        "info_player_coop" =>
        {
            ent["classname"] = "info_player_deathmatch";

            if "index" in ent
            {
                ent.remove( "index" );
            }
        }
    }
}
