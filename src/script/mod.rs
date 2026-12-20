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
pub mod api;
pub mod engine;

pub use engine::
{
    ScriptFile,
    ScriptState
};

use std::
{
    collections::HashSet,
    path::PathBuf
};

use anyhow::
{
    Result,
    bail
};

use rhai::
{
    Engine,
    FnAccess,
    Module
};

use crate::
{
    prelude::*,
    utils
};
/// Converts a Rust type as printed by Rhai's metadata into the type a script sees.
fn display_type(name: &str) -> String
{
    let compact = name.chars().filter( |c| !c.is_whitespace() ).collect::<String>();

    if let Some( inner ) = compact.strip_prefix( "Result<" )
    && let Some( inner ) = inner.strip_suffix( ",Box<EvalAltResult>>" )
    {
        return display_type( inner );
    }

    match compact.as_str()
    {
        "" | "()" => "void",
        "&str" | "String" | "ImmutableString" => "string",
        "INT" | "i32" => "int",
        "FLOAT" | "f32" => "float",
        "Array" => "array",
        "EntityHandle" | "&mutEntityHandle" => "EntityDictionary",
        _ => name.trim()
    }.into()
}
/// Formats one parameter, dropping the type when Rhai could not name it.
fn display_param(param: &str) -> String
{
    match param.split_once( ':' )
    {
        Some( (name, ty) ) => format!( "{}: {}", name.trim(), display_type( ty ) ),
        None => param.trim().into()
    }
}
/// Renders every public function registered by one exported module.
fn render_section(module: Module, skip_receiver: bool) -> String
{
    let mut engine = Engine::new();
    engine.register_global_module( module.into() );

    let mut rows = engine.collect_fn_metadata( None, |info|
    {
        let meta = info.metadata;

        if meta.access != FnAccess::Public || meta.name.contains( '$' )
        {   // Special names are the property/index aliases, not the documented methods.
            return None;
        }

        let params = meta.params_info
            .iter()
            .skip( skip_receiver as usize )
            .map( |p| display_param( p.as_str() ) )
            .collect::<Vec<_>>()
        .join( ", " );

        let docs = meta.comments
            .iter()
            .flat_map( |block| block.lines() )
            .map( |line| line.strip_prefix( "///" ).map( |line| line.strip_prefix( ' ' ).unwrap_or( line ) ).unwrap_or( line ))
            .collect::<Vec<_>>()
        .join( "\n" );

        Some( format!( "{}({params}) : {}\n\t{docs}\n", meta.name, display_type( meta.return_type.as_str() ) ) )
    }, false );

    rows.sort();
    rows.join( "\n" )
}
/// Returns the script API reference for every global function and entity method.
pub fn docs() -> String
{
    format!(
        "Global Functions:-\n{}\nEntity Methods:-\n{}\n\
        For more information about the Rhai scripting language, read the Rhai Book: https://rhai.rs/book/\n",
        render_section( api::globals::rhai_module_generate(), false ),
        render_section( api::entity::rhai_module_generate(), true )
    )
}

/// Turns `use_map`/`use_maps` entries into files. Globs are expanded and filtered to entity
/// files; plain paths are kept as written. Order is kept and duplicates removed.
fn expand_directives(declared: &[String]) -> Result<Box<[PathBuf]>>
{
    let mut out = vec![];
    let mut failed = vec![];

    for entry in declared
    {
        if utils::is_pattern( entry )
        {
            match glob::glob( entry )
            {
                Ok( paths ) =>
                {
                    let matched = paths
                        .flatten()
                        .filter( |p| p.is_file() && p.has_extension( EntityFileType::VARIANTS ) )
                    .collect::<Vec<_>>();

                    if matched.is_empty()
                    {
                        eprintln!( "No entity files matched target pattern '{entry}'." );
                        failed.push( entry.clone() );

                        continue;
                    }

                    out.extend( matched );
                }

                Err( e ) =>
                {
                    eprintln!( "Bad target pattern '{entry}': {e}" );
                    failed.push( entry.clone() );
                }
            }
        }
        else
        {
            out.push( PathBuf::from( entry ) );
        }
    }

    if out.is_empty() && !failed.is_empty()
    {
        bail!( "No entity files matched any target pattern: {failed:?}" );
    }

    let mut seen = HashSet::new();
    out.retain( |p| seen.insert( p.clone() ) );

    Ok( out.into_boxed_slice() )
}
