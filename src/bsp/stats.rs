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
    fmt::
    {
        Display,
        Formatter,
        Result
    },
    path::PathBuf
};

use crate::
{
    bsp::ent::entity_text, 
    prelude::*
};

pub struct EntityReport
{
    pub path: PathBuf,
    pub bspver: &'static str,
    pub total_entities: usize,
    pub point_entities: usize,
    pub brush_entities: usize,
    pub total_brush_models: usize,
    pub unused_model_indices: Box<[usize]>
}

impl From<&MapBinary> for EntityReport
{
    fn from(bsp: &MapBinary) -> Self
    {
        let ent_data = bsp.lump( LumpType::Entities )
            .expect( "Every supported format carries an entity lump" );
        let model_count = bsp
            .lump( LumpType::Models )
            .expect( "Every supported format carries a model lump" )
            .len() / bsp.model_record_size();
        
        let all_ents = String::from_utf8_lossy( entity_text( ent_data ) );
        let entities = EntityDictionary::from_ent_txt( &all_ents );
        let mut point = 0;
        let mut brush = 0;
        let mut referenced = vec![false; model_count].into_boxed_slice();

        if let Some( worldspawn ) = referenced.first_mut()
        {   // Worldspawn HAS to exist, but a short or empty Models lump gives model_count 0
            *worldspawn = true;
        }
        
        for ent in &entities
        {
            if let Some( idx ) = ent.get_model_index()
            {
                brush += 1;

                if idx < model_count
                {
                    referenced[idx] = true;
                }
            }
            else
            {
                point += 1;
            }
        }

        Self
        {
            path: bsp.path.clone(),
            bspver: bsp.version(),
            total_entities: entities.len(),
            point_entities: point,
            brush_entities: brush,
            total_brush_models: model_count,
            unused_model_indices: ( 1..model_count ).filter( |&i| !referenced[i] ).collect()
        }
    }
}
// Formats the report as a big fat string 
impl Display for EntityReport
{
    fn fmt(&self, f: &mut Formatter<'_>) -> Result
    {
        writeln!( f, "  File: {:?}", self.path )?;
        writeln!( f, "  BSP Version: {}", self.bspver )?;
        writeln!( f )?;
        writeln!( f, "  Point entities:         {:>5}", self.point_entities )?;
        writeln!( f, "  Brush entities:         {:>5}", self.brush_entities )?;
        writeln!( f, "  Total entities:         {:>5}", self.total_entities )?;
        writeln!( f, "  Brush models in lump:   {:>5}", self.total_brush_models )?;
        writeln!( f )?;

        if self.unused_model_indices.is_empty()
        {
            writeln!( f, "  [Unused brush models]  0" )?;
            writeln!( f, "    (none)" )?;
        }
        else
        {
            writeln!( f, "  [Unused brush models]  {}", self.unused_model_indices.len() )?;
            for idx in &self.unused_model_indices
            {
                writeln!( f, "    model *{} exists but no entity references it", idx )?;
            }
        }

        writeln!( f )
    }
}
