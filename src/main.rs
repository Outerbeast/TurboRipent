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
    env,
    io::
    {
        self,
        Write,
        stdout
    },
    ops::ControlFlow, process::ExitCode
};

use anyhow::Result;

use crossterm::
{
    style::Stylize,
    terminal
};

use dialoguer::console::Term;
use turboripent::
{
    prelude::*,
    utils
};

fn run() -> Result<ExitCode>
{
    crossterm::execute!( io::stdout(), terminal::SetTitle( APPNAME ) )?;
    println!( "{}\nExtract and Import BSP entity data", APPNAME.on_green().bold().underline_white() );
    // `get_args` offers every token to `Menu::from_str`: one that parses is an action, anything
    // else is a path. Everything from here on - help, validation, dispatch and the flagless
    // batch - belongs to `Menu::check_args`.
    let ( flags, paths ) = utils::get_args::<Menu, _>( env::args_os().skip( 1 ) );

    let Some( had_failures ) = Menu::check_args( &flags, &paths )?
    else
    {   // No arguments at all: the interactive menu is the only thing left to run.
        while let ControlFlow::Continue( msg ) = Menu::show()
        {
            crossterm::execute!( io::stdout(), terminal::SetTitle( APPNAME ) )?;
            println!( "{msg}\nPress any key to return..." );
            let terminal = Term::stdout();
            terminal.read_key()?;
            terminal.clear_screen()?;
        }

        return Ok( ExitCode::SUCCESS );
    };

    Ok( if had_failures
    {
        ExitCode::FAILURE
    }
    else
    {
        ExitCode::SUCCESS
    })
}

fn main() -> ExitCode
{
    match run()
    {
        Ok( code ) => code,
        Err( e ) =>
        {
            Write::flush( &mut stdout() ).ok();
            eprintln!( "Application error: {e}." );
            
            ExitCode::FAILURE
        }
    }
}
