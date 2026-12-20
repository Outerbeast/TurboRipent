/*
	TurboRipent - Entity ripping tool for GoldSrc BSPs
	Version 2.2.0

Copyright (C) 2025 Outerbeast
This program is free software: you can redistribute it and/or modify
it under the terms of the GNU General Public License as published by
the Free Software Foundation; either version 3 of the License, or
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
        RefCell
    },
    collections::
    {
        HashMap,
        HashSet
    },
    path::
    {
        Path,
        PathBuf
    },
    rc::Rc
};

use anyhow::
{
    Result,
    anyhow,
    bail
};

use rhai::
{
    AST,
    ASTNode,
    Array,
    Dynamic,
    Engine,
    EvalAltResult,
    Expr,
    Expression,
    NativeCallContext,
    Position,
    Scope,
    packages::Package,
};

use rhai_fs::FilesystemPackage;

use crate::
{
    prelude::*,
    utils
};

use super::api::
{
    entity,
    globals,
    EntityHandle
};

thread_local!
{
    /// `shared` script globals, kept between runs. A unit value is treated as unset, which
    /// lets scripts test `type_of(x) == "()"`.
    static SCRIPT_SHARED: RefCell<HashMap<String, Dynamic>> = RefCell::new( HashMap::new() );
    /// Names redeclared during the current target, written back after it runs and saves.
    static SCRIPT_SHARED_TOUCHED: RefCell<HashSet<String>> = RefCell::new( HashSet::new() );
}

fn shared_get(name: &str) -> Option<Dynamic>
{
    SCRIPT_SHARED.with( |shared| shared.borrow().get( name ).cloned() )
}
/// Writes each shared name from this target back to the store. A unit value removes the
/// entry instead of storing it.
fn shared_commit(scope: &Scope)
{
    let touched: Vec<_> = SCRIPT_SHARED_TOUCHED
        .with( |touched| touched.borrow_mut().drain().collect() );

    SCRIPT_SHARED.with( |shared|
    {
        let mut shared = shared.borrow_mut();

        for name in touched
        {
            match scope.get_value::<Dynamic>( &name )
            {
                Some( value ) if !value.is_unit() => { shared.insert( name, value ); }
                Some( _ ) => { shared.remove( &name ); }
                None => { }
            }
        }
    });
}
/// A compiled Rhai script and the path it came from.
pub struct ScriptFile
{
    ast: AST,
    path: PathBuf
}

impl ScriptFile
{
    /// Where this script was loaded from, for target selection and diagnostics.
    pub fn path(&self) -> &Path
    {
        &self.path
    }
    /// Returns the files this script applies to.
    ///
    /// In order of precedence: explicit targets; the file next to a `.rhai` script
    /// (`level.ent.rhai` -> `level.ent`); then the script's own `use_map`/`use_maps`.
    /// An error is returned when none of these produces a target.
    pub fn resolve_targets(&self, explicit_targets: &[PathBuf]) -> Result<Box<[PathBuf]>>
    {
        if !explicit_targets.is_empty()
        && let expanded = utils::expand_targets( explicit_targets )?
        && !expanded.is_empty()
        {
            return Ok( expanded );
        }
        
        if let script_path = self.path()
        && script_path.has_extension( &["rhai"] )
        && let derived = script_path.with_extension( "" ) 
        && derived.try_exists()?
        {
            return Ok( [derived].into() );
        }
        // The targets a script declares through its `use_map`/`use_maps` directives.
        //
        // An AST query and nothing more: entries are returned exactly as written, in source
        // order. Expanding them into files is `expand_directives`' job, which keeps this half
        // testable without touching the filesystem.
        let mut script_declared_targets = vec![];

        self.as_ref().walk( &mut |path: &[ASTNode<'_>]|
        {
            if let Some( ASTNode::Expr( Expr::Custom( custom, _ ) ) ) = path.last()
            && let Some( directive ) = custom.tokens.first()
            {
                match directive.as_str()
                {
                    "use_map" =>
                    {
                        if let Some( Expr::StringConstant( value, _ ) ) = custom.inputs.first()
                        {
                            script_declared_targets.push( value.to_string() );
                        }
                    }

                    "use_maps" =>
                    {
                        if let Some( Expr::Array( entries, _ ) ) = custom.inputs.first()
                        {
                            for entry in entries.iter()
                            {
                                if let Expr::StringConstant( value, _ ) = entry
                                {
                                    script_declared_targets.push( value.to_string() );
                                }
                            }
                        }
                    }

                    _ => { }
                }
            }

            true
        });
        
        let targets = super::expand_directives( &script_declared_targets )?;

        if targets.is_empty()
        {
            bail!( "No target BSP/ENT specified. Name one on the command line, pass a target, give \
                the script a `use_map`/`use_maps`, or put it next to the file it edits." );
        }

        Ok( targets )
    }
    /// Runs the script on one target and saves the entities if any changed.
    pub fn execute_on(&self, target: &Path) -> Result<()>
    {
        println!( "Current target: {target:?}" );
        // A failed run must not leave names behind for the next target to commit.
        SCRIPT_SHARED_TOUCHED.with( |touched| touched.borrow_mut().clear() );

        let ctx = ScriptState::try_from( target )?;
        let mut scope = Scope::new();

        ctx
            .build_engine()?
            .eval_ast_with_scope::<()>( &mut scope, self.as_ref() )
        .map_err( |e| anyhow!( "Script Error for'{target:?}':\n{e}" ) )?;

        if ctx.ehandles.borrow().iter().any( |h| h.is_dirty() )
        {
            ctx.save().map_err( |e| anyhow!( "Couldn't save entities to {target:?}: {e}" ) )?;
        }
        // Only a target that ran and saved gets to advance the shared state.
        shared_commit( &scope );

        Ok( () )
    }
}

impl TryFrom<&Path> for ScriptFile
{
    type Error = anyhow::Error;
    /// Compiles a script file. The script is compiled once and can then run on many targets.
    fn try_from(script_path: &Path) -> Result<Self, Self::Error>
    {
        println!( "Loading Script: {script_path:?}\n" );
        // Nothing but the custom `use_map`/`use_maps` syntax is needed to parse, and
        // that is engine-wide, so a default `ScriptState` is enough here.
        let ast = ScriptState::default()
            .build_engine()?
            .compile_file( script_path.to_path_buf() )
        .map_err( |e| anyhow!( "Script Load Error for '{script_path:?}':\n{e}" ) )?;

        Ok( Self { ast, path: script_path.into() } )
    }
}

impl AsRef<AST> for ScriptFile
{   /// The compiled script.
    fn as_ref(&self) -> &AST
    {
        &self.ast
    }
}
/// The entities and target for one script run.
#[derive( Clone, Default )]
pub struct ScriptState
{
    pub ehandles: Rc<RefCell<Vec<EntityHandle>>>,
    pub target: PathBuf
}

impl ScriptState
{
    /// The state for the target currently being evaluated. It is stored on the engine as its
    /// default tag, so native functions can reach it through their `NativeCallContext`.
    pub fn from_context(ctx: &NativeCallContext) -> Rc<Self>
    {
        ctx.engine().default_tag().clone().cast::<Rc<Self>>()
    }
    /// Builds the scripting engine and registers every script function.
    pub fn build_engine(&self) -> Result<Engine>
    {
        let mut engine = Engine::new();
        // rhai-fs 'FilesystemPackage' -> the "fs::" namespace used by the
        // scripts (see _scripts/fs.rhai for the full function list).
        FilesystemPackage::new().register_into_engine_as( &mut engine, "fs" );
        
        engine
            .register_type_with_name::<EntityHandle>( "EntityDictionary" )
        // ---------- Script plumbing ----------
        // Script directives: 'use_map "a.bsp";' / 'use_maps ["a.bsp", "b.ent"];'
        // are real parser keywords; values are harvested from the AST at load time,
        // so the closures here are no-ops at eval time.
            .register_custom_syntax( ["use_map", "$expr$"], false, |_, _| Ok( Dynamic::UNIT ) )?
            .register_custom_syntax( ["use_maps", "$expr$"], false,|_, _| Ok( Dynamic::UNIT ) )?
        // Shared script globals: 'shared name;' / 'shared name = expr;'. The first
        // declaration creates the value; later runs bind whatever is already stored
        // and ignore the initialiser. Updates are written back once the target has run
        // and saved. Scripts test presence with `type_of(x) == "()"`.
            .register_custom_syntax_with_state_raw( "shared",
                |symbols, look_ahead, _state|
                {
                    match symbols.len()
                    {
                        1 => Ok( Some( "$ident$".into() ) ),
                        2 if look_ahead == "=" => Ok( Some( "=".into() ) ),
                        3 => Ok( Some( "$expr$".into() ) ),
                        _ => Ok( None )
                    }
                },
                true,
                |ctx, inputs, _state|
                {
                    let name = inputs
                        .first()
                        .and_then( Expression::get_string_value )
                        .ok_or_else( || EvalAltResult::ErrorRuntime(
                            "shared: expected a variable name".into(), Position::NONE ) )?
                        .to_string();

                    let value = 
                    match shared_get( &name )
                    {
                        Some( value ) => value,
                        // A bare declaration binds unit, which `type_of` reports as "()".
                        None => 
                        match inputs.get( 1 )
                        {
                            Some( expr ) => expr.eval_with_context( ctx )?,
                            None => Dynamic::UNIT
                        }
                    };
                    // An EntityHandle belongs to one target's ScriptState; persisting it
                    // would leave later maps mutating an entity they can never save.
                    if value.is::<EntityHandle>()
                    {
                        return Err( EvalAltResult::ErrorRuntime( format!(
                            "shared variable '{name}' cannot hold an EntityHandle" ).into(),
                            Position::NONE ).into() );
                    }

                    SCRIPT_SHARED_TOUCHED.with( |touched| touched.borrow_mut().insert( name.clone() ) );
                    ctx.scope_mut().push( name, value );

                    Ok( Dynamic::UNIT )
                })
        // Global functions and entity methods. The current target is carried on the engine
        // as its default tag, which native functions read through their call context.
            .set_default_tag( Dynamic::from( Rc::new( self.clone() ) ) )
            .register_global_module( globals::rhai_module_generate().into() )
            .register_global_module( entity::rhai_module_generate().into() );

        Ok( engine )
    }
    /// Entities with a non-empty dictionary, optionally only those carrying `key`.
    pub fn entity_array(&self, key: Option<&str>) -> Array
    {
        self.ehandles
            .borrow()
            .iter()
            .filter( |h| !h.edict().is_empty() && key.is_none_or( |k| h.edict().contains_key( k ) ) )
            .map( |h| Dynamic::from( h.clone() ) )
        .collect()
    }
    /// Saves all the entities to file.
    pub(crate) fn save(&self) -> Result<(), Box<EvalAltResult>>
    {
        let entities: Vec<_> = self.ehandles
            .borrow()
            .iter()
            .map( EntityDictionary::from )
        .collect();

        EntityDictionary::save_entities( &entities, &self.target ).map_err( |e| format!( "save failed: {e}" ).into() )
    }
}

impl TryFrom<&Path> for ScriptState
{
    type Error = anyhow::Error;
    /// Loads the entities at `target` and wraps them in handles.
    fn try_from(target: &Path) -> Result<Self, Self::Error>
    {
        Ok( Self
        {
            ehandles: Rc::new( RefCell::new(
                EntityDictionary::load_entities( target )?
                    .into_iter()
                    .map( |edict| EntityHandle::new( edict, false ) )
                .collect() ) ),
            target: target.to_path_buf()
        })
    }
}
