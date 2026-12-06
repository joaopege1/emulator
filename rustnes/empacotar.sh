#!/bin/sh
# Empacota o rustnes para macOS. Gera, em dist/:
#   rustnes.app              o app, para abrir com dois cliques
#   rustnes-<versão>.dmg     a imagem de disco: abra e arraste o app para Aplicativos
#   rustnes                  o executável avulso, para usar no terminal
#
# Uso: ./empacotar.sh
set -e
cd "$(dirname "$0")"

versao=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
arquitetura=$(uname -m)

echo "== compilando o rustnes $versao ($arquitetura), em modo release"
cargo build --release

rm -rf dist
app=dist/rustnes.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/rustnes "$app/Contents/MacOS/rustnes"
cp assets/rustnes.icns "$app/Contents/Resources/rustnes.icns"

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>                <string>rustnes</string>
    <key>CFBundleDisplayName</key>         <string>rustnes</string>
    <key>CFBundleIdentifier</key>          <string>local.rustnes.emulador</string>
    <key>CFBundleExecutable</key>          <string>rustnes</string>
    <key>CFBundleIconFile</key>            <string>rustnes</string>
    <key>CFBundlePackageType</key>         <string>APPL</string>
    <key>CFBundleShortVersionString</key>  <string>$versao</string>
    <key>CFBundleVersion</key>             <string>$versao</string>
    <key>LSApplicationCategoryType</key>   <string>public.app-category.games</string>
    <key>LSMinimumSystemVersion</key>      <string>11.0</string>
    <key>NSHighResolutionCapable</key>     <true/>
</dict>
</plist>
EOF

# Os Macs com chip Apple só rodam código assinado. Sem um certificado de
# desenvolvedor, a assinatura "ad-hoc" (-s -) basta para rodar neste Mac.
echo "== assinando (ad-hoc)"
codesign --force --deep --sign - "$app"

echo "== gerando o dmg"
pasta_dmg=dist/dmg
mkdir -p "$pasta_dmg"
cp -R "$app" "$pasta_dmg/"
ln -s /Applications "$pasta_dmg/Applications"
hdiutil create -quiet -volname "rustnes $versao" -srcfolder "$pasta_dmg" -ov -format UDZO "dist/rustnes-$versao.dmg"
rm -rf "$pasta_dmg"

cp target/release/rustnes dist/rustnes

echo
echo "Pronto:"
ls -lh dist
