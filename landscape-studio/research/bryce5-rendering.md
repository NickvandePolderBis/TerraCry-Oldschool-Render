# Bryce 5 rendering research

Primary source: `Corel Bryce v5 original code/Documentation/Bryce5_Manual.pdf` (the numbered pages below are printed manual pages, not PDF page indices). The supplied directory contains installers, `.br5` sample scenes and bitmaps, but no readable Bryce rendering source files were found. Therefore the following implementation is an interpretation, not a reconstruction of its source code.

## Documented behavior

- Manual pp. 133–141: diffusion, ambience and specularity control material lighting. Material channels have separate colors; metallicity colors reflection. Bump height modifies apparent surface relief. Transparency, transparent color, reflection and refraction interact. Bryce expresses refraction as 100 times the refractive index (e.g. 130 for water).
- Manual pp. 305–306: Default disables antialiasing; Regular detects high-contrast areas in a rendered image and antialiases selectively; Super traces a user-selected number of rays per pixel. Premium offers effects including soft shadows, blurry reflection and transmission, depth of field and True Ambience.
- Manual p. 310: maximum ray depth limits tracing through objects; total internal reflection also has a depth setting.
- `Manual Tutorial/` contains Bryce `.br5` scenes and accompanying BMPs that could serve as reference material once the corresponding scene can be opened in Bryce and matched in this editor.

## Current Landscape Studio approximation

- Export has no antialiasing, adaptive 2×2, and full 3×3 supersampling. Adaptive selection uses an RGB contrast threshold against four neighbors; the precise Bryce threshold, sample positions, and filter are not specified in the manual. Preview remains single-sample.
- Objects support diffuse/ambient/specular controls, color, metallic reflection, transparency tint, refraction, two simple object-space procedural patterns, and bump normals. These procedural patterns are not Bryce's Deep Texture Editor algorithms and do not import `.br5` materials.
- Secondary rays intersect terrain, objects and water; water can reflect scene geometry. Snell refraction and total internal reflection are bounded by the adjustable ray-depth limit. At the limit rays return the sky. The model assumes air outside each object, so overlapping or nested refractive media are approximated. Transparent shadows attenuate light without colored caustics; terrain shadows use coarse sampling. Haze is applied per traced segment.
- Premium effects, Bryce's precise material compositing, texture-channel mapping, full shadow and atmosphere models, and the original algorithms remain unimplemented. Sampling and lighting have not yet been calibrated against matched Bryce renders. Ray depth, supersampling, and reflections increase rendering time.

## Next validation work

Render simple matched reference scenes in Bryce 5/5.5 and Landscape Studio (a high-contrast sphere, a mirror, glass, water reflecting an object, and textured terrain). Save camera, material, lighting and render settings alongside the BMPs; compare edges, highlights, transparency, shadows and colors before tuning. The bundled `.br5` files cannot currently be imported by Landscape Studio.

## Experimental image finishes

Output → Render Style now offers Original, Bryce-inspired, Windows 95, XP and Vista. The reference `Render Examples/CrescentSea.jpg` suggests deep shadows and strong cool highlights; the Bryce finish explores this through contrast and saturation. These are post-render color experiments, not calibrated renderer emulations. Windows 95 uses ordered dithering into a 3:3:2 palette; XP lifts midtones and saturation; Vista uses cooler luminous highlights. No dependencies added. Selection is saved with the scene and supports existing undo/redo; old scenes default to Original. Preview and export share the finish, although preview sampling and dither scale on screen differ. Complex reference geometry, ocean displacement and lighting still require further renderer work.
