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
    fs,
    path::
    {
        Path,
        PathBuf
    }
};

use anyhow::
{
    anyhow,
    Result,
    bail
};

use crossterm::style::Stylize;

use crate::
{
    script,
    bsp::
    {
        ent,
        stats::EntityReport
    },
    prelude::*,
    utils
};
/// The results of a batch: one payload per success, plus the paths that failed.
#[derive( Debug )]
pub struct BatchJob<T>
{
    pub succeeded: Box<[T]>,
    pub failed: Box<[PathBuf]>
}

impl<T> BatchJob<T>
{
    /// Runs `job` on every target and collects the results. A failed target does not stop
    /// the batch.
    fn run<F>(targets: &[PathBuf], mut job: F) -> BatchJob<T>
    where F: FnMut(&Path) -> Result<T>
    {
        let( mut succeeded, mut failed ) = ( Vec::with_capacity( targets.len() ), Vec::with_capacity( targets.len() ) );

        for target in targets
        {
            match job( target )
            {
                Ok( payload ) => succeeded.push( payload ),
                Err( e ) =>
                {
                    eprintln!( "⚠️ {}", e.to_string().yellow() );
                    failed.push( target.clone() );
                }
            }
        }

        Self { succeeded: succeeded.into_boxed_slice(), failed: failed.into_boxed_slice() }
    }

    pub fn report(&self, noun: &str, hint: Option<&str>, only_failures: bool) -> bool
    {
        if !self.succeeded.is_empty()
        {
            println!( "✅ {}", format!( "{} {noun}(s) processed.", self.succeeded.len() ).green() );
        }

        if only_failures && !self.failed.is_empty() 
        {
            let mut s_failure = format!( "{} {noun}(s) failed.", self.failed.len() );

            if let Some( s ) = hint && !s.is_empty()
            {
                s_failure.push_str( "\n{s}" );
            }

            eprintln!( "⚠️ {}", s_failure.yellow() );
        }

        !self.failed.is_empty()
    }
}
/// Extracts or imports entities for every BSP in a file, folder or pattern. `Repair` runs
/// on ENT files instead of BSPs.
pub fn batch_ripent(bsp_fileordir_path: &Path, action: &Menu) -> Result<BatchJob<PathBuf>>
{
    if !matches!( action, Menu::Extract | Menu::Import | Menu::SplitExtract | Menu::SplitImport | Menu::Repair )
    {
        bail!( "Invalid action '{action:?}' for batch ripent." );
    }

    let extensions = 
    match action
    {
        Menu::Repair => EntityFileType::VARIANTS,
        _ => &[EntityFileType::Bsp]
    };

    let targets = utils::collect_files( bsp_fileordir_path, extensions )?;

    if targets.is_empty()
    {
        bail!( "{}", nothing_found( bsp_fileordir_path, extensions ) );
    }

    let ripent_fn = |target: &Path| -> Result<PathBuf>
    {   // Named `target`, not `bsp_path`: under `Repair` these are `.ent` files.
        println!( "{}", format!( "Executing '{action:?}' for: {target:?}" ).cyan() );

        if *action == Menu::Repair
        {
            return repair( target )
                .map( |_| target.to_path_buf() )
                .map_err( |e| anyhow!( "{action:?} failed for file {target:?}: {e}" ) );
        }

        let bsp_file = MapBinary::load( target )
            .map_err( |e| anyhow!( "Failed to load file {target:?}: {e}" ) )?;

        let ent_path = target.with_extension( EntityFileType::Ent );
        let warn_overwrite = |path: &Path|
        {
            if path.try_exists().unwrap_or( false )
            {
                eprintln!( "{}", format!( "⚠️ Overwriting existing {path:?}" ).yellow() );
            }
        };

        let result =
        match action
        {
            Menu::Extract =>
            {
                warn_overwrite( &ent_path );
                ExtractTarget::Single.with( &bsp_file, Some( &ent_path ) ).map( |_| () )
            },
            Menu::Import => Ok( ImportSource::Single( ent_path ).with( bsp_file )?.save()? ),
            Menu::SplitExtract => // Extracts to a `.entp` + `.entm` pair, naming either first if it already exists.
            {
                let base = target.with_extension( "" );

                warn_overwrite( &base.with_extension( EntityFileType::PointEnt ) );
                warn_overwrite( &base.with_extension( EntityFileType::BrushEnt ) );

                ExtractTarget::Split.with( &bsp_file, Some( &base ) ).map( |_| () )
            },
            Menu::SplitImport => Ok( ImportSource::Split( target.with_extension( "" ) ).with( bsp_file )?.save()? ),
            // `Repair` returned above and the guard at the top of this function refuses every
            // other variant, so nothing reaches here. Reported rather than `unreachable!()`:
            // this is the exact spot where an unhandled variant already caused a panic once,
            // and under the release profile's `panic = "abort"` that is a hard process kill.
            _ => bail!( "{action:?} is not a ripent action." )
        };

        result
            .map( |_| target.to_path_buf() )
            .map_err( |e| anyhow!( "{action:?} failed for file {target:?}: {e}" ) )
    };

    Ok( BatchJob::run( &targets, ripent_fn ) )
}
/// Runs a script on every target it resolves to. The script is compiled once and reused.
pub fn batch_script(script_path: &Path, explicit_targets: &[PathBuf]) -> Result<BatchJob<PathBuf>>
{
    let script = script::ScriptFile::try_from( script_path )?;
    let targets = script.resolve_targets( explicit_targets )?;
    // The target is named in the failure, as it is for every other action's per-target error -
    // without it a batch over a folder reports the same message once per file with nothing to
    // say which file.
    let script_fn = |target: &Path| script
        .execute_on( target )
        .map( |()| target.to_path_buf() )
    .map_err( |e| anyhow!( "Couldn't process {target:?}: {e}" ) );

    Ok( BatchJob::run( &targets, script_fn ) )
}
// Stat generation for BSP files, Result: collection of BSP file reports + the paths that failed to load.
// A load failure must stay in `failed` rather than being folded into the report string,
// otherwise the caller sees `Ok` and the process exits 0 on a broken BSP.
pub fn batch_stats(bsp_fileordir_path: &Path) -> Result<BatchJob<(PathBuf, String)>>
{
    let bsps = utils::collect_files( bsp_fileordir_path, &[EntityFileType::Bsp] )?;

    if bsps.is_empty()
    {
        bail!( "{}", nothing_found( bsp_fileordir_path, &[EntityFileType::Bsp] ) );
    }

    let stats_fn = |bsp_path: &Path| -> Result<(PathBuf, String)>
    {
        let bsp = MapBinary::load( bsp_path )
            .map_err( |e| anyhow!( "Failed to load {bsp_path:?}: {e}" ) )?;

        Ok( ( bsp_path.to_path_buf(), EntityReport::from( &bsp ).to_string() ) )
    };

    Ok( BatchJob::run( &bsps, stats_fn ) )
}
/// Extracts a BSP to ENT, or imports an ENT/ENTP/ENTM into its BSP, based on the file type.
pub fn auto_ripent(bsporent_path: &Path) -> Result<()>
{
    if !bsporent_path.try_exists()?
    {
        bail!( "BSP rip: '{bsporent_path:?}' does not exist."  );
    }
    // `ext` is bound separately from `FileKind::of` because the two failure cases below have
    // to be told apart - a folder from an extension this tool does not know - and both
    // messages quote the user's own spelling back at them.
    let ext = bsporent_path.extension().and_then( |ext| ext.to_str() );

    match EntityFileType::of( bsporent_path )
    {
        Some( EntityFileType::Bsp ) =>// Extract from BSP to ENT
        {
            let ent_path = bsporent_path.with_extension( EntityFileType::Ent );// "level.bsp" -> "level.ent"
            // BSP already has been extracted, deny overwrite
            if ent_path.try_exists()?
            {
                bail!( "'{bsporent_path:?}' already has a sibling '{ent_path:?}'. Pass the .{} file to import it, or use {} to overwrite.", <EntityFileType as AsRef<str>>::as_ref( &EntityFileType::Ent ), Menu::Extract.as_ref() );
            }

            ExtractTarget::Single.with( &MapBinary::load( bsporent_path )?, Some( &ent_path ) )?;
            println!( "Extracted entities → {ent_path:?}" );

            Ok( () )
        }

        Some( EntityFileType::Ent ) =>// Import from ENT to BSP
        {
            let bsp_path = bsporent_path.with_extension( EntityFileType::Bsp );// "level.ent" -> "level.bsp"
            ImportSource::Single( bsporent_path.to_path_buf() ).with( MapBinary::load( &bsp_path )? )?.save()?;
            println!( "Imported entities → {bsp_path:?}" );
            // The source is kept. It is the only copy of anything the import did not
            // put back, and deleting it here meant a mistyped batch destroyed every
            // one of them unasked - and a failed delete reported the import, which
            // had already been written, as a failure.
            println!( "ℹ️ Left '{bsporent_path:?}' in place - delete it yourself when you no longer need it." );

            Ok( () )
        }

        Some( EntityFileType::PointEnt ) | Some( EntityFileType::BrushEnt ) =>// Import from .entp + .entm to BSP
        {
            let bsp_path = bsporent_path.with_extension( EntityFileType::Bsp );
            ImportSource::Split( bsp_path.with_extension( "" ) ).with( MapBinary::load( &bsp_path )? )?.save()?;
            println!( "Imported split entities → {bsp_path:?}" );
            // Both halves were read to build the import; both are kept, for the same
            // reason the single `.ent` is.
            println!( "ℹ️ Left '{:?}' and '{:?}' in place - delete them yourself when you no longer need them.",
                bsp_path.with_extension( EntityFileType::PointEnt ), bsp_path.with_extension( EntityFileType::BrushEnt ) );

            Ok( () )
        }

        None => bail!( 
        match ext
        {
            Some( other_ext ) => format!( "Invalid file type '{other_ext}'. Requires ENT/BSP." ),
            None => "Cannot use folder. Must specify a ENT/BSP file.".into()
        })
    }
}
/// Rewrites a BSP or ENT file with normalised entity text.
pub fn repair(bsporent_path: &Path) -> Result<()>
{
    if !bsporent_path.try_exists()?
    {
        bail!( "BSP repair: '{bsporent_path:?}' does not exist." );
    }
    // As in `auto_ripent` above: `ext` is kept so the two failure cases stay distinguishable.
    let ext = bsporent_path.extension().and_then( |ext| ext.to_str() );

    match EntityFileType::of( bsporent_path )
    {
        Some( EntityFileType::Bsp ) =>
        {
            let bsp = MapBinary::load( bsporent_path )?;
            let ent_txt = ent::normalise_entities( &ExtractTarget::Text.with( &bsp, None )? );
            ImportSource::Text( ent_txt ).with( bsp )?.save()?;
            println!( "Repaired entities → {bsporent_path:?}" );
        }

        Some( EntityFileType::Ent ) | Some( EntityFileType::PointEnt ) | Some( EntityFileType::BrushEnt ) =>
        {
            fs::write( bsporent_path, ent::normalise_entities( &fs::read_to_string( bsporent_path )? ).as_bytes() )?;
            println!( "Repaired entities → {bsporent_path:?}" );
        }

        None => bail!( 
        match ext
        {
            Some( other_ext ) => format!( "Invalid file type '{other_ext}'. Requires ENT/BSP." ),
            None => "Cannot use folder. Must specify a ENT/BSP file.".to_string()
        })
    }

    Ok( () )
}
/// Builds the "nothing found" message, naming the extensions that were searched for.
fn nothing_found(path: &Path, extensions: &[EntityFileType]) -> String
{
    let list = extensions.iter().map( |ext| format!( ".{}", <EntityFileType as AsRef<str>>::as_ref( ext ) ) ).collect::<Vec<_>>().join( ", " );
    let mut msg = format!( "No {list} files were found in '{path:?}'." );
    // Only meaningful for the BSP-only actions: a `.ent` is a valid input to them
    // as a *sibling* of the BSP to act on, never as the target itself.
    if matches!( extensions, [EntityFileType::Bsp] )
    {
        msg.push_str( &format!( "\nIf you entered an '.{}' file, you have to use the '.{}' file instead.",
            <EntityFileType as AsRef<str>>::as_ref( &EntityFileType::Ent ), <EntityFileType as AsRef<str>>::as_ref( &EntityFileType::Bsp ) ) );
    }

    msg
}
