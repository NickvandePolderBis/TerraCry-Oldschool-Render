# Starter scene references

- Mountain Lake: inspired by the composition in [Bryce 5 mini tutorial 05](https://horo.ch/raytracing/tuts/pdf/minitut05_en.pdf), with hills, water, and haze.
- Desert Sunset: inspired by this [Bryce desert landscape tutorial](https://www.youtube.com/watch?v=Rs72LrxPQEg), using warm terrain, atmospheric haze, and a low sun.
- Reflective Objects: inspired by the reflective sphere study in [Bryce 5 mini tutorial 08](https://horo.ch/raytracing/tuts/pdf/minitut08_en.pdf).

These are original editable arrangements made with the editor's existing terrain, water, materials and sky. They are interpretations, not imported Bryce scenes or exact replicas.

## Terrain and preview update

Mountain Lake now selects the Rocky mountains profile (warped, multiscale ridges).
Desert Sunset selects Wind-shaped dunes (broad wandering crests and fine wind
ripples in surface shading) and side lighting. Terrain Lab exposes these profiles
for saved scenes; missing profile fields default to Classic waves, preserving old
scene geometry. The new defaults apply when creating a fresh template scene.

The preview renderer uses a shared 551×551 height cache at 0.4 world-unit spacing,
centered around the camera, with exact evaluation outside its footprint. This can
soften small silhouette details in previews; surface normals and BMP exports still
use the procedural height function. Conservative height bounds also skip terrain
marching for rays that cannot meet the surface. No new dependencies are needed.

Local dev-profile benchmark, including cache construction, three runs at 520×390:
original lake/desert medians were 138/135 ms; the same profiles after acceleration
were 28/29 ms; the richer new profiles measured approximately 32/31 ms. These are
render times on this machine, not guaranteed frame rates. Reflective Objects stayed
around 6 ms. Tests cover legacy defaults, height bounds, entry/exit rays, cache
fallback, and scene serialization. BMP exports and previews were visually checked.

## Additional Bryce-inspired scenes

The new compositions are original interpretations of reference motifs, built with
supported primitives. The local images are in `Corel Bryce v5 original code/Render Examples`.

- **Amethyst Lagoon:** `Amethyst Isle.png` informed the purple sky/water, blue islands
  and leaning dark monoliths. Its intricate materials and geometry are not reproduced.
- **Golden Canyon:** `Monument Canyon.png` informed the rocky framing, gold centerpiece
  and water reflections. Our three pillars replace the reference's elaborate spiral.
  [David Brinnen's Bryce 5 Canyon Terrains tutorial](https://horo.ch/raytracing/tuts/pdf/minitut04_en.pdf)
  also provided terrain-composition context; its sharpening/subplateau operators are
  not implemented here.
- **Mirror Court:** `Crystalline Plain.png` informed the pastel atmosphere and mirror
  plane. Polished orbs and marble plinths stand in for its crystalline trees; rainbow
  dispersion and tree generation remain unsupported.

Cylinders and discs now use direct wall/cap intersections, including rays starting
inside, instead of up to 256 field-marching steps plus numerical normal estimates.
This improves cap normals and avoids the iteration limit near grazing surfaces.
Existing shapes and material controls are retained; there are no new dependencies.

Same-machine dev-profile preview medians (three runs, 520×390, including renderer
setup): Golden Canyon 61 → 33 ms; Mirror Court 55 → 8 ms. Amethyst Lagoon remains
about 91 ms because reflective terrain is still costly. The original three starter
scenes remained near 32, 31 and 6 ms. These measurements are not frame-rate promises.
All six scenes were validated, serialized and rendered for a manual image check.
