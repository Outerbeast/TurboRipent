/* hl2sc.rhai

    Half-Life to Sven Co-op helper script to get it ready for porting.

    Sven Co-op only allows forward map transitions. A trigger_changelevel
    that points back to the map processed just before the current one is
    therefore dead weight; convert it into a func_clip so the player cannot
    walk back through it.

    "Previous map" is tracked with the shared variable `prevMap`, which is
    assigned `current_map()` at the end of every target. Shared values live
    for the whole TurboRipent process, so the maps must be processed in
    gameplay order in one run (a use_maps batch, a folder/glob, or repeated
    TUI Script runs without exiting the application).

    Matching is case-insensitive and ignores directories and extensions, so
    "mymap", "mymap.bsp", "maps/mymap.ent" and "MAPS\\Mymap" all compare
    equal.

    Read-only for forward changelevels: only backward ones are modified.

    Imported are a bunch of other scripts that makes entity tweaks and fixes necessary for Sven Co-op.
    These are run in the order they are imported.
*/
import "start2dm";
import "unsupported_brushents";
import "not_in_deathmatch";
import "striketimefix";
import "envshooter_scale"

shared prevMap;// shared global variable to track previous map - remains alive between script contexts.

fn map_stem(value)
{
    let path  = value.to_lower();
    let base  = path.split_rev("/")[0].split_rev("\\")[0];
    let parts = base.split_rev(".", 2);

    if parts.len() > 1 { parts[1] } else { parts[0] }
}

if type_of( prevMap ) == "()"
{
    print("hl2sc: first map; no previous map to compare against.");
}
else
{
    let previous = map_stem( prevMap );
    let clipped = 0;

    for ent in all_entities( "map" )
    {
        if !("classname" in ent) || ent["classname"] != "trigger_changelevel"
        {
            continue;
        }

        let target = map_stem( ent["map"] );

        if target == "" || target != previous
        {
            continue;
        }

        let old_map = ent["map"];

        ent["classname"] = "func_clip";
        ent.remove( "map" );
        ent.remove( "landmark" );
        ent.remove( "changedelay" );

        clipped += 1;
        print(`hl2sc: clipped backward trigger_changelevel to "${old_map}"`);
    }

    if clipped == 0
    {
        print(`hl2sc: no changelevel points back to ${prevMap}.`);
    }
}

prevMap = current_map();
print(`hl2sc: prevMap = ${prevMap}`);

// This needs to run AFTER hl2sc.rhai, so that the changelevel triggers are already converted to func_clip by this point.
import "changelevel";