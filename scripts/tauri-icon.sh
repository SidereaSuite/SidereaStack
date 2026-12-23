#!/bin/bash
# Renders the app icon of the Mac app (Design/AppIcon/AppIcon.icon, an Icon Composer document) into the icon files of the Tauri
# app (tauri/src-tauri/icons/: PNGs, icon.icns, icon.ico). Run it when the icon document changes, commit the result.
#
# How: `actool` compiles the document into an asset catalog, a stub app bundle carries that catalog, and macOS draws the icon of
# the bundle at 1024 px (the same rendering Finder shows, with the rounded square and its shadow, which Tauri expects on macOS).
# That PNG goes through `tauri icon`. Only the desktop files are copied: the mobile sets that `tauri icon` also writes are dropped.
# (Icon Composer's own `ictool` is not part of Xcode's command line tools, `xcrun ictool` is only a wrapper around actool.)
#
# Usage: scripts/tauri-icon.sh [path/to/Icon.icon]     default: Design/AppIcon/AppIcon.icon
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
icon="${1:-$repo/Design/AppIcon/AppIcon.icon}"
dest="$repo/tauri/src-tauri/icons"
work="$(mktemp -d /tmp/siderea-icon.XXXXXX)"
trap 'rm -rf "$work"' EXIT

[ -d "$icon" ] || { echo "No icon document: $icon" >&2; exit 1; }

# 1. Compile the document. The partial plist is not needed but actool insists on writing one.
mkdir -p "$work/catalog"
xcrun actool "$icon" --compile "$work/catalog" --output-format human-readable-text --errors --warnings \
  --output-partial-info-plist "$work/catalog/partial.plist" --app-icon AppIcon \
  --target-device mac --platform macosx --minimum-deployment-target 26.0 --development-region en >/dev/null

# 2. A stub app that only carries the icon. It needs an executable and a signature, or Finder draws the "prohibited" sign on top.
stub="$work/Stub.app"
mkdir -p "$stub/Contents/MacOS" "$stub/Contents/Resources"
cp "$work/catalog/Assets.car" "$stub/Contents/Resources/"
cp /usr/bin/true "$stub/Contents/MacOS/Stub"
cat > "$stub/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>de.kuhlmay.siderea.icon-stub</string>
<key>CFBundleExecutable</key><string>Stub</string>
<key>CFBundleName</key><string>Stub</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconName</key><string>AppIcon</string>
</dict></plist>
EOF
codesign -s - -f "$stub" >/dev/null 2>&1
lsregister=/System/Library/Frameworks/CoreServices.framework/Versions/A/Frameworks/LaunchServices.framework/Versions/A/Support/lsregister
"$lsregister" -f "$stub"
trap '"$lsregister" -u "$stub" >/dev/null 2>&1 || true; rm -rf "$work"' EXIT

# 3. Draw the icon of the stub at 1024 px.
cat > "$work/render.swift" <<'EOF'
import AppKit
let args = CommandLine.arguments
let size = 1024
let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: size, pixelsHigh: size, bitsPerSample: 8, samplesPerPixel: 4,
                           hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
rep.size = NSSize(width: size, height: size)
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
NSWorkspace.shared.icon(forFile: args[1]).draw(in: NSRect(x: 0, y: 0, width: size, height: size),
                                               from: .zero, operation: .copy, fraction: 1)
NSGraphicsContext.restoreGraphicsState()
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: args[2]))
EOF
swiftc -O "$work/render.swift" -o "$work/render"
"$work/render" "$stub" "$work/icon-1024.png"

# 4. Tauri's formats. `tauri icon` writes the mobile sets too; only the files already in icons/ are taken over.
pnpm --dir "$repo/tauri" tauri icon "$work/icon-1024.png" -o "$work/tauri" >/dev/null
mkdir -p "$dest"
find "$work/tauri" -maxdepth 1 -type f \( -name '*.png' -o -name '*.icns' -o -name '*.ico' \) -exec cp {} "$dest/" \;
echo "Icons written to $dest"
