# Open production USD scenes the Mantis checks use

Fetched by `tools/mantis_usd_scenes.py` into `tests/production/usd/`, which git ignores, from the Academy Software
Foundation's USD Assets Working Group (https://github.com/usd-wg/assets) at revision `091bb5c6` (29/10/2026). Each
licence was read in the scene's own folder before use. They are not in the repository because of their size; all
four may be copied, shown and handed on with the credit below.

| Scene | Opened | By | Licence | What it exercises |
|---|---|---|---|---|
| Open Chess Set | `OpenChessSet/chess_set.usda` | Moeen Sayed and Mujtaba Sayed; MaterialX conversion by Chris Rydalch and Jonathan Stone; USD by Pablo Delgado; contributed by SideFX, held by the Academy Software Foundation | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | references, inherits, a shading variant per piece, MaterialX and preview materials, textures |
| Standard Shader Ball | `StandardShaderBall/standard_shader_ball_scene.usda` | the USD Assets Working Group, after Thomas Anagnostou's material preview scene | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | sublayers, variants, many MaterialX materials, EXR maps |
| Teapot | `Teapot/Teapot.usd` | the USD Assets Working Group, after the Tea Set by James Ray Cook, Jurita Burger and Rico Cilliers at Poly Haven | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | payloads, draw modes, textures |
| USD Mini Car Kit | `Vehicles/USD_Mini_Car_Kit/assets/vehicles/vehicleVariants.usda` | Robin-Yann Storm (https://rystorm.com), from models by Kenney (https://kenney.nl) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | a variant set that swaps whole vehicles, nested wheel variants |

Pictures of these scenes in `docs/mantis-usd-*.png` carry the same credit in their captions.

Tests only: Pixar's Kitchen Set (`Kitchen_set.usd` and `Kitchen_set_instanced.usd`, the zip of 21/07/2022 from
https://openusd.org/files/Kitchen_set.zip, checked by its SHA-256), fetched by the same script into
`tests/production/pixar/`, which git ignores. Copyright Disney/Pixar, modelled by Christina Faraj after concept art by
Paul Felix. Its licence allows personal, non-commercial testing of USD only, and forbids handing it or anything made
from it on and using it to make images or online content. So it is used by the tests on the machine that fetched it
(srlegrand, 15/12/2026), and no file, screenshot, render or README picture of it is ever made or kept. Disney's Moana
Island is tens of gigabytes and is left for a machine that can hold it.
