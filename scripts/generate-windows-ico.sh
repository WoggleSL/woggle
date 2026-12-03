#!/bin/bash

# Input and output paths
INPUT="../assets/woggle-logo.svg"
BASENAME="woggle"
TARGET_DIR="../assets/windows"
OUTPUT="$TARGET_DIR/$BASENAME.ico"

# Ensure input file exists
if [ ! -f "$INPUT" ]; then
  echo "❌ Error: File '$INPUT' not found."
  exit 1
fi

# Ensure target directory exists
mkdir -p "$TARGET_DIR"

# Create resized PNG
echo "🔧 Resizing images..."
for SIZE in 256 128 64 48 32 24 16; do
  rsvg-convert -w $SIZE -h $SIZE "$INPUT" -o "${BASENAME}-${SIZE}.png"
done

# Create the .ico file from resized images
echo "🎯 Generating ICO file..."
magick \
  "${BASENAME}-256.png" \
  "${BASENAME}-128.png" \
  "${BASENAME}-64.png" \
  "${BASENAME}-48.png" \
  "${BASENAME}-32.png" \
  "${BASENAME}-24.png" \
  "${BASENAME}-16.png" \
  "$OUTPUT"

# Clean up intermediate PNG
echo "🧹 Cleaning up temporary files..."
rm "${BASENAME}"-{256,128,64,48,32,24,16}.png

echo "✅ ICO file created: $OUTPUT"
