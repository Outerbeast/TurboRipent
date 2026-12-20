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
fn main() -> std::io::Result<()>
{
    // Referenced so Cargo treats the build-dependency as used; it exists to
    // unify rhai's `metadata` feature with rhai-fs's build script (see Cargo.toml).
    let _ = std::any::type_name::<rhai::Engine>();

    cfg_select!
    {
        windows =>
        {
            const PRODUCT_NAME: &str = "TurboRipent";
            let root = std::path::PathBuf::from( std::env::var_os( "CARGO_MANIFEST_DIR" ).unwrap_or_default());
            const AUTHOR: &str = env!( "CARGO_PKG_AUTHORS" );
            const VERSION: &str = env!( "CARGO_PKG_VERSION" );
            const DESCRIPTION: &str = env!( "CARGO_PKG_DESCRIPTION" );

            winresource::WindowsResource::new()
                .set( "ProductName", PRODUCT_NAME )
                .set( "ProductVersion", VERSION )
                .set( "FileDescription", DESCRIPTION )
                .set( "FileVersion", VERSION )
                .set( "LegalCopyright", AUTHOR )
                .set( "OriginalFilename", &format!( "{PRODUCT_NAME}.exe" ) )
                .set( "InternalName", PRODUCT_NAME )
                .set( "CompanyName", AUTHOR )
                .set( "LegalTrademarks", AUTHOR )
                .set( "Comments", DESCRIPTION )
                .set_icon( concat!( env!( "CARGO_PKG_NAME" ), ".ico" ) )
                .set_manifest( include_str!( concat!( env!( "CARGO_PKG_NAME" ), ".manifest.xml" ) ) )
            .compile()?;

            let cmd = format!( "@echo off\n\"%~dp0{PRODUCT_NAME}.exe\" -edit \"%~1\"" );
            std::fs::write( root.join( format!( "{PRODUCT_NAME}-Editor.cmd" ) ), cmd )
        }

        _ => Ok(())
    }
}
