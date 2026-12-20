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
pub mod ent;
pub mod stats;

use std::
{
    fs,
    io::
    {
        self,
        Write
    },
    ops::Range,
    path::
    {
        Path,
        PathBuf
    }
};

use anyhow::
{
    Result,
    anyhow,
    bail
};
// The header and the two lumps this build uses (entities, models) are identical
// across BSP29, BSP30, BSP2 and 2PSB; those formats only differ in lump contents
// this tool never reads.
const LUMP_TABLE_OFFSET: usize = 4;
const LUMP_COUNT: usize = 15;
const LUMP_ENTRY_SIZE: usize = 8;
const HEADER_SIZE: usize = LUMP_TABLE_OFFSET + LUMP_COUNT * LUMP_ENTRY_SIZE;
const MODEL_RECORD_SIZE: usize = 64;
/// A lump this build reads or writes. Entities are lump 0 and models are lump 14 in every
/// supported format.
#[derive( Clone, Copy, Debug, PartialEq, Eq )]
pub enum LumpType { Entities = 0, Models = 14 }

impl LumpType
{
    const fn slot(self) -> usize { self as usize }
}
/// An entry in the lump table: a file offset and a byte length.
#[derive( Clone, Copy, Debug )]
struct Lump
{
    offset: usize,
    length: usize
}

impl TryFrom<Lump> for Range<usize>
{
    type Error = anyhow::Error;

    fn try_from(lump: Lump) -> Result<Self>
    {
        let end = lump.offset
            .checked_add( lump.length )
            .ok_or_else( || anyhow!(
                "Lump range overflows usize: offset {} + length {}",
                lump.offset, lump.length
            ) )?;

        Ok( lump.offset..end )
    }
}
/// A loaded BSP file: its lump table, raw bytes and source path.
pub struct MapBinary
{
    version: &'static str,
    lumps: [Lump; LUMP_COUNT],
    content: Vec<u8>,
    path: PathBuf
}

impl MapBinary
{
    /// Returns the BSP format from the first four bytes, or an error if it is not supported.
    fn get_format(content: &[u8]) -> Result<&'static str>
    {
        let Some( head ) = content.get( ..4 )
        else
        {
            bail!( "File size doesn't match expected BSP header ({HEADER_SIZE} bytes)." );
        };

        match head
        {
            b"BSP2" => Ok( "BSP2" ),
            b"2PSB" => Ok( "2PSB" ),
            _ => match i32::from_le_bytes( head.try_into()? )
            {
                29 => Ok( "BSP29" ),
                30 => Ok( "BSP30" ),
                other => bail!(
                    "Unrecognised BSP magic/version ({other}). This build handles Quake BSP29, GoldSrc BSP30, BSP2 and 2PSB." )
            }
        }
    }

    pub fn load(path: &Path) -> Result<Self>
    {
        let content = fs::read( path )?;
        let version = Self::get_format( &content )?;

        if content.len() < HEADER_SIZE
        {
            bail!( "File size doesn't match expected {version} header ({HEADER_SIZE} bytes)." );
        }

        let mut lumps = [Lump { offset: 0, length: 0 }; LUMP_COUNT];

        for (i, lump) in lumps.iter_mut().enumerate()
        {
            let at = LUMP_TABLE_OFFSET + i * LUMP_ENTRY_SIZE;
            let offset = u32::from_le_bytes( content[at..at + 4].try_into()? ) as usize;
            let length = u32::from_le_bytes( content[at + 4..at + 8].try_into()? ) as usize;
            // A non-empty lump that starts inside the header would let a rewrite
            // copy header bytes around as if they were lump data.
            if length != 0 && offset < HEADER_SIZE
            {
                bail!( "Lump {i} overlaps the BSP header." );
            }

            if offset.checked_add( length ).is_none_or( |end| end > content.len() )
            {
                bail!(
                    "Lump {i} is out of bounds: it extends past the end of the file ({} bytes).",
                    content.len() );
            }

            *lump = Lump { offset, length };
        }

        Ok( Self { version, lumps, content, path: path.to_path_buf() } )
    }
    /// Returns the bytes of the given lump.
    pub fn lump(&self, kind: LumpType) -> Result<&[u8]>
    {
        let lump = self.lumps[kind.slot()];
        let range = Range::try_from( lump )?;

        self.content.get( range )
            .ok_or_else( || anyhow!( "Lump {kind:?} is out of bounds." ) )
    }
    /// Replaces one lump's data. If it fits the existing slot it is written in place and
    /// NUL-padded; otherwise it is appended at the end of the file. Space is never
    /// reclaimed, so the file only grows.
    pub fn replace_lump(&mut self, kind: LumpType, new_data: &[u8]) -> Result<()>
    {
        let slot = kind.slot();
        let Lump { offset, length } = self.lumps[slot];

        if length != 0 && new_data.len() <= length
        {
            let end = offset + new_data.len();
            self.content[offset..end].copy_from_slice( new_data );
            self.content[end..offset + length].fill( 0 );

            return Ok( () );
        }

        let new_offset = self.content.len();
        let new_length = new_data.len();
        let offset_field = u32::try_from( new_offset )
            .map_err( |e| anyhow!( "BSP file is too large for a 32-bit lump offset: {e}" ) )?;
        let length_field = u32::try_from( new_length )
            .map_err( |e| anyhow!( "Lump data is too large for a 32-bit lump length: {e}" ) )?;

        self.content.extend_from_slice( new_data );

        let at = LUMP_TABLE_OFFSET + slot * LUMP_ENTRY_SIZE;
        self.content[at..at + 4].copy_from_slice( &offset_field.to_le_bytes() );
        self.content[at + 4..at + 8].copy_from_slice( &length_field.to_le_bytes() );
        self.lumps[slot] = Lump { offset: new_offset, length: new_length };

        Ok( () )
    }

    pub fn save(&self) -> io::Result<()>
    {
        // A per-process temp name keeps two instances saving the same map from
        // renaming each other's half-written file.
        let mut tmp = self.path.clone().into_os_string();
        tmp.push( format!( ".{}.tmp", std::process::id() ) );
        let tmp = PathBuf::from( tmp );
        // Flush the replacement before the rename: otherwise a crash can leave the
        // map's name pointing at data that never reached the disk.
        let write = (||
        {
            let mut file = fs::File::create( &tmp )?;
            file.write_all( &self.content )?;
            file.sync_all()?;
            drop( file );

            fs::rename( &tmp, &self.path )
        })();

        if let Err( e ) = write
        {
            let _ = fs::remove_file( &tmp );
            return Err( e );
        }
        // The rename is a change to the parent directory; without flushing it the
        // old name can come back after a crash. Directory fsync isn't available on
        // Windows, where the rename is journalled anyway.
        #[cfg( unix )]
        if let Some( dir ) = self.path.parent() && let Ok( dir ) = fs::File::open( dir )
        {
            let _ = dir.sync_all();
        }

        Ok( () )
    }
    /// The format name, e.g. `BSP30`.
    pub fn version(&self) -> &'static str { self.version }
    /// Size in bytes of one model record in the models lump.
    pub fn model_record_size(&self) -> usize { MODEL_RECORD_SIZE }
}

