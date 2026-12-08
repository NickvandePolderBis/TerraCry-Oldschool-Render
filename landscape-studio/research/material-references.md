# Material template research

Bryce 5 material design combines color, ambient, diffuse, specular, reflection, transparency, refraction and procedural textures. See [Corel’s Bryce 5 materials tutorial](https://product.corel.com/en/Bryce/5/Tutorials/html_docs/boolean/b_booleans_06.html) and [Bryce rock material tutorial](https://www.horo.ch/raytracing/tuts/pdf/minitut15_en.pdf).

Clear and blue glass use refractive index 1.52, diamond 2.42, and the existing water preset 1.33, informed by [OpenStax reference values](https://texascourses.org/resource/reference-tables). The other values are artistic starting points, not measurements or exact Bryce presets. Gold and copper use tinted metallic reflections; obsidian uses a dark polished marble pattern; sandstone uses muted colors and bump.

The renderer does not model wavelength dispersion, physically based Fresnel, rough reflections, caustics, or actual rock microstructure. Diamond will not produce spectral fire, and sandstone's stripe-like marble pattern is only a placeholder. Refraction and reflection can require higher ray depth and increase render time. Water uses a subtle fixed reflection and a paler transmission tint; white and black marble use softer vein colors. These remain artistic approximations. New templates and menu presets are separate copies; editing a file does not change the built-in menu.
