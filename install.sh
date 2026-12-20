#!/bin/sh
# Builds TurboRipent and installs it for the current user so it can be launched
# from any terminal. Re-run to update.
#
#   ./install.sh
#   PREFIX=/usr/local sudo ./install.sh
set -eu

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$script_dir"

BIN_NAME=TurboRipent
PREFIX=${PREFIX:-$HOME/.local}
bin_dir=$PREFIX/bin
desktop_dir=$PREFIX/share/applications
icon_dir=$PREFIX/share/icons/hicolor
ICON_NAME=turboripent
ICON_SRC=$script_dir/TurboRipent.ico

if [ "$(id -u)" -eq 0 ] && [ "$PREFIX" = "$HOME/.local" ]
then
    echo "Warning: running as root, installing into $PREFIX" >&2
fi

# The release pipeline's build script, so there is one build definition.
sh ./build.sh

if ! mkdir -p "$bin_dir" "$desktop_dir" "$icon_dir" 2>/dev/null || [ ! -w "$bin_dir" ] || [ ! -w "$desktop_dir" ] || [ ! -w "$icon_dir" ]
then
    echo "Cannot write to $bin_dir, $desktop_dir or $icon_dir." >&2
    echo "Pick a writable prefix, e.g. PREFIX=/usr/local sudo ./install.sh" >&2
    exit 1
fi

bin=$bin_dir/$BIN_NAME

# Copy then rename, so an instance that is already running is never truncated.
cp "target/release/$BIN_NAME" "$bin.new"
chmod 755 "$bin.new"
mv -f "$bin.new" "$bin"

"$bin" -help >/dev/null 2>&1 || {
    echo "Installed binary at $bin failed to run." >&2
    exit 1
}

# Install the icon into the hicolor theme so menus/trays pick it up. Prefer PNGs
# converted from the .ico; fall back to the .ico itself when ImageMagick is absent.
icon_magick=
if command -v magick >/dev/null 2>&1
then
    icon_magick=magick
elif command -v convert >/dev/null 2>&1
then
    icon_magick=convert
fi

if [ -n "$icon_magick" ] && [ -f "$ICON_SRC" ]
then
    for size in 16 24 32 48 64 72 96 128 256
    do
        size_dir=$icon_dir/${size}x${size}/apps
        mkdir -p "$size_dir"
        if ! "$icon_magick" "$ICON_SRC[-1]" -resize "${size}x${size}" \
            -background none -gravity center -extent "${size}x${size}" \
            "$size_dir/$ICON_NAME.png" 2>/dev/null
        then
            echo "Failed to convert icon to ${size}x${size} PNG." >&2
            exit 1
        fi
    done
    icon_value=$ICON_NAME
    if command -v gtk-update-icon-cache >/dev/null 2>&1
    then
        gtk-update-icon-cache -f -t "$icon_dir" >/dev/null 2>&1 || true
    fi
elif [ -f "$ICON_SRC" ]
then
    size_dir=$icon_dir/256x256/apps
    mkdir -p "$size_dir"
    cp "$ICON_SRC" "$size_dir/$ICON_NAME.ico"
    chmod 644 "$size_dir/$ICON_NAME.ico"
    icon_value=$size_dir/$ICON_NAME.ico
else
    icon_value=$ICON_NAME
fi

# Absolute Exec paths: menu sessions do not reliably inherit the user's PATH.
cat > "$desktop_dir/turboripent.desktop" <<EOF
[Desktop Entry]
Name=$BIN_NAME
Comment=BSP entity ripping tool
Exec="$bin"
Icon=$icon_value
Terminal=true
Type=Application
Categories=Game;Utility;
EOF

cat > "$desktop_dir/turboripent-editor.desktop" <<EOF
[Desktop Entry]
Name=$BIN_NAME Editor
Comment=Edit BSP and ENT files
Exec="$bin" -edit %f
Icon=$icon_value
Terminal=true
Type=Application
Categories=Game;Utility;
EOF

if command -v update-desktop-database >/dev/null 2>&1
then
    update-desktop-database "$desktop_dir" >/dev/null 2>&1 || true
fi

case ":$PATH:" in
    *":$bin_dir:"*) ;;
    *)
        echo
        echo "$bin_dir is not in PATH. Add it with one of:"
        echo "  sh/bash/zsh:  echo 'export PATH=\"$bin_dir:\$PATH\"' >> ~/.profile"
        echo "  fish:         fish_add_path $bin_dir"
        ;;
esac

version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -n 1)

echo
echo "Installed $BIN_NAME $version to $bin"
echo "Launch it from any directory:"
echo "  $BIN_NAME <map.bsp>"
echo "  $BIN_NAME -edit <map.bsp>"
