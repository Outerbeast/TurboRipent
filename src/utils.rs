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
//use anyhow::Result;
use std::
{
    collections::HashSet,
    ffi::OsString,
    path::PathBuf,
    str::FromStr
};

use anyhow::
{
    anyhow,
    Result
};

use strum::VariantArray as _;
use crate::bsp::ent::EntityFileType;
/// Returns the directory a blank input is resolved against, or "." if it fails.
#[macro_export] macro_rules! current_dir_path
{
    () =>
    {
        if std::io::IsTerminal::is_terminal( &std::io::stdin() )
        {
            std::env::current_dir().unwrap_or( std::path::PathBuf::from( "." ) )
        }
        else
        {
            std::env::current_exe()
                .ok()
                .and_then( |p| p.parent().map( |p| p.to_path_buf() ) )
            .unwrap_or( std::path::PathBuf::from( "." ) )
        }
    };
}
/// Splits command-line tokens into actions and paths. A token that parses as `F` is an
/// action; anything else is a path. `--` ends the actions, and everything after it is a
/// path.
pub fn get_args<F, I>(tokens: I) -> (Box<[F]>, Box<[PathBuf]>)
where
    F: FromStr,
    I: IntoIterator<Item = OsString>
{
    let mut flags = vec![];
    let mut paths = vec![];
    let mut terminated = false;

    for token in tokens
    {
        // Consumed, not kept as a path named `--`.
        if !terminated && token.to_str() == Some( "--" )
        {
            terminated = true;
            continue;
        }

        match token.to_str().filter( |_| !terminated ).and_then( |text| F::from_str( text ).ok() )
        {
            Some( flag ) => flags.push( flag ),
            None => paths.push( token.into() )
        }
    }

    ( flags.into_boxed_slice(), paths.into_boxed_slice() )
}
/// True if `s` contains a glob character (`*`, `?` or `[`).
#[inline] pub fn is_pattern(s: &str) -> bool
{
    s.contains( '*' ) || s.contains( '?' ) || s.contains( '[' )
}
/// Rejects a path that does not exist. Empty paths and glob patterns are accepted
/// unchecked.
pub fn check_path(p: &std::path::Path) -> Result<(), String>
{
    if p.as_os_str().is_empty() || is_pattern( &p.to_string_lossy() )
    {
        return Ok( () );
    }

    match p.try_exists()
    {
        Ok( true ) => Ok( () ),
        Ok( false ) => Err( format!( "Error processing {p:?}: path does not exist." ) ),
        Err( e ) => Err( format!( "Error processing {p:?}: {e}" ) ),
    }
}

pub trait HasExtension
{
    fn has_extension<E: AsRef<str>>(&self, extensions: &[E]) -> bool;
}

impl<T: AsRef<std::path::Path>> HasExtension for T
{   /// True if the path has any of the given extensions.
    fn has_extension<E: AsRef<str>>(&self, extensions: &[E]) -> bool
    {
        let Some( ext ) = self.as_ref().extension().and_then( |e| e.to_str() )
        else
        {
            return false;
        };

        extensions.iter().any( |e| ext.eq_ignore_ascii_case( e.as_ref() ) )
    }
}
/// Collects files with the given extensions from a file, folder or glob. Folder input is
/// searched recursively and skips dot-directories.
pub fn collect_files<P, E>(input: P, extensions: &[E]) -> Result<Box<[std::path::PathBuf]>, glob::PatternError>
where 
    P: AsRef<std::path::Path>,
    E: AsRef<str>
{
    let path = input.as_ref();
    // Its a single file of the given extensions, return it as a single-element vector.
    // A pattern has to be excluded explicitly: `Path::extension` reads the tail of
    // `*.bsp` as `bsp`, so a pattern that happens to name the right extension looked
    // exactly like a literal file and was handed back unexpanded.
    if !path.as_os_str().is_empty()
    && !path.is_dir()
    && !is_pattern( &path.to_string_lossy() )
    && path.has_extension( extensions )
    {
        return Ok( [path.to_path_buf()].into() );
    }

    if path.as_os_str().is_empty()
    {   // No input, use the directory the app was launched from
        return collect_files( &current_dir_path!(), extensions );
    }

    let pattern =
    if path.is_dir()
    {   // Folder input, walk it recursively. `**` matches zero or more path
        // components, so `{dir}/**/*` reaches the folder's own entries as well as
        // everything beneath it.
        format!( "{}/**/*", path.to_string_lossy() )
    }
    else if is_pattern( &path.to_string_lossy() )
    {   // Filter input, use the input as-is (with wildcard)
        path.to_string_lossy().to_string()
    }
    else// user wildcard IS the pattern
    {
        return Ok( [].into() );
    };
    // `require_literal_leading_dot` keeps the recursion out of dot-directories. It
    // is off by default in `glob`, which would otherwise descend into every one of
    // them looking for a `.bsp`.
    let options = glob::MatchOptions
    {
        require_literal_leading_dot: true,
        ..glob::MatchOptions::new()
    };

    Ok( glob::glob_with( &pattern, options )?
        .flatten()
        .filter( |p| p.is_file() && p.has_extension( extensions ) )
        .collect() )
}

pub fn remove_files<E>(paths: &[std::path::PathBuf], some_extensions: Option<&[E]>)
where E: AsRef<str>
{
    if paths.is_empty()
    {
        return;
    }

    for p in paths
    {
        if let Some( extensions ) = some_extensions
        {
            for ext in extensions
            {
                // `E` is only bound by `AsRef<str>`, so the `OsStr` and `Display` uses below
                // both have to go through it. Not `for &ext` either - `AsRef<str>` does not
                // imply `Copy`, and the generic caller must not have to be.
                if let ext = ext.as_ref() 
                && let Err( e ) = std::fs::remove_file( p.with_extension( ext ) )
                {
                    eprintln!( "⚠️ Couldn't delete '{p:?}' with extension '{ext}': {e}" );
                }
            }
        }
        else
        {
            if let Err( e ) = std::fs::remove_file( p )
            {
                eprintln!( "⚠️  Couldn't delete {p:?}: {e}" );
            }
        }
    }
}
/// Turns files, folders and glob patterns into a list of entity files. Folders are searched
/// recursively, order is kept, and duplicates are removed.
pub fn expand_targets(targets: &[PathBuf]) -> Result<Box<[PathBuf]>>
{
    let mut out = vec![];

    for t in targets
    {
        let expandable = t.as_os_str().is_empty() || t.is_dir() || is_pattern( &t.to_string_lossy() );

        if !expandable
        {
            out.push( t.clone() );
            continue;
        }

        let collected = collect_files( t, EntityFileType::VARIANTS )
            .map_err( |e| anyhow!( "Bad target '{t:?}': {e}" ) )?;

        out.extend( collected );
    }

    let mut seen = HashSet::new();
    out.retain( |p| seen.insert( p.clone() ) );

    Ok( out.into() )
}

pub fn pending_in_folder(inputs: &[PathBuf]) -> Box<[PathBuf]>
{
    let completed = inputs
        .iter()
        .filter( |p| p.has_extension( &[EntityFileType::Bsp] ) )
        .filter( |p|
        {
            let exists = |ext| p.with_extension( ext ).try_exists().unwrap_or( false );
            exists( EntityFileType::Ent ) || ( exists( EntityFileType::PointEnt ) && exists( EntityFileType::BrushEnt ) )
        })
        .flat_map( |p| [p.clone(), p.with_extension( EntityFileType::Ent ),
            p.with_extension( EntityFileType::PointEnt ), p.with_extension( EntityFileType::BrushEnt )] )
    .collect::<HashSet<_>>();

    inputs
        .iter()
        .filter( |p| !completed.contains( *p ) )
        .cloned()
    .collect()
}
