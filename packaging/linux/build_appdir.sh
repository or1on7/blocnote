#!/usr/bin/env bash
# Prépare l'AppDir pour appimagetool (à exécuter depuis la racine du dépôt,
# après `cargo build --release`). Le binaire Rust est autonome : aucune lib
# système n'est embarquée.
set -euo pipefail
cd "$(dirname "$0")/../.."

rm -rf AppDir
mkdir -p AppDir/usr/bin \
         AppDir/usr/share/applications \
         AppDir/usr/share/icons/hicolor/256x256/apps \
         AppDir/usr/share/metainfo

cp target/release/blocnote AppDir/usr/bin/blocnote
# appimagetool exige le .desktop à la racine de l'AppDir (en plus de applications/)
cp packaging/linux/blocnote.desktop AppDir/blocnote.desktop
cp packaging/linux/blocnote.desktop AppDir/usr/share/applications/blocnote.desktop
cp packaging/linux/com.or1on7.blocnote.appdata.xml AppDir/usr/share/metainfo/com.or1on7.blocnote.appdata.xml
cp resources/icons/blocnote.png AppDir/usr/share/icons/hicolor/256x256/apps/blocnote.png
cp resources/icons/blocnote.png AppDir/blocnote.png

# AppRun fourni explicitement (le AppRun généré par appimagetool pose des
# problèmes de permissions en conteneur rootless).
cat > AppDir/AppRun <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/blocnote" "$@"
EOF

# appimagetool exige des droits lecture/exécution pour tous (et AppRun +x).
chmod -R a+rX AppDir
chmod a+rx AppDir/AppRun

echo ">> AppDir prêt"
