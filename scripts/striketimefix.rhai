let all = all_entities( "StrikeTime" );

for ent in all
{   // Clamps StrikeTime to 0.1 if 0 or below.
    if parse_float( ent["StrikeTime"] ) <= 0
    {
        print(`Clamping beam ${ent["targetname"]} StrikeTime value from ${ent["StrikeTime"]} to 0`);
        ent["StrikeTime"] = 0.1;
    }
    // Swaps life and StrikeTime if life is greater than StrikeTime.
    if parse_float( ent["life"]) > parse_float( ent["StrikeTime"] )
    {
        let tmp = ent["life"];
        ent["life"] = ent["StrikeTime"];
        ent["StrikeTime"] = tmp;
    }
}
