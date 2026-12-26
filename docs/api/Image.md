## `Image`

Read and tune an entity's `ImageComponent` (#418) — the UI's rectangle graphic,
Unity's `Image`. It fills the entity's laid-out rect with a tint colour, optionally
multiplied by a texture. Colours are **display-space (sRGB) RGBA with straight
alpha**, each `0..1` — a 50% alpha looks exactly as it does in an image editor.
Getters return a neutral default (zeros, `"None"`, `false`, `nil`) when the entity
has no Image; setters are then no-ops. Adding an Image also adds a `RectTransform`.
How each type draws is in [`docs/ui.md`](../ui.md). To draw it through a custom ui
shader (glitch, hologram, dissolve…), use `UI.SetShader` (see `UI.md`, #427).

| Function | Signature | Returns |
|---|---|---|
| `Image.GetColor` / `SetColor` | `(id)` / `(id, r, g, b, a)` | `r, g, b, a` (each clamped to 0..1) |
| `Image.GetTexture` / `SetTexture` | `(id)` / `(id, path)` | texture path, or `nil` for a solid colour (`nil` / `""` clears it). `"rt:<name>"` shows a camera's render texture (see [`Camera`](Camera.md#camera-entities-projection-and-render-textures-430)) |
| `Image.GetType` / `SetType` | `(id)` / `(id, name)` | `"Simple"`, `"Sliced"`, `"Tiled"` or `"Filled"` |
| `Image.GetBorder` / `SetBorder` | `(id)` / `(id, l, b, r, t)` | `Sliced` 9-slice borders in texels (each ≥ 0) |
| `Image.GetFillMethod` / `SetFillMethod` | `(id)` / `(id, name)` | `"Horizontal"`, `"Vertical"` or `"Radial360"` |
| `Image.GetFillOrigin` / `SetFillOrigin` | `(id)` / `(id, name)` | `"Left"`, `"Right"`, `"Bottom"` or `"Top"` — fitted to the method (`Bottom`↔`Left`, `Top`↔`Right`) |
| `Image.GetFillAmount` / `SetFillAmount` | `(id)` / `(id, amount)` | the visible fraction, clamped to 0..1 |
| `Image.GetFillClockwise` / `SetFillClockwise` | `(id)` / `(id, bool)` | `Radial360` sweep direction |
| `Image.GetPreserveAspect` / `SetPreserveAspect` | `(id)` / `(id, bool)` | `Simple`: fit the texture's aspect inside the rect |
| `Image.GetRaycastTarget` / `SetRaycastTarget` | `(id)` / `(id, bool)` | whether the pointer can hit it |
| `Image.GetGradient` / `SetGradient` | `(id)` / `(id, gradient)` | a gradient tint in place of the colour (the table in [`Shape`](Shape.md)), or `nil`; `nil` clears it (#425) |
| `Image.GetShadow` / `SetShadow` | `(id)` / `(id, dx, dy, blur, r, g, b, a)` | drop shadow of the picture's outline: offset (y up), edge softness (0: hard), colour (alpha 0: off) |
| `Image.GetGlow` / `SetGlow` | `(id)` / `(id, size, intensity, r, g, b, a)` | outer glow round the picture's outline: reach past the edge, brightness multiplier, colour (size or alpha 0: off) |
| `Image.GetBlend` / `SetBlend` | `(id)` / `(id, name)` | `"Normal"`, `"Additive"`, `"Multiply"` or `"Screen"` (#425) |

Name setters are case-insensitive; an unrecognized name is ignored. A health bar
is `SetType(id, "Filled")` + `SetFillAmount(id, hp / max)`; a cooldown ring is the
same with `SetFillMethod(id, "Radial360")`.

The shadow and glow follow what is drawn, whatever the type: an icon's transparent
parts, a 9-slice frame, the filled part of a bar. Lengths are reference units.
Changing an effect's colour, intensity or offset, or moving, turning or fading the
Image, costs nothing extra; changing its glow size, shadow blur, rect size or fill
amount blurs its outline again (small passes, on that frame only). A see-through texture
shows its glow through itself: a glass panel that glows is a [`Shape`](Shape.md). What they look like
on thin pictures and live textures is in [`docs/ui.md`](../ui.md#look-shapes-gradients-effects-and-blend-modes).

```lua with=id
Image.SetGlow(id, 12, 1.2, 0.0, 0.8, 1.0, 1.0)        -- a cyan halo, 12 units out
Image.SetShadow(id, 4, -4, 6, 0, 0, 0, 0.6)           -- down and right, soft
```
