#!/bin/sh
# Installs the VST3 plugin next to this script.
#   ./install.sh               for you, into ~/.vst3
#   sudo ./install.sh --system for everyone, into /usr/lib/vst3
#   add --uninstall to remove it again
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
dest="${HOME:-}/.vst3"
remove=no
for arg in "$@"; do
  case "$arg" in
    --system) dest=/usr/lib/vst3 ;;
    --uninstall) remove=yes ;;
    *) echo "usage: $0 [--system] [--uninstall]" >&2; exit 2 ;;
  esac
done

for plugin in "$here"/*.vst3; do
  [ -d "$plugin" ] || { echo "No plugin next to this script." >&2; exit 1; }
  name=$(basename "$plugin")
  if [ "$remove" = yes ]; then
    rm -rf "${dest:?}/$name"
    echo "Removed $dest/$name"
  else
    mkdir -p "$dest"
    # Copied beside the old one and swapped, so that a running DAW never sees half a plugin.
    rm -rf "$dest/.$name.new"
    cp -R "$plugin" "$dest/.$name.new"
    rm -rf "${dest:?}/$name"
    mv "$dest/.$name.new" "$dest/$name"
    echo "Installed $dest/$name"
    echo "Restart your DAW, or let it rescan its plugins."
  fi
done
