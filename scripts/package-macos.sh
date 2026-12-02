#!/bin/bash

PROFILE="packaging"
RELEASE_DIR="target/$PROFILE"
APP_DIR="$RELEASE_DIR/macos"
APP_NAME="Woggle.app"
VERSION=$(grep -q '\..*\.' VERSION && cat VERSION || echo "$(cat VERSION).0")
DMG_NAME="woggle-macos-universal.dmg"
DMG_DIR="$RELEASE_DIR"

# package dmg
echo "Packing disk image..."
# Remove disk images restored from caches created before DMG output was moved
# outside the source directory.
rm -f "$APP_DIR"/*.dmg
ln -sf /Applications "$APP_DIR/Applications"
hdiutil create "$DMG_DIR/$DMG_NAME" -volname "Woggle" -fs HFS+ -srcfolder "$APP_DIR" -ov -format UDZO
echo "Packed '$APP_NAME' in '$DMG_DIR/$DMG_NAME'"
