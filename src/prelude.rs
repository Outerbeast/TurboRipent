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
//! Crate-wide convenience prelude, imported via `use crate::prelude::*;`.
//!
//! `EntityFileType::VARIANTS` and `Menu::VARIANTS` are read in `exec`, `editor`, `script` and
//! `cli`, all of which import this prelude, so `VariantArray` has to be in scope there - importing
//! it only where the enum is declared makes it visible inside `bsp::ent` alone. `utils` does not
//! import the prelude and names `strum::VariantArray` directly.
pub use strum::VariantArray;

// Items re-exported at the crate root keep a single source of truth; the rest are reached via
// their defining modules.
pub use crate::
{
    APPNAME,
    MapBinary,
    EntityFileType,
    EntityDictionary,
    ExtractTarget,
    ImportSource,
    Menu,
    bsp::LumpType,
    utils::HasExtension
};
