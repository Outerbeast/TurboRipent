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
    fmt::Display,
    fs,
    ops::ControlFlow,
    path::PathBuf,
    str::FromStr
};

use anyhow::
{
    Result,
    bail
};

use crossterm::style::Stylize;

use dialoguer::
{
    Confirm,
    Input,
    Select,
    console::Term,
    theme::ColorfulTheme
};

use strum_macros::
{
    EnumMessage,
    EnumString,
    VariantArray
};

use strum::
{
    AsRefStr,
    EnumMessage as _,
};

use crate::
{
    exec,
    editor,
    prelude::*,
    script,
    utils
};
/// Actions available from the command line and the interactive menu.
#[derive( Copy, AsRefStr, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, EnumMessage, EnumString, VariantArray )]
pub enum Menu
{
    #[strum( to_string = "-close", message = "Exit TurboRipent" )] Close,

    #[strum(
        to_string = "-help",
        serialize = "--help",
        serialize = "-usage",
        serialize = "--usage",
        serialize = "-h",
        serialize = "-?",
        message = "Usage Information"
    )]
    Help,

    #[strum(
        to_string = "-extract",
        serialize = "--extract",
        serialize = "-export",
        serialize = "--export",
        serialize = "-e",
        message = "Extract an entity list (.ent file) from a BSP file"
    )]
    Extract,

    #[strum(
        to_string = "-import",
        serialize = "--import",
        serialize = "-i",
        message = "Import an entity list (.ent file) into BSP file"
    )]
    Import,

    #[strum(
        to_string = "-splitextract",
        serialize = "--splitextract",
        serialize = "-split-extract",
        serialize = "--split-extract",
        serialize = "-splitexport",
        serialize = "--splitexport",
        serialize = "-se",
        message = "Extract split .entp (point entities) + .entm (brush entities) from a BSP"
    )]
    SplitExtract,

    #[strum(
        to_string = "-splitimport",
        serialize = "--splitimport",
        serialize = "-split-import",
        serialize = "--split-import",
        serialize = "-si",
        message = "Import split .entp (point entities) + .entm (brush entities) into BSP (both files required)"
    )]
    SplitImport,

    #[strum(
        to_string = "-repair",
        serialize = "--repair",
        serialize = "-parse",
        serialize = "--parse",
        serialize = "-r",
        message = "Repair entities in a BSP file (re-parse and re-serialise)"
    )]
    Repair,

    #[strum(
        to_string = "-stats",
        serialize = "--stats",
        serialize = "-info",
        serialize = "--info",
        message = "Show BSP information",
        detailed_message = "Display BSP information such as number of point entities, brush entities, etc."
    )]
    Stats,

    #[strum(
        to_string = "-edit",
        serialize = "--edit",
        serialize = "-editor",
        serialize = "--editor",
        serialize = "-gui",
        serialize = "--gui",
        serialize = "-ed",
        message = "Launch Entity Editor",
        detailed_message = "Opens an interactive entity editor for a BSP or ENT file. You can view, edit, and manipulate entities directly within the editor. This is useful for fine-tuning your map."
    )]
    Edit,

    #[strum(
        to_string = "-script",
        serialize = "--script",
        message = "Execute script",
        detailed_message = "Runs a script file '.rhai'; target from the script name ('level.ent.rhai' -> 'level.ent') or the 'use_map'/'use_maps' directives"
    )]
    Script,

    #[strum(
        to_string = "-scriptdocs",
        serialize = "--scriptdocs",
        serialize = "-script-docs",
        serialize = "--script-docs",
        message = "Show script API documentation",
        detailed_message = "Lists every global function and entity method available to .rhai scripts."
    )]
    Docs
}

impl Menu
{
    /// Returns the single action named by the flags, or `None` when there are none.
    pub fn from_flags(flags: &[Self], paths: &[PathBuf]) -> Result<Option<Self>>
    {
        let mut actions = flags.to_vec();
        actions.sort_unstable();
        actions.dedup();
        // Close/Help/ScriptDocs name no work, and the editor prompts for its own file, so none of
        // them need a path.
        if actions.len() > 1
        || ( actions.first().is_some_and( |bl| !matches!( bl, Self::Close | Self::Help | Self::Docs | Self::Edit ) ) && paths.is_empty() )
        {
            bail!( "Usage: {APPNAME} <action> <path|folder> - exactly one action, and at least one path (except -edit)." );
        }

        Ok( actions.first().copied() )
    }
    /// Builds the help text for every action, or only for those in `only`.
    pub fn help_for(only: Option<&[Self]>) -> String
    {
        if let Some( opt ) = only && opt.len() == 1
        {
            return opt[0].to_string();
        }

        let mut help = format!(
            "\n{}\nThis tool allows you to extract and import BSP entity data.\nOptions:-\n",
            "❓-Help-❓".cyan()
        );

        for action in only.unwrap_or( Self::VARIANTS )
        {   // Close and Help are not offered as work, so the full listing hides them.
            // An explicit request (`-help close`) still gets its line.
            if only.is_none() && matches!( action, Self::Close | Self::Help )
            {
                continue;
            }
            // `as_ref()` would return the stringified Menu variant
            help.push_str( action.to_string().as_str() );
        }

        if only.is_none()
        {
            help.push_str( "\nUse '-help <option>' for details on one option." );
        }

        help.push_str( &format!( "\nThank you for using {APPNAME}!" ) );

        help
    }
    /// Shows the interactive menu and returns the text to display next.
    pub fn show() -> ControlFlow<(), String>
    {
        let action = Self::VARIANTS
        [
            Select::with_theme( &ColorfulTheme::default() )
                .with_prompt( "\nSelect an option\n↑↓ + Space/Enter" )
                .items( Self::VARIANTS
                    .iter()
                    .filter( |option| **option != Self::Docs ) // Script docs is CLI only
                    .map( |option| format!( "{option:?}" ) ) )
                .default( Self::Extract as usize )
                .interact()
            .unwrap_or_else( |e| { eprintln!( "❌ {}", format!( "dialoguer: interact failed: {e}" ).red() ); Self::Close as usize } )
        ];

        match action
        {
            Self::Close =>
            {
                let _ = Term::stdout().clear_screen();
                return ControlFlow::Break( () );
            }

            Self::Help => return ControlFlow::Continue( Self::help_for( None ) ),
            Self::Docs => return ControlFlow::Continue( script::docs() ),
            Self::Edit =>
            // editor asks user for chosen BSP/ENT itself, so empty path is fine from the menu
            return match editor::launch( "" )
            {
                Ok( () ) => ControlFlow::Continue( "Editor closed.".into() ),
                Err( e ) => ControlFlow::Continue( format!( "❌ {action:?} failed: {e}" ).red().to_string() )
            },
        

            _ => { }
        }

        let chosen_file =
        get_prompt_input(
            &format!( "Drag a BSP/ENT file or folder you want to {action:?} (leave blank to use the folder you launched from, enter 'x' to cancel)\n" ) );
        if chosen_file == "x"
        {
            return ControlFlow::Continue( "".into() );
        }
        // A `.ent`/`.entp`/`.entm` names the same map as its sibling `.bsp`, and the actions that
        // work on the BSP's entity lump act on that sibling. Repair is excluded because `repair`
        // dispatches on the extension and takes the entity file itself - swapping would make a TUI
        // Repair on `level.ent` quietly repair `level.bsp`. Script never reaches this: it returned
        // above, because its target comes from its own `use_map`/`use_maps` or the companion
        // convention, and swapping first would override the script's intent.
        let chosen_path = PathBuf::from( &chosen_file );
        let chosen_bsp =
        if EntityFileType::of( &chosen_path ).is_some_and( |kind| kind.is_entity_file() )
        && action != Self::Repair
        {
            let sibling = chosen_path.with_extension( EntityFileType::Bsp );
            if action == Self::Stats
            {
                println!( "📊 '{chosen_file}' carries no stats of its own - reporting on its sibling '{sibling:?}'." );
            }

            sibling
        }
        else
        {
            chosen_path
        };

        let mut processed_bsps = vec![];

        match action
        {
            Self::Extract | Self::Import | Self::SplitExtract | Self::SplitImport | Self::Repair =>
            {
                match exec::batch_ripent( &chosen_bsp, &action )
                {
                    Ok( outcome ) =>
                    {
                        // The successes come back as paths rather than as a count because the
                        // import-cleanup tail below deletes them, not just tallies them.
                        processed_bsps = outcome.succeeded.to_vec();
                        outcome.report( "BSP",
                            Some( "If importing, check that the .ent (or .entp/.entm) file exists for the BSP." ), false )
                    }

                    Err( e ) => return ControlFlow::Continue( format!( "❌ {action:?} failed: {e}" ).red().to_string() )
                }
            }

            Self::Stats =>
            {
                match exec::batch_stats( &chosen_bsp )
                {
                    Ok( outcome ) =>
                    {
                        let save_logs = confirm( "Save stats to file (.log)?" );
                        let mut buf = format!( "\n{}\n", "================= TurboRipent - Entity Report =================".cyan() );

                        for ( path, report ) in &outcome.succeeded
                        {
                            buf.push_str( &format!( "📊 {:?}:\n{report}\n{}\n", path.file_stem().unwrap_or_default(), "_".repeat( 100 ) ) );

                            if save_logs && let Err( e ) = fs::write( path.with_extension( "log" ), report )
                            {
                                buf.push_str( &format!( "❌ Failed to save stats for {path:?}: {e}" ).red().to_string() );
                            }
                        }

                        return ControlFlow::Continue( buf );
                    }

                    Err( e ) => return ControlFlow::Continue( format!( "❌ {action:?} failed: {e}" ).red().to_string() )
                }
            }

            Self::Script =>
            {
                let script = get_prompt_input( "\nDrag or enter a script file ('.rhai') (enter 'x' to cancel)\n" );
                
                if script.is_empty() || script == "x"
                {
                    return ControlFlow::Continue( "Script: no script file given.".into() );
                }

                match exec::batch_script( &PathBuf::from( script ), &[PathBuf::from( chosen_file )] )
                {
                    Ok( outcome ) => outcome.report( "target", None, false ),
                    Err( e ) => return ControlFlow::Continue( format!( "❌ {action:?} failed: {e}" ).red().to_string() )
                }
            }
            // These were handled earlier.
            Self::Close | Self::Help | Self::Edit | Self::Docs => unreachable!()
        };

        if matches!( action, Self::Import | Self::SplitImport ) 
        && !processed_bsps.is_empty()
        && confirm( "❓ Delete remaining entity files?" )
        {
            match action
            {
                Self::Import => utils::remove_files( &processed_bsps, Some( &[EntityFileType::Ent] ) ),
                Self::SplitImport => utils::remove_files( &processed_bsps, Some( &[EntityFileType::BrushEnt, EntityFileType::PointEnt] ) ),
                _ => unreachable!()
            }
        }

        ControlFlow::Continue( format!( "{action:?} done." ) )
    }
    /// Runs the given arguments. `None` means there were none, so the caller should show the
    /// menu; `Some` reports whether anything failed.
    pub fn check_args(flags: &[Self], paths: &[PathBuf]) -> Result<Option<bool>>
    {
        // Help answers wherever it appears, so it is checked before the one-action rule
        // and before a path is required.
        if flags.contains( &Self::Help )
        {
            let mut topics = Vec::with_capacity( paths.len() );
            let mut unknown = false;

            for p in paths
            {
                let name = p.to_string_lossy();
                let flag = format!( "-{}", name.trim_start_matches( '-' ).to_ascii_lowercase() );

                match Self::from_str( &flag ).ok()
                {
                    Some( topic ) => topics.push( topic ),
                    None =>
                    {
                        eprintln!( "⚠️ No option named {p:?}." );
                        unknown = true;
                    }
                }
            }
            // No topics means the full listing; an unknown name also falls back to it,
            // after the warning above has told the user which name was not recognised.
            println!( "{}", Self::help_for( ( !paths.is_empty() && !unknown ).then_some( topics ).as_deref() ) );

            return Ok( Some( false ) );
        }

        let Some( action ) = Self::from_flags( flags, paths )?
        else
        {   // No action and no paths is the interactive menu, which the caller owns.
            if paths.is_empty()
            {
                return Ok( None );
            }

            return Ok( Some( Self::auto_batch( paths ) ) );
        };

        let mut had_failures = false;

        match action
        {
            Self::Close => println!( "\nThank you for using {APPNAME}!" ),
            Self::Edit =>
            {   // A missing path is not an error: `editor::launch` prompts for one, the same way
                // the interactive menu's Editor option does.
                editor::launch( paths.first().cloned().unwrap_or_default() )?;
            }

            Self::Repair | Self::Extract | Self::Import | Self::SplitExtract | Self::SplitImport =>
            {
                for p in paths
                {
                    if let Err( e ) = utils::check_path( p )
                    {
                        eprintln!( "❌ {}", e.red() );
                        had_failures = true;

                        continue;
                    }
                    // Through `batch_ripent`, not `exec::repair` straight. The batch layer is
                    // what expands a folder or a pattern and what picks the extension set per
                    // action, so a folder of `.ent` files behaves the same here as it does in
                    // the TUI.
                    match exec::batch_ripent( p, &action )
                    {
                        Ok( outcome ) => had_failures |= outcome.report( "BSP", None, false ),
                        Err( e ) =>
                        {
                            eprintln!( "❌ {}", format!( "{action:?} failed for {p:?}: {e}" ).red() );
                            had_failures = true;
                        }
                    }
                }
            }

            Self::Stats =>
            {
                for p in paths
                {
                    if let Err( e ) = utils::check_path( p )
                    {
                        eprintln!( "❌ {}", e.red() );
                        had_failures = true;

                        continue;
                    }

                    match exec::batch_stats( p )
                    {
                        Ok( outcome ) =>
                        {
                            for ( report_path, report_txt ) in &outcome.succeeded
                            {
                                println!( "{report_path:?}:\n{report_txt}\n" );
                            }
                            // The successes were the reports themselves, printed just above,
                            // so there is no processed count left to give - only failures are
                            // news.
                            had_failures |= outcome.report( "BSP", None, true );
                        }

                        Err( e ) =>
                        {
                            eprintln!( "❌ {}", format!( "Stats failed for {p:?}: {e}" ).red() );
                            had_failures = true;
                        }
                    }
                }
            }

            Self::Script =>
            {   // Every path is a script, not a target: `-script` resolves its own targets
                // from the script name or its `use_map`/`use_maps` directives, so there is
                // nothing here to expand.
                for p in paths
                {
                    match exec::batch_script( p, &[] )
                    {
                        Ok( outcome ) => had_failures |= outcome.report( "target", None, false ),
                        Err( e ) =>
                        {
                            eprintln!( "❌ {}", format!( "Script failed for {p:?}: {e}" ).red() );
                            had_failures = true;
                        }
                    }
                }
            }
            Self::Docs => println!( "{}", script::docs() ),
            // Answered above, before the one-action rule.
            Self::Help => unreachable!()
        }

        Ok( Some( had_failures ) )
    }
    /// Handles `TR <path|folder|pattern>` with no action flag: extracts a BSP or imports an ENT.
    fn auto_batch(paths: &[PathBuf]) -> bool
    {
        let mut had_failures = false;

        for p in paths
        {
            if let Err( e ) = utils::check_path( p )
            {
                eprintln!( "❌ {}", e.red() );
                had_failures = true;

                continue;
            }
            // A folder, a glob or a blank argument stands for a set of files rather than
            // one, and `auto_ripent` only ever sees the individual ones - it dispatches on
            // an extension and rejects a directory outright, so `TR maps` could never
            // report on a folder.
            let mut inputs = 
            match utils::expand_targets( std::slice::from_ref( p ) )
            {
                Ok( inputs ) => inputs.into_vec(),
                Err( e ) =>
                {
                    eprintln!( "❌ {}", format!( "Error processing {p:?}: {e}" ).red() );
                    had_failures = true;

                    continue;
                }
            };

            if inputs.is_empty()
            {
                // Nothing was there to begin with: that *is* a failure, the user
                // pointed at something with no entity files in it.
                eprintln!( "❌ {}", format!( "No BSP or ENT files were found in '{p:?}'." ).red() );
                had_failures = true;

                continue;
            }

            if inputs.len() != 1 || inputs[0] != *p
            {   // Expanded from a folder or a pattern, so completed round trips are
                // dropped: `auto_ripent` refuses an extracted BSP, and reporting every
                // refusal would make a second run over a folder look like a failure.
                let found = inputs.len();
                inputs = utils::pending_in_folder( &inputs ).into_vec();

                if inputs.is_empty()
                {
                    // Everything found was already extracted, which is the expected
                    // state of a folder on its second run - not a failure.
                    println!( "ℹ️ Nothing to do in '{p:?}' - all {found} map(s) are already extracted." );
                    continue;
                }
            }

            for input in &inputs
            {
                if let Err( e ) = exec::auto_ripent( input )
                {
                    eprintln!( "❌ {}", format!( "Error processing {input:?}: {e}" ).red() );
                    had_failures = true;

                    continue;
                }
            }
        }

        had_failures
    }
}

impl Display for Menu
{   /// Renders this action as one line of help.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        let name_width = Self::VARIANTS
            .iter()
            .map( |action| format!( "{action:?}" ).chars().count() )
            .max()
        .unwrap_or_default();
    
        let flags_width = Self::VARIANTS
            .iter()
            .map( |action| action.get_serializations().to_vec().join( ", " ).chars().count() )
            .max()
        .unwrap_or_default();

        let flags = self.get_serializations().to_vec().join( ", " );
        let desc = self.get_message().unwrap_or_default().replace( "\"", "" );
        let detailed = self.get_detailed_message().unwrap_or_default();

        writeln!( f, "{:<name_width$} | {:<flags_width$} | {desc}. {detailed}", format!( "{self:?}" ), flags )
    }
}
/// Prompts for a line of input and returns it with surrounding quotes removed.
pub fn get_prompt_input(prompt: &str) -> String
{   
    if prompt.is_empty()
    {
        eprintln!( "Prompt is empty." );
        return String::default();
    }
    // IO error but specifically when Input fails because terminal drops the ball for whatever reason
    // Absorb error and return empty string if it happens
    let input: String = Input::with_theme( &ColorfulTheme::default() )
        .with_prompt( prompt )
        .allow_empty( true )
        .interact()
    .unwrap_or_default();
    // Strip surrounding matching quotes (double or single)
    let stripped =
    if let input = input.trim()
    && input.len() > 1
    && ( ( input.starts_with( '"' ) && input.ends_with( '"' ) ) || ( input.starts_with( '\'' ) && input.ends_with( '\'' ) ) )
    {
        &input[1..input.len() - 1]
    }
    else
    {
        &input
    };

    cfg_select!
    {
        windows => stripped.into(),
        target_os = "linux" =>
        {
            let mut result = String::with_capacity( stripped.len() );
            let mut chars = stripped.chars();

            while let Some( c ) = chars.next()
            {
                if c == '\\'
                {
                    result.push( chars.next().unwrap_or( c ) );
                }
                else
                {
                    result.push( c );
                }
            }

            result
        }
    }
}
/// Asks a yes/no question. Returns false on cancel.
pub fn confirm(prompt: &str) -> bool
{
    Confirm::with_theme( &ColorfulTheme::default() )
        .with_prompt(
            if prompt.is_empty()
            {
                "Confirm?"
            }
            else
            {
                prompt
            })
        .default( false )
        .report( true )
        .interact_opt()
        .ok()
        .flatten()
    .unwrap_or( false )
}
