/*
	TurboRipent - Entity ripping tool for GoldSrc BSPs
	Version 2.2.0

Copyright (C) 2025 Outerbeast
This program is free software: you can redistribute it and/or modify
it under the terms of the GNU General Public License as published by
the Free Software Foundation, either version 3 of the License, or
(at your option) any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
GNU General Public License for more details.

You should have received a copy of the GNU General Public License
along with this program. If not, see <https://www.gnu.org/licenses/>.
*/
use std::
{
    ffi::OsStr,
    fmt::
    {
        self,
        Display,
        Write
    },
    fs,
    ops::
    {
        Deref,
        DerefMut
    },
    path::
    {
        Path,
        PathBuf
    }
};

use anyhow::
{
    Result,
    bail
};

use crossterm::style::Stylize;
use indexmap::IndexMap;

use strum_macros::
{
    AsRefStr,
    EnumString,
    VariantArray
};

use crate::prelude::*;
/// The type of an entity or BSP file, from its extension.
#[derive( Copy, Clone, Debug, PartialEq, Eq, Hash, AsRefStr, EnumString, VariantArray )]
#[strum( ascii_case_insensitive )]
pub enum EntityFileType
{
    #[strum( to_string = "bsp" )] Bsp,
    #[strum( to_string = "ent" )] Ent,
    #[strum( to_string = "entp" )] PointEnt,
    #[strum( to_string = "entm" )] BrushEnt
}

impl EntityFileType
{
    /// Returns the file type for the path's extension, or `None` for a folder, a missing
    /// extension, or an unknown one.
    pub fn of(path: &Path) -> Option<Self>
    {
        path
            .extension()
            .and_then( |ext| ext.to_str() )
            .and_then( |ext| ext.parse().ok() )
    }
    /// True for `.ent`, `.entp` and `.entm` files.
    pub const fn is_entity_file(&self) -> bool
    {
        matches!( self, Self::Ent | Self::PointEnt | Self::BrushEnt )
    }
}
/// Lets `Path::with_extension` take an `EntityFileType` directly. A bare `.as_ref()` is
/// ambiguous with the derived `AsRef<str>`, so spell it `<Self as AsRef<str>>::as_ref`.
impl AsRef<OsStr> for EntityFileType
{
    fn as_ref(&self) -> &OsStr
    {
        OsStr::new( <Self as AsRef<str>>::as_ref( self ) )
    }
}

#[derive( Clone, Default, Debug, PartialEq )]
pub struct EntityDictionary(pub(crate) IndexMap<String, String>);

impl EntityDictionary
{   /// Creates a dictionary holding only the given classname.
    pub fn from_classname(classname: &str) -> Self
    {
        Self( [( "classname".to_string(), classname.to_string() )].into_iter().collect() )
    }
    /// Parses entity text and returns an array ptr to the dictionaries.
    #[inline] pub fn from_ent_txt(ent_txt: &str) -> Box<[Self]>
    {
        Self::parse_entity_blocks( ent_txt ).collect()
    }
    /// Parses entity text one `{...}` block at a time.
    pub fn parse_entity_blocks(ent_txt: &str) -> impl Iterator<Item = Self>
    {
        let mut blocks = vec![];
        let mut block = String::new();
        let mut in_block = false;
        let mut in_quote = false;

        for (i, ch) in ent_txt.char_indices()
        {
            if !in_block
            {
                if ch == '{'
                {
                    in_block = true;
                    in_quote = false;
                    block.clear();
                }
                continue;
            }

            match ch
            {
                '"' =>
                {
                    in_quote = !in_quote;
                    block.push( ch );
                }
                '}' if !in_quote =>
                {
                    blocks.push( Self::from( block.as_str() ) );
                    in_block = false;
                }
                '}' =>
                {   // A closing brace inside a quoted value is ordinary text, unless
                    // the quote never closes (malformed input): then it still ends the
                    // block so later entities are not swallowed.
                    if ent_txt[i + ch.len_utf8()..].contains( '"' )
                    {
                        block.push( ch );
                    }
                    else
                    {
                        blocks.push( Self::from( block.as_str() ) );
                        in_block = false;
                        in_quote = false;
                    }
                }
                _ => block.push( ch ),
            }
        }

        blocks.into_iter()
    }
    
    pub fn get_classname(&self) -> &str
    {
        self.0
            .get( "classname" )
            .filter( |s| !s.is_empty() )
            .map( |s| s.as_str() )
        .unwrap_or( "<no classname>" )
    }
    /// Returns the brush model index, or `None` for a point entity. Worldspawn is model 0.
    pub fn get_model_index(&self) -> Option<usize>
    {
        if self.get_classname() == "worldspawn"
        {
            return Some( 0 );
        }

        self.0
            .get( "model" )
            .and_then( |m| m.strip_prefix( '*' ) )
            .and_then( |s| s.parse().ok() )
    }
    /// Returns the entity's `spawnflags`, or `None` if it has none.
    #[inline] pub fn get_spawnflags(&self) -> Option<u32>
    {
        self.0.get( "spawnflags" ).and_then( |s| s.parse().ok() )
    }

    pub fn set_spawnflags(&mut self, flags: u32)
    {
        if flags == 0
        {
            self.0.shift_remove( "spawnflags" );
            return;
        }

        self.0.insert( "spawnflags".to_string(), flags.to_string() );
    }

    pub fn to_kv_pairs(&self) -> Vec<(String, String)>
    {
        let mut pairs: Vec<_> = self
            .iter()
            .map( |(k, v)| ( k.clone(), v.clone() ) )
        .collect();
    
        pairs.sort_unstable_by( |a, b| a.0.cmp( &b.0 ) );

        pairs
    }

    pub fn to_txt(entities: &[Self]) -> String
    {
        let mut buf = String::new();

        for kv in entities
        {
            if kv.is_empty()
            {
                continue;
            }

            buf.push_str( "{\n" );

            for (key, value) in kv.iter()
            {
                writeln!( buf, "\"{key}\" \"{value}\"" ).expect( "infallible: writing to String" );
            }

            buf.push_str( "}\n" );
        }

        buf
    }
    /// Loads entities from an ENT or BSP file.
    pub fn load_entities(file_path: &Path) -> Result<Box<[Self]>>
    {
        let ext = file_path.extension().and_then( |ext| ext.to_str() );

        match EntityFileType::of( file_path )
        {
            Some( EntityFileType::Bsp ) => Ok( Self::from_ent_txt( &ExtractTarget::Text.with( &MapBinary::load( file_path )?, None )? ) ),
            Some( _ ) => Ok( Self::from_ent_txt( &fs::read_to_string( file_path )? ) ),
            None => bail!( 
            match ext
            {
                Some( other_ext ) => format!( "Invalid file type '{other_ext}'. Requires ENT/BSP." ),
                None => "Cannot use folder. Must specify a ENT/BSP file.".to_string()
            })
        }          
    }
    /// Writes entities to an ENT file, or into a BSP's entity lump.
    pub fn save_entities(entities: &[Self], file_path: &Path) -> Result<()>
    {
        let ent_txt = Self::to_txt( entities );
        let ext = file_path.extension().and_then( |ostr| ostr.to_str() );

        match EntityFileType::of( file_path )
        {
            Some( EntityFileType::Bsp ) => Ok( ImportSource::Text( ent_txt ).with( MapBinary::load( file_path )? )?.save()? ),
            Some( _ ) => Ok( fs::write( file_path, &ent_txt )? ),
            None => bail!(
            match ext
            {
                Some( other_ext ) => format!( "Invalid file type '{other_ext}'. Requires ENT/BSP." ),
                None => "Cannot use folder. Must specify a ENT/BSP file.".to_string()
            })
        }
    }
}

impl From<&str> for EntityDictionary
{   /// Builds a dictionary from one entity block.
    fn from(ent_block: &str) -> Self
    {
        let mut this = Self::default();
        let mut iter = ent_block.split( '"' ).skip( 1 ).step_by( 2 );

        while let Some( key ) = iter.next()
        {
            if let Some( value ) = iter.next()
            {
                this.insert( key.to_string(), value.to_string() );
            }
        }

        this
    }
}

impl From<&[(&str, &str)]> for EntityDictionary
{   /// Builds a dictionary from key/value pairs.
    fn from(kvs: &[(&str, &str)]) -> Self
    {
        let mut this = Self::default();

        for row in kvs
        {
            let key = row.0.trim();

            if !key.is_empty()
            {
                this.insert( key.to_string(), row.1.to_string() );
            }
        }

        this
    }
}

impl Deref for EntityDictionary
{
    type Target = IndexMap<String, String>;

    fn deref(&self) -> &Self::Target
    { 
        &self.0
    }
}

impl DerefMut for EntityDictionary
{
    fn deref_mut(&mut self) -> &mut Self::Target
    { 
        &mut self.0 
    }
}

impl Display for EntityDictionary
{
    /// Writes `!!EPAIRS`, then one `"key" "value"` line per pair.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        let mut buf = String::from( "!!EPAIRS\n" );
        for (k, v) in self.iter()
        {
            writeln!( &mut buf, "\"{k}\" \"{v}\"" ).expect( "infallible write" );
        }

        buf.pop();// Remove the trailing newline
        write!( f, "{buf}" )
    }
}
/// Returns the entity text with trailing NUL padding removed.
pub(crate) fn entity_text(data: &[u8]) -> &[u8]
{
    let end = data.iter().rposition( |&byte| byte != 0 ).map_or( 0, |last| last + 1 );
    &data[..end]
}
pub enum ExtractTarget
{
    Text,
    Single,
    Split
}

impl ExtractTarget
{
    /// Returns the BSP's entity text. With an output path, also writes it as a single `.ent`
    /// or a `.entp` + `.entm` pair.
    pub fn with(&self, bsp: &MapBinary, some_output_path: Option<&Path>) -> Result<String>
    {
        let ent_data = entity_text( bsp.lump( LumpType::Entities )? );

        if ent_data.is_empty()
        {
            bail!( "Entity lump is empty" );
        }

        let all_ents = str::from_utf8( ent_data )?.to_owned();

        match self
        {
            Self::Text => Ok( all_ents ),
            Self::Single =>
            {
                let Some( out ) = some_output_path 
                else
                {
                    bail!( "ExtractTarget::Single requires an output path" );
                };

                fs::write( out, all_ents.as_bytes() )?;
                Ok( all_ents )
            }

            Self::Split =>
            {
                let Some( out ) = some_output_path 
                else
                {
                    bail!( "ExtractTarget::Split requires an output path" );
                };
                
                let( brush_ents, point_ents ): ( Vec<_>, Vec<_> ) =
                    EntityDictionary::parse_entity_blocks( &all_ents )
                        .partition( |ent| ent.get_model_index().is_some() );

                fs::write( out.with_extension( EntityFileType::PointEnt ), EntityDictionary::to_txt( &point_ents ) )?;
                fs::write( out.with_extension( EntityFileType::BrushEnt ), EntityDictionary::to_txt( &brush_ents ) )?;

                println!( "Extracted split entities → {:?} and {:?}",
                    out.with_extension( EntityFileType::PointEnt ), out.with_extension( EntityFileType::BrushEnt ) );

                Ok( all_ents )
            }
        }
    }
}

pub enum ImportSource
{
    Text(String),
    Single(PathBuf),
    Split(PathBuf)
}

impl ImportSource
{
    /// Loads entity text from the source and replaces the BSP's entity lump. The BSP file is
    /// not written until `save()` is called.
    pub fn with(self, mut bsp: MapBinary) -> Result<MapBinary>
    {
        let ent_txt = 
        match self
        {
            Self::Text( t ) => t,
            Self::Single( p ) => fs::read_to_string( p )?,
            Self::Split( base ) => // Content has to be combined before importing
            {
                let point_ents_file = base.with_extension( EntityFileType::PointEnt );
                let brush_ents_file = base.with_extension( EntityFileType::BrushEnt );
                // Both halves are named in both failure messages, and the pair is a fixed
                // requirement rather than something the caller varies, so it is bound once
                // here instead of being spelled into each `bail!` separately.
                let both_required = format!( "Both .{} and .{} are required.",
                    <EntityFileType as AsRef<str>>::as_ref( &EntityFileType::PointEnt ),
                    <EntityFileType as AsRef<str>>::as_ref( &EntityFileType::BrushEnt ) );

                if !point_ents_file.try_exists()?
                {
                    bail!( "Cannot import split entities: missing {point_ents_file:?}.\n{both_required}" );
                }

                if !brush_ents_file.try_exists()?
                {
                    bail!( "Cannot import split entities: missing {brush_ents_file:?}.\n{both_required}" );
                }

                let mut combined = fs::read_to_string( &point_ents_file )?;
                combined.push( '\n' );
                combined.push_str( &fs::read_to_string( &brush_ents_file )? );

                combined
            }
        };

        let mut entities = EntityDictionary::from_ent_txt( &normalise_entities( &ent_txt ) ).into_vec();
        strip_invalid_brushents( &mut entities, &bsp )?;

        if entities.is_empty()
        {
            bail!( "Entity file contains no entities; refusing to replace the map's entity lump with an empty one." );
        }

        let mut out = EntityDictionary::to_txt( &entities );

        if out.trim().is_empty()
        {
            bail!( "Entity output is empty after normalisation; refusing to write it." );
        }

        if !out.ends_with( '\0' )
        {
            out.push( '\0' );
        }

        bsp.replace_lump( LumpType::Entities, out.as_bytes() )?;

        Ok( bsp )
    }
}
/// Rewrites entity text with consistent braces and one key/value pair per line.
pub fn normalise_entities(text: &str) -> String
{   // Pass 1: Structural normalisation (quote-aware brace handling)
    let mut struct_fixed = String::new();
    let mut in_quote = false;
    let mut depth = 0;

    for c in text.chars()
    {
        match c
        {
            '\r' => continue,
            '"' =>
            { 
                in_quote = !in_quote;
                struct_fixed.push( c );
            }

            '{' if !in_quote =>
            {
                if !struct_fixed.is_empty() && !struct_fixed.ends_with( '\n' )
                {
                    struct_fixed.push( '\n' );
                }

                struct_fixed.push_str( "{\n" );
                depth = depth.max( 0 ) + 1;
            }

            '}' if !in_quote =>
            {
                if !struct_fixed.ends_with( '\n' )
                {
                    struct_fixed.push( '\n' );
                }

                depth -= 1;
                struct_fixed.push( c );
                struct_fixed.push( '\n' );
            }

            _ if depth > 0 => struct_fixed.push( c ),
            _ => { }
        }
    }

    while depth > 0
    {
        struct_fixed.push_str( "}\n" );
        depth -= 1;
    }
    // Pass 2: Per-line kvp fixing
    let mut fixed = String::new();
    let mut in_block = false;

    for line in struct_fixed.lines()
    {
        let trimmed = line.trim();

        if trimmed == "{"
        {
            in_block = true;
            fixed.push_str( line );
            fixed.push( '\n' );
        }
        else if trimmed == "}"
        { 
            in_block = false;
            fixed.push_str( line );
            fixed.push( '\n' );
        }
        else if in_block && !trimmed.is_empty()
        {
            let q: Vec<_> = trimmed.split( '"' ).collect();
            match q.len() - 1
            {
                2 =>
                {
                    let key = q[1];
                    if !q[2].trim().is_empty()
                    {
                        writeln!( fixed, "\"{key}\" \"{}\"", q[2].trim() ).expect( "infallible: writing to String" );
                    }
                }

                3 => writeln!( fixed, "\"{}\" \"{}\"", q[1], q[3] ).expect( "infallible: writing to String" ),
                4 =>
                {
                    fixed.push_str( line );
                    fixed.push( '\n' );
                }

                5 ..= 7 =>
                {
                    let clean: String = q[3..q.len()-1].concat().chars().filter( |c| *c != '"' ).collect();
                    if !clean.is_empty()
                    {
                        writeln!( fixed, "\"{}\" \"{clean}\"", q[1] ).expect( "infallible: writing to String" );
                    }
                }

                _ =>
                {
                    let mut i = 0;
                    while i + 3 < q.len() - 1
                    {
                        writeln!( fixed, "\"{}\" \"{}\"", q[i + 1], q[i + 3] ).expect( "infallible: writing to String" );
                        i += 4;
                    }
                }
            }
        }
        else
        {
            fixed.push_str( line );
            fixed.push( '\n' );
        }
    }

    fixed
}
/// Removes entities whose `model` index does not exist in the BSP.
fn strip_invalid_brushents(entities: &mut Vec<EntityDictionary>, bsp: &MapBinary) -> Result<()>
{
    let models = bsp.lump( LumpType::Models )?;
    let model_indices = models.len() / bsp.model_record_size();

    entities.retain( |ent|
    {
        let Some( idx ) = ent.get_model_index()
        else
        {
            return true
        };

        if idx == 0 || idx < model_indices
        {
            return true;
        }

        eprintln!( "⚠️ {}", format!( "entity \"{}\" references non-existent brush model *{idx}, discarding...", ent.get_classname() ).yellow() );

        false
    });

    Ok( () )
}
