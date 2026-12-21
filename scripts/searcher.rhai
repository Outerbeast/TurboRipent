/* searcher.rhai
    Interactive entity search for TurboRipent.
    A query matches case-insensitively against an entity's classname, key
    names and values. Leave the prompt blank to quit.
    Read-only: the file is never modified or saved.
*/
fn entity_matches(ent, needle)
{
    if ent.classname().to_lower().contains( needle )
    {
        return true;
    }

    for key in ent.all_keys()
    {
        if key.to_lower().contains( needle ) || ent[key].to_lower().contains( needle )
        {
            return true;
        }
    }

    false
}

fn print_match(ent)
{
    print(`  ${ent.classname()}  targetname="${ent["targetname"]}"  origin="${ent["origin"]}"  model="${ent["model"]}"`);
}

print(`Searching ${current_map()} (${num_entities()} entities)`);
print("Matches classname, key names and values. Leave blank to quit.");

let query = prompt( "Search entity: " );
let all = all_entities();

while query != ""
{
    let needle = query.to_lower();
    let found  = [];

    for ent in all
    {
        if entity_matches( ent, needle )
        {
            found.push( ent );
        }
    }

    if found.len() == 0
    {
        print(`No entities matched "${query}".`);
    }
    else
    {
        print(`${found.len()} match(es) for "${query}":`);

        for ent in found
        {
            print_match( ent);
        }
    }

    print("");
    query = prompt( "Search entity: " );
}

print( "Search finished." );
