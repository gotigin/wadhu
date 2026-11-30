#!/usr/bin/env bash
# Shrink the fonts in a staged wadhu.com tree to the characters the site draws.
#
# Every font a Makepad site declares is fetched before its first frame, and
# the files are whole typefaces: the two IBM Plex Sans faces this page uses are 356 KB. This rewrites the
# staged copies — never the ones in the repo — so each keeps only
#   - every character that appears in sites/wadhu/src/*.rs (all the site's copy,
#     tables and symbols live there), and
#   - plain Latin for anything typed or computed: Basic Latin everywhere, and
#     in the Latin faces also Latin-1, Latin Extended-A and -B, IPA (ə), spacing modifier
#     letters, combining marks, Latin Extended Additional (Vietnamese ệ,
#     Azerbaijani ə, Romanian ș, Uzbek ʻ live there), general punctuation,
#     currency signs and the four arrows.
# Shaping tables are kept for the glyphs that stay, so conjuncts and joined
# forms still work. Names are replaced with placeholders (some of these
# faces reserve their name for the unmodified font).
#
#   ./sites/wadhu/scripts/subset-fonts.sh <staged public dir>
#
# Needs cargo: the cutting is tools/font-tools, built on first use.
# Text a visitor types in a script the site's own copy does not use shows empty boxes — add a sample
# of it to the sources if that ever matters.
# Used by deploy-firebase.sh (run-web.sh keeps the fonts whole).
set -euo pipefail

OUT="${1:?usage: subset-fonts.sh <staged public dir>}"
SITE="$(cd "$(dirname "$0")/.." && pwd)"
FONT_DIR="$OUT/makepad_widgets/resources"
LATIN_MORE='U+00A0-00FF,U+0100-036F,U+1E00-1EFF,U+2010-2027,U+2030-203A,U+20A0-20BF,U+2190-2193'

if [[ ! -d "$FONT_DIR" ]]; then
  echo "error: no fonts at $FONT_DIR" >&2
  exit 1
fi
WS="$(cd "$SITE/../.." && pwd)"
cargo build -q --release --manifest-path "$WS/Cargo.toml" -p font-tools
FONT_TOOLS="$WS/target/release/font-tools"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
# One line holding every distinct character of the sources.
cat "$SITE"/src/*.rs | LC_ALL=C.UTF-8 grep -o . | LC_ALL=C.UTF-8 sort -u | tr -d '\n' > "$WORK/chars.txt"
if [[ "$(LC_ALL=C.UTF-8 wc -m < "$WORK/chars.txt")" -lt 60 ]]; then
  echo "error: could not read the site's characters from $SITE/src" >&2
  exit 1
fi

before=0
after=0
count=0
for font in "$FONT_DIR"/IBMPlexSans-Text.ttf "$FONT_DIR"/IBMPlexSans-SemiBold.ttf; do
  [[ -f "$font" ]] || continue
  name="$(basename "$font")"
  ranges='U+0020-007E'
  case "$name" in
    Noto*) ;;                       # a script face: its Latin is never drawn
    *) ranges="$ranges,$LATIN_MORE" ;;
  esac
  if ! "$FONT_TOOLS" subset "$font" --output-file="$WORK/$name" \
      --text-file="$WORK/chars.txt" --unicodes="$ranges" \
      --layout-features='*' --notdef-outline --no-hinting --obfuscate-names \
      > "$WORK/log.txt" 2>&1; then
    echo "error: font-tools subset failed on $name" >&2
    cat "$WORK/log.txt" >&2
    exit 1
  fi
  was="$(stat -c %s "$font")"
  now="$(stat -c %s "$WORK/$name")"
  # A face that did not get smaller (already a subset) is left as it is.
  if (( now < was )); then
    cp "$WORK/$name" "$font"
  else
    now="$was"
  fi
  before=$(( before + was ))
  after=$(( after + now ))
  count=$(( count + 1 ))
done
if (( count == 0 )); then
  echo "error: no font matched in $FONT_DIR" >&2
  exit 1
fi
echo "Subset $count fonts: $(( before / 1024 )) KB → $(( after / 1024 )) KB ($(LC_ALL=C.UTF-8 wc -m < "$WORK/chars.txt") characters in the sources)"
