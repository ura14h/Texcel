# Texcel local patches

This directory holds the `epaint` 0.38.0 source from crates.io, part of
[egui](https://github.com/emilk/egui). The crate package carries no license
file; its `Cargo.toml` states `MIT OR Apache-2.0`. Texcel selects this copy
through `[patch.crates-io]` in the root `Cargo.toml`. The change below is
offered under the same license as this crate (MIT OR Apache-2.0), not under
Texcel's MIT license, and is marked with a `Texcel patch` comment in the source.

## Monochrome embedded bitmaps are not color glyphs

### Symptom

On Windows, choosing MS Gothic, MS PGothic, MS Mincho, or MS PMincho as the
sheet font made the sheet's text disappear. The glyphs were drawn, but in
white, so they vanished on the light theme's background (they would show as
white text on a dark background). Text at sizes for which the font has no
embedded bitmap was not affected, but `glyph_for_size` falls back to the
nearest strike, so in practice every size was hit.

### Cause

These fonts carry one-bit embedded bitmaps for small sizes in `EBLC`/`EBDT`
tables, next to their TrueType outlines. With the `color_fonts` feature (which
eframe turns on through `egui_system_font_provider`), epaint 0.38.0 does this
in `src/text/font_face.rs`:

1. `has_color_glyphs` is true for any face with a `COLR`, `sbix`, `CBDT`, or
   `EBDT` table.
2. `has_color_glyph` then treats a glyph as a color glyph whenever
   `bitmap_strikes().glyph_for_size()` finds an embedded bitmap for it, without
   looking at what kind of bitmap it is. skrifa's `bitmap_strikes()` reads
   `EBDT` as well as `sbix` and `CBDT`.
3. `rasterize_color_glyph` renders such a glyph with `vello_cpu` and a white
   paint. glifo, which draws the glyph run for `vello_cpu`, only decodes PNG
   bitmaps; for a `Mask` bitmap it falls back to the glyph's outline and fills
   it with the white paint.
4. The result is returned with `is_color: true`, so the tessellator does not
   tint it with the text color.

The same happens for any `Mask` bitmap, whichever table it comes from: skrifa
returns `Mask` for bit depths 1, 2, 4, and 8 in both `EBDT` and `CBDT`. Only
32-bit `CBDT` data (PNG or BGRA) and `sbix` images are color.

### Change

`has_color_glyph` counts an embedded bitmap as a color glyph only when its data
is not `BitmapData::Mask`. A mask glyph goes down the normal outline path and
takes the text color, as before `color_fonts` existed. `COLR` glyphs and PNG or
BGRA bitmaps still take the color path. The fonts' bitmaps themselves are not
used; text is drawn from the outlines at every size, as egui draws other fonts.

Not changed: a 32-bit BGRA bitmap (`BitmapData::Bgra`) is still treated as a
color glyph, though glifo does not decode it either and would draw the outline
in white. No such font is known to be in use with Texcel.

### Tests

Texcel's `monochrome_bitmap_glyphs_take_the_text_color` test in
`src/ui/font_setup_test.rs` adds a one-bit `EBLC`/`EBDT` strike to the Inter
test font and checks that the laid-out glyph is drawn and is not a color glyph.
It fails on the unpatched crate. MS Gothic, MS Mincho, and their monospace use
in source editing were checked on a real Windows machine.

### Upstream

As of 2026-12-05 the same code is in epaint 0.38.0 and on egui's `main`
branch, and no egui issue reports it. When updating egui, check whether
`has_color_glyph` (or its replacement) still accepts `Mask` bitmaps; if it no
longer does, drop this copy and its `[patch.crates-io]` entry, and keep the
test.
