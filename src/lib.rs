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
pub const APPNAME: &str = "TurboRipent";

pub mod bsp;
pub mod exec;
pub mod utils;
pub mod script;
pub mod prelude;
mod cli;
mod editor;

pub use bsp::
{
    MapBinary,
    ent::
    {
        EntityFileType,
        EntityDictionary,
        ExtractTarget,
        ImportSource
    }
};

pub use cli::Menu;
pub use utils::
{
    get_args,
    collect_files
};

pub use exec::batch_script;
