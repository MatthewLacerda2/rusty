## `Graphics`

Live control over the engine's **existing** post-FX and quality knobs, so a script
can drive its own settings logic. The per-volume getters/setters target the **main
camera**, Unity's `Camera.main`: the base of the screen stack, the lowest
`render_order` active camera that renders to the screen (a render-texture camera never
is). Its `PostProcessingComponent` (color/bloom/SSR/shadows/SSAO/custom effects and
their params) and its `CameraComponent` (motion blur, FXAA, TAA) are what the window shows,
so a write takes effect there next frame. With no screen camera, or its volume missing
or inactive, setters are no-ops and getters report what a new volume starts with (an
effect's on/off switch reads `false`: nothing runs).
The editor's Camera card edits the same motion-blur fields (a "Motion Blur" checkbox,
its quality, and "Samples" `2..=32` while the quality is `Custom`, "Intensity" `0..=1`
and "Clamp" `0..=0.2` sliders) through the same ops. A new camera starts with motion
blur on at the `Medium` quality (32 `Custom` samples), intensity `0.5` and clamp
`0.05`. With no screen camera nothing blurs, and the motion-blur getters say so:
`false`, `0`, `0` and `0`.

**Post-FX is per view** (#1434), Unity URP's camera-stack rule: each view runs it once,
with the settings of **its base camera**, that camera entity's own `CameraComponent`
and `PostProcessingComponent`. The window and the Game view use the main camera;
overlay cameras stacked on it add no post-FX of their own. A render-texture camera
uses its own. The Scene view's free camera has no entity, so it previews the main
camera. A camera with no active volume runs neutral (no grade, bloom or custom
effects; FXAA still follows its `fxaa_active`), so a scene whose only volume sits on
a render-texture camera shows a neutral window and Scene view. `Graphics.*` writes
reach the window only; another camera's settings (a security monitor's grade) are
set on that camera entity, in the inspector or the scene file.

<!-- sorted: one row per function pair, by name; the sections below say what each does -->
| Function | Signature | Returns |
|---|---|---|
| `Graphics.GetAdaptationSpeed` / `SetAdaptationSpeed` | `()` / `(up, down)` | `up, down` in EV per second (each clamped 0–100; **default `1, 3`**) |
| `Graphics.GetBloomActive` / `SetBloomActive` | `()` / `(bool)` | `bool` |
| `Graphics.GetBloomDirtIntensity` / `SetBloomDirtIntensity` | `()` / `(value)` | `number` (≥ 0, **default `0`**; see *Bloom*) |
| `Graphics.GetBloomDirtTexture` / `SetBloomDirtTexture` | `()` / `(path)` | `string` or `nil`: the lens dirt image (`nil` or `""` clears it; see *Bloom*) |
| `Graphics.GetBloomIntensity` / `SetBloomIntensity` | `()` / `(value)` | `number` (≥ 0) |
| `Graphics.GetBloomQuality` / `SetBloomQuality` | `()` / `(name)` | `"Low"` / `"Medium"` / `"High"` / `"Custom"`: which buffer size it runs at (**default `"Medium"`**; `"Low"` / `"Medium"` / `"High"` take the running preset's values, `"Custom"` the ones beside it; names are case-insensitive, an unknown one raises an error listing them; see *Quality presets*) |
| `Graphics.GetBloomResolutionDivisor` / `SetBloomResolutionDivisor` | `()` / `(n)` | `number`: the `Custom` buffer is the view's size over this (clamped 1–4, **default `2`**) |
| `Graphics.GetBloomScatter` / `SetBloomScatter` | `()` / `(value)` | `number` (clamped 0–1, **default `0.7`**): how far the glow spreads (see *Bloom*) |
| `Graphics.GetBloomThreshold` / `SetBloomThreshold` | `()` / `(value)` | `number` (≥ 0) |
| `Graphics.GetChromaticAberrationActive` / `SetChromaticAberrationActive` | `()` / `(bool)` | `bool` (**default `false`**) |
| `Graphics.GetChromaticAberrationIntensity` / `SetChromaticAberrationIntensity` | `()` / `(value)` | `number` (clamped 0–1, **default `0.3`**) |
| `Graphics.GetColorLookup` / `SetColorLookup` | `()` / `(path)` | `string` or `nil`: the user LUT file (a `.cube`, or a Unity strip `.png`; `nil` or `""` clears it; see *Color Lookup*) |
| `Graphics.GetColorLookupContribution` / `SetColorLookupContribution` | `()` / `(value)` | `number` (how much of the LUT applies, clamped 0–1, **default `1`**) |
| `Graphics.GetContrast` / `SetContrast` | `()` / `(value)` | `number` |
| `Graphics.GetCustomEffects` / `SetCustomEffects` | `()` / `({names})` | array of baked postfx module names, in run order (**default empty**; empty with no active volume) |
| `Graphics.GetDefaultOption` / `SetDefaultOption` | `(name)` / `(name, bool)` | `bool`: the project's default for an option |
| `Graphics.GetDefaultQuality` / `SetDefaultQuality` | `()` / `(name \| nil)` | `string` or `nil`: the preset a player with no saved choice gets (`project.rusty`'s `"default"`; `nil` selects the middle one; an unknown name raises an error listing them; see *Quality presets*) |
| `Graphics.GetDefaultRenderScale` / `SetDefaultRenderScale` | `()` / `(scale \| "match_display")` | `number`, or `"match_display"` (`1 / Video.GetDisplayScale()`): the render scale that runs while the player has chosen none (`project.rusty`'s `"graphics"`, **default `1`**; not a positive number nor `"match_display"` raises an error; see *Render scale*) |
| `Graphics.GetDepthOfFieldAperture` / `SetDepthOfFieldAperture` | `()` / `(f_stop)` | `number`: Bokeh's f-stop, lower blurs more (clamped 1–32, **default `5.6`**) |
| `Graphics.GetDepthOfFieldFocalLength` / `SetDepthOfFieldFocalLength` | `()` / `(mm)` | `number`: Bokeh's focal length, longer blurs more (clamped 1–300, **default `50`**) |
| `Graphics.GetDepthOfFieldFocusDistance` / `SetDepthOfFieldFocusDistance` | `()` / `(metres)` | `number`: Bokeh's distance in focus, along the view axis (clamped to `0.1`–`10000`; `math.huge` is focus at infinity; **default `10`**) |
| `Graphics.GetDepthOfFieldGaussianEnd` / `SetDepthOfFieldGaussianEnd` | `()` / `(metres)` | `number`: where it is full (clamped ≥ 0; an end nearer than the start is drawn at the start, an instant edge; **default `30`**) |
| `Graphics.GetDepthOfFieldGaussianMaxRadius` / `SetDepthOfFieldGaussianMaxRadius` | `()` / `(value)` | `number`: the full blur's width (clamped 0.5–1.5, **default `1`**) |
| `Graphics.GetDepthOfFieldGaussianStart` / `SetDepthOfFieldGaussianStart` | `()` / `(metres)` | `number`: where the Gaussian blur starts (clamped ≥ 0, independent of the end, as in Unity; **default `10`**) |
| `Graphics.GetDepthOfFieldMode` / `SetDepthOfFieldMode` | `()` / `(name)` | `"Off"` / `"Gaussian"` / `"Bokeh"` (**default `"Off"`**; names are case-insensitive, an unknown one raises an error listing them; see *Depth of field*) |
| `Graphics.GetDepthOfFieldQuality` / `SetDepthOfFieldQuality` | `()` / `(name)` | which working resolution it blurs at (**default `"Medium"`**; `"Low"` / `"Medium"` / `"High"` take the running preset's values, `"Custom"` the ones beside it; names are case-insensitive, an unknown one raises an error listing them; see *Quality presets*) |
| `Graphics.GetDepthOfFieldResolutionDivisor` / `SetDepthOfFieldResolutionDivisor` | `()` / `(n)` | `number`: the `Custom` blur runs at the view's size over this (clamped 1–4, **default `2`**) |
| `Graphics.GetExposure` / `SetExposure` | `()` / `(ev)` | `number` (EV): the configured exposure, in both modes (the adapted EV in `Automatic` is the dev-only `Debug.GetAdaptedExposure`; see *Automatic exposure*) |
| `Graphics.GetExposureCompensation` / `SetExposureCompensation` | `()` / `(ev)` | `number` (clamped −10–10, **default `0`**) |
| `Graphics.GetExposureLimits` / `SetExposureLimits` | `()` / `(min_ev, max_ev)` | `min_ev, max_ev` (each clamped −10–10, `max_ev` ≥ `min_ev`; **default `-6, 6`**) |
| `Graphics.GetExposureMode` / `SetExposureMode` | `()` / `(name)` | `"Fixed"` / `"Automatic"` (**default `"Fixed"`**; names are case-insensitive) |
| `Graphics.GetFilmGrainActive` / `SetFilmGrainActive` | `()` / `(bool)` | `bool` (**default `false`**) |
| `Graphics.GetFilmGrainIntensity` / `SetFilmGrainIntensity` | `()` / `(value)` | `number` (clamped 0–1, **default `0.3`**) |
| `Graphics.GetFilmGrainResponse` / `SetFilmGrainResponse` | `()` / `(value)` | `number` (how much the grain fades in bright areas, clamped 0–1, **default `0.8`**) |
| `Graphics.GetFogBaseHeight` / `SetFogBaseHeight` | `()` / `(y)` | `number` (world height, **default `0`**) |
| `Graphics.GetFogColor` / `SetFogColor` | `()` / `(r, g, b)` | `r, g, b` (linear, each clamped ≥ 0) |
| `Graphics.GetFogDensity` / `SetFogDensity` | `()` / `(value)` | `number` (per world unit, clamped ≥ 0, **default `0.02`**) |
| `Graphics.GetFogEnd` / `SetFogEnd` | `()` / `(units)` | `number` (clamped ≥ 0, **default `100`**; linear mode only) |
| `Graphics.GetFogHeightFalloff` / `SetFogHeightFalloff` | `()` / `(value)` | `number` (clamped ≥ 0, **default `0`** = uniform) |
| `Graphics.GetFogMode` / `SetFogMode` | `()` / `(name)` | `"Off"` / `"Linear"` / `"Exponential"` / `"ExponentialSquared"` (**default `"Off"`**; names are case-insensitive) |
| `Graphics.GetFogStart` / `SetFogStart` | `()` / `(units)` | `number` (clamped ≥ 0, **default `10`**) |
| `Graphics.GetFxaaActive` / `SetFxaaActive` | `()` / `(bool)` | `bool` (**default `true`**) |
| `Graphics.GetGainWheel` / `SetGainWheel` | `()` / `(r, g, b, offset)` | `r, g, b, offset`: the Gain wheel, as the Lift wheel |
| `Graphics.GetGamma` / `SetGamma` | `()` / `(value)` | `number` (display-gamma tweak, **neutral `1.0`**, clamped ≥ 0.01) |
| `Graphics.GetGammaWheel` / `SetGammaWheel` | `()` / `(r, g, b, offset)` | `r, g, b, offset`: the Gamma wheel, as the Lift wheel. Not `GetGamma`, the display-gamma tweak |
| `Graphics.GetHistogramPercent` / `SetHistogramPercent` | `()` / `(low, high)` | `low, high` (clamped 0–100, `high` ≥ `low`; **default `10, 90`**) |
| `Graphics.GetHueShift` / `SetHueShift` | `()` / `(degrees)` | `number` (clamped −180–180, **neutral `0`**) |
| `Graphics.GetLensFlareActive` / `SetLensFlareActive` | `()` / `(bool)` | `bool` (**default `false`**; runs only while bloom does; see *Lens flare*) |
| `Graphics.GetLensFlareChromaticAberration` / `SetLensFlareChromaticAberration` | `()` / `(value)` | `number` (how far the flare's red and blue split, clamped 0–1, **default `0.5`**) |
| `Graphics.GetLensFlareGhostCount` / `SetLensFlareGhostCount` | `()` / `(n)` | `number` (ghosts per bright pixel, clamped 0–8, **default `4`**) |
| `Graphics.GetLensFlareGhostIntensity` / `SetLensFlareGhostIntensity` | `()` / `(value)` | `number` (clamped ≥ 0, **default `1`**) |
| `Graphics.GetLensFlareHaloIntensity` / `SetLensFlareHaloIntensity` | `()` / `(value)` | `number` (clamped ≥ 0, **default `0.5`**) |
| `Graphics.GetLensFlareIntensity` / `SetLensFlareIntensity` | `()` / `(value)` | `number` (the whole flare's strength, clamped ≥ 0, **default `1`**) |
| `Graphics.GetLensFlareStreakIntensity` / `SetLensFlareStreakIntensity` | `()` / `(value)` | `number` (horizontal streaks, clamped ≥ 0, **default `0`** = none) |
| `Graphics.GetLensFlareTint` / `SetLensFlareTint` | `()` / `(r, g, b)` | `r, g, b` (linear, each clamped 0–1, **default white**) |
| `Graphics.GetLiftWheel` / `SetLiftWheel` | `()` / `(r, g, b, offset)` | `r, g, b, offset`: the Lift wheel (colour each clamped 0–1, offset −1–1, **neutral `1, 1, 1, 0`**) |
| `Graphics.GetMotionBlurActive` / `SetMotionBlurActive` | `()` / `(bool)` | `bool` |
| `Graphics.GetMotionBlurIntensity` / `SetMotionBlurIntensity` | `()` / `(value)` | `number`: Unity's *Intensity*, the shutter fraction (clamped 0–1, **default `0.5`**, a 180° shutter) |
| `Graphics.GetMotionBlurMaxLength` / `SetMotionBlurMaxLength` | `()` / `(value)` | `number`: Unity's *Clamp*, the longest streak as a fraction of the view's height (clamped 0–0.2, **default `0.05`**) |
| `Graphics.GetMotionBlurQuality` / `SetMotionBlurQuality` | `()` / `(name)` | which tap count it runs at (**default `"Medium"`**; `"Low"` / `"Medium"` / `"High"` take the running preset's values, `"Custom"` the ones beside it; names are case-insensitive, an unknown one raises an error listing them; see *Quality presets*) |
| `Graphics.GetMotionBlurSamples` / `SetMotionBlurSamples` | `()` / `(n)` | `number`: the `Custom` taps (clamped 2–32; the clamp is in the shared authoring op) |
| `Graphics.GetOption` / `SetOption` | `(name)` / `(name, bool)` | `bool`: the player's graphics option (see *Player options*; **default**: the project's default for it, `true` unless `SetDefaultOption` changed it) |
| `Graphics.GetOptionNames` | `()` | array of every option name, alphabetical (a menu's order) |
| `Graphics.GetPostParam` / `SetPostParam` | `(name)` / `(name, value)` | a custom effect's runtime param: `number`, or an array for a vector param (the effect's baked default until set; the block's catalog default with no active volume, where a set raises an error) |
| `Graphics.GetQuality` / `SetQuality` | `()` / `(name)` | `string`: the running quality preset's name (one of the project's, case-insensitive; an unknown one raises an error listing them; `nil` when the project has none; see *Quality presets*) |
| `Graphics.GetRenderScale` / `SetRenderScale` | `()` / `(scale)` | `number`: the scene's resolution as a factor of the surface's, the one running (clamped 0.1–2; **default**: the project's, `1` unless `SetDefaultRenderScale` changed it; see *Render scale*) |
| `Graphics.GetSaturation` / `SetSaturation` | `()` / `(value)` | `number` |
| `Graphics.GetShadowCascades` / `SetShadowCascades` | `()` / `(n)` | `number` (clamped 1–4, **default `4`**) |
| `Graphics.GetShadowDistance` / `SetShadowDistance` | `()` / `(units)` | `number` (world units, clamped ≥ 1, **default `100`**; the running preset's `sun_distance_scale` multiplies it, see *Quality presets*) |
| `Graphics.GetSsaoActive` / `SetSsaoActive` | `()` / `(bool)` | `bool` (**default `true`** on a volume; `false` with no active volume) |
| `Graphics.GetSsaoIntensity` / `SetSsaoIntensity` | `()` / `(value)` | `number` (clamped 0–4, **default `1`**) |
| `Graphics.GetSsaoQuality` / `SetSsaoQuality` | `()` / `(name)` | which samples and resolution it runs at (**default `"Medium"`**; `"Low"` / `"Medium"` / `"High"` take the running preset's values, `"Custom"` the ones beside it; names are case-insensitive, an unknown one raises an error listing them; see *Quality presets*) |
| `Graphics.GetSsaoRadius` / `SetSsaoRadius` | `()` / `(units)` | `number` (world units, clamped ≥ 0.01, **default `0.5`**) |
| `Graphics.GetSsaoResolutionDivisor` / `SetSsaoResolutionDivisor` | `()` / `(n)` | `number`: the `Custom` occlusion target is the view's size over this (clamped 1–4, **default `2`**) |
| `Graphics.GetSsaoSamples` / `SetSsaoSamples` | `()` / `(n)` | `number`: the `Custom` samples per texel (clamped 1–64, **default `8`**) |
| `Graphics.GetSsilActive` / `SetSsilActive` | `()` / `(bool)` | `bool`: screen-space indirect lighting (**default `false`**; see *Screen-space indirect lighting*) |
| `Graphics.GetSsilBounces` / `SetSsilBounces` | `()` / `(n)` | `number`: how many surfaces the light is followed off (clamped 1–5, **default `3`**; see *Screen-space indirect lighting*) |
| `Graphics.GetSsilIntensity` / `SetSsilIntensity` | `()` / `(value)` | `number`: how strongly the bounce lights a surface (clamped 0–4, **default `1`**) |
| `Graphics.GetSsilQuality` / `SetSsilQuality` | `()` / `(name)` | which samples and resolution it gathers at (**default `"Medium"`**; `"Low"` / `"Medium"` / `"High"` take the running preset's values, `"Custom"` the ones beside it; names are case-insensitive, an unknown one raises an error listing them; see *Quality presets*) |
| `Graphics.GetSsilRadius` / `SetSsilRadius` | `()` / `(units)` | `number`: the gather's reach, world units (clamped 0.1–10, **default `2`**) |
| `Graphics.GetSsilResolutionDivisor` / `SetSsilResolutionDivisor` | `()` / `(n)` | `number`: the `Custom` gather runs at the view's size over this (clamped 1–4, **default `2`**) |
| `Graphics.GetSsilSamples` / `SetSsilSamples` | `()` / `(n)` | `number`: the `Custom` samples per texel (clamped 1–32, **default `8`**) |
| `Graphics.GetSsrActive` / `SetSsrActive` | `()` / `(bool)` | `bool` |
| `Graphics.GetSsrAlgorithm` / `SetSsrAlgorithm` | `()` / `(name)` | HDRP's *Algorithm*: `"Approximation"` (**default**) blurs this frame's hits alone; `"PBRAccumulation"` also accumulates each pixel's reflection over the frames before, reprojected by the motion vectors (names are case-insensitive, an unknown one raises an error listing them; see *Screen-space reflections*) |
| `Graphics.GetSsrMinSmoothness` / `SetSsrMinSmoothness` | `()` / `(smoothness)` | `number`: HDRP's *Minimum Smoothness*, below which a surface keeps its probe or sky reflection (clamped 0–1, **default `0.7`**: reflects up to roughness 0.3, fully to 0.1; `0.3` reflects up to roughness 0.7, fully to 0.5; whole by smoothness 0.9 whatever the minimum; from `0.96` no surface reflects and SSR does not run) |
| `Graphics.GetSsrQuality` / `SetSsrQuality` | `()` / `(name)` | which march it runs (**default `"Medium"`**; `"Low"` / `"Medium"` / `"High"` take the running preset's values, `"Custom"` the ones beside it; names are case-insensitive, an unknown one raises an error listing them; see *Quality presets*) |
| `Graphics.GetSsrRayLength` / `SetSsrRayLength` | `()` / `(units)` | `number`: under `"Mixed"` tracing, how far a traced ray reaches, world units, HDRP's *Ray Length* (clamped 1–500, **default `80`**); past it the probe or sky |
| `Graphics.GetSsrRayMinSmoothness` / `SetSsrRayMinSmoothness` | `()` / `(smoothness)` | `number`: under `"Mixed"` tracing, the smoothness a surface needs for its misses to trace a ray (clamped 0–1, **default `0.7`**, roughness 0.3; read as never below `min_smoothness`, so it keeps the value asked for when that one moves) |
| `Graphics.GetSsrResolutionDivisor` / `SetSsrResolutionDivisor` | `()` / `(n)` | `number`: the `Custom` march runs at the frame's size over this (1 full, 2 half; clamped 1–4, **default `2`**); a near-mirror marches every pixel at any |
| `Graphics.GetSsrStepLength` / `SetSsrStepLength` | `()` / `(units)` | `number`: the `Custom` march's step, world units (clamped 0.05–2, **default `0.375`**) |
| `Graphics.GetSsrSteps` / `SetSsrSteps` | `()` / `(n)` | `number`: the `Custom` march's step count (clamped 1–256, **default `32`**) |
| `Graphics.GetSsrTraceDynamicObjects` / `SetSsrTraceDynamicObjects` | `()` / `(bool)` | `bool`: whether the `Custom` quality's `"Mixed"` rays also hit rigid moving objects (**default `true`**, as at every level of the seeded presets; see *Screen-space reflections*) |
| `Graphics.GetSsrTraceResolutionDivisor` / `SetSsrTraceResolutionDivisor` | `()` / `(n)` | `number`: the `Custom` quality's divisor of the frame's resolution `"Mixed"`'s rays trace at, whatever the march's own (1 full, 2 half; clamped 1–4, **default `2`**) |
| `Graphics.GetSsrTracing` / `SetSsrTracing` | `()` / `(name)` | HDRP's *Tracing*: `"RayMarching"` (**default**) marches the screen alone; `"Mixed"` also traces a ray against the scene, moving objects included, where the march misses (names are case-insensitive, an unknown one raises an error listing them; see *Screen-space reflections*) |
| `Graphics.GetSurfaceCacheActive` / `SetSurfaceCacheActive` | `()` / `(bool)` | `bool`: surface cache global illumination (**default `false`**; see *Surface cache global illumination*) |
| `Graphics.GetSurfaceCacheIntensity` / `SetSurfaceCacheIntensity` | `()` / `(value)` | `number`: how strongly the surface cache lights a surface (clamped 0–4, **default `1`**, the light as it is kept; `0` leaves none in place of the ambient) |
| `Graphics.GetSurfaceCachePatchSize` / `SetSurfaceCachePatchSize` | `()` / `(metres)` | `number`: the `Custom` patches' side in the first ring (0.25–2, **default `0.25`**; out of range raises an error naming it, as the three below do) |
| `Graphics.GetSurfaceCacheQuality` / `SetSurfaceCacheQuality` | `()` / `(name)` | which patches, rings, rays and resolution it runs at (**default `"High"`**; `"Low"` / `"Medium"` / `"High"` take the running preset's values, `"Custom"` the ones beside it; see *Quality presets*) |
| `Graphics.GetSurfaceCacheRays` / `SetSurfaceCacheRays` | `()` / `(n)` | `number`: the `Custom` rays a frame of a patch of the first ring in view, any other tracing half (a whole number, 1–16, **default `6`**) |
| `Graphics.GetSurfaceCacheResolutionDivisor` / `SetSurfaceCacheResolutionDivisor` | `()` / `(n)` | `number`: the `Custom` light is gathered on screen at the view's size over this (a whole number, 1–4, **default `2`**) |
| `Graphics.GetSurfaceCacheRings` / `SetSurfaceCacheRings` | `()` / `(n)` | `number`: how many `Custom` rings of patches, each reaching twice as far as the last (a whole number, 1–6, **default `5`**) |
| `Graphics.GetTaaActive` / `SetTaaActive` | `()` / `(bool)` | `bool` (**default `false`**; `false` with no screen camera; see *TAA*) |
| `Graphics.GetTaaAntiFlicker` / `SetTaaAntiFlicker` | `()` / `(value)` | `number`: HDRP's *Anti-Flicker*, how far a still pixel blinking under the jitter holds its history (clamped 0–1, **default `0.5`**, HDRP's; `0` holds nothing; see *TAA*, *Anti-Flicker* for what it softens) |
| `Graphics.GetTaaBaseBlendFactor` / `SetTaaBaseBlendFactor` | `()` / `(value)` | `number`: URP's *Base Blend Factor*, the history's share for a still pixel (frame influence is `1 - base`; clamped 0.6–0.98, **default `0.9`**; see *TAA*) |
| `Graphics.GetTaaContrastAdaptiveSharpening` / `SetTaaContrastAdaptiveSharpening` | `()` / `(value)` | `number`: RCAS strength, on the tonemapped image after the resolve (clamped 0–1, **default `0`**: no sharpen; see *TAA*) |
| `Graphics.GetTaaJitterScale` / `SetTaaJitterScale` | `()` / `(value)` | `number`: URP's *Jitter Scale* on the sub-pixel jitter (clamped 0–1, **default `1`**; see *TAA*) |
| `Graphics.GetTaaMipBias` / `SetTaaMipBias` | `()` / `(value)` | `number`: URP's *Mip Bias* on material-map sampling, added to the bias TAAU applies (clamped −1–0, **default `0`**; see *TAA*) |
| `Graphics.GetTaaQuality` / `SetTaaQuality` | `()` / `(name)` | `"VeryLow"` / `"Low"` / `"Medium"` / `"High"` / `"VeryHigh"` (**default `"High"`**, URP's; names are case-insensitive, an unknown one raises an error listing them; see *TAA*) |
| `Graphics.GetTaaVarianceClampScale` / `SetTaaVarianceClampScale` | `()` / `(value)` | `number`: URP's *Variance Clamp Scale*, the history box's half-width in deviations (clamped 0.6–1.2, **default `0.9`**; see *TAA*) |
| `Graphics.GetTextureBudget` / `SetTextureBudget` | `()` / `(mb)` | `number`: the megabytes of video memory textures may hold, the budget running (the player's choice, else the running preset's `texture_streaming.budget_mb`; **default `1024`**, `Medium`'s; a set below 64 is raised to 64; see *Texture budget*) |
| `Graphics.GetTonemap` / `SetTonemap` | `()` / `(name)` | `"Neutral"` / `"AgX"` / `"ACES"` / `"Reinhard"` / `"None"` (**default `"Neutral"`**; Unity's names; names are case-insensitive) |
| `Graphics.GetVignetteActive` / `SetVignetteActive` | `()` / `(bool)` | `bool` (**default `false`**; see *Lens effects*) |
| `Graphics.GetVignetteCenter` / `SetVignetteCenter` | `()` / `(x, y)` | `x, y` (screen uv, `0, 0` top-left, each clamped 0–1, **default `0.5, 0.5`**) |
| `Graphics.GetVignetteColor` / `SetVignetteColor` | `()` / `(r, g, b)` | `r, g, b` (linear, each clamped 0–1, **default black**) |
| `Graphics.GetVignetteIntensity` / `SetVignetteIntensity` | `()` / `(value)` | `number` (clamped 0–1, **default `0.3`**) |
| `Graphics.GetVignetteSmoothness` / `SetVignetteSmoothness` | `()` / `(value)` | `number` (falloff softness, clamped 0.01–1, **default `0.2`**) |
| `Graphics.GetVolumetricFogActive` / `SetVolumetricFogActive` | `()` / `(bool)` | `bool`: volumetric fog (**default `false`**; see *Volumetric fog*) |
| `Graphics.GetVolumetricFogAlbedo` / `SetVolumetricFogAlbedo` | `()` / `(r, g, b)` | `r, g, b`: the colour the fog scatters with (linear, each clamped 0–1, **default white**) |
| `Graphics.GetVolumetricFogAnisotropy` / `SetVolumetricFogAnisotropy` | `()` / `(g)` | `number`: where light scatters, `0` evenly, toward `1` onward (clamped −0.95–0.95, **default `0`**) |
| `Graphics.GetVolumetricFogBaseHeight` / `SetVolumetricFogBaseHeight` | `()` / `(y)` | `number`: world height below which the fog is at full density (clamped ±100000, **default `0`**) |
| `Graphics.GetVolumetricFogDepthExtent` / `SetVolumetricFogDepthExtent` | `()` / `(units)` | `number`: how far from the camera the froxels reach, HDRP's *Volumetric Fog Distance* (world units, clamped 4–1000, **default `64`**) |
| `Graphics.GetVolumetricFogGlobalLightProbeDimmer` / `SetVolumetricFogGlobalLightProbeDimmer` | `()` / `(value)` | `number`: how much of the scene's ambient the fog scatters (clamped 0–1, **default `1`**) |
| `Graphics.GetVolumetricFogMaximumHeight` / `SetVolumetricFogMaximumHeight` | `()` / `(y)` | `number`: world height at which the density has fallen to `1/e` (clamped ±100000, **default `50`**) |
| `Graphics.GetVolumetricFogMeanFreePath` / `SetVolumetricFogMeanFreePath` | `()` / `(units)` | `number`: HDRP's *Fog Attenuation Distance*, how far light goes before all but `1/e` is gone; shorter is thicker (world units, clamped 1–10000, **default `400`**) |
| `Graphics.GetVolumetricFogQuality` / `SetVolumetricFogQuality` | `()` / `(name)` | which froxel grid it runs (**default `"Medium"`**; `"Low"` / `"Medium"` / `"High"` take the running preset's values, `"Custom"` the ones beside it; names are case-insensitive, an unknown one raises an error listing them; see *Quality presets*) |
| `Graphics.GetVolumetricFogResolution` / `SetVolumetricFogResolution` | `()` / `(n)` | `number`: the `Custom` froxels across the view, `9/16` of it up (clamped 16–256, **default `160`**) |
| `Graphics.GetVolumetricFogSlices` / `SetVolumetricFogSlices` | `()` / `(n)` | `number`: the `Custom` depth slices (clamped 16–128, **default `64`**) |
| `Graphics.GetWhiteBalance` / `SetWhiteBalance` | `()` / `(temperature, tint)` | `temperature, tint` (each clamped −100–100, **neutral `0, 0`**; see *Colour grading*) |
| `Graphics.QualityPresets` | `()` | array of the project's presets, in order, each `{ name, ssao, ssr, ... }` with every value it holds (see *Quality presets*) |
| `Graphics.RemoveQualityPreset` | `(name)` | nothing; removes the project's preset of that name (an unknown one raises an error listing them) |
| `Graphics.ResetOptions` | `()` | nothing; every option back to the project's default |
| `Graphics.ResetRenderScale` | `()` | nothing; forgets the player's render scale, so the project's default runs again (see *Render scale*) |
| `Graphics.ResetTextureBudget` | `()` | nothing; forgets the player's texture budget, so the running preset's applies again (see *Texture budget*) |
| `Graphics.SetQualityPreset` | `(name, values)` | nothing; writes `values` (any part of a preset's, as `QualityPresets` lists them, `name` included when it is this one's) over the preset of that name, or adds it over the engine's values (a key a preset has not, or another `name`, raises an error) |

### Post effects

Each post effect is one module in every layer of the engine (#1467): its settings on
the volume (motion blur, FXAA and TAA on the camera, as Unity keeps them), its ops, its
`Graphics.*` functions, its Inspector section, its render functions or pass, and its
section below. They run in this order: depth of field, TAA, motion blur, the exposure
meter, bloom's chain and the lens flare over the HDR scene; then the composite, which runs
chromatic aberration, screen-space reflections, bloom's add, the lens flare's add and the
exposure on the HDR colour, then the grading LUT (white balance, Lift / Gamma / Gain, the color
adjustments, the tonemapper, the display gamma and the Color Lookup, baked into one
table), then the vignette and film grain on the display colour; then the custom
effects and FXAA (skipped on a frame TAA ran). On a camera that TAA upscales (a
render scale below 1, *TAA*) depth of field runs at the scaled size and everything
from TAA on at the output's. An effect that is off costs nothing and leaves the image
byte-identical; one left on at a zero strength draws the same image, but may still
run its passes (bloom at intensity `0` still runs its chain).

**Tweening.** Every numeric knob of an effect tweens by its path inside the effect's
settings, `Tween.To(volume, "Graphics.<effect>.<knob>", to, seconds)` on the volume
entity `volume`, through the same op as its `Graphics.*` function and the Inspector's
slider, so it clamps the same way (see [`Tween.md`](Tween.md)). Each section lists its
paths; a switch, a mode or a name does not tween.

<!-- effect: depth_of_field -->
#### Depth of field

**Depth of field** (#1445) is Unity URP's override, in its two modes. **Gaussian**
blurs only the background: nothing nearer than the **start**, ramping to the full
**max radius** (`1` is 12 px at 1080p) at the **end**; cheap, for menus and
cutscenes. **Bokeh** is a lens: a thin-lens circle of confusion from the **focus
distance**, the **aperture** (f-stop) and the **focal length** on a 35 mm sensor, so
both what lies nearer and what lies beyond the focus blur, with round bokeh, up to a
radius of 1/40 of the view's height. Near blur spreads over what is in focus behind
it; far blur never bleeds over a sharp foreground. Aiming down sights is a tween of
the focus: `Tween.To(camera, "Graphics.depth_of_field.focus_distance", 1.5, 0.2)`
(every numeric knob tweens as `"Graphics.depth_of_field.<knob>"`, the knob's field
name; see [`Tween.md`](Tween.md)). It runs first in the chain, on the HDR scene,
before motion blur, bloom and the grade (Unity's order). Each pixel's blur comes from
its depth along the view axis of **the camera that drew it** (so the focus is a plane,
as in Unity: a wall at the focus distance is sharp to its corners), and a viewmodel on
a `DepthOnly` overlay camera (a gun 0.6 m from its camera) stays sharp while the world
focuses far: an overlay camera's pixels are outside the world's focus. Only opaque
and cutout surfaces write that depth: a transparent viewmodel pixel (a muzzle flash,
scope glass) takes the blur of what lies behind it, while opaque viewmodel meshes
stay sharp. Its **quality** sets its cost, the working resolution it blurs at (the
seeded presets' `Medium` level: half resolution on the `Low` and `Medium` presets,
full on `High`; `Custom` takes the `resolution_divisor` knob); no preset turns it
off (see *Quality presets*). The player's `depth_of_field` option turns it off, and the editor's Scene view never runs
it. While it runs the view writes the velocity target its depths come from, as for
motion blur; mode `Off` costs nothing and draws exactly what no depth of field does.
The Inspector's **Depth of Field** section edits the same fields, and they are saved
with the scene. `Debug.Stats().gpu_passes.depth_of_field` times it.

Tween paths: `Graphics.depth_of_field.gaussian_start`, `Graphics.depth_of_field.gaussian_end`, `Graphics.depth_of_field.gaussian_max_radius`, `Graphics.depth_of_field.focus_distance`, `Graphics.depth_of_field.aperture`, `Graphics.depth_of_field.focal_length`.

<!-- effect: motion_blur -->
#### Motion blur

**Motion vectors** (#1435). A view whose base camera runs motion blur (it is on, and
the player's option allows it) also writes a per-pixel velocity buffer from its opaque
pass: each solid's motion since last frame, through its own last-frame transform and
skin, so an enemy running past a still camera moves in it and a viewmodel camera's
gun, turning with its camera, does not. Mesh particles ride the opaque pass and write
the camera's motion alone; transparent surfaces, sprite particles, ribbons, decals and
UI write none; the sky writes the camera's rotation. A first draw, a scene load, Play
or Stop, a switch of the main camera or a resize has no last frame, so nothing smears
across a cut; neither does a camera newly in the stack (a weapon switch's viewmodel
camera). A view running depth of field or SSR writes it too (SSR reads only its depths,
so SSR alone records no poses, #1526); no other frame pays for it.
`Debug.Stats().velocity_passes` counts the passes that wrote it.

**Per-object motion blur** (#1436) reads that buffer, so what blurs is what moved on
screen: an enemy running past a still camera, a swing, a ragdoll, and the world under
a turning camera, while a viewmodel camera's gun stays sharp. It is the
reconstruction filter shooters use (McGuire 2012, as refined for CoD: Advanced
Warfare): each pixel blurs along the longest motion near it, nearer surfaces smear
over farther ones and never the reverse, so a moving silhouette's blur reaches past
its edge onto the background behind it. A pixel's *streak* is its motion over one
frame times the camera's **intensity** (Unity's *Intensity*: the shutter fraction,
`0.5` a 180° shutter), at most the camera's **clamp** long (Unity's *Clamp*: a fraction
of the view's height), so a fast flick never smears the whole screen. **Samples** is
how many taps each pixel reads along it. A frame where nothing moved is
pixel-identical to motion blur off, and a frame with no motion history (the first, a
cut) blurs nothing. Like FXAA it is the camera's: it runs without a post-processing
volume. The editor's Scene view never blurs and writes no velocity, as Unity's
doesn't; the Game view and the player do. Depth ordering holds under a `DepthOnly`
overlay camera: each camera writes which camera of the stack drew a surface and its
depth along that camera's view axis beside its motion. A higher camera is in front whatever the
depths say, so a viewmodel camera's gun stays sharp even against a wall nearer to
the world camera than the gun is to its own; within one camera the nearer surface is
in front, so an enemy passing a wall smears over the wall at full strength. A surface
that was behind the camera last frame (a projectile past the player's head) writes no
motion. A render-texture camera drawn every N frames (`update_every`) blurs one
frame's worth of motion, not N. Bloom reads the blurred image, as in URP and HDRP. Its
cost is `Debug.Stats().gpu_passes.motion_blur`.

<!-- effect: exposure -->
#### Exposure

**Exposure** (#1444) is a plain HDR scale ahead of the grade, the image times
`2^ev`: in `"Fixed"` mode the volume's EV (`Graphics.SetExposure`), in `"Automatic"`
the metered one. A new volume starts `Fixed` at `0`.

**Automatic exposure** (#1444) is Unity HDRP's *Automatic Histogram*: eye
adaptation, so stepping from a dark corridor into daylight blinds you for a moment and
a dark room becomes readable once you're in it. With the mode `"Automatic"`, each frame
the renderer meters its view's HDR scene into a 64-bin log-luminance histogram (on the
GPU, from the scene downsampled to a quarter of its size, so every pixel counts by its
area and a small bright lamp doesn't flicker the exposure as the camera moves, and
weighted towards the centre of the picture, a corner counting a quarter as much as the
middle, as HDRP's *Center Weighted* metering does), averages the bins between the **low** and **high
percentiles** (the darkest and brightest pixels ignored), and computes the exposure
that brings that average to middle grey, plus the **compensation**, held to the
**limits**. The applied exposure eases towards it at **speed up** EV per second while
rising (the image brightening: into the dark) and **speed down** while falling (into
light). Every EV is the unit of the fixed `exposure` (the image is scaled by `2^ev`), so
a dark room meters a positive EV, daylight a negative one, and the limits bound the
exposure itself. Adaptation runs on **game time**: a paused game (`Time.timeScale = 0`)
holds its exposure, and a headless capture at tick N is reproducible. Outside Play it
snaps to the metered value every frame, so the editor shows the settled exposure; in
Play it snaps on a cut (the first frame, a scene load, Play or Stop, a switch of the main
camera, a resize). Each view meters itself: a render-texture camera adapts to its own
picture, never the window's. The exposure is applied before the grading LUT, like the
fixed one. `Graphics.GetExposure` returns the configured `exposure` in both modes,
never the adapted one: scripts run in the deterministic sim, and the adapted EV is read
back from the GPU (another GPU may meter a hair differently). An agent checking
adaptation reads it with the dev-only `Debug.GetAdaptedExposure()`, a frame or so late
(exactly, in a headless capture). There is no player
option for it; the exposure is the developer's look. The Inspector's **Color
Correction** section edits the same fields, and they are saved with the scene. A new
volume starts `Fixed`.

Tween paths: `Graphics.exposure.fixed_ev`, `Graphics.exposure.automatic.min_ev`, `Graphics.exposure.automatic.max_ev`, `Graphics.exposure.automatic.compensation`, `Graphics.exposure.automatic.speed_up`, `Graphics.exposure.automatic.speed_down`, `Graphics.exposure.automatic.low_percent`, `Graphics.exposure.automatic.high_percent`.

#### Lens effects

**Lens effects** (#1439) are Unity's **Vignette**, **Chromatic Aberration** and
**Film Grain** overrides, built into the volume (they were authored `Shader.Bake`
blocks before). Each is off until its `active` flag is set; its strengths then start
at a visible `0.3` (Unity's start at `0`). They run inside the composite, in Unity's
order: **chromatic aberration** splits green and blue outwards along the radius from
the screen centre, three taps on the HDR image before the grade, growing with the
squared distance so the centre stays clean; the **vignette** fades the graded image
towards its `color` with the distance from its `center`; **film grain** is last,
before the custom effects and FXAA: per-pixel noise scaling the colour, faded in the
highlights by `response`. The grain is seeded by the pixel and the game clock
(`Scene` shader time), so a capture at a given tick is reproducible and an
edit-mode capture (time `0`) is stable. An effect off (or at intensity `0`) costs
nothing and leaves the image byte-identical. The player's `vignette`,
`chromatic_aberration` and `film_grain` options gate them (*Player options*), and
the Inspector's **Lens Effects** section edits the same fields.

<!-- effect: chromatic_aberration -->
#### Chromatic aberration

Splits green and blue outwards from the screen centre, on the HDR image before the
grade; its **intensity** (`0`–`1`) is how far the channels split at the corners. The
player's `chromatic_aberration` option gates it. Tween paths: `Graphics.chromatic_aberration.intensity`.

<!-- effect: ssil -->
#### Screen-space indirect lighting

**SSIL** (#1750, Godot 4's SSIL; HDRP's SSGI in its cheap form) gives realtime light
one to five bounces off the surfaces on screen: a point light on a red wall tints the white
floor in front of it, a muzzle flash lights the corridor around it, a lit wall
colours the enemy beside it. It is **off by default**; a volume turns it on. Each
frame, before the base camera's opaque pass, a half-resolution pass (at the seeded
`Medium` level) gathers a cosine-distributed hemisphere of samples around each
surface point, sharing SSAO's depth prepass and sample pattern (it draws that prepass itself
when SSAO is off). Each sample lands on the surface on screen there and reads **last
frame's** light at that surface, reprojected through last frame's camera, faded by
distance over the last third of 1.5 × `radius`. Whether the two surfaces face each
other is a yes/no test, not a weight: past it, a wall turned 85° from the point gives
what a head-on wall gives, and the cosine comes only from how the samples are spread
over the hemisphere. A sample counts only where the two face each other, its surface
stands off this one's plane by more than SSAO's slope-scaled bias (so a flat floor
never lights itself) and nothing on screen stands between the two: three depth taps along the segment between them, so a lit wall's
top showing over a waist-high partition doesn't light the floor behind it.
A depth-aware blur, a temporal accumulate (90% history, rejected where a surface's
distance from the eye moved or its normal turned by more than about 25°, clamped to
the frame's own neighbourhood, so a light switched off is gone a frame after its last bounce; no
TAA needed) and a depth-aware upsample follow. The forward pass adds the result to
the **indirect diffuse** only, through the same `albedo × (1 − reflectivity) ×
(1 − metallic)` response (`reflectivity` the dielectric reflectance `Material.md`'s
`ior`, `specular` and the specular maps set, so 0.96 for the default 4 %) and SSAO as the ambient term: a metal takes none, and a transparent surface
or an overlay camera (a viewmodel) reads none.

**Bounces.** The volume's `bounces` (1 to 5, **default 3**, clamped; a scene saved without it
takes 3) is how many surfaces the light is followed off, set with `Graphics.SetSsilBounces(n)`. At 1, only what a lamp or a glow
lights directly passes light on, so a surface two hops from the lamp gets none of it. Above
1, each bounce is gathered from the one before it as **last frame** left it, times what the
surface there passes on: its diffuse colour, by the response and occlusion below and the
fog in front of it. So a green floor turns the light it hands to the wall green, a metal or
an unlit surface passes nothing on, and no surface passes on more than reached it. Every
bounce reads the same samples, and the blur, the accumulate and the upsample run once, on their
sum, so a bounce more costs texture reads and memory, not another chain of passes.
`intensity` scales that sum once: 2 doubles the light at any count. Each bounce reaches
1.5 × `radius` from the last surface, and only surfaces on screen take part. The light
takes a frame per bounce to build up, and is gone within one frame more than the count
after its lamp goes out. A changed count keeps the history, so it never flashes. The count
is the scene's own, in no quality preset. The Inspector's *Bounces* row and
`Graphics.SetSsilBounces` set it too, and the scene file keeps it.

**It never gathers light a bake already bounced.** What the first bounce reads of each pixel
is the share of its colour that is the **diffuse** direct light (with what comes through a
translucent surface) of lights **no lightmap bake took
in**, plus the emission of meshes no bake took in: not its indirect term (lightmap, light probe,
flat ambient or SSIL itself), not its environment reflection, and not a lamp's specular highlight.
So a highlight on a glossy surface draws no bright squares on what faces it, and a metal, which has
no diffuse light, passes on none of a lamp's. As Unity's
`Light.bakingOutput`, a lightmap bake records the lights it took in (every active
`Mixed` or `Baked` light above intensity 0, in the scene's lightmap set); their
bounce is in the lightmap, so SSIL leaves them out, until the next bake. A bake
also holds the emission of every active, static, unskinned mesh, lightmapped or
not (one at *Scale In Lightmap* 0 or with no UV2 still emits in it), so once a
scene has a bake no such mesh's glow is gathered; a mesh that isn't static (a
moving prop, an enemy's glowing parts) bounces its glow as ever. A light that moved since
still reads as baked, as in Unity; a light spawned since (a script's muzzle flash,
set `Realtime`, or a `Baked` one previewed before its bake) was never baked and bounces. So a lightmapped scene
whose lights were all baked brightens by **at most 0.5%** of its light with SSIL on
(the tests hold it for a `Baked` and a `Mixed` light; both measure 0), and so does a
scene lit only by flat ambient. A scene with no lightmap bake has no record: its
`Mixed` lights' bounce adds to what a light-probe bake stored for them. Unlit
surfaces and the sky feed nothing. The share is taken of the **fogged** colour, as
the fog takes it from the light, so fog never bounces more than the light under it.
It does tint the bounce, because the share is one number (below): a fogged pixel
passes on its fog's colour at its light's share, so under thick fog the bounce of a
red light turns almost the fog's grey (measured: green at 0.99 of red), at no more
than the light's own brightness. An authored
surface block that scales the colour per channel (`hit_flash`, `dissolve`, `tint`)
scales the share with it, as it scales SSR's reflection; one that isn't such a
scale (`toon_ramp`, `hologram`, `desaturate` above 0) feeds nothing, and the light one adds of its own
(`fresnel_rim`, `emissive_boost`, `pulse_glow`) is not gathered.
**Limits of the record.** It is per light, not per surface: one lightmapped prop
makes the bake record every active `Mixed` light, so those lights feed SSIL
nowhere, even over surfaces no lightmap holds their bounce for (too little light,
silently); a dynamic light meant to bounce is spawned after the bake or set
`Realtime`. A `Mixed` light placed at intensity 0 is not recorded, so a flash a
script raises later bounces; one baked lit and dimmed to 0 since stays recorded.
**The share is one number per pixel**, measured by the brightest channel, and it scales the drawn
colour, highlight and all. Under a highlight the bounce keeps the brightness of the diffuse light
(by its brightest channel) but is tinted toward the highlight's colour: a white one on a green
floor passes on some red and blue. A pixel
lit by both a baked red light and a realtime green one passes on its whole colour
at the green's share, so some of the baked red bounces a second time. Above one bounce the share
is kept in 15 dithered steps, beside what the surface passes on, in 16 a channel. The source is
the base camera's HDR colour right after its opaque pass, before SSR, translucents,
overlay cameras, bloom, the grade and the UI.

A cut (a scene load, Play or Stop, a camera switch), a resize or a change of
resolution divisor leaves it no history: that frame adds nothing, and the bounce
builds back over the next frames. A change of sample count, `radius` or `intensity`
keeps the history, which the accumulate blends over within a few frames, so a
tweened knob never flashes. **A single headless frame shows no bounce**: render a
few frames of the same view (four, and one more for each bounce past the first, is plenty) before a screenshot is read. Bake
captures and the shader preview never run it; a render texture's camera runs it in
its own view when its `post_fx` is on. With TAA on (#1702), each frame is drawn
jittered and SSIL rebuilds and reprojects its points through that frame's jittered
camera, so last frame's light is read where it was drawn; the sub-pixel shift moves
its samples by under a texel at half resolution, which the accumulate averages like
its own noise, and TAA's resolve runs after, over the lit image. **Budget**: a target of 1.5 ms at 1080p, half resolution, **not yet measured** (`Debug.Stats().gpu_passes.ssil` times it;
lavapipe has no timer). Its **quality** sets the samples and resolution (see
*Quality presets*):
the seeded `Medium` preset gathers 6, 8 or 12 samples at half resolution at its
`Low`, `Medium` and `High` levels (the `Low` preset 4, 6 and 8; the `High` preset 8
and 12 at half, 16 at full), and `Custom` gathers `samples` at `resolution_divisor`.
With the surface cache on too, it adds only what is smaller than a patch (*Surface cache
global illumination*, **Beside SSIL**).
The player's `ssil` option gates it.
Tween paths: `Graphics.ssil.intensity`, `Graphics.ssil.radius`.

<!-- effect: surface_cache -->
#### Surface cache global illumination
**Surface cache global illumination** (Unity 6.7's, for URP) is diffuse light that bounces
with no bake, for a scene too big to bake. It is **off by default**. It
lights what is within about 100 m of the camera, fading to the ambient by 120 m. Light goes on bouncing for as long as it lasts, from
directional, point and spot lights and from surfaces' own glow. The
`"SurfaceCache"` view mode (`Camera.md`) shows what it holds, and `"IndirectOnly"` what it lights.

**What it lights.** On an **opaque** surface with **no lightmap** its light takes the place of the
light probes' or the ambient's, under SSAO as they are, scaled by `intensity`. A lightmapped
surface keeps its page and draws as before. Metals take none, reflections stay the probes' and
SSR's, whose *Mixed* rays light what they hit by the cache (*Screen-space reflections*), and translucents, particles, fog, an overlay camera (a viewmodel)
and a render texture's camera keep the probes or the ambient. A streamed piece's **stand-in** is lit as
the piece is, so the light stays through their cross-fade; where the two lie apart, what the piece
uncovers starts from the ambient, as any surface that comes into view. A room or a shaded pavement the sky's rays barely reach is
**darker than under the flat ambient**, which lights through walls.

**Beside SSIL**, with both on, no light is counted twice and there is nothing to set. The cache
carries every bounce, near and far; a patch holds the mean of the light about it, and SSIL adds only
how a point differs from that mean: the brighter line where a lit wall meets the floor, the colour
under a small box. It may take light away as well as add it, so a room is as bright with both as
with the cache alone (within a thousandth in the tests' room and corner). SSIL then looks no farther
than one patch **where the point is** (0.5 m near the camera, 4 m in the last ring at `Medium`), nor
than its own `radius`, and its `bounces` past the first count only where the cache does not light.
Its `intensity` scales what it adds, and so does the cache's: at `SetSurfaceCacheIntensity(0)` SSIL
adds nothing where the cache lights. A lightmapped surface, which the cache leaves alone, keeps SSIL
as it is without the cache, less the later bounces off surfaces the cache lights. A cached surface
shows the cache's light alone in its first frame in view, and for as long as it comes at the camera
or leaves it by over some 1% of its distance a frame (4 cm at 4 m, so a crate at 3 m/s and 60 frames
a second): SSIL looks for it where it stood. Either can come or
go in play: SSIL gives way pixel by pixel as the cache's light arrives, and takes over again within
some 20 frames when it is turned off. **Smaller patches do more for the picture than SSIL beside
larger ones**: on lavapipe, against patches of 6 cm, SSIL took 5% off the error of 0.5 m patches
among small boxes and 16% off that of 1 m patches by a sunlit wall, and nothing in a plain room,
where halving the patches took off two fifths to two thirds of it in each.

**Whether to run both:** leave SSIL off beside the cache unless a scene of small things shows the
difference. At 1080p on an RTX 2060 it costs 1.2 ms of GPU time there in a room and 1.9 ms in a `city` street,
2 to 3 ms of the whole frame, and changes about 1% of the pixels in the room and 0.1% in the street
(by more than 2 of 255, the cache at `Medium`). The cache at `High` without SSIL costs less than at `Medium` with it.

The surfaces the camera sees are divided into **patches**: a patch is one side (of six) of one
cell of a grid about the camera. **Rings** of them nest there, each reaching twice as far with cells
twice as long. The numbers here are the `Medium` level's (*Levels*, below), four rings: 0.5 m cells to 15 m off (along the farthest axis), then 1 m to 30, 2 m to 60 and 4 m to 120.
Over the last fifth of each its light blends into the next ring's, and the last ring's into the probes' or the
ambient's, so no edge shows. **A surface that changes ring starts from the light it had** and sharpens
over the next second, so neither walking up to a wall nor off it drops its light. One side of a cell holds
**up to six patches, one for each surface there**: the floor on both sides of a thin wall, or a wall and the
window set back in it. **A patch lights only what it could see**: it looks along eight ways of its own surface for
the walls about it, one way every second frame (every fourth where no camera sees it), and nothing past one of
them takes its light. A pixel of each 8×8 tile asks for its
patch each frame, so a surface that comes into view is wholly patched within 64 frames (128 where two
rings blend), and one of many pixels at once. A ray that lands where no patch is asks for one too, behind the camera as well
(past the first ring, in the next one's larger cells),
which takes only a slot no other holds and gives way to
any the camera asks for. A patch of the first ring the camera sees traces four rays a frame over its
hemisphere, any other two (a look for a wall is two short ones more), and one of the two farthest rings no camera sees only every fourth frame, so far
light off screen changes more slowly. Each keeps two means of what they bring: a recent one, a tenth of it new each frame, and a settled one over about four
seconds, which is what lights the surface. A fifth ray traces an earlier one again, the brightest
met in each quarter of the hemisphere in turn. Where that ray brings something else, the settled
mean gives way by how much of the surface's light that source carries, and one more ray is traced
again, a dimmer one, to see whether the rest of the light went with it. Where the two means part by
more than the rays' noise, the settled one starts over. **A light put out or swapped for another colour is
followed in frames, near and far alike**: what a surface gets straight from what it lit is 95% gone in 5 frames, and
in a closed hall, where light goes on bouncing, four fifths of the old light is gone in 10 frames and over nine tenths
in 30, all but one patch in twenty within an eighth of the others. A small light where it is most of
what lights the surface goes as fast; a still view stays still. A light **dimmed by less than about a third**
eases over a second or more instead. A small lamp switched off in a **well-lit** place eases out over a second or two, and
the rest of the light hardly moves. The few rays of the first frames show as **soft blotches after a
large change**, which smooth out over the next seconds. A source that lights up, or a dim one that
goes out beside a brighter, eases in or out over the settled mean's seconds instead where few of a
patch's rays meet it.

At half resolution (the level's) each pixel then gathers the patches around it, which is blurred and brought up to
full size, each surface keeping its own light up to the edge where it meets another; one too thin to
hold a half-resolution pixel takes what is nearest in depth, and among parts packed as close as pipes or seats
far off, the light of whatever there faces the camera. **The light follows a normal map** (and
a detail map's or a decal's bend), as a directional lightmap's does: the cache keeps which way it mostly comes from,
and the relief that leans to it is brighter, up to twice, the rest dimmer. A surface with none, and SSIL's part, take the
geometry's normal. **It falls back to the probes or the ambient, never to black**, where no
patch is held yet: on the first frame, after a cut, a resize or a turn, settling over the next ten or
so frames, and past the last ring. A patch missing or new in one ring shows the next ring's light until it settles.

A ray that lands on a surface brings back what the directional lights (shadowed by a ray each), the
lamps and the surface's own glow send, and **the light the patch there keeps**, so each frame adds a
bounce. A surface sends back at most nine tenths of what its patch keeps, so a closed white room
settles, at up to ten times its first bounce. Where no patch is held yet, or past the last ring, the ray
brings the first bounce alone. An unlit surface sends its colour, and one with a lightmap what its page
holds, which has its bounces and the lamps baked into it already.
**Point and spot lights** are picked two a hit, the brighter there the more often, and shadowed by a
ray where they cast shadows, so a hundred lamps cost about what ten do. A mesh whose
*Cast Shadows* is `"Off"` ([`Light`](Light.md#cast-shadows)) stops neither that ray nor a
directional light's, so a lamp inside such a bulb bounces as it lights; a `"ShadowsOnly"` one stops
both and is itself never hit. Each 8 m of the world
lists the 32 brightest that reach it, and past about 64 m of the camera each 16 m, to about 128 m (longer cells, and farther, where a `Custom` cache reaches past that); a dimmer or farther one lights
surfaces but bounces nothing. An **Area** light bounces only from a page, as it lights only through
a bake. **Small glowing objects** (what a ray can hit, below, within a metre of its middle, by its
material's `emissive`; not one hit as its *Ray mesh*, which has no glow) are aimed at by a ray of
their own, so a bulb or a sign does not flicker; an unlit
material's colour is not. The wall by a bulb is lit as a whole patch would be: closer to it than half a cell, its
glow is softened, more so the farther the camera, whose cells are larger. A glow as long as a cell, a tube along a wall, is not.
A ray that meets nothing brings the scene's ambient from that direction,
so an open floor keeps the ambient it would take anyway. Opaque objects are
hit, **moving ones where they are this frame** (those the base camera's `culling_mask` draws, so not a viewmodel's own), whether SSR's *Mixed* tracing hits those or not
(`trace_dynamic_objects`), and a tree as a still shape of it, its *Ray mesh* ([`Mesh`](Mesh.md)), which the engine makes unless you name one. A door that shuts or a crate that
lands blocks at once, and the patches it covers light nothing about it from their next looks, within 16 frames. A moving
thing carries its light with it into new cells. A **skinned** character takes the light and neither blocks nor
bounces any, as in Unity. The rays go through the GPU's ray tracing hardware
where it has it, else through a shader, to the same light. **A wall of 10 cm holds light back** to about 60 m from the camera; in the last ring's 4 m
cells up to a tenth of a lit room's light can show in a dark one along such a wall, and a wall of no thickness (one
plane seen from both sides) may leak anywhere. A cell with more than six surfaces on one side leaves the rest to the
next ring, then to the probes or the ambient.

**Levels.** `quality` picks them, from the running preset (*Quality presets*): `High` where a volume names none. The seeded `Medium` preset's are

| level | `patch_size` | `rings` | `rays` | `resolution_divisor` | pool | patches and rays a frame down a `city` street | held at 1080p |
|---|---|---|---|---|---|---|---|
| `Low` | 1 m | 3 | 4 | 3 | 6,144 | 6,144 and 21,000 | 86 MB |
| `Medium` | 0.5 m | 4 | 4 | 2 | 16,384 | 16,384 and 36,000 | 118 MB |
| `High` | 0.25 m | 5 | 6 | 2 | 20,480 | 20,480 and 57,000 | 134 MB |

All three reach 120 m: `Low` leaves out the ring of the smallest patches, so light by a corner or a
small thing is softer, and `High` adds one of smaller. Walking the streamed full-size `city`
at 1080p on an RTX 2060 the cache takes 1.8 ms of GPU time at `Low`, 3.5 at `Medium` and 4.6 at `High`. The seeded `Low` preset runs `Low`, `Low`
and `Medium` for the three levels, and `High` runs `Medium`, `High` and `High`. **`Custom`** takes the volume's own
`patch_size` (0.25–2), `rings` (1–6), `rays` (1–16) and `resolution_divisor` (1–4), which start as the table's `High`: it reaches
`30 * patch_size` metres in the first ring and twice as far in each after, fading over the last fifth. A number out of its
range is refused with the range, by `Graphics.*`, a component write and a preset; a scene file's is held
to the range as it loads. Each ring adds 13 MB of tables and 4,096 patches to
the pool, half as many where `patch_size` is 1 or more; the rays and the resolution change no patch.

**A level changed while it runs never drops the light.** Other rays or another resolution show on the
next frame, over the same patches. Another `patch_size` or `rings` makes new patches, which fill
unseen for 96 frames while the old ones go on lighting the view, then take their place: until then the
cache holds the memory and does the work of both. So does a quality preset selected, or a camera switched to one at
another level. A scene load, Play, Stop or a resized window starts over at the level then set.

The pool holds 16,384 patches at `Medium`. One no camera has seen and no ray met for 240 frames is given up;
with the pool full, those only rays met go first, then the longest unseen, and a view that needs more than the pool holds
leaves the rest of its surfaces without. The patches move with a floating-origin shift, go on
through an additive scene or a streamed piece that joins or leaves, and a new scene, Play, Stop or a resized
window starts them over. A piece blocks and bounces light from the frame it joins until the frame it leaves,
and what it lit follows as any change does; one that is out does neither: rays pass its stand-in, which is lit but blocks and bounces nothing. The same frames keep the same
light on the same machine, and no script reads it. **A single headless frame shows only the
fallback**: `Harness.Screenshot`'s `settle` draws the frames it needs (120 is plenty).

It runs for the screen's base camera alone: a render texture's camera and a bake hold none.
Where the scene's ray-traced tree is too big for the GPU it stays off, said once on the
console. On, it holds about 118 MB at 1080p at `Medium`, beside the ray-traced tree and the hit maps it shares
with SSR's *Mixed* tracing (`Debug.Stats().surface_cache_bytes`), and draws the depth prepass
where SSAO, SSIL or occlusion culling had not, the stand-ins in view in it, each drawn once more; off, nothing of it exists.
Its GPU time is `gpu_passes` `surface_cache`, `surface_cache_rays` and `surface_cache_screen`: 0.18, 0.63 and
0.99 ms at 1080p on an RTX 2060 in the full-size `city` while it had the first ring alone, and 0.37, 1.89 and 1.22 at `Medium`
in the streamed one. A moving object the rays can hit costs a rebuild of the movers'
small tree on each frame one moves (`Debug.Stats().ray_moving_rebuilds`).
The player's `surface_cache` option gates it.
Tween path: `Graphics.surface_cache.intensity`.

<!-- effect: volumetric_fog -->
#### Volumetric fog

**Volumetric fog** (#1703) puts light in the air: lamps get halos, a shadowed spot
casts a shaft with a dark side, a hall fills with haze. It is HDRP's *Fog* with
volumetrics (Frostbite's froxel scattering, as UE's *Volumetric Fog* and Godot 4 run
it), **off by default**; a volume turns it on. Its settings take HDRP's names and
defaults: `mean_free_path` (*Fog Attenuation Distance*, 400 m: shorter is thicker),
`albedo` (white), `anisotropy` (0, isotropic; toward 1 a lamp glows brighter looking
into it), `base_height` and `maximum_height` (full density below 0, falling to `1/e`
at 50 m), `depth_extent` (*Volumetric Fog Distance*, 64 m) and
`global_light_probe_dimmer` (how much of the ambient it scatters, 1). The distance and
height fog (`Graphics.SetFogMode` and its siblings) still draws under it.

Each frame, before the base camera draws, a compute pass lights a **froxel grid**
over the view (the quality's froxels across, `9/16` of that up, its slices deep,
exponential from half a metre to `depth_extent`): at a jittered point in each froxel
the fog's density, lit by the ambient (the light probes' where the scene has them,
read from a coarse 16×8×16 grid around the camera refilled only when the probes
change or the camera crosses into another cell, so a sealed room's air is as dark
as its probes; else the scene ambient), the live suns (the first through its shadow
cascades), the clustered point and spot lights through their shadows, and the
**`Baked` lamps unshadowed** (they reach surfaces only through the lightmaps, so a
lightmapped level gets its halos from here; each camera keeps the 64 that matter most,
32 per cluster, as for its live lights), each through Henyey-Greenstein's phase.
An Area light gives no halo yet. A `Baked` lamp's light is in the probes too, so
near probes it lights it also reaches the air as a soft, probe-wide glow under its
halo.
Each froxel keeps 85% of last frame's at the same world point, reprojected, so a
light that moves leaves under 5% of its old glow after 19 frames; a cut (a scene
load, Play or Stop, a camera switch), a resize or a change of grid starts over. A
second pass integrates the grid front to back, and every pass that fogs reads it:
opaque and transparent surfaces (decals with them), the sky (the whole volume) and
particles (per vertex). A surface's colour becomes `colour × transmittance +
in-scattered light`; an Additive surface is only dimmed and a Multiply one's tint
fades toward white, since what is behind them already carries that air. SSR's reflections and SSIL's bounce are dimmed by the same
fog the surface got, so neither adds light the fog took. World-space canvases and
trails take only the distance fog.

**Which cameras.** The base camera of a view. An overlay camera (a viewmodel) reads
none: at arm's length there is no air in front of a gun to speak of. A render
texture's camera runs its own when its `post_fx` is on; bake captures and the shader
preview never do. Off, nothing runs and no texture is read: the frame is the same
bytes as without the feature.

**Cost.** Its **quality** sets the grid (see *Quality presets*): the seeded `Medium`
preset runs 80, 120 or 160 froxels across with 48, 64 or 64 slices at its `Low`,
`Medium` and `High` levels (the `Low` preset 64×32, 80×48 and 120×64; the `High`
preset 120×64, 160×64 and 160×128), and `Custom` runs `resolution` × `slices`. Each
froxel grid is 8 bytes a froxel: 160×90×64 is 7.4 MB, and a view running it holds two
(this frame and its history) beside the renderer's one integrated grid. That grid
is sized for the camera that runs last, so a render-texture camera whose `Custom`
grid differs from the screen's makes it reallocate twice a frame: give both the
same grid. Expected to
take 0.5–1 ms at 160×90×64, **not yet measured**
(`Debug.Stats().gpu_passes.volumetric_fog` times it; `volumetric_froxels` counts the
froxels lit). The player's `volumetric_fog` option gates it.
Tween paths: `Graphics.volumetric_fog.mean_free_path`, `Graphics.volumetric_fog.anisotropy`, `Graphics.volumetric_fog.base_height`, `Graphics.volumetric_fog.maximum_height`, `Graphics.volumetric_fog.depth_extent`, `Graphics.volumetric_fog.global_light_probe_dimmer`.

<!-- effect: ssr -->
#### Screen-space reflections

**SSR** marches each smooth enough surface pixel's reflected ray against the scene and,
where it hits something on screen, puts that in place of the sky or reflection probe
the surface was reflecting. A surface reflects from its `min_smoothness` (HDRP's
*Minimum Smoothness*, smoothness being 1 − roughness; default 0.7, so roughness 0.3)
and all of it from 0.2 of smoothness above that (roughness 0.1 by default), or from
0.9 when that comes sooner (HDRP's default *Smoothness Fade Start*: a `min_smoothness`
of 0.8 fades in over 0.1); from 0.96, the smoothest any surface gets (roughness is at
least 0.04), no surface reflects and the view runs no SSR at all. It is weighted
by the material's Fresnel (its metallic and base colour) at the shading normal, its
SSAO and its fog. A rough surface reflects a blur (#1736, #2028): each pixel's hit is
averaged with its neighbours' over the disk the surface's GGX lobe spreads a
reflection across there (wider the further the reflected thing is from the surface,
HDRP's neighbour reuse made deterministic: the average reads mips of the hits), so a
satin floor shows a soft reflection of what stands on it and a mirror a sharp one,
and a rough reflection's silhouette fades across its blur instead of stepping where
one pixel's ray hits and its neighbour's misses (up to roughness 0.05 the hit is
read sharp at any resolution, widening to the full lobe by 0.1). Every pixel, whether
its own ray hit or missed, takes its blur from how far away the hits around it are on
average, those that reflect something counting most, spread by its own lobe and no
wider than that lobe spreads a hit at the march's reach. That average changes smoothly
across the frame, between two hits at different distances (a bottle in front of the
shelf behind it) as between a hit and a miss, so a reflection's outline is as soft as
its inside, its edge softens outwards too, and nothing inside it is drawn crisp; a
roughness map's detail, and a smooth surface beside a rough one, keep their own blur;
and a mirror's stays sharp. A contact reflection takes the average of what is around
it too: one as wide as a box standing on a satin floor stays tight against its foot
among a far wall's long rays, but one only a few pixels wide (a chair leg, a thin
post) on a rough floor (about 0.35 and up) with long rays all around it is blurred as
wide as they are, and fades to the probe reflection with them. The average counts only pixels on the
same surface (the same plane), so a reflection mostly neither fades at a surface's border nor bleeds onto the
surface beside it; it is an approximation, since each sample reads a mip texel half
the blur's radius wide, and in a band about that wide at a corner it does
(SSR holds a copy of the opaque image, an `Rgba16Float` frame, and the hits' two
pyramids, at 1080p about 22 MB each). That blur is this frame's alone under the default
*Approximation* algorithm (below), so a rough reflection of thin things (a row of bottle
necks a few pixels wide) changes shape from frame to frame as TAA's jitter moves them in
and out of the pixels: `"PBRAccumulation"` holds it still. A `receive_ssr` transparent reads
its hit sharp, with no such average. A hit fades by its
confidence (the screen's edge, wider the blurrier it is, and the march's last fifth of
reach) and a miss keeps the sky or probe reflection, so a weak hit falls back to it
without a seam. A hit on something brighter than a half float holds (an emissive past
65504) counts as a miss. A ray a normal map tilts below the surface's own geometry (a
rough, bumpy floor seen at a grazing angle) is a miss too, rather than reflecting the
floor it leaves: the hits around it may fill it, within its own lobe's blur, and where
none reach it keeps the probe reflection. The march (#2004) takes steps of at most `step_length`
and at most 1/64 of the screen's shorter side (1/`steps` of it for fewer than 64 steps,
so any count can still cross the screen's height), so it sees anything on screen wider
than that (a bottle, a pole) and spends its reach where the ray crosses the screen fast;
where a step goes behind the scene, or comes back out, it halves the step four times to
find where, so a reflected silhouette is drawn to the texel, not in stairs of a step.
A point counts as a hit only on a surface or up to 0.15 m behind it (or 2% of its depth,
for a floor seen near grazing): the depth holds only front faces, so a ray that meets
an object's unseen back is taken to hit it, and one that passes further behind it
marches on rather than smearing it. A hit whose blur on screen is wide (its cone's
radius past 4% of the screen's shorter side, gone by 12%: a long ray from a rough
surface) fades to the probe reflection, which an average over so wide a disk would
only approximate; a contact reflection (a short ray) keeps it. A material with `receive_ssr` off keeps its probe
reflection (see `Material.SetReceiveSsr`). It runs on the base camera's opaque image, right after its opaque
pass (HDRP's order): translucent surfaces, particles, ribbons and world canvases blend
over the reflection (a `Transparent` material with `receive_ssr` traces its own in
its pass, against that opaque image, sharp and so never below a smoothness of 0.7; see `Material.SetReceiveSsr`), depth of field and motion blur blur it, and a `DepthOnly` overlay
camera (a viewmodel) draws over it and gets none. An authored surface block that
restyles the colour scales the reflection with it (`hit_flash` at amount 1 shows
none); one that isn't a per-channel scale of it (`toon_ramp`, `hologram`, `desaturate`)
gets no SSR on an opaque surface. A `receive_ssr` transparent traces its hit before
its blocks run, so any block restyles its reflection with the rest of its colour.
Its GPU cost is `Debug.Stats().gpu_passes` `ssr` (the trace) plus `ssr_pyramids`
plus `ssr_resolve`. Where SSR is off the forward shader reflects
the sky or a reflection probe. Its **quality** sets the march (see *Quality presets*):
the seeded `Medium` preset marches 16, 32 or 64 steps at its `Low`, `Medium` and
`High` levels, reaching at most 8, 12 or 16 m (the `Low` preset 16, 16 and 32; the
`High` preset 32, 64 and 128, reaching 25.6 m; less where the ray crosses the screen
fast), and `Custom` marches `steps` steps of at most `step_length` world units. It also sets the
march's **resolution**, `resolution_divisor`: every preset marches each pixel at `High` and one
pixel in a 2×2 block at `Medium` and `Low`, as what a march costs is mostly its pixels (`Custom`
takes 1 to 4). The resolve still runs at full resolution: each pixel first takes the four
marched ones nearest it, only those on its own surface (within 2% of its distance from its
plane, and facing its way), so no reflection bleeds across an edge; one with none on its surface
keeps its probe or sky reflection, or its ray under `"Mixed"`, as where a march misses. A near-mirror (roughness up
to 0.05), whose reflected detail would soften, marches every pixel at any divisor, so a view full of
mirrors saves nothing. Under `"PBRAccumulation"` the marched pixel of a block moves each frame, in the
same order in a replay, so the frames it keeps gather them all; under `"Approximation"` it stays put,
and a tiny, very bright light reflected in a rough surface blinks more as the camera pans (about twice
as much for a 5-pixel bulb in a rough metal ceiling): `High`, or a divisor of 1, is the fix there.
A translucent's own march is not affected. No preset turns it off. The player's `ssr` option gates
it. A new volume starts with SSR on at the `Medium` quality.

Its **algorithm** (HDRP's *Algorithm*) is `"Approximation"` by default: each frame's
reflection is its own hits, blurred as above, and nothing is kept between frames.
`"PBRAccumulation"` (HDRP's *PBR Accumulation*) also blends each pixel's reflection with
its own of the frames before (this frame weighs a tenth, so about the last ten count),
found where the motion vectors say the pixel was (it turns them on, moving objects'
included, where TAA, motion blur and depth of field leave them off). A pixel starts over,
with this frame's reflection alone, where the camera reveals it (its history was written at
a distance off the one its surface stood at by more than 2%, plus what that surface's
distance changes over two of its pixels, so a far floor seen at a grazing angle keeps its
history under TAA's jitter), on a camera cut or scene change, after a resize and on the
first frame; and a pixel moving on screen weighs this frame more, all of it from 8 pixels a
frame (HDRP's *Speed Rejection*), so the reflection on a moving surface does not trail it.
A reflection that moves across a still surface (a hit object moving, a light coming on)
settles over those ten frames. It costs two more frames of history (an `Rgba16Float`
reflection and an `R16Float` distance each, at 1080p about 41 MB in all), the resolve's
reads of them, inside `ssr_resolve`, and the motion vectors where nothing else drew them;
the trace does not change but for which pixels it marches below full resolution.

Its **tracing** (HDRP's *Tracing*) is `"RayMarching"` by default: the march above,
alone. `"Mixed"` (HDRP's *Mixed*) also traces a ray against the scene where the
march missed, or its hit faded below full confidence, on a surface at least
`ray_min_smoothness` smooth (default 0.7; never below `min_smoothness`): it starts at
the surface along the same reflected direction and reaches at most `ray_length` world
units (HDRP's *Ray Length*, default 80), its hit fading out over that reach's last
fifth. So a glossy floor or a mirror reflects what is behind the camera, above the
screen or hidden behind something, where `"RayMarching"` shows the probe or the sky. A
ray sees only what the ray-traced scene holds: what an opaque material draws of a shown
object. The static ones are in one tree (see `Debug.Stats` `ray_tree_mb`); a moving
object is hit where it is this frame, through a second, small tree over those that are
not static, with the same reach, smoothness and resolution, and only where the screen's
base camera draws its layer, so a gun only an overlay camera draws is not hit. The quality's
`trace_dynamic_objects` decides that, for SSR alone (the surface cache's rays always hit them): on at every level of the seeded presets, and turned off
by a preset's field, or for `Custom` by `SetSsrTraceDynamicObjects(false)`. Off, a moving
object is reflected while on screen, through the march, and drops to the probe when off it, as
under `"RayMarching"`. What a moving object costs: that small tree rebuilt
on a frame one of them moved (`Debug.Stats` `ray_moving_rebuilds`), its mesh's tree built
once and written after the ones already held, and the tree's buffers grown when they run
out of room, rarely, as each growth leaves a quarter more (`ray_tree_growths`); the
static objects' tree is never rebuilt or uploaded again for it. A skinned mesh,
a material whose vertices move (wind, a vertex offset), a `Transparent` or `Cutout`
material, a trail and particles are never hit, but a mesh that names a *Ray mesh*
([`Mesh`](Mesh.md)), and a plant, which is given one, is hit as that shape, whatever its materials. A moving object's ray hit is shaded as a
static one's, and also shadows a ray hit's directional light, unless its *Cast Shadows* is
`"Off"` ([`Light`](Light.md#cast-shadows)); a `"ShadowsOnly"` one shadows it and is not hit. The resolve's history
follows the reflecting surface, not what it reflects, so under `"PBRAccumulation"` a fast
mover's reflection may trail. On the RTX 2060, `games/lab`'s moving objects add
0.05 ms to `gpu.ssr_rays` with hardware rays, and nothing above noise on the software path;
off, they cost an empty walk per ray. Its hit is shaded more simply than the forward pass shades the
surface. It takes the face's flat normal, with no smooth vertex normals and no normal map,
so a curved metal reflects in facets; it reads no occlusion map, no detail maps and no
decals; a directional light adds
only diffuse light, no specular highlight; and a directional lightmap adds no specular. An
unlit material's hit (a light's own mesh) is its unlit colour, unlit and reflecting
nothing, as it draws on screen. Otherwise its diffuse is the material's base colour (a base
colour map is read from a shared 256×256 copy with mips, at its UV0 and the material's
tiling, at a mip from the ray's footprint, so a far hit does not alias) times its mesh's
vertex colour where the material asks for it (`vertex_colors`), times its diffuse
share, `(1 - reflectivity) * (1 - metallic)`, times its light. Its specular is the
environment's: the reflection probes the object's own centre blends on screen (else the
fallback probe or the sky), read along the direction reflected about the hit's normal at
the hit's roughness and weighted by the forward pass's split-sum environment BRDF, so a
full metal reflects the probe or the sky tinted by its base colour, not black, and a
non-metal adds only its small dielectric reflection (its `ior` and `specular`; its
specular maps are not read). It is one bounce: no ray leaves the hit, so a metal seen in a
reflection never shows ray-traced reflections of its own. Its emission is added (its
emissive map included, read from the same copy at the same mip, as the forward pass masks
it). Its `metallic` and `roughness` are the ones the forward pass shades with, their maps
included, read from the same copy at the same mip; so a metal-roughness material whose
metallic map is 0 in places reflects lit there. The copy holds up to 256 maps,
or as many as the device's texture array has layers if fewer, base colour maps first, then emissive, metallic and
roughness ones: a map past that limit is not read, and its material's hit takes the scalar
alone. Its light is the lightmap at the
hit (every light's bounce and `Baked` lights' direct light, so an Area light, which
always bakes, is reflected in full), or its probe light without one, plus each `Mixed`
or `Realtime` directional light's direct light, shadowed by a ray against the same
scene or by the shadowmask where the scene bakes one. **With the surface cache off**, a `Mixed`
or `Realtime` point or spot light's direct light is not in a ray hit. **With the cache on**
(*Surface cache global illumination*, above), a hit with no lightmap takes the light the cache
keeps there, scaled by its `intensity`, in place of the probe light or the ambient, so a mirror
shows the bounced light the room has on screen: blended between the patches about the hit, and
giving way to the probes or the ambient where none is held or it is still settling, so
neither a scene load nor a resize makes it jump. And every hit takes the `Mixed` and `Realtime` point and
spot lights that reach it too, but one a lightmap already holds: all those its place in the world lists (the 32
brightest), each shadowed by a ray of its own, so a hit costs a ray more for every lamp that
could light it.
A reflection makes no patch: what only a mirror shows is lit once the cache's own rays have
met it. A lamp's highlight is in no hit. A ray hit is fogged by the
scene's height fog (*Fog*, below) as a march hit is, over the straight line from the
camera to the hit, so the two meet without a seam;
the volumetric fog is not in it, since its grid holds only the view's frustum and a ray
hit is mostly outside it. A ray hit then counts as a hit of the march, with its distance, so the resolve averages
the two alike: a reflection's edge between them has no seam. The rays trace at
`trace_resolution_divisor` of the frame's resolution, whatever the march's own `resolution_divisor` (the quality's: 2 at every level
of every preset, half, as HDRP's ray-traced reflections trace unless *Full Resolution* is
ticked; a preset's field or `Custom` sets 1), each ray shared by the pixels of its block
on the same surface (by depth and normal), so it does not bleed across an edge. A
`Transparent` surface with `receive_ssr` (`Material`) traces too (further than HDRP, whose
*Mixed* reads only its deferred G-buffer and whose transparents keep the march): where the
march over the opaque image falls short of full confidence, a ray from the surface, under the
same `ray_length`, `ray_min_smoothness` and shading as an opaque pixel's, and never below the
transparent's own floor of 0.7 smoothness. Its surface is drawn first, at the rays' size, by a
prepass of only the translucents that can reach `ray_min_smoothness`, so where two such
surfaces cover one pixel the nearest takes the ray and the one behind keeps its march alone.
A ripple that turns the reflection below the surface traces no ray there (as on an opaque
pixel), so water never reflects its own floor. One ray serves a block of pixels and nothing
averages them, so a ray is kept no brighter than the brightest of its eight neighbours', and
one none of them confirms is dropped: a lamp one ripple's ray alone reaches shows no dot.
The prepass, those rays and their bound are `gpu_passes` `ssr_transparent_rays`, their texels counted in
`ssr_ray_texels`; with no such translucent in view they do not run. A scene
whose ray-traced tree is too big for the GPU traces as `"RayMarching"`, said once on the
console. Where the GPU has ray tracing hardware, through Vulkan's ray queries, the rays ask it
instead of walking the tree in the shader: the same hits, culled face by face as the material
draws, with nothing to set. `Debug.Stats` `ray_tree_hardware` says which one runs, and `make
bench-scenes SET=render.hardware_rays=false` measures the shader's walk; in a running dev
build `Debug.SetHardwareRays(false)` swaps to it (`Debug.md`). A mesh's hardware structure is built once with its
tree and shrunk to the size it needs over the next frames, with the same hits; a moving object
rebuilds only the movers' small one. A mesh has one structure for each way the scene's materials draw
its faces, so a ray asks once whatever they are: a two-sided one holds its triangles twice, and a
`render_face` changed in play builds another by the next frame. If the driver fails to make them,
the shader walks from then on, said once on the console. Its cost is `Debug.Stats().gpu_passes` `ssr_rays` and its texels
`ssr_ray_texels`; a load whose volume traces `"Mixed"` builds the trees of the meshes a
ray may hit in its warm-up. Nothing of it exists under `"RayMarching"`.

What `"Mixed"` costs over `"RayMarching"`, measured with `make bench-scenes` at 1920×1080
on an RTX 2060 (26 views of each level, quality `High`; *heaviest* is the view that
costs most):

| level | divisor | mean | heaviest view |
|---|---:|---:|---:|
| tower-bar (a bar, a polished counter) | 1 | +1.91 ms | +7.62 ms |
| tower-bar | 2 | +0.89 ms | +3.22 ms |
| cozy-coffee (a café) | 1 | +0.77 ms | +1.51 ms |
| cozy-coffee | 2 | +0.55 ms | +0.85 ms |

Those are the shader's walk. What the GPU's ray tracing hardware saves over it, on the same
RTX 2060 (driver 610.57.04, a Ryzen 5 3400G), in scenes of primitives; one of dense meshes is
not measured. `make ray-scene`, one ray a pixel at 1920×1080 (*lean* finds the hit, *full hit*
also reads what it hit), with the same hit pixels on both paths:

| scene | shader, lean / full hit | hardware, lean / full hit | tree build, shader → hardware |
|---|---:|---:|---:|
| `lab` (44 instances) | 3.64 / 3.85 ms | 1.14 / 1.14 ms | 0.9 → 2.1 ms |
| `arena` at Dust2's size (815) | 4.00 / 4.15 ms | 1.00 / 1.00 ms | 2.2 → 2.5 ms |
| `city` at full size (49,986) | 4.84 / 4.98 ms | 1.31 / 1.26 ms | 84.7 → 101.5 ms |

In a frame the saving is smaller, since shading a hit costs the same. `make bench-scenes` on
`lab`, one run each way (the shader's run before and after the hardware's):

| `lab` | shader | hardware | shader again |
|---|---:|---:|---:|
| `ssr_rays`, mean | 1.306 ms | 0.838 ms | 1.287 ms |
| `ssr_rays`, worst camera's p95 | 5.035 ms | 2.388 ms | 4.935 ms |
| the GPU's whole frame | 8.853 ms | 8.350 ms | 8.834 ms |

The cost is the rays themselves (`ssr_rays`, and `ssr_transparent_rays` for the
translucents; the march, the resolve and the opaque forward pass do not move, and the
transparent pass reads up to eight more texels a pixel), so its levers are the ones that decide how many rays run and how far:
`trace_resolution_divisor`, `ray_min_smoothness` (fewer surfaces trace) and
`ray_length`, and `trace_dynamic_objects` (off, no ray walks the moving objects).
Tween paths: `Graphics.ssr.step_length`, `Graphics.ssr.min_smoothness`,
`Graphics.ssr.ray_min_smoothness`, `Graphics.ssr.ray_length` (a count, as `steps` and
`resolution_divisor` and `trace_resolution_divisor`, does not tween; nor do the `tracing` and `algorithm` names,
nor the `trace_dynamic_objects` switch).

<!-- effect: bloom -->
#### Bloom

**Bloom** bleeds the scene's bright parts into their surroundings, as Unity URP's
does, after Call of Duty's (Jimenez, SIGGRAPH 2014; #1700). A prefilter keeps the
light above the **threshold** (by a pixel's brightest channel, with a soft knee half
the threshold wide either side, as URP fixes it) into the first mip of a chain, at a
fraction of the view's resolution its **quality** picks from the running preset (the
seeded `Medium` preset's levels: a quarter at `Low`, half at `Medium` and `High`; the
`High` preset's `Medium` level is a third; `Custom` takes the `resolution_divisor`
knob; see *Quality presets*), so each level changes what the chain costs. A lower level
also widens the glow on screen (at a quarter every mip covers twice the pixels it
does at half), and at 4K
the 8-mip cap leaves the widest glow at half the screen share it has at 1080p. Past
half resolution the prefilter still writes at half and a resample takes that down to
the chain's size, so every scene pixel reaches the chain and a one-pixel spark moving
across the view keeps its glow. That costs the prefilter's 13 taps per half-size
texel (3.25 per scene pixel) at every level, plus the resample's 13 per first-mip
texel (1.4 per scene pixel at a third, 0.8 at a quarter); what a lower level saves is
in the chain below it, smaller at every mip, and its widest upsample. Each mip below is half the one
above, down to a few texels across (at most 8 mips), and the chain is blended back up,
each mip taking the **scatter**'s share of the wider glow below it (`0`: a tight glow,
`1`: a wide, soft one). The composite adds the result times the **intensity**, before
the exposure. The prefilter's Karis average weighs each box of texels down by its
brightness, which damps how far a lone specular sparkle spreads into the texels
around it (not its own glow). A NaN pixel is dropped; an infinite one is clamped to
65472 and still glows (or, where the driver's filtering makes it NaN, dropped), so
neither reaches the chain as inf or NaN. The chain is allocated the first frame a
view blooms and dropped when it stops, so bloom off costs nothing. It
reads the scene after depth of field and motion blur, so a moving highlight blooms
along its streak. The player's `bloom` option gates it. A new volume starts with bloom
on at intensity `1`, threshold `0.8`, scatter `0.7`.

**Lens dirt** (#1442) is Unity's *Dirt Texture* / *Dirt Intensity*: an image that
the bloom lights, so smudges on the lens show only where bright light reaches them
(`bloom × intensity × dirt × dirt intensity`, added with the bloom, as Unity adds it:
fading the bloom's intensity fades the smudges too). The image covers the screen
without stretching, centred, its overflow cropped, as Unity places it. It needs both
a **dirt texture** and a **dirt intensity** above `0`, and shows nothing while bloom
is off. The texture is loaded whenever a volume names one, even at a dirt intensity of
`0`, so tweening the intensity up never loads it mid-effect. A path that starts
`engine/` names a file the engine ships, wherever it is installed (the rule texture
recipes follow, `docs/api/Texture.md` *Image files*): `engine/textures/lens_dirt.png`
is the engine's own neutral smudges, for a game with no art of its own; an
`rt:<name>` render texture works too. A missing or unreadable file is logged once and
draws no dirt (a missing one is picked up when it appears, an unreadable one when it
is written again). A new volume starts with no dirt texture and a dirt intensity of `0`.
Tween paths: `Graphics.bloom.intensity`, `Graphics.bloom.threshold`,
`Graphics.bloom.scatter`, `Graphics.bloom.dirt_intensity`.

<!-- effect: lens_flare -->
#### Lens flare

**Lens flare** (#1443) is Unity URP's *Screen Space Lens Flare*: built from bloom's
prefiltered first mip (thresholded, before the chain spreads it, so the scatter
never reshapes it), so **every** bright pixel (the sun, a muzzle flash, a fire)
flares with no per-light authoring. Each bright pixel throws **ghosts** mirrored
through the screen centre (`ghost_count` of them, each at its own scale and lens
tint, so a light left of the centre ghosts on the right), a **halo** ring around the
centre, lit most by what is near it, and optional horizontal **streaks**, the
anamorphic lens's, the same share of the screen at every resolution. The whole is multiplied by the `tint` and the `intensity`, its red
and blue split by its own `chromatic_aberration`. It renders at half bloom's
resolution (a quarter of the view's) and the composite adds it right after bloom's
add, as URP's uber pass does: the exposure and the grade apply to it, and it never
blooms itself, is never reflected by screen-space reflections, nor split by the
volume's chromatic aberration.
**It runs only while bloom runs**, since it reads bloom's chain: bloom off, or the
player's `bloom` option off, means no flare. The player's `lens_flare` option gates
it. A new volume starts with it off; once on, four
ghosts, a halo at `0.5` and no streaks. A frame with nothing reaching bloom's soft
knee (half the threshold, `0.4` at the default `0.8`) is byte-identical with it on and
off, and a flare that can add nothing (no ghosts,
halo or streaks, or a black tint) costs no pass. Its GPU time is
`Debug.Stats().gpu_passes.lens_flare`. Tween paths: `Graphics.lens_flare.intensity`,
`Graphics.lens_flare.ghost_intensity`, `Graphics.lens_flare.halo_intensity`,
`Graphics.lens_flare.streak_intensity`, `Graphics.lens_flare.chromatic_aberration`.

#### Colour grading

**Colour grading** (#1440) is Unity URP's: **white balance** (temperature warms
towards yellow or cools towards blue, tint pushes towards magenta or green),
**Lift / Gamma / Gain** (three trackballs moving the blacks, the midtones and the
whites: the colour's hue tints that range, a grey colour tints nothing, and the
offset brightens or darkens it), a **hue shift** rotating every hue, and contrast
and saturation. Exposure stays a plain HDR scale ahead of all of it. Everything but
the display gamma acts on the scene's linear HDR colour, before the tonemap, in
URP's order: white balance, contrast, Lift / Gamma / Gain, the hue shift,
saturation; the display gamma acts on the tonemapped colour. The renderer bakes the whole grade and the tonemap into a 32³ lookup table
per view and grades each pixel with one read of it (tetrahedral interpolation, so a grey
reads only grey entries and stays exact under a tonemapper that mixes the channels); the table is rebaked only on
a frame where one of those knobs or the tonemap changed, which `Debug.Stats()`
counts as `grade_lut_bakes`. Each view grades with its base camera's volume, like
the rest of its post-FX. The Inspector's **Color Correction** section edits the
same fields, and they are saved with the scene.

<!-- effect: white_balance -->
#### White balance

Temperature and tint, each `-100`–`100`, neutral `0, 0`:
`Graphics.SetWhiteBalance(temperature, tint)`. Tween paths: `Graphics.white_balance.temperature`, `Graphics.white_balance.tint`.

<!-- effect: lift_gamma_gain -->
#### Lift / Gamma / Gain

Three trackballs, each a colour and an offset (`Graphics.Set{Lift,Gamma,Gain}Wheel`).
The offsets tween: `Graphics.lift_gamma_gain.lift.offset`, `Graphics.lift_gamma_gain.gamma.offset`, `Graphics.lift_gamma_gain.gain.offset`.

<!-- effect: color_adjustments -->
#### Color adjustments

Contrast and saturation (`0`–`2`, neutral `1`: Unity's `-100`–`100`) and the hue
shift (`-180`–`180` degrees, neutral `0`), all before the tonemap: Unity's *Color
Adjustments*. Contrast works as URP's does, in log space around the 0.18 grey card
(ACEScc under the ACES tonemapper, LogC under the others), so a moderate boost (`1.1`–`1.2`)
deepens the shadows without clipping dark surfaces to black, and contrast below `1`
flattens towards mid-grey rather than washing black out to a light grey.
Tween paths: `Graphics.color_adjustments.contrast`, `Graphics.color_adjustments.saturation`, `Graphics.color_adjustments.hue_shift`.

<!-- effect: tonemapping -->
#### Tonemapping

The operator that brings HDR to the display, and the display-gamma tweak after the
rest of the grade (#1701):

- **`"Neutral"`**, the default: Khronos PBR Neutral (Unity's mode of that name is the
  same idea). Colours below about 0.76 pass through 1:1 with their hue and saturation,
  so an author's albedo and light colours survive; brighter ones roll off to white
  along a line that keeps their hue, so a saturated orange lamp stays orange.
- **`"AgX"`**: Blender 4's and Godot 4.4's filmic curve, a log encoding of about
  16.5 EV around middle grey and a sigmoid; contrastier than Neutral, and bright
  saturated colours bleach towards white. The sigmoid runs per channel, so like ACES
  it turns a saturated orange towards yellow as it brightens: for warm lamps that
  must stay orange, use Neutral.
- **`"ACES"`**: Narkowicz's fit of the ACES film curve, at the original curve's
  exposure (his fit pre-exposes the input; rusty undoes that, so 1.0 maps to about
  0.67, not 0.8). Rich contrast, but applied per channel, so saturated highlights turn
  in hue (orange goes yellow) and clip to flat white-yellow.
- **`"Reinhard"`**: `c / (1 + c)` per channel, a soft, flat rolloff.
- **`"None"`**: clamp only, for debugging.

A volume saved without a mode reads as `"Neutral"`; one that saved `"ACES"` keeps it.
Contrast works in ACEScc under ACES and in LogC under every other mode (URP's split).

**Gamma** is a display-gamma *tweak*, not the output encode: the render target
(window, Game view, and headless screenshot alike) is sRGB and encodes linear →
display in hardware, exactly once (#415). `1.0` leaves the image untouched; `> 1`
lifts the midtones, `< 1` darkens them.

Tween paths: `Graphics.tonemapping.display_gamma`.

<!-- effect: color_lookup -->
#### Color Lookup

**Color Lookup** (#1441) is Unity's override of that name: a LUT a colourist
graded in Photoshop, DaVinci Resolve or Affinity and exported, applied last, on the
display colour after the tonemap and the rest of the grade, sRGB-encoded (as URP
applies it), and blended in by its **contribution** (`0` none, `1` all of it). Two
formats are read:

- **`.cube`** (Adobe's Cube LUT format, what Resolve and Photoshop export): a 3D
  table, `LUT_3D_SIZE` from `2` to `65` (`33` and `65` are Resolve's), with its
  `DOMAIN_MIN` / `DOMAIN_MAX` (or Resolve's `LUT_3D_INPUT_RANGE`), `#` comment lines
  and `TITLE`. A 1D LUT is refused.
- **A strip `.png`**, Unity's 2D layout, common in asset packs: `N` slices of
  `N × N` side by side, `N² × N` pixels (`256×16`, `1024×32`), blue by slice, red
  to the right and green upwards (the bottom row is green `0`).

Put the file under the project's **`assets/`** (`assets/luts/` is a good home) and
name it by its project-relative path, as a texture is named: `Graphics.SetColorLookup(
"assets/luts/warm.cube")`. Only there is it reloaded when an outside tool saves over
it (the editor watches `assets/`) and copied into an exported game; a file elsewhere
loads, but neither follows. The path is stored as written with `/` separators and
no leading `./`, so one file is one entry. The renderer folds it into the view's grading LUT, so it
costs a pixel nothing, and rebakes when the path, the contribution or the file
changes (a file saved over is read again). A missing or malformed LUT is logged
once, naming the file (and, for a `.cube`, the line), and grades as if none were
set. The Inspector's **Color Lookup** rows, at the end of **Color Correction**, edit
the same fields; the path is written when its field loses focus.

Tween paths: `Graphics.color_lookup.contribution`.

<!-- effect: vignette -->
#### Vignette

Fades the graded image towards its **colour** with the distance from its **centre**;
**intensity** is how strongly, **smoothness** how soft the falloff. The player's
`vignette` option gates it. Tween paths: `Graphics.vignette.intensity`, `Graphics.vignette.smoothness`, `Graphics.vignette.center.x`, `Graphics.vignette.center.y`.

<!-- effect: film_grain -->
#### Film grain

Per-pixel noise on the graded image, the last thing the composite draws, faded in
the highlights by its **response**; seeded by the game clock, so a capture at a tick
is reproducible. The player's `film_grain` option gates it. Tween paths: `Graphics.film_grain.intensity`, `Graphics.film_grain.response`.

<!-- effect: custom_effects -->
#### Custom effects

**Custom effects** (#397) are authored postfx modules — `Shader.Bake` with
`pass = "postfx"` (`Shader.md`) — run by the post chain, the way Unity's volume
stack runs custom post effects: damage vignettes, a low-health grayscale, CRT
scanlines on a menu camera.

```lua no-run
Shader.Bake({ pass = "postfx", name = "hurt",
  blocks = { { id = "damage_vignette", params = { color = {0.8, 0.0, 0.0} } },
             { id = "tint", params = { color = {1.0, 0.6, 0.6} } } } })
Graphics.SetCustomEffects({ "hurt" })   -- next frame: red-edged, reddened
Graphics.SetCustomEffects({})           -- off again
```

- **Order and placement.** The list runs in order, **after tonemapping and before
  FXAA**: on the display-referred image in `[0, 1]` that grades like these are
  designed for, and before anti-aliasing so an effect's own hard edges (scanlines,
  posterize bands) are smoothed like the scene's. Each entry is one fullscreen pass;
  names may repeat.
- **Names** are what `Shader.Bake` was given (the file is `<name>.wgsl` in the
  default authored-shader dir, `assets/shaders`). `SetCustomEffects` raises
  an error — and changes nothing — for an empty name or one that is a path (`/`,
  `\`, a leading `.`). A name not baked yet is accepted.
- **Fail-safe.** A module that is missing, fails to compile, or doesn't fit the post
  pass is logged once and **skipped**; the rest of the list still runs and the frame
  never goes black. Re-baking any module makes the renderer reload the list next
  frame, so a fixed or edited effect is picked up live.
- **What a module sees.** Binding 1 is the colour so far (binding 2 its sampler);
  binding 3 is **the previous frame's** result of this chain, for feedback effects
  (black on the first frame, after a resize and in a newly loaded scene; after the list
  was empty for a while, the last frame it ran); bindings 0, 4 and 5 are the post
  params, scene depth and skybox (the panorama as its file holds it, without the scene's
  exposure, rotation and tint; while `Lighting.SetSkybox` fades, the old one until the fade ends), as for the built-in passes; group 1 is the
  module's runtime params (see *Post params* below).
- **Where it lives.** The list is saved with the volume, and the Inspector's
  **Custom Effects** section (add by name, reorder, remove) edits the same field. No
  active volume, no custom effects.
- **Cost.** One fullscreen pass per effect, plus one copy that keeps the history
  (and, with FXAA off, one more that lands the result on screen). Its two
  targets (16 MB at 1080p, per view) are made when the scene's first effect runs and
  kept until another scene is drawn; an empty list costs nothing else.

**Post params** (#671) drive a custom effect's **runtime** block params per frame —
the strengths a game fades with gameplay (`*` in `Shader.md`'s postfx list):

```lua no-run
Shader.Bake({ pass = "postfx", name = "hurt",
  blocks = { { id = "damage_vignette", params = { color = {0.8, 0, 0} } } } })
Graphics.SetCustomEffects({ "hurt" })
function Update()
  Graphics.SetPostParam("damage_vignette.intensity", 1 - health / maxHealth)
end
```

- **Where they live.** On the active volume (`custom_effects.params`, saved with
  the scene like its other knobs), Unity's volume-profile overrides without the
  blending. A set is a uniform write the next frame packs — never a re-bake.
- **Names** are `"<block>.<param>"`, or `"<block>.<index>.<param>"` (the block's
  position in its recipe, required when it appears more than once) — the scheme
  `Material.SetShaderParam` uses. One name addresses the **whole list**: every
  listed effect whose recipe has that runtime param draws with the value.
- **Strict.** `SetPostParam` raises an error, and stores nothing, for a name no
  listed effect exposes at runtime (it names the culprit, says when the param is
  baked, and lists the runtime params there are), a wrong number of values (one
  number broadcasts to every lane), or no active volume. So list and bake the
  effect before setting its params. `GetPostParam` answers with the stored value,
  else the effect's baked default; with no active volume, the block's catalog
  default.
- **Tweening.** `Tween.To(volume, "Graphics.<name>", …)` eases a param of the
  volume entity `volume` over time (#661) — a damage vignette fading back to 0 —
  through the same check as `SetPostParam`; see [`Tween.md`](Tween.md).

<!-- effect: fxaa -->
#### FXAA

**FXAA** is the anti-aliasing pass at the very end of the chain, running on the
tonemapped image just before it reaches the screen. It is **on by default** — a
scene saved before the knob existed loads with it on, and so does a scene with no
camera component at all, which is why `GetFxaaActive` returns `true` rather than
`false` when there is no active camera. It has no quality knob (the player's `fxaa`
option can turn it off): a cheap fullscreen pass is exactly the anti-aliasing an
integrated GPU wants. Turning it off restores raw, stair-stepped
edges — useful for a pixel-art look, or for diffing screenshots. While the camera's
TAA runs, FXAA is skipped whatever `fxaa_active` says (see *TAA*).

<!-- effect: taa -->
#### TAA

**TAA** (temporal anti-aliasing, #1702) is the camera's other anti-aliasing,
**off by default** (as URP's camera is): it costs a history target and can ghost.
With `taa_active` on, every camera of the stack draws with its projection moved a
fraction of a pixel each frame (URP's Halton (2, 3) sequence), and a resolve after
depth of field and before motion blur (URP's order) blends this frame into the
view's history: last frame's image, reprojected through the motion vectors and
clamped into the current pixel's 3×3 colour range, then mixed in with URP's
defaults (the current frame weighs 0.1, the clamp spans the neighbours' mean ± 0.9
deviations, no texture mip bias). Thin edges stop crawling and sub-pixel
highlights stop sparkling under a moving camera; a still frame settles toward a
supersampled one.

Two rules go beyond URP's (#1846). **A moving pixel trusts its history less**:
its current frame weighs from 0.1 still up to 0.25 at 2 pixels of motion a frame
(Unity's Post-processing Stack v2 blends the same way), so a turning view stays
nearly as sharp as a still one. **A revealed surface drops its history** (FSR2's
depth test): the history keeps each pixel's distance from its camera, and where
a pixel now lies more than 10 % farther than everything last frame held around it
(a wall coming out from behind a pillar, a grunt stepping clear of a crate) the
history fades, gone at 25 %. So a reveal shows no smear of what covered it, even
when both are the same grey, which the colour clamp alone cannot tell apart. The
distance, not the depth along the view axis, so a fast flick of the camera is no
reveal. Across a camera stack the order decides: where a viewmodel's gun moves off
a wall the wall is a reveal, and where it arrives over one nothing is. A still
pixel blends as URP's except where it is on a locked line or where the *Anti-Flicker*
below holds one that keeps blinking (on by default; at `0` a still pixel off a line
blends exactly as URP's). These are
fixed constants for now. The distances cost each TAA camera half again its colour
history: 24 bytes a pixel, 50 MB at 1920×1080, before the Anti-Flicker's frames
(83 MB in all by default, below).

**A thin line keeps its light** (#2972, FSR2's *locks*). In some frames the jitter
misses a line about a pixel wide (an LED strip, a lit cable, a railing) and the colour
box then holds only what surrounds it, and URP's blend weighs a bright colour down, so
such a line used to dim, lose its bloom and break into dashes. A pixel found on a line
(both sides across it at least twice as dark, or both twice as bright, and the line
goes on along it) is locked: a bright one is averaged in light, as supersampling would,
and once the line has twice been missed and come back, its history is kept through the
frames that miss it. A line crossing pixels as the view moves brings its lock along. A pixel-wide emissive line
settles within a few percent of the 2× supersampled brightness, at native scale and at
`0.67` (lavapipe). The lock lets go once the line has gone unseen for longer
than the jitter hid it before: a pixel-wide line taken away or put out is gone within 2
frames, or 4 at `0.67`; one much thinner than a pixel can linger up to 8 frames, or 14 while TAA upscales.
A lock keeps the light the line had when it earned it, to within a stop, never light
gained since: a flash on a lit or pale line shows and goes as it would without the lock,
one or many (a 0.3-pixel line lit to 20 every 6 frames is at most 1.4 times as bright
between flashes as with no locks; lavapipe), and a light switched on earns its hold anew.
A dark line that stands off what is behind it by about 1 % of its distance (a cable 5 cm
off a wall 5 m away) also goes dark with each flash of automatic fire.
**What is not kept:** a thin bright line on or beside a depth edge (an LED strip flush on a
bar's front edge, one within a pixel or so of a pillar's outline) does not keep its lock, so
it looks as it does without locks: dim, with little bloom, and broken up when upscaled.
**What still glows:** a line lit again and again that, unlit, is within 2× of the brightness
of a surface it lies closer to than that, since nothing then shows it is there: lit to 20
every 6 frames, it stays between about 1 and 4 from the third flash on. A line a third of a
pixel thick lit every 2 or 3 frames does too, wherever it is. A light that brightens the
surface about as much as the line makes no line, so neither locks.
Never locked: a reactive pixel (below), one just revealed, a line moving against what
is behind it by more than a tenth of a pixel a frame (it would trail), a lone bright
dot (a glint), and any pixel at quality `VeryLow` or `Low`. There is no setting, and it
takes no memory of its own.

**Anti-Flicker** (#2228, HDRP's; on by default at HDRP's `0.5`). URP's colour box is the
current frame's own, so where some sub-pixel offsets give a patch a very
different value (a glossy SSR reflection near a small bright bulb, a specular
glint) the patch is its own box and each blink reaches the screen: a still view
flickers. With `taa_anti_flicker` above `0` (`0`..`1`), a **still** pixel that
keeps blinking holds its history's luma against the blinks: a blink is a change
undone on the very next frame, and once a pixel's blinks recur, its history's
luma may sit up to four times (at `1`; the setting scales it) its recurring
blinks outside the box, so they average away (on the case that found it, a still
view's worst blink drops from 26 levels to 11 at the default `0.5` and to 9 at `1`;
lavapipe). Its hue and saturation are the
clamp's, as URP's are, so a light turning from red to blue at the same
brightness shows the new hue as fast. **The hold is for a still view**: it
falls off as a pixel moves, from all of it at 0.05 pixels a frame to none at 2
(the ramp of *A moving pixel trusts its history less*, above). On the case that
found it, a panning view's worst one-frame blink at `1` against URP's (RTX
2060): a quarter of a pixel a frame, 8 levels against 13; half a pixel, 7
against 9; a pixel, 13 against 14; from 2 pixels a frame, the same as URP's. What it costs a pixel-a-frame pan: the image sits within 2 levels
of URP's, with no trail behind the bulb's edge. A revealed or reactive pixel is
never held. On (the default), each TAA camera keeps 16 bytes a pixel more (83 MB
in all at 1920×1080); at `0` the resolve is URP's but for the rules above, and costs
nothing more.

**What it softens**, measured on a still view (lavapipe; in rendered frames, so
the time scales with the frame rate): a one-frame flash repeated on a still pixel
shows fully its first two times. From its third, at the default `0.5`, flashes 6
frames apart show 30 % the third time, then about an eighth (12 %), and 10 frames
apart 70 %, then 58 %; at `1`, 6 frames apart about a tenth of themselves, and 10
frames apart 40 % the third time, then a quarter. A strobe, a flickering light, or a fast gun's flashes lighting a
wall or the viewmodel are softened so, the faster the more, and nearly removed at
`1`. A
lone change on a pixel that was not blinking (a light switched on, a single muzzle
flash, a shadow crossing a calm floor) is as sharp as URP's; on a thin line, some
repeated flashes linger (*A thin line keeps its light*, above). On a pixel already
blinking under the jitter (a textured surface, an edge; more of the image while TAA
upscales), a lone flash's end lingers: on a noise ceiling it sits a level or more
over URP's for 26 frames after the flash at `0.5` (25 at render scale `0.67`),
starting at 20 levels against URP's 9; at `1`, 31 frames (34), starting at 30. So
the default holds a still view (a held aim at glossy reflections, a menu scene)
and softens a fast gun's muzzle flashes on a wall from the third shot: a shooter
whose flashes and strobes are the point lowers it, or sets `0` for URP's resolve;
a view that still blinks at `0.5` raises it toward `1`.

Unity's camera has **one anti-aliasing mode**, so with both on, TAA runs and the
FXAA pass is skipped; `fxaa_active` keeps its value for when TAA is turned off. TAA
needs the velocity target, so a view running it pays for the motion-vector pass
too.

**Translucents are reactive** (#1845, FSR2's *reactive mask*). Transparent
surfaces, sprite particles and ribbons write no motion of their own, so the history
reprojects them with the surface behind them and averages a moving one with that
surface's past (a plasma ball loses its rim and swirl, and over a plain wall
trails). So where the view runs TAA they also write how much of each pixel they
laid down this frame, and there the frame weighs more again (the history's share
times `1 - reactive`, as FSR2): a surface blending over what is behind writes its
alpha (FSR2's recommendation; a refracting or absorbing one, which composites what
is behind it itself, writes 1), an additive one how much it brightened the pixel
(the largest channel of what it added, tonemapped by `x / (1 + x)`: an
approximation of FSR2's `GenerateReactiveMask`, which tonemaps the colour before
and after compositing, where the pass can't read what is under it), a multiplying
one how much it can darken it; all capped at FSR2's 0.9.

**A still translucent is not** (#2973): under `Auto` a mesh that looks as it did last
frame keeps its history, as `Off` does, so calm water and still glass do not shimmer
(at alpha 0.85 the mask would throw most of the history away each frame). It is still
when all of these hold, read on the CPU from the object and its material, never from pixels:

- neither the mesh (its pose, its bones, its vertices) nor the **camera's position**
  changed since the last frame. A camera that only turns or zooms counts as still; one
  that travels slides the surface over what is behind it, whose motion the history
  follows, so it would smear;
- nothing of its material changed: a script scrolling its offset, fading its alpha or
  driving a shader param makes it reactive on the frames it writes;
- its surface shader does not read game time (`uv_scroll`, `vertex_waves`, `pulse_glow`,
  … do, even at speed 0, so water that scrolls or waves stays reactive), and it shows no
  render texture;
- where it refracts or absorbs, nothing solid came or went in view, and none moved that could
  show through it (tested by bounds, so a mover close beside it can count; a `"Sphere"`, which
  bends to anywhere, counts every mover in view, and one with `ray_traced_refraction` every
  moving object a ray can hit, out of view too);
- where it traces SSR (`receive_ssr`, with SSR running), nothing solid in view moved, came or
  went, wherever it is on screen: the reflection may show it. Under `"Mixed"` tracing with
  `trace_dynamic_objects`, a moving object the rays can hit counts out of view too. So a
  reflecting pool calms once nothing around it moves;
- where an overlay camera (`DepthOnly`: a viewmodel) draws it, no camera under that one
  moved at all, a turn or a zoom included. One that refracts or absorbs there shows what
  those cameras drew, so it is reactive too while anything they draw moves, wherever it is
  on screen, or while they draw a particle, a ribbon, a world canvas or a translucent
  that is not still.

What moves behind a plain blended pane does not count: the pane keeps its history there
as `Off` does. One that writes its own motion is reactive as before, and so are particles
(mesh ones too) and ribbons.

`Material.SetReactive` and
`Particles.SetReactive` (`Auto`, the default; `Off`; `Full`, 0.9) override it,
where the draw shows (a `Full` sprite's transparent corners stay as `Off`): `Off`
for a surface that should keep its history while it or the camera moves, `Full` for
a fast effect. A level of an [`LODGroup`](LODGroup.md) in the middle of a cross-fade
writes nothing, still or moving and whatever its material's setting: the history is what
blends the fade's pattern. Ribbons are always `Auto`. A translucent drawn by a lower camera of
the stack never makes a higher camera's surface reactive (a window behind a
viewmodel's gun), even under the higher camera's own translucents (a muzzle flash
over the gun): a pixel keeps the topmost camera's reactivity, so a lower camera's
translucent under a higher camera's translucent gives up its own there. A solid-looking
translucent can instead write its own motion, `Material.SetWritesMotion` (HDRP's
*Transparent Writes Motion Vectors*): TAA, motion blur and depth of field then move
it as a solid, and its reveals drop the history as an opaque surface's do. Decals
move with the surface they are folded into and need neither. With no translucent
on screen nothing changes: the mask reads zero and every pixel resolves as before.
The mask costs 2 bytes a pixel at the scene's size (4 MB at 1920×1080), the
translucent passes one more blended target.

The first frame after a cut (a
scene load, Play or Stop, a camera switch, a resize, `Camera.ResetHistory()`) is the
current frame alone, so nothing of the last shot ghosts in. **A teleport is no cut by
itself** (no distance heuristic, as in Unity): after jumping the camera, call
`Camera.ResetHistory()` (`Camera.md`, *Teleports*), or the old view ghosts into the
new one wherever the history survives the clamp. The editor's Scene view never runs TAA (it keeps
FXAA); the Game view, the player and a render-texture camera with `taa_active` and
`post_fx` on do, each with its own history. The player's `taa` option can turn it
off.

**With a render scale below 1, TAA upscales** (TAAU, #1702; URP's STP and HDRP's
FSR2 do the same, at the same place): the scene renders at the scaled size and
TAA rebuilds the output-resolution image from the jittered samples of many frames,
instead of the bilinear upscale. It is sharper than the bilinear upscale in most
views and softer than native: `0.67` keeps shapes and edges clean and loses some fine
texture, `0.5` loses most of it. Thin lines stay whole at both, bright strips with their
glow (*A thin line keeps its light*, above); a fast camera move still softens a fence's
bars. Depth of field runs before it, at the scaled size; TAA then
upscales, and everything after it (motion blur, the exposure meter, bloom, the
composite with the grade, the authored effects) runs at the output's size on the
resolved image and writes the screen, so bloom, film grain, a screen-space pattern
and a HUD glass panel's backdrop blur see a stable image. FXAA is skipped. What the
scale saves is the scene's own shading (and depth of field); the chain after TAA
costs what it costs at the output's size. While it upscales, the jitter runs a
sequence of `8 × (1/scale)²` offsets (18 at `0.67`, 32 at `0.5`) and every
material map (albedo, normal, metallic, roughness, emissive, a surface block's mask
and the decals) reads with a mip bias of `log2(scale)`, so its detail matches the
output's pixels; the lightmaps and the ambient occlusion keep theirs. A
render-scale change, a resize and a move to a monitor of another density under
`"match_display"` start the history over: no ghost of the old size. At `1` (or
above, supersampling) it resolves at the scene's size as before. There is no filter
setting: with TAA on and a scale below `1` it upscales, and with TAA off the
bilinear upscale runs as it always did.

**Harness screenshots see one frame of it, not a player's settled image.** A
headless capture (`Harness.Screenshot`, `Harness.Render`) draws one frame per shot
through one kept view, and FXAA is skipped whenever the resolve ran. So with TAA on,
the first shot, and the first after any cut (another scene, Play or Stop, a shot at
another size), is the raw jittered frame: aliased, and shifted up to half a pixel.
Upscaling (a render scale below 1), it is that frame's 3×3 reconstruction at the
output's size: as soft as a bilinear upscale, and shifted too. Each later shot
blends 0.1 of its own frame into the history of the shots before it (upscaling,
0.1 times how near its nearest sample landed to the pixel), however many sim steps
apart they were, so two shots of an unchanged scene can differ. `Harness.Step` renders nothing, so
steps never settle it. A shot after a camera jump ghosts the last shot's view in
unless the jump is cut (`Camera.ResetHistory()`); `Harness.Screenshot(path, { settle
= n })` draws `n` frames with no sim step before the shot, so the history converges:
a still pixel keeps 0.9ⁿ of the old view, about 3% at 32 and 0.1% at 64. It draws
them only when the frame reads history at all (#2092, `Debug.Stats().history_passes`):
TAA, SSIL, the surface cache, the volumetric fog, an authored effect, motion vectors on a frame that is
not a cut, a shown render texture, or a shadow tile resize still pending. With none
of those, a settled shot is one render. A cut and a
settle give a player's settled image of the new view; a cut alone, the new view's
first frame. To compare shots pixel for pixel, or to judge a scene's edges, turn TAA off
for the capture (`Graphics.SetTaaActive(false)`: FXAA then runs, if it is on).

**Camera TAA settings** (#1847, URP's `taaSettings`). The resolve's strength is on
the camera, by URP's names and defaults, and HDRP's Anti-Flicker at HDRP's default;
the Inspector's Camera card edits the same
fields, saved with the scene. **Base Blend Factor** is the history's share for a
still pixel (frame influence `1 - base`; `0.9` is URP's 0.1 influence). A moving
pixel's weight (0.25, #1846) never drops below the still one's, so a low Base Blend
Factor never makes motion ghost more than stillness. **Variance Clamp Scale** is the
colour box's half-width in deviations (`0.9`). **Jitter Scale** scales the sub-pixel
offset (`1`). **Mip Bias** biases material-map sampling toward sharper mips (`0`,
added to the negative bias TAAU applies). The float ranges (Base Blend Factor
`0.6`..`0.98`, Variance Clamp Scale `0.6`..`1.2`, Jitter Scale `0`..`1`, Mip Bias
`-1`..`0`, sharpening `0`..`1`) are URP's Camera Inspector bounds, which every
setter here clamps to; URP's own script setters accept wider values. #1846's moving
and reveal rules stay fixed constants. **Anti-Flicker** (`0`..`1`, default `0.5`) is
HDRP's camera setting of that name; see *Anti-Flicker* above.

**Quality** (URP's `VeryLow`…`VeryHigh`, default `High`) picks URP's
`DoTemporalAA(clamp, motion, history, central)` for each level:

| Quality | Colour box | Motion | History | Current pixel |
|---|---|---|---|---|
| `VeryLow` | 5-tap cross, min/max | the pixel's own | bilinear | point |
| `Low` | 5-tap cross, min/max | frontmost of the 5-tap cross | bilinear | point |
| `Medium` | 3×3, variance clamp | frontmost of the 3×3 | bilinear | point |
| `High` | 3×3, variance clamp | frontmost of the 3×3 | 5-tap bicubic | point |
| `VeryHigh` | 3×3, variance, clipped toward the centre | frontmost of the 3×3 | 5-tap bicubic | re-filtered |

`High` is what the resolve always did. Where rusty differs from URP: a history that
reprojects off the image is dropped at every level (URP's `VeryLow` keeps it);
while TAA upscales, the box is always the 3×3 the reconstruction reads, narrowed
by the variance from `Medium` up; and rusty's reveal and reactive rules, and the
anti-flicker, run at every level, the thin lines' locks from `Medium` up.

**Contrast Adaptive Sharpening** (#1847, URP's TAA *Contrast Adaptive Sharpening*)
runs AMD's RCAS where URP does, in the final post pass: on the tonemapped image
after the composite and the authored effects, at the output's size, to counter
TAA's softness (and TAAU's at low scales). Bloom, the exposure meter and motion
blur read the unsharpened scene. Its strength is `0`..`1`; `0` (the default) runs
no pass and leaves the frame byte-identical, so a game turns it on only where it
wants it. It runs only on a frame TAA resolved.

Tween paths (the float knobs, through the camera entity): `Graphics.taa.base_blend_factor`, `Graphics.taa.variance_clamp_scale`, `Graphics.taa.jitter_scale`, `Graphics.taa.mip_bias`, `Graphics.taa.contrast_adaptive_sharpening`, `Graphics.taa.anti_flicker` (the quality, a mode, does not tween).

### Lighting settings

The volume also carries the sun's shadow cascades and the ambient occlusion, which
shape the lighting passes rather than the post chain, and the scene its fog.

**Sun shadows** are cascaded (#435): the camera's view, out to the **shadow
distance**, is split into `1`–`4` slices, each with its own shadow map fitted to it
and following the camera, so the first few metres get the sharpest shadow and a
caster anywhere in a level still casts. Past the distance shadows fade out over its
last tenth. The running quality preset multiplies the distance and sizes the maps
(`shadows`, *Quality presets*). Both knobs live on the main camera's post-processing component (the
Inspector's **Shadows** section edits the same fields; #1434) and are saved with the
scene, so an indoor level can spend its cascades on 40 m and an outdoor one on 150 m;
without an active volume on the main camera the defaults above apply. The cascades
follow the screen, and render-texture cameras sample the same maps. Each cascade costs one more depth pass for
the moving casters it holds (static casters are re-drawn only when a cascade moves, #355, which a turning sun does to all of them every frame, so its shadows never lag); one
that holds none is not redrawn while it stands still.

**Fog** (#437) is a **scene setting**, not a volume knob: it is saved with the
scene, edited in the Inspector's **Scene Settings → Fog** section (the same fields),
and the `Fog*` functions work whether or not the scene has a post-processing
volume. One shared shader function applies it to **every world-space pass** —
opaque and transparent surfaces, unlit surfaces, alpha-blended and additive
particles — and decals are part of the surface they mark (#638), so smoke and
bullet holes fade exactly like the wall behind them, and the sky blends to the fog colour at the horizon (fading out toward the
zenith) so fogged geometry never silhouettes against a clear sky. It runs in linear
HDR before post-FX; the in-game UI is never fogged.

- **Mode** sets how fog grows with distance past **start**: `Linear` ramps from
  none at `start` to full at `end`; `Exponential` is `1 − e^(−density·d)`;
  `ExponentialSquared` is `1 − e^(−(density·d)²)` (clear up close, then closing in
  fast). `Off` disables it everywhere.
- **Height**: below **base height** fog is at full thickness; above it, it thins
  by `e^(−falloff·h)`. A falloff of `0` is uniform fog; `0.2`–`1` pools it low, like
  smoke on a warehouse floor. The thickness is averaged along each view ray, so
  looking down into a fogged pit from above reads right.

The shader-authoring block `height_fog` (`Shader.md`) is a separate, per-material
*look*; every authored surface variant is fogged by the scene fog on top of it.
Fog is render-only, so it cannot affect the deterministic sim.

**SSAO** (screen-space ambient occlusion, #436) darkens the *ambient* light where
geometry crowds a point — the strip of floor at a crate's foot, the inside corner of
a room, the gap behind a door frame — which probes are too sparse to see. It touches
only the ambient term and the environment reflection, never the sun, a lamp or a
spotlight, so a lit wall stays lit; the reflection takes it as *specular occlusion*
(Frostbite's, as HDRP has it, #1697), so a glossy surface seen head-on is occluded
less than a rough one; it is computed before the forward pass, not over
the finished image, so fog (applied after lighting) fogs the occluded colour rather
than AO darkening the fog. **Radius** is how far (world units) another surface can be and
still shade a point; **intensity** is the strength (`0` none, `1` natural, up to `4`
exaggerated). The knobs live on the post-processing component (the Inspector's
**Ambient Occlusion** section edits the same fields) and are saved with the scene;
scenes saved before the knob existed load with it on. Each view runs its base
camera's AO, like the rest of its post-FX (*Post-FX is per view*, above); a camera
without an active volume runs none. A `DepthOnly` camera stacked on another (a
viewmodel) runs none of its own and its solids take no occlusion, as with Unity URP's
overlay cameras (#1497): a gun shading itself is not worth a full-screen pass.

Its **quality** sets its cost (see *Quality presets*): the seeded presets' `Medium`
level traces 8 samples per texel at half resolution on the `Medium` preset, 16 at
full on `High` and 6 at half on `Low`; `Custom` traces the `samples` knob at the
`resolution_divisor` knob's resolution. No preset turns it off. Each camera that runs it also draws its visible solids once more, depth only (a prepass into the
view's own depth, which the forward pass starts from where depth priming runs), runs a
25-tap depth-aware blur at the occlusion's resolution, and below full resolution one
depth-aware upsample to it (4 taps a pixel), as HDRP does (#1578): everything but the
prepass and the upsample scales with the divisor. The frame stats report it
(`ssao_samples`, the prepass inside `draw_calls` / `triangles`, and GPU time as
`depth_prepass`, `ssao` and `ssao_blur`; see `Debug`). `SetSsaoActive(false)` —
or intensity `0` — skips the occlusion, blur and upsample, and the prepass unless
something else still needs it: SSIL or the surface cache, or, where depth priming runs,
a camera the GPU culls, which then draws only its late set, or one that draws fewer
than 32 opaque instances (`Lighting.md`, *GPU occlusion culling*).

### Quality presets

Every post effect with a cost carries a **quality** on its camera or volume (#1522),
HDRP's model: `"Low"`, `"Medium"` or `"High"` take that effect's values from the
**running quality preset**, its row for that level, and `"Custom"` takes the values
authored beside it (SSAO's and SSIL's `samples` and `resolution_divisor`, SSR's `steps`,
`step_length`, `resolution_divisor`, `trace_resolution_divisor` and `trace_dynamic_objects`, the surface cache's
`patch_size`, `rings`, `rays` and `resolution_divisor`, bloom's and depth of field's `resolution_divisor`, motion blur's
`samples`, volumetric fog's `resolution` and `slices`). A new volume and camera start at `"Medium"`, the surface
cache at `"High"`. A preset never turns an
effect off: an effect a camera has on (and the player allows) runs, at the quality
its settings say. The Inspector shows each effect's quality, and its `Custom` fields
while it is `Custom`.

The presets are **the game's**, as Unity's Project Settings → Quality levels are:
`project.rusty` holds them under `"quality"`, in order, each a name and every
effect's values at the three levels, plus the one a player with no saved choice
gets (`"default"`, which `GetDefaultQuality` / `SetDefaultQuality` read and write;
without one, the middle preset):

```json
"quality": { "default": "Medium", "presets": [
  { "name": "Low", "ssao": { "low": { "samples": 4, "resolution_divisor": 2 }, … },
    "ssil": { … }, "surface_cache": { "low": { "patch_size": 1.0, "rings": 3, "rays": 4, "resolution_divisor": 3 }, … },
    "ray_traced_refraction": { "active": true, "steps": 32, "trace_resolution_divisor": 4, "ray_length": 80 },
    "ssr": { … }, "bloom_resolution_divisor": { "low": 4, "medium": 4, "high": 2 },
    "depth_of_field_resolution_divisor": { … }, "motion_blur_samples": { … },
    "volumetric_fog": { "low": { "resolution": 64, "slices": 32 }, … },
    "ui_blur_divisor": 4, "shadowmask_mode": "Shadowmask", "gpu_occlusion_culling": "Auto",
    "gpu_cluster_culling": false, "mesh_lod_threshold": 1.0,
    "texture_streaming": { "active": true, "budget_mb": 512 },
    "realtime_reflection_probes": { "active": true, "faces_per_frame": 1 },
    "shadows": { "active": true, "sun_resolution": 512, "sun_distance_scale": 0.5,
      "lamp_atlas_resolution": "auto", "lamp_distance": 30 } }, … ] }
```

A new project is seeded with `Low`, `Medium` and `High` (`Medium` first); the game may
edit, rename, add to or delete them, in the file or through `SetQualityPreset` /
`RemoveQualityPreset`, which write the file in the editor and the headless session
(in the player and `play` they change the running game only). `QualityPresets()` lists them with every
value; `SetQualityPreset(name, values)` writes only the values it names, and takes a
listed preset back whole:

```lua
Graphics.SetQualityPreset("Ultra", { ssao = { high = { samples = 48 } } })
Graphics.SetQuality("Ultra")   -- the player's menu entry
local p = Graphics.QualityPresets()[1]
p.ssao.low.samples = 5
Graphics.SetQualityPreset(p.name, p)
```

A preset in the file may name only some values, as `SetQualityPreset` may: the rest
are the seeded `Medium` preset's (a key a preset doesn't have is refused when the
file loads). The editor re-reads the presets from `project.rusty` at each Play and
before each write, so a hand edit to the file reaches the next Play, and a save
made from the editor (a build setting, another preset) keeps it.

`ray_traced_refraction` is what every material with that flag runs at ([`Material`](Material.md),
*Ray-traced refraction*): `active` (off, such a surface steps through the screen and traces
nothing), `steps` (1 to 256, the steps through the screen, which reach as far whatever their count;
32, 48 and 64 in the seeded `Low`, `Medium` and `High`), `trace_resolution_divisor` (1 to 4, the
rays' divisor of the frame's resolution: 4, 2 and 2) and `ray_length` (1 to 500 m, 80 in all
three; the last fifth fades). A number out of its range is refused, with the range.
`Graphics.SetQualityPreset("High", { ray_traced_refraction = { trace_resolution_divisor = 1 } })`
traces a ray for every pixel.

`realtime_reflection_probes` is Unity's *Realtime Reflection Probes* toggle (`active`) with a
per-frame budget (`faces_per_frame`, the face renders a frame does over every realtime probe,
a probe's whole prefilter counting as one more): the seeded `Low`, `Medium` and `High` hold 1, 2
and 2, which keeps a sliced update near 1 ms of GPU time a frame on an RTX 2060 at 128 texels
([*Realtime probes*](Reflection.md#realtime-probes) has the costs). `Graphics.SetQualityPreset("Low", { realtime_reflection_probes = {
active = false } })` stops them updating on `Low` ([`Reflection`](Reflection.md#realtime-probes)).

`SetQuality(name)` selects one (the editor's **Config** menu lists them too); the
running preset's values reach the renderer next frame, and bloom reallocates its
buffers when its divisor actually changes. `ui_blur_divisor` is the UI backdrop
blur's, which has no volume (a power of two). `shadowmask_mode` (#1695) is Unity's
`QualitySettings.shadowmaskMode`, one value per preset as Unity keeps it per quality
level, read only in a scene whose Mixed Lighting Mode is `"Shadowmask"`
([`Light`](Light.md), *Shadowmask*): `"Shadowmask"` (only dynamic casters draw a
`Mixed` light's realtime shadow, unless volumetric fog is on or the mask pages are
not bound yet, when every caster does; the seeded `Low` and `Medium`) or
`"DistanceShadowmask"` (every caster, within the shadow distance; the seeded `High`).
`Graphics.SetQualityPreset("High", { shadowmask_mode = "Shadowmask" })` sets it.
`gpu_occlusion_culling` (#1963) is Unity 6's *GPU Occlusion* toggle with a third value:
`"Off"`, `"On"`, or `"Auto"` (every seeded preset), where each camera turns it on while it
hides enough triangles, or a large enough share of its own, to pay for itself (*Auto*, there, #3182). It says whether a camera with
`use_occlusion_culling` culls the opaque meshes its GPU depth pyramid finds hidden ([`Lighting`](Lighting.md), *GPU occlusion
culling*). `gpu_cluster_culling` (#1968, `false` in every seeded preset) has that cull
also test a big static mesh's clusters one by one, so the part of it another wall
hides is not drawn ([`Lighting`](Lighting.md), *GPU occlusion culling*, *Per
cluster*). They are two switches: the first alone culls whole meshes, the second
does nothing on a camera the first leaves off, and both on gives the whole cull. `SetQualityPreset` writes only
the keys it names, so a preset that wants the whole cull names both:

```lua
Graphics.SetQualityPreset("High", { gpu_occlusion_culling = "On", gpu_cluster_culling = true })
```

The cull's own passes can cost more than the draws it saves, which is what `"Auto"` weighs;
name `"On"` or `"Off"` only where a measurement on the project's scenes beats it. `make bench-scenes` opens the project read-only and plays with its
`"default"` preset (the middle one without it); run it once as it is and once with
`SET="gpu_occlusion_culling=On gpu_cluster_culling=true"` (`docs/testing.md`, *an
override*): each row prints its change against the scene's last run. The cull
pays where `gpu_ms` and `renderer_ms` drop; `hiz_culled` and `cluster_culled` say
what it removed. The baked PVS reads neither switch. A new project writes its presets in full, so one
made while the key was `true` or `false` holds that, which no longer loads: write `"Auto"`,
`"On"` or `"Off"` in its `project.rusty`.

`mesh_lod_threshold` is Unity's *Mesh LOD Threshold*, in pixels (0 to 64; 1 in every seeded
preset): an imported mesh is drawn at the simplest of its generated levels
([`Assets`](Assets.md#generate-mesh-lods)) that strays from the full mesh by no more than this on
screen (and, on a polished material, turns a reflection by no more), measured at the height the scene is drawn at (so a lower render scale draws simpler
meshes), from the nearest point of the object's bounds. Each camera picks its own, once a frame. An
object goes back to a finer level only past 1.25 times the threshold, so one at the border does not
flicker. Shadows follow. An object may be held to a level or biased
([`Mesh`](Mesh.md#level-of-detail)). `0` draws every other mesh in full; higher is
cheaper, and shows its swaps. `mesh_lod_draws` and
`mesh_lod_triangles_saved` in [`Debug.Stats`](Debug.md) say what it does:

```lua
Graphics.SetQualityPreset("Low", { mesh_lod_threshold = 2 })
```

`texture_streaming` is Unity's `QualitySettings.streamingMipmapsActive` and
`streamingMipmapsMemoryBudget`: whether a material's textures give up mip levels when
memory is short, those their use on screen needs least first, and how many megabytes of
textures (streamed or not) may be resident at once ([`Texture`](Texture.md), *Mip
streaming*). Every seeded preset streams, with a budget of 512 MB (`Low`), 1024
(`Medium`, the default; more than Unity's 512) or 2048 (`High`). A player's choice
replaces the preset's (*Texture budget*):

```lua
Graphics.SetQualityPreset("Low", { texture_streaming = { budget_mb = 128 } })
```

`shadows` says how good shadows are and how far away they stop, for the whole game (#3245):

| Key | Meaning | `Low` | `Medium` | `High` |
|---|---|---|---|---|
| `active` | shadow maps at all, the sun's and the lamps' | `true` | `true` | `true` |
| `sun_resolution` | texels a side of each of the sun's cascades (a power of two, 256 to 4096) | `512` | `1024` | `1024` |
| `sun_distance_scale` | multiplies the volume's shadow distance (`SetShadowDistance`; 0.125 to 4) | `0.5` | `1` | `1` |
| `lamp_atlas_resolution` | the atlas point and spot lights share, URP's *Shadow Atlas Resolution*: `"auto"`, sized by the lamps and the card (below), or texels a side (a power of two, 512 to 8192) | `"auto"` | `"auto"` | `"auto"` |
| `lamp_distance` | metres from the camera past which a point or spot light draws no shadow (1 to 10000) | `30` | `60` | `100` |

Over the last tenth of `lamp_distance` a lamp's shadow fades out; past it the lamp lights
unshadowed and gives its atlas tiles back, so a far lamp's shadow costs nothing
([`Light`](Light.md), *Shadows*). **A far lamp without a shadow shines through walls**, so
`lamp_distance` should reach across the largest room seen at once. The sun's maps take
`32 × sun_resolution²` bytes, 32 MB at `Medium`, and an atlas of a given side `8 × side²`, 32 MB
at 2048. A change shows on the next frame, and only a map whose size changed is made
again (its static casters drawn anew that frame); `active = false` frees both. Rays trace their
own shadows (SSR's *Mixed*, the surface cache), which no key here changes, and a bake reads
none of them. A value out of its range is refused.

```lua
Graphics.SetQualityPreset("Low", { shadows = { lamp_distance = 45 } })
Graphics.SetQualityPreset("High", { shadows = { lamp_atlas_resolution = 4096 } })  -- fixed: 128 MB
```

**What `"auto"` gives** (#3343). In a window the atlas is the smallest size that holds the tiles of
every lamp that casts within `lamp_distance`, in view or not, and of those a realtime probe shows:
2, 4, 8 and so on to 512 MB. It is never more than a quarter of the video memory the card has free,
what the atlas holds counted as free. For lamps that want 8, 133 and 600 MB:

| Card, and what a game leaves free | 8 MB wanted | 133 MB wanted | 600 MB wanted |
|---|---|---|---|
| 1 GB, 700 MB | 8 MB | 128 MB | 128 MB |
| 2 GB, 1500 MB | 8 MB | 256 MB | 256 MB |
| 6 GB, 3600 MB | 8 MB | 256 MB | 512 MB |
| 12 GB, 10000 MB | 8 MB | 256 MB | 512 MB |

Room buys no sharper shadow than before: a lamp's tile is 512² at most at every size. It keeps
lamps from being dropped, halved or baked again. A scene starts at the size its first frame wants.
After that the atlas grows once more has been wanted for half a second, and every tile keeps its place and
its bake. It shrinks once half has been enough for five seconds (longer each time it has to grow
back, up to 80), and never by moving a tile of a lamp in view. When the card runs short it shrinks at the next
reading, about a second at most, whatever is in view, and tiles that no longer fit are baked again.

A given number stays, but is held to the same quarter. On a card that does not say what is free, and in
a headless run (captures, tests), nothing follows the card: `"auto"` is 2048², 32 MB, at
every preset, and a number is taken as it is. `make bench-scenes` sizes it as a window does.
`Debug.Stats().video_memory.parts.lamp_atlas` reads what it holds, may take and wants
([`Debug`](Debug.md)).

A project with no presets runs the seeded
`Medium` preset's values.

### Texture budget

`SetTextureBudget(mb)` is the player's choice of how much video memory textures may
hold, for a graphics settings menu. It wins over the running preset's
`texture_streaming.budget_mb` and stays when the preset changes;
`ResetTextureBudget()` forgets it, so the preset's runs again. `GetTextureBudget`
returns the one that runs. The preset is never written to: `QualityPresets()` lists
what the project set. A value below 64 is raised to 64, there is no ceiling tied to
the card, a fraction is dropped and a NaN is an error.

It takes effect from the next frame, down or up, through the texture streaming
([`Texture`](Texture.md), *Mip streaming*). With the running preset's
`texture_streaming` `active` off, the choice is kept and does nothing. It applies in
the standalone player and the editor's Game view; the **Scene view** follows the
preset. It is **persisted** through `Storage` (`graphics.texture_budget`) at the Stop
and quit boundaries, and a saved value that is no number, or below 64, is ignored
with a warning. During a run `ResetTextureBudget` is the only way back: Stop and
quit write the running choice back to `Storage`.

```lua
-- An options menu's "Texture memory" row, and its "Default".
for _, mb in ipairs({ 512, 1024, 2048, 4096 }) do
  -- draw a button labelled mb .. " MB", highlighted when
  -- Graphics.GetTextureBudget() == mb; when pressed: Graphics.SetTextureBudget(mb)
end
-- on "Default": Graphics.ResetTextureBudget()
```

### Render scale

`SetRenderScale(s)` (#1498) is Unity URP's *Render Scale*: the screen's camera stack
renders the 3D scene at `s` times the surface's resolution, each side rounded (at
least 1 pixel). Every scene target is that size: colour, depth (which the SSAO prepass fills),
motion vectors and the post-FX targets, so the cost of the fill-bound passes follows
the pixel count. The finished, post-processed image is then upscaled (bilinear, as
URP's *Auto* filter outside FSR) to the surface **before the UI**, which stays at
native resolution and sharp. A camera running TAA upscales through TAA instead,
inside the chain (see *TAA*): there the post targets from TAA on (motion blur,
bloom, the exposure meter, the composite, the authored effects) are the surface's
size, no scaled copy of the image is kept to upscale, and only the scene, its depth, motion vectors, SSAO, SSR and depth of field
are the scaled size. Below `1` the scene looks softer; above `1` it
supersamples. On a 2× Retina surface `0.5` renders at the 1× pixel count:
`Video.SetResolution` sizes the window (or, fullscreen, the whole framebuffer, UI
included), and cannot do that. Each side is capped at the device's largest texture
(`max_texture_dimension_2d`, 8192 px on most GPUs), so `2` on a 5K screen renders
8192 px wide rather than failing.

Range `0.1`–`2` (URP's), **default `1`**, which renders exactly as without it (no
upscale pass). Like the quality preset it is a player setting: it writes the same shared cell,
applies the next frame in the standalone player and the editor's Game view, and is
**persisted** through `Storage` (`graphics.render_scale`) at the Stop and quit
boundaries. `GetRenderScale` returns the scale that runs, the player's or the
default.

**Project default** (#1715). While the player has chosen no scale (no
`graphics.render_scale` in `Storage`), the project's runs: `SetDefaultRenderScale`,
or **File → Build Settings → Default render scale**, which write `project.rusty`'s
`"graphics": { "render_scale": … }` (in the player and the harness the setter
changes it in memory only). It is a factor, or `"match_display"`: `1 /
Video.GetDisplayScale()`, the scene at the 1× pixel count on a HiDPI display
(`0.5` on a 2× Retina) and native on a 1× monitor, following the window to another
monitor the next frame. A value in the file that is neither (a string, `null`,
zero or below) keeps `1` and warns; out of range clamps. Changing the default
applies at once unless the player chose a scale. `ResetRenderScale` is an options
menu's "Default": it forgets the choice (deleting the `Storage` key at the next
Stop or quit), so the default runs again, display-matched if it is. During a run it
is the only way back: Stop and quit write the running choice back to `Storage`, so
a script's `Storage.Delete("graphics", "render_scale")` does not bring the default
back. A hand edit of `project.rusty`'s default runs from the next Play. Per-preset
render scales are not part of the quality presets yet. Screen sizes stay the surface's: `UI.GetScreenSize`, the UI's layout and
`Camera.ScreenToWorldRay` speak surface pixels whatever the scale. The editor's **Scene
view** ignores it, as Unity's Scene view does; so do render textures, which keep
their own size.

### Player options

The **player graphics options** (#1438) are what an options menu's "Motion blur:
off" writes. They **gate** effects rather than set them: an effect runs for a view
only when its camera has it on **and** the player's option allows it. So the developer's authored look stays on each camera, and the
player's choice holds for every camera and every scene, including ones loaded later.
An option can only turn an effect off; it never turns on what a camera left off.

<!-- sorted: one row per option, by name, the order `GetOptionNames` lists them in -->
| Option | Gates |
|---|---|
| `bloom` | the camera's volume's bloom |
| `chromatic_aberration` | the volume's chromatic aberration |
| `depth_of_field` | the volume's depth of field |
| `film_grain` | the volume's film grain |
| `fxaa` | the camera's FXAA |
| `lens_flare` | the volume's lens flare (only while bloom runs) |
| `motion_blur` | the camera's motion blur |
| `ssao` | the volume's ambient occlusion |
| `ssil` | the volume's screen-space indirect lighting |
| `ssr` | the volume's screen-space reflections |
| `surface_cache` | the volume's surface cache global illumination |
| `taa` | the camera's TAA (when it is off, FXAA runs if the camera's `fxaa_active` and the `fxaa` option allow it) |
| `vignette` | the volume's vignette |
| `volumetric_fog` | the volume's volumetric fog |

Names are snake_case; an unknown name raises an error listing the valid ones.
`SetOption` takes effect next frame and is **persisted** through `Storage`
(`graphics.options`, beside `graphics.quality`) at the Stop and quit boundaries, so
the choice sticks across relaunches. Only the options the player set are saved
(Unity's PlayerPrefs), so the rest keep following the project defaults, even a
default a later version of the game changes.

The editor's **Scene view** ignores the player options, as Unity's Scene view ignores
PlayerPrefs: it gates on the camera only (the quality preset still applies). The Game view, the player and
every headless capture (a `play` scenario's screenshot, an MCP capture) honour all
three, so a shot shows what `GetOption` says.

**Project defaults.** What a fresh install starts with is the game's, set once for
the whole project: `SetDefaultOption`, or the checkboxes under **File → Build
Settings → Player graphics defaults**, which write the same value into
`project.rusty` (`"graphics_options"`; see [`Application.md`](Application.md)). At
startup the saved player options are read over these defaults, so an option the
player never touched follows the project, and changing a default applies at once to
every option the player hasn't set (in the editor, a preview of a fresh install).
`ResetOptions` is the menu's "Restore defaults": it forgets the player's choices. A game that doesn't want players choosing simply leaves the switch out
of its menu: every option defaults to allowed.

```lua
-- An options menu: one toggle per switch, and a "Restore defaults" button.
for _, name in ipairs(Graphics.GetOptionNames()) do
  local on = Graphics.GetOption(name)
  -- draw a toggle labelled `name`, showing `on`; when the player flips it:
  -- Graphics.SetOption(name, not on)
end
-- on "Restore defaults":
Graphics.ResetOptions()
```

**Determinism.** Every `Graphics` write is **one-way** into render-only state: the
post-FX volume and the preset and options cell are read by the render layer, never by
`FixedUpdate`. Toggling these knobs therefore cannot change how the deterministic
sim evolves, and a headless replay stays bit-for-bit stable regardless of them.

The player's quality preset and the `Video` settings below are **persisted** through
`Storage` (the `graphics.quality` key, the preset's name, and the `video`
namespace): the windowed app reads them at startup and writes them back, the preset
at the Stop and quit boundaries and the video settings at quit, so the app relaunches
at the last-chosen preset and video settings. Only a preset the player chose is
saved, so one who never chose follows the project's default; a saved name the game
has since removed runs the default.
