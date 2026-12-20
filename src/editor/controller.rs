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
    path::
    {
        Path,
        PathBuf
    }
};

use indexmap::map::Entry;

use cursive::
{
    Cursive,
    event::
    {
        Event,
        Key
    },
    view::scroll::Scroller,
    views::
    {
        Checkbox,
        Dialog,
        EditView,
        LinearLayout,
        NamedView,
        ScrollView,
        SelectView
    }
};

use crate::prelude::*;
use super::view::
{
    self,
    ENTITY_LIST,
    ENTITY_LIST_SCROLL,
    FLAG_TABLE,
    FILTER,
    PROPERTY_TABLE
};
/// Binds view events to controller callbacks
pub fn with_controller<F>(siv: &mut Cursive, cb: F)
where F: FnOnce(&mut EditorController, &mut Cursive)
{   // The controller is taken out while the callback runs, so re-entrant callbacks cannot double-borrow it
    let Some( mut controller ) = siv.take_user_data::<_>()
    else
    {
        return
    };

    cb( &mut controller, siv );
    siv.set_user_data( controller );
}
/// A snapshot of the editor's state for undo and redo.
#[derive( Clone )]
struct UndoState
{
    entities: Box<[EntityDictionary]>,
    selected_entity: Option<usize>
}
/// The editor's state.
#[derive( Default )]
pub struct EditorController
{
    entities: Vec<EntityDictionary>,
    saved: Box<[EntityDictionary]>,
    filtered_idxs: Vec<usize>,
    selected_entity: Option<usize>,
    rows: Vec<(String, String)>,
    shown_classname: String,
    updating_views: bool,
    undo_stack: Vec<UndoState>,
    redo_stack: Vec<UndoState>,
    file_path: PathBuf,
    clipboard: Option<arboard::Clipboard>
}

impl EditorController
{
    pub fn new(file_path: &Path, entities: &[EntityDictionary]) -> Self
    {
        Self
        {
            saved: entities.into(),
            entities: entities.to_vec(),
            file_path: file_path.to_path_buf(),
            ..Default::default()
        }
    }
    /// Attaches the controller to the UI and fills the entity list.
    pub fn register(self, siv: &mut Cursive)
    {
        siv.set_user_data( self );
        siv.add_global_callback( Event::Key( Key::Esc ), |siv| with_controller( siv, EditorController::on_close ) );

        siv.call_on_name( ENTITY_LIST, |list: &mut SelectView<_>|
        {
            list.set_on_select( |siv, pos| with_controller( siv, |ctrl, siv| ctrl.on_list_select( siv, *pos ) ) );
        });

        siv.call_on_name( FILTER, |filter: &mut EditView|
        {
            filter.set_on_edit( |siv, _, _| with_controller( siv, EditorController::apply_filter ) );
        });

        with_controller( siv, EditorController::populate_list );
    }

    fn populate_list(&mut self, siv: &mut Cursive)
    {
        self.rebuild_list( siv, "" );
    }

    fn apply_filter(&mut self, siv: &mut Cursive)
    {
        if self.updating_views
        {
            return;
        }

        if self.has_pending_row_edits()
        {
            self.push_undo();
            self.commit_rows();
        }

        let filter = siv
            .call_on_name( FILTER, |input: &mut EditView| input.get_content().to_string() )
        .unwrap_or_default();

        self.rebuild_list( siv, &filter );
    }

    fn rebuild_list(&mut self, siv: &mut Cursive, filter: &str)
    {
        self.filtered_idxs = self.compute_filtered_idxs( filter );
        self.updating_views = true;

        siv.call_on_name( ENTITY_LIST, |list: &mut SelectView<_>|
        {
            list.clear();

            for (pos, &idx) in self.filtered_idxs.iter().enumerate()
            {
                list.add_item( self.entities[idx].get_classname().to_string(), pos );
            }

            if !self.filtered_idxs.is_empty()
            {
                list.set_selection( 0 );
            }
        });

        self.updating_views = false;
        view::set_entity_count( siv, self.filtered_idxs.len(), self.entities.len(), !filter.trim().is_empty() );

        match self.filtered_idxs.first().copied()
        {
            Some( idx ) if self.selected_entity != Some( idx ) => self.select_entity( siv, idx ),
            Some( _ ) => { }
            None =>
            {
                self.selected_entity = None;
                self.rows.clear();
                self.refresh_table( siv );
            }
        }
    }
    /// Returns the indices of entities matching `filter`.
    fn compute_filtered_idxs(&self, filter: &str) -> Vec<usize>
    {
        let filter = filter.trim().to_lowercase();
        let mut hay = String::new();

        self.entities
            .iter()
            .enumerate()
            .filter_map( |(idx, ent)|
            {
                let hit = |text: &str, hay: &mut String|
                {
                    hay.clear();
                    hay.extend( text.chars().flat_map( char::to_lowercase ) );
                    hay.contains( &filter )
                };

                ( filter.is_empty()
                    || hit( ent.get_classname(), &mut hay )
                    || ent.iter().any( |(k, v)| hit( k, &mut hay ) || hit( v, &mut hay ) ) )
                    .then_some( idx )
            })
        .collect()
    }

    fn on_list_select(&mut self, siv: &mut Cursive, pos: usize)
    {
        if self.updating_views
        {
            return;
        }

        let Some( &idx ) = self.filtered_idxs.get( pos )
        else
        {
            return
        };

        if self.selected_entity == Some( idx )
        {
            return;
        }
        // Commit any pending edits before switching entities; entity switches act as one undo step
        if self.has_pending_row_edits()
        {
            self.push_undo();
            self.commit_rows();
        }
        self.select_entity( siv, idx );
    }
    /// Moves the list highlight and the properties table onto the given entity
    fn set_active_entity(&mut self, siv: &mut Cursive, idx: usize)
    {
        let Some( pos ) = self.filtered_idxs.iter().position( |&i| i == idx )
        else
        {
            return
        };

        self.updating_views = true;
        siv.call_on_name( ENTITY_LIST, |list: &mut SelectView<usize>| list.set_selection( pos ) );
        self.updating_views = false;
        let _ = siv.call_on_name( ENTITY_LIST_SCROLL, |scroll: &mut ScrollView<NamedView<SelectView<usize>>>| scroll.get_scroller_mut().scroll_to_y( pos ) );
        self.select_entity( siv, idx );
    }

    fn select_entity(&mut self, siv: &mut Cursive, idx: usize)
    {
        self.selected_entity = Some( idx );
        self.load_rows();
        self.refresh_table( siv );
    }

    fn load_rows(&mut self)
    {
        self.rows = self
            .selected_entity
            .and_then( |idx| self.entities.get( idx ) )
            .map( |entity| entity.to_kv_pairs() )
        .unwrap_or_default();

        self.shown_classname = self
            .rows
            .iter()
            .find( |row| row.0.trim() == "classname" )
            .map( |row| row.1.clone() )
            .filter( |value| !value.trim().is_empty() )
        .unwrap_or_else( || "<no classname>".to_string() );
    }
    /// Whether the property rows differ from the currently selected entity's stored pairs.
    fn has_pending_row_edits(&self) -> bool
    {
        let Some( ent ) = self.selected_entity.and_then( |idx| self.entities.get( idx ) )
        else
        {
            return false;
        };

        self.rows.len() != ent.len()
            || ent.iter().any( |(k, v)| !self.rows.iter().any( |(rk, rv)| rk == k && rv == v ) )
    }
    /// Writes the property table rows back into the currently selected entity
    fn commit_rows(&mut self)
    {
        let Some( idx ) = self.selected_entity
        else
        {
            return
        };

        if idx < self.entities.len()
        {   // Rebuilds an entity dictionary from the property table rows.
            // Empty keys are dropped, duplicate keys keep their last value.
            let pairs: Vec<_> = self.rows
                .iter()
                .map( |(key, value)| ( key.as_str(), value.as_str() ) )
            .collect();

            self.entities[idx] = EntityDictionary::from( pairs.as_slice() );
        }
    }

    fn refresh_table(&mut self, siv: &mut Cursive)
    {
        self.updating_views = true;
        siv.call_on_name( PROPERTY_TABLE, |table: &mut LinearLayout|
        {
            while table.len() > self.rows.len()
            {
                table.remove_child( table.len() - 1 );
            }

            while table.len() < self.rows.len()
            {
                let index = table.len();
                table.add_child( view::property_row( index, &self.rows[index].0, &self.rows[index].1 ) );
            }
        });

        for (index, row) in self.rows.iter().enumerate()
        {
            siv.call_on_name( &format!( "property_key_{index}" ), |key: &mut EditView|
            {
                if key.get_content().as_str() != row.0.as_str()
                {
                    key.set_content( row.0.as_str() );
                }
            });

            siv.call_on_name( &format!( "property_value_{index}" ), |value: &mut EditView|
            {
                if value.get_content().as_str() != row.1.as_str()
                {
                    value.set_content( row.1.as_str() );
                }
            });
        }

        let entity = self.selected_entity.and_then( |idx| self.entities.get( idx ) );
        let flags = entity.and_then( EntityDictionary::get_spawnflags ).unwrap_or( 0 );

        siv.call_on_name( FLAG_TABLE, |table: &mut LinearLayout|
        {
            if entity.is_none()
            {
                table.clear();
            }
            else if table.is_empty()
            {
                for sf_boxs in view::SPAWNFLAG_BOXES.chunks( 4 )
                {
                    let mut row = LinearLayout::horizontal();

                    for &mask in sf_boxs
                    {
                        row.add_child( view::flag_checkbox( mask ) );
                    }

                    table.add_child( row );
                }
            }
        });

        if entity.is_some()
        {
            for mask in view::SPAWNFLAG_BOXES
            {
                siv.call_on_name( &format!( "flag_{mask}" ), |cb: &mut Checkbox|
                {
                    cb.set_checked( flags & mask != 0 );
                });
            }
        }

        self.updating_views = false;

        let classname = self
            .selected_entity
            .and_then( |idx| self.entities.get( idx ) )
            .map( |entity| entity.get_classname() );

        view::set_properties_title( siv, classname );
    }

    /// Saves, then rebuilds the list. Returns false if the save failed.
    fn save_and_rebuild(&mut self, siv: &mut Cursive) -> bool
    {
        let saved = 
        if let Err( e ) = self.save()
        {
            view::set_status_error( siv, "❌ Failed to save entities" );
            view::popup( siv, "Error", &format!( "❌ Failed to save entities: {e}" ), "OK", |_| { } );
            false
        }
        else
        {
            true
        };

        let filter = Self::current_filter( siv );
        self.rebuild_list( siv, &filter );
        saved
    }

    fn property_changed(&mut self, siv: &mut Cursive, row: usize, is_key: bool, value: String)
    {
        if self.updating_views || row >= self.rows.len()
        {
            return;
        }

        let was_classname_row = self.rows[row].0.trim() == "classname";

        if is_key
        {
            self.rows[row].0 = value;
        }
        else
        {
            self.rows[row].1 = value;
        }

        if was_classname_row || self.rows[row].0.trim() == "classname"
        {   // Keep the entity listbox entry in sync while the classname is edited
            self.sync_entity_list_label( siv );
        }
    }
    /// Updates the selected entity's list label to its classname. An empty classname keeps
    /// the old label.
    fn sync_entity_list_label(&mut self, siv: &mut Cursive)
    {
        let Some( idx ) = self.selected_entity
        else
        {
            return
        };

        let Some( pos ) = self.filtered_idxs.iter().position( |&i| i == idx )
        else
        {
            return
        };

        let candidate = self
            .rows
            .iter()
            .find( |row| row.0.trim() == "classname" )
            .map( |row| row.1.clone() )
        .unwrap_or_default();

        if !candidate.trim().is_empty()
        {
            self.shown_classname = candidate;
        }

        self.updating_views = true;
        siv.call_on_name( ENTITY_LIST, |list: &mut SelectView<usize>|
        {
            // SelectView has no in-place label mutator, so replace the item at its position;
            // the callback returned by remove_item is intentionally dropped.
            list.remove_item( pos );
            list.insert_item( pos, self.shown_classname.clone(), pos );
            // remove_item nudges the focus up (shown row), so restore it to the original row
            list.set_selection( pos );
        });
        self.updating_views = false;
    }

    pub fn delete_property_row(&mut self, siv: &mut Cursive, row: usize)
    {
        if row < self.rows.len()
        {
            let key = self.rows[row].0.trim().to_string();
            self.push_undo();
            self.rows.remove( row );// move commit AFTER removing the row
            self.commit_rows();
            self.refresh_table( siv );

            let message = 
            if key.is_empty()
            {
                "Removed empty property row".to_string()
            }
            else
            {
                format!( "Removed property \"{key}\"" )
            };

            view::set_status( siv, &message );
        }
    }

    fn save(&mut self) -> anyhow::Result<()>
    {
        EntityDictionary::save_entities( &self.entities, &self.file_path )?;
        self.saved = self.entities.as_slice().into();
        
        Ok( () )
    }

    fn current_filter(siv: &mut Cursive) -> String
    {
        siv.call_on_name( FILTER, |input: &mut EditView| input.get_content().to_string() )
            .unwrap_or_default()
    }
    /// The editor's clipboard handle, created on first use. It must stay alive on Linux/X11,
    /// where it owns the selection.
    fn clipboard(&mut self) -> Result<&mut arboard::Clipboard, arboard::Error>
    {
        if self.clipboard.is_none()
        {
            self.clipboard = Some( arboard::Clipboard::new()? );
        }

        Ok( self.clipboard.as_mut().expect( "clipboard initialized above" ) )
    }
    // ============ UNDO / REDO ================
    /// Captures the current state.
    fn snapshot(&self) -> UndoState
    {
        UndoState
        {
            entities: self.entities.as_slice().into(),
            selected_entity: self.selected_entity
        }
    }
    /// Snapshots the current state onto the undo stack and clears the redo stack.
    fn push_undo(&mut self)
    {
        self.undo_stack.push( self.snapshot() );
        self.redo_stack.clear();
    }
    /// Restores the given snapshot and rebuilds every derived view/table.
    fn restore(&mut self, siv: &mut Cursive, state: UndoState)
    {
        self.entities = state.entities.into_vec();
        self.selected_entity = state.selected_entity;
        let filter = Self::current_filter( siv );
        self.filtered_idxs = self.compute_filtered_idxs( &filter );
        self.updating_views = true;

        siv.call_on_name( ENTITY_LIST, |list: &mut SelectView<_>|
        {
            list.clear();

            for (pos, &idx) in self.filtered_idxs.iter().enumerate()
            {
                list.add_item( self.entities[idx].get_classname().to_string(), pos );
            }
        });

        self.updating_views = false;
        view::set_entity_count( siv, self.filtered_idxs.len(), self.entities.len(), !filter.trim().is_empty() );
        // Prefer the restored selection if it is still valid, otherwise fall back to the first visible one
        let effective = self
            .selected_entity
            .filter( |&i| i < self.entities.len() )
            .or( self.filtered_idxs.first().copied() );

        self.selected_entity = effective;

        match effective
        {
            Some( idx ) =>
            {
                if let Some( pos ) = self.filtered_idxs.iter().position( |&i| i == idx )
                {
                    self.updating_views = true;
                    siv.call_on_name( ENTITY_LIST, |list: &mut SelectView<usize>| list.set_selection( pos ) );
                    let _ = siv.call_on_name( ENTITY_LIST_SCROLL, |scroll: &mut ScrollView<NamedView<SelectView<usize>>>| scroll.get_scroller_mut().scroll_to_y( pos ) );
                    self.updating_views = false;
                }

                self.select_entity( siv, idx );
            }

            None =>
            {
                self.rows.clear();
                self.refresh_table( siv );
            }
        }
    }

    pub fn on_undo(&mut self, siv: &mut Cursive)
    {
        self.commit_rows();
        let Some( state ) = self.undo_stack.pop()
        else
        {
            view::set_status_error( siv, "Nothing to undo" );
            return
        };
        self.redo_stack.push( self.snapshot() );
        self.restore( siv, state );
        view::set_status( siv, "↩️ Undid last change" );
    }

    pub fn on_redo(&mut self, siv: &mut Cursive)
    {
        let Some( state ) = self.redo_stack.pop()
        else
        {
            view::set_status_error( siv, "Nothing to redo" );
            return
        };
        self.undo_stack.push( self.snapshot() );
        self.restore( siv, state );
        view::set_status( siv, "↪️ Redid last change" );
    }
    // ============ BUTTON CALLBACKS ================
    pub fn on_create(&mut self, siv: &mut Cursive)
    {
        self.commit_rows();
        self.push_undo();
        self.entities.push( EntityDictionary::from_classname( "new_entity" ) );
        let new_idx = self.entities.len() - 1;
        // Reset the filter so the new entity is visible in the list
        self.updating_views = true;
        siv.call_on_name( FILTER, |input: &mut EditView| input.set_content( "" ) );
        self.updating_views = false;
        let saved = self.save_and_rebuild( siv );
        self.set_active_entity( siv, new_idx );

        if saved
        {
            view::set_status( siv, &format!( "🆕 Created new_entity ({} entities)", self.entities.len() ) );
        }
    }

    pub fn on_clone(&mut self, siv: &mut Cursive)
    {
        self.commit_rows();

        let Some( cloned ) = self.selected_entity.and_then( |idx| self.entities.get( idx ).cloned() )
        else
        {
            view::set_status_error( siv, "No entity selected" );
            return
        };

        let classname = cloned.get_classname().to_string();
        self.push_undo();
        self.entities.push( cloned );
        let new_idx = self.entities.len() - 1;
        let saved = self.save_and_rebuild( siv );
        self.set_active_entity( siv, new_idx );

        if saved
        {
            view::set_status( siv, &format!( "🖨️ Cloned {classname} ({} entities)", self.entities.len() ) );
        }
    }

    pub fn on_delete(&mut self, siv: &mut Cursive)
    {
        self.commit_rows();

        let Some( idx ) = self.selected_entity
        else
        {
            view::set_status_error( siv, "No entity selected" );
            return
        };

        let classname = self.entities.get( idx ).map( |entity| entity.get_classname().to_string() ).unwrap_or_default();
        self.push_undo();

        if idx < self.entities.len()
        {
            self.entities.remove( idx );
        }

        if self.save_and_rebuild( siv )
        {
            view::set_status( siv, &format!( "🗑️ Deleted {classname} ({} entities)", self.entities.len() ) );
        }
    }

    /// Copies the selected entity to the clipboard in Display (!!EPAIRS) format
    pub fn on_copy(&mut self, siv: &mut Cursive)
    {   // commit pending edits so the clipboard holds what the user sees
        self.commit_rows();

        let Some( entity ) = self.selected_entity.and_then( |idx| self.entities.get( idx ) )
        else
        {
            view::set_status_error( siv, "No entity selected" );
            return
        };

        let classname = entity.get_classname().to_string();
        let text = format!( "{entity}" );

        match self.clipboard().and_then( |cb| cb.set_text( text ) )
        {
            Ok( () ) => view::set_status( siv, &format!( "📋 Copied {classname} to clipboard" ) ),
            Err( e ) =>
            {
                view::set_status_error( siv, "❌ Failed to copy to clipboard" );
                super::view::popup( siv, "Error", &format!( "❌ Failed to copy: {e}" ), "OK", |_| { } );
            }
        }
    }
    /// Merges the clipboard entity into the selected entity. Conflicting keys get a `#N`
    /// suffix.
    pub fn on_paste(&mut self, siv: &mut Cursive)
    {
        self.commit_rows();

        let text = match self.clipboard().and_then( |cb| cb.get_text() )
        {
            Ok( text ) => text,
            Err( e ) =>
            {
                view::set_status_error( siv, "❌ Failed to read clipboard" );
                super::view::popup( siv, "Error", &format!( "❌ Failed to read clipboard: {e}" ), "OK", |_| { } );
                return;
            }
        };

        let wrapped = format!( "{{{text}}}" );
        let src = EntityDictionary::from_ent_txt( &wrapped )
            .into_iter()
            .next()
            .filter( |ent| !ent.is_empty() );

        let Some( src ) = src
        else
        {
            view::set_status_error( siv, "Clipboard does not contain an entity" );
            super::view::popup( siv, "Error", "❌ Clipboard does not contain an entity.", "OK", |_| { } );
            return;
        };

        let Some( idx ) = self.selected_entity.filter( |&idx| idx < self.entities.len() )
        else
        {
            view::set_status_error( siv, "No entity selected" );
            return
        };

        self.push_undo();

        for ( key, value ) in src.iter()
        {
            if key == "classname"
            {   // The destination classname is always overwritten
                self.entities[idx].insert( key.clone(), value.clone() );
            }
            else if self.entities[idx].contains_key( key )
            {
                let mut n = 0;

                loop
                {
                    n += 1;
                    if let Entry::Vacant( e ) = self.entities[idx].entry( format!( "{key}#{n}" ) )
                    {
                        e.insert( value.clone() );
                        break;
                    }
                }
            }
            else
            {
                self.entities[idx].insert( key.clone(), value.clone() );
            }
        }

        self.load_rows();
        self.sync_entity_list_label( siv );
        self.refresh_table( siv );

        let classname = self.entities[idx].get_classname().to_string();
        view::set_status( siv, &format!( "📥 Pasted entity into {classname}" ) );
    }

    pub fn on_add_property_row(&mut self, siv: &mut Cursive)
    {   // Commit pending edits first so they are not clobbered by the table rebuild
        let Some( _ ) = self.selected_entity
        else
        {
            return
        };

        self.commit_rows();
        self.push_undo();
        self.rows.push( ( String::new(), String::new() ) );
        self.refresh_table( siv );
        // Note sure how to deal with the Result from focus_name, but it's not critical
        match siv.focus_name( &format!( "property_key_{}", self.rows.len() - 1 ) )
        {
            Ok( _o ) => { },
            Err(  _e ) => { },
        }

        view::set_status( siv, "➕ Added property row" );
    }

    pub fn on_save(&mut self, siv: &mut Cursive)
    {
        self.commit_rows();
        if let Err( e ) = self.save()
        {
            view::set_status_error( siv, "❌ Failed to save entities" );
            view::popup( siv, "Error", &format!( "❌ Failed to save entities: {e}" ), "OK", |_| { } );
        }
        else
        {
            siv.quit();
        }
    }
    fn on_close(&mut self, siv: &mut Cursive)
    {   // Esc closes the top dialog first, so popups/confirm dialogs never stack
        if siv.screen().len() > 1
        {
            siv.pop_layer();
            return;
        }
        // No changes to save, just exit
        self.commit_rows();

        if self.entities.as_slice() == &*self.saved
        {
            siv.quit();
            return;
        }

        let file_name = self.file_path.file_name().unwrap_or_default().to_string_lossy().to_string();

        let mut confirm = Dialog::text( format!( "Save changes to {file_name}?" ) )
            .title( "Confirm changes" )
            .button( "Yes", |siv|
            {
                with_controller( siv, |ctrl, siv|
                {
                    if let Err( e ) = ctrl.save()
                    {
                        view::set_status_error( siv, "❌ Failed to save entities" );
                        super::view::popup( siv, "Error", &format!( "❌ Failed to save entities: {e}" ), "OK", |_| { } );
                    }
                    else
                    {
                        siv.quit();
                    }
                })
            })
            .button( "No", |siv| siv.quit() )
            .button( "Cancel", |siv| { siv.pop_layer(); } );
        // Relabel to square brackets, matching the other buttons
        for ( label, button ) in [ "[ Yes ]", "[ No ]", "[ Cancel ]" ].into_iter().zip( confirm.buttons_mut() )
        {
            button.set_label_raw( label );
        }

        siv.add_layer( confirm );
    }
}
// ============ CALLBACK GLUE FOR THE VIEW ================
pub fn property_changed(siv: &mut Cursive, row: usize, is_key: bool, value: String)
{
    with_controller( siv, |ctrl, siv| ctrl.property_changed( siv, row, is_key, value ) );
}

pub fn flag_changed(siv: &mut Cursive, mask: u32, checked: bool)
{
    with_controller( siv, |ctrl, siv|
    {
        if ctrl.updating_views
        {
            return;
        }

        let Some( idx ) = ctrl.selected_entity
        else
        {
            return
        };

        let mut flags = ctrl.entities
            .get( idx )
            .and_then( EntityDictionary::get_spawnflags )
        .unwrap_or( 0 );
    
        ctrl.commit_rows();
        ctrl.push_undo();

        if checked
        {
            flags |= mask;
        }
        else
        {
            flags &= !mask;
        }

        if let Some( entity ) = ctrl.entities.get_mut( idx )
        {
            entity.set_spawnflags( flags );
        }
        // Keep the property-table rows in sync so a later commit/save doesn't drop the change
        let value = 
        if flags == 0 
        { 
            String::new()
        }
        else
        {
            flags.to_string()
        };

        match ctrl.rows.iter_mut().find( |( k, _ )| k == "spawnflags" )
        {
            Some( row ) => row.1 = value,
            None if flags != 0 => ctrl.rows.push( ( "spawnflags".to_string(), value ) ),
            None => { }
        }

        ctrl.refresh_table( siv );
    });
}
