let all = all_entities();

for ent in all
{
    if ent.classname != "env_shooter" || !("scale" in ent)
    {
        continue;
    }

    if parse_float( ent["scale"] ) > 1
    {
        print(`Clamping env_shooter ${ent["targetname"]} scale value from ${ent["scale"]} to 1`);
        ent["scale"] = 1;
    }
}
