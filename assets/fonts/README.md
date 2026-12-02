# Bundled sheet fonts

Texcel bundles the Japanese Regular and Bold faces of Noto Sans CJK JP and
Noto Sans Mono CJK JP from the official `notofonts/noto-cjk` repository:

- `NotoSansCJKjp-Regular.otf`
- `NotoSansCJKjp-Bold.otf`
- `NotoSansMonoCJKjp-Regular.otf`
- `NotoSansMonoCJKjp-Bold.otf`

The proportional faces are from [`Sans/OTF/Japanese/`](https://github.com/notofonts/noto-cjk/tree/main/Sans/OTF/Japanese); the monospace faces are
from [`Sans/Mono/OTF/Japanese/`](https://github.com/notofonts/noto-cjk/tree/main/Sans/Mono/OTF/Japanese). The monospace files came from the official
[Sans2.004/11_NotoSansMonoCJKjp.zip release archive](https://github.com/notofonts/noto-cjk/releases/download/Sans2.004/11_NotoSansMonoCJKjp.zip).
Their license is in `LICENSE-Noto-Sans-CJK.txt` (SIL Open Font License 1.1).
The bundled faces provide a fixed Japanese fallback for proportional and
monospace application text.

Noto Sans CJK is developed by Google and Adobe; the font copyright is held by
Adobe and the Noto Sans CJK name is a Google trademark.

## Inter

`Inter-Variable.ttf` is Inter from Google Fonts, taken from the
[`ofl/inter`](https://github.com/google/fonts/tree/main/ofl/inter) folder of the
official `google/fonts` repository (`Inter[opsz,wght].ttf`, renamed). It is a
variable font with optical size and weight axes; Texcel reads it at weight 400
for regular text and 700 for bold. It is the sheet's default font when the app
is shown in English, with Noto Sans CJK JP drawing the characters Inter lacks.
Its license is in `LICENSE-Inter.txt` (SIL Open Font License 1.1).
