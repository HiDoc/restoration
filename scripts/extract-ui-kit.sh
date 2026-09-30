#!/usr/bin/env bash
# Cuts the Art Nouveau UI kit sheet (1448x1086) into the assets used by the nouveau skin.
# Usage: scripts/extract-ui-kit.sh path/to/ui-kit.webp
set -euo pipefail

KIT=${1:?usage: extract-ui-kit.sh <ui-kit image>}
OUT="$(dirname "$0")/../src/assets/nouveau"
mkdir -p "$OUT"

# Crop, then clear the parchment background by flood-filling from the four corners.
flood() {
  magick "$KIT" -crop "$2" +repage -alpha set -fuzz "${3:-10}%" -fill none \
    -draw 'color 0,0 floodfill' -draw 'color %[fx:w-1],0 floodfill' \
    -draw 'color 0,%[fx:h-1] floodfill' -draw 'color %[fx:w-1],%[fx:h-1] floodfill' \
    -trim +repage -filter Lanczos -resize 200% -quality 88 "$OUT/$1.webp"
}

# World Overview card with its contents painted over, leaving an empty ornate frame for border-image.
frame() {
  magick "$KIT" -crop 252x263+1176+321 +repage -fill 'rgb(238,228,204)' \
    -draw 'rectangle 30,10 190,30' -draw 'rectangle 14,30 240,255' \
    -alpha set -fuzz 6% -fill none \
    -draw 'color 0,0 floodfill' -draw 'color %[fx:w-1],0 floodfill' \
    -draw 'color 0,%[fx:h-1] floodfill' -draw 'color %[fx:w-1],%[fx:h-1] floodfill' \
    -filter Lanczos -resize 200% -quality 88 "$OUT/$1.webp"
}

# Light line icon on dark green -> white glyph whose alpha is its brightness (used as a CSS mask).
glyph() {
  magick "$KIT" -crop "$2" +repage -colorspace Gray -level 45%,90% -background white -alpha shape \
    -trim +repage -filter Lanczos -resize 200% -quality 88 "$OUT/$1.webp"
}

frame card-frame
flood seasons 327x100+293+162
flood btn-journal 74x74+649+175
flood btn-settings 74x74+729+175
flood btn-map 74x74+809+175
flood divider 307x30+405+1016

# Colour icons from the game icon set (row 20) and panels.
for spec in vitality:764 moisture:821 pollution:879 temperature:939 diversity:999 plants:1050 \
            birds:1117 pollinators:1185 settings:1256 journal:1325 leaf:1387; do
  flood "icon-${spec%%:*}" "44x38+$(( ${spec##*:} - 22 ))+1002" 12
done
flood icon-species 30x30+464+524 12
flood icon-observe 32x26+265+390 12
flood icon-hypothesize 28x30+270+462 12
flood icon-test 28x30+270+540 12
flood icon-restore 33x32+727+458 12
flood icon-clean 34x32+780+458 12
flood icon-modify 37x32+835+458 12

# Dock glyphs (drawn light on the green dock).
glyph glyph-goals 36x36+416+900
glyph glyph-species 34x34+523+903
glyph glyph-climate 38x36+623+900
glyph glyph-hydrology 30x34+734+902
glyph glyph-interactions 36x34+833+902
glyph glyph-events 38x32+936+903
glyph glyph-settings 34x34+1043+902
