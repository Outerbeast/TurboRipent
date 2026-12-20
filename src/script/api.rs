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
    cell::
    {
        Cell,
        Ref,
        RefCell,
        RefMut
    },
    rc::Rc
};

use rhai::plugin::*;
use crate::bsp::ent::EntityDictionary;
/// The global functions available to scripts. Each function is registered by `build_engine`
/// through `rhai_module_generate`; its name and doc comment are the script API.
#[export_module]
pub(crate) mod globals
{
    use rhai::
    {
        Array,
        EvalAltResult,
        NativeCallContext,
        Position,
        INT
    };

    use crate::script::ScriptState;
    use super::EntityHandle;
    /// Fails the script if the condition is not true.
    #[rhai_fn( return_raw )]
    pub fn assert(cond: bool) -> Result<(), Box<EvalAltResult>>
    {
        if cond { Ok( () ) }
        else    { Err( EvalAltResult::ErrorRuntime( "assertion failed".into(), Position::NONE ).into() ) }
    }
    /// Asks the user for a line of input and returns it (empty on cancel/EOF).
    pub fn prompt(message: &str) -> String
    {
        crate::cli::get_prompt_input( message )
    }
    /// Asks the user for confirmation yes/no.
    pub fn confirm(message: &str) -> bool
    {
        crate::cli::confirm( message )
    }
    /// Returns the current map file path as a string the script is executing on.
    pub fn current_map(ctx: NativeCallContext) -> String
    {
        ScriptState::from_context( &ctx ).target.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }
    /// Gets the total number of entities in the map.
    pub fn num_entities(ctx: NativeCallContext) -> INT
    {
        ScriptState::from_context( &ctx ).ehandles
            .borrow()
            .iter()
        .filter( |h| !h.edict().is_empty() ).count() as INT
    }
    /// Returns a list of all the entities in the map.
    pub fn all_entities(ctx: NativeCallContext) -> Array
    {
        ScriptState::from_context( &ctx ).entity_array( None )
    }
    /// Returns a list of the entities that have the given key.
    #[rhai_fn( name = "all_entities" )]
    pub fn all_entities_for(ctx: NativeCallContext, key: &str) -> Array
    {
        ScriptState::from_context( &ctx ).entity_array( Some( key ) )
    }
    /// Creates a new entity with the given classname and entdata, and adds it to the map.
    pub fn create_entity(ctx: NativeCallContext, classname: &str, entdata: &str) -> EntityHandle
    {
        let h_newent = EntityHandle::from_entdata( classname, entdata );
        ScriptState::from_context( &ctx ).ehandles.borrow_mut().push( h_newent.clone() );

        h_newent
    }
    /// Creates a temporary entity with the given classname and entdata; it is not added to the map and is never saved.
    pub fn temp_entity(classname: &str, entdata: &str) -> EntityHandle
    {
        EntityHandle::from_entdata( classname, entdata )
    }
    /// Duplicates an entity and adds the copy to the map.
    pub fn duplicate_entity(ctx: NativeCallContext, entity: EntityHandle) -> EntityHandle
    {
        let h_copy = entity.duplicate();
        ScriptState::from_context( &ctx ).ehandles.borrow_mut().push( h_copy.clone() );

        h_copy
    }
    /// Saves all entities to the target file.
    #[rhai_fn( return_raw )]
    pub fn save(ctx: NativeCallContext) -> Result<(), Box<EvalAltResult>>
    {
        ScriptState::from_context( &ctx ).save()
    }
}
/// The entity methods available to scripts. Each function is registered by `build_engine`
/// through `rhai_module_generate`; its name, arity and doc comment are the script API.
#[export_module]
pub(crate) mod entity
{
    use rhai::
    {
        Array,
        Dynamic,
        FLOAT,
        INT
    };

    use super::EntityHandle;
    /// Returns the value of the given key for the entity, or an empty string if absent.
    /// Also available as `ent[key]`, e.g. `ent["angles"]`.
    #[rhai_fn( name = "get", index_get, pure )]
    pub fn get(h: &mut EntityHandle, key: &str) -> String
    {
        h.edict().get( key ).cloned().unwrap_or_default()
    }
    /// Sets the value of the given key from an integer.
    /// Also available as `ent[key] = value`, e.g. `ent["health"] = 50`.
    #[rhai_fn( name = "set", index_set )]
    pub fn set_int(h: &mut EntityHandle, key: &str, value: INT)
    {
        h.edict_mut().insert( key.to_string(), value.to_string() );
    }
    /// Sets the value of the given key from a floating-point number.
    /// Also available as `ent[key] = value`, e.g. `ent["scale"] = 2.5`.
    #[rhai_fn( name = "set", index_set )]
    pub fn set_float(h: &mut EntityHandle, key: &str, value: FLOAT)
    {
        h.edict_mut().insert( key.to_string(), value.to_string() );
    }
    /// Sets the value of the given key for the entity, creating it if needed.
    /// Also available as `ent[key] = value`, e.g. `ent["origin"] = "1 2 3"`.
    #[rhai_fn( name = "set", index_set )]
    pub fn set_str(h: &mut EntityHandle, key: &str, value: &str)
    {
        h.edict_mut().insert( key.to_string(), value.to_string() );
    }
    /// Sets the value of the given key from an array of numbers joined by spaces.
    /// Also available as `ent[key] = value`, e.g. `ent["_color"] = [ 255, 128, 0 ]`.
    #[rhai_fn( name = "set", index_set )]
    pub fn set_array(h: &mut EntityHandle, key: &str, value: Array)
    {
        let joined = value
            .iter()
            .map( |v|
            {
                if let Ok( x ) = v.as_int()
                {
                    x.to_string()
                }
                else if let Ok( x ) = v.as_float()
                {
                    x.to_string()
                }
                else
                {
                    v.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join( " " );

        h.edict_mut().insert( key.to_string(), joined );
    }
    /// Removes the given key from the entity, if present.
    pub fn remove(h: &mut EntityHandle, key: &str)
    {
        if let mut pair = h.0.borrow_mut() && pair.0.shift_remove( key ).is_some()
        {
            pair.1.set( true );
        }
    }
    /// Checks whether the given key exists. Also available as `key in ent`, e.g. `"classname" in ent`.
    #[rhai_fn( pure )]
    pub fn contains(h: &mut EntityHandle, key: &str) -> bool
    {
        h.edict().contains_key( key )
    }
    /// Returns the entity's classname as a string. Also available as the `ent.classname` property, e.g. `ent.classname == "func_door"`.
    #[rhai_fn( name = "classname", get = "classname", pure )]
    pub fn classname(h: &mut EntityHandle) -> String
    {
        h.edict().get_classname().to_string()
    }
    /// Returns the entity's brush model index, or -1 if not set;
    /// 0 means its "worldspawn", -1 means its some point entity.
    /// Also available as the `ent.model_index` property, e.g. `ent.model_index;`.
    #[rhai_fn( name = "model_index", get = "model_index", pure )]
    pub fn model_index(h: &mut EntityHandle) -> INT
    {
        h.edict().get_model_index().map_or( -1, |i| i as INT )
    }
    /// Checks whether the given spawnflag bit is set.
    #[rhai_fn( pure )]
    pub fn has_flags(h: &mut EntityHandle, flag: INT) -> bool
    {
        h.edict().get_spawnflags().is_some_and( |flags| flags as INT & flag == flag )
    }
    /// Sets the given spawnflag bit on the entity.
    pub fn set_flag(h: &mut EntityHandle, flag: INT)
    {
        if flag == 0
        {
            return;
        }

        let spawnflags = h.edict().get_spawnflags().unwrap_or( 0 );
        h.edict_mut().set_spawnflags( spawnflags | flag as u32 );
    }
    /// Clears the given spawnflag bit from the entity.
    pub fn clear_flag(h: &mut EntityHandle, flag: INT)
    {
        if flag == 0
        {
            return;
        }

        let spawnflags = h.edict().get_spawnflags().unwrap_or( 0 );
        h.edict_mut().set_spawnflags( spawnflags & !( flag as u32 ) );
    }
    /// Returns all key names on the entity, including spawnflags.
    /// Also available as the `ent.all_keys` property, e.g. `ent.all_keys;`.
    #[rhai_fn( name = "all_keys", get = "all_keys", pure )]
    pub fn all_keys(h: &mut EntityHandle) -> Array
    {
        h.edict().keys().cloned().map( Dynamic::from ).collect()
    }
    /// Removes all keys from the entity, including classname.
    pub fn delete(h: &mut EntityHandle)
    {
        h.edict_mut().clear();
    }
}
/// A script-visible handle to one entity. Changes through the handle write to the entity in
/// the script's list.
#[derive( Clone )]
pub struct EntityHandle(pub Rc<RefCell<(EntityDictionary, Cell<bool>)>>);

impl EntityHandle
{
    pub fn new(ent: EntityDictionary, dirty: bool) -> Self
    {
        Self( Rc::new( RefCell::new( ( ent, Cell::new( dirty ) ) ) ) )
    }
    /// Builds a handle from raw entdata, defaulting the classname when absent.
    pub fn from_entdata(classname: &str, entdata: &str) -> Self
    {
        let mut this_edict = EntityDictionary::from( entdata );

        if !this_edict.contains_key( "classname" ) || this_edict.get_classname().is_empty()
        {
            this_edict.insert( "classname".to_string(), classname.to_string() );
        }

        Self::new( this_edict, true )
    }
    /// Deep-copies this entity's keyvalues into a new, dirty, unattached handle.
    pub fn duplicate(&self) -> Self
    {
        Self::new( self.into(), true )
    }
    /// Read access to this entity's keyvalues.
    pub fn edict(&self) -> Ref<'_, EntityDictionary>
    {
        Ref::map( self.0.borrow(), |pair| &pair.0 )
    }
    /// Mutable access to this entity's keyvalues; the entity is marked dirty on grant.
    pub fn edict_mut(&self) -> RefMut<'_, EntityDictionary>
    {
        let pair = self.0.borrow_mut();
        pair.1.set( true );

        RefMut::map( pair, |pair| &mut pair.0 )
    }

    pub fn is_dirty(&self) -> bool
    {
        self.0.borrow().1.get()
    }
}

impl From<&EntityHandle> for EntityDictionary
{
    /// Clones the entity's keyvalues out of the handle.
    fn from(h: &EntityHandle) -> Self
    {
        Self( h.edict().0 .clone() )
    }
}
