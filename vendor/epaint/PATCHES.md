# Texcel local patches

This directory holds the `epaint` 0.38.0 source from crates.io, part of
[egui](https://github.com/emilk/egui). The crate package carries no license
file; its `Cargo.toml` states `MIT OR Apache-2.0`. Texcel selects this copy
through `[patch.crates-io]` in the root `Cargo.toml`. The change below is
offered under the same license as this crate (MIT OR Apache-2.0), not under
Texcel's MIT license, and is marked with a `Texcel patch` comment in the source.

## Monochrome embedded bitmaps are not color glyphs

`FontFace::has_color_glyph` in `src/text/font_face.rs` no longer counts a glyph
whose embedded bitmap is a one-bit or grayscale mask (`EBDT`, as in MS Gothic
and MS Mincho) as a color glyph. Such a glyph is drawn from its outline like
any other text glyph and takes the text color.

The release sent these glyphs down the color emoji path. That path fills the
outline with white and marks the result as a color image, so egui never tinted
it, and the sheet's text was invisible on a light background at every size
for which the font has a bitmap strike. Texcel's
`monochrome_bitmap_glyphs_take_the_text_color` test in
`src/ui/font_setup_test.rs` covers this case.
