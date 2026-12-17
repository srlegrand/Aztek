# Mantis: the plan

What the mantis branch works on next, in order. srlegrand's notes of 13/12/2026 are the source; he changes this file
when the order changes. docs/MANTIS.md says what is in.

How an item is worked:

- Take the first item not marked done or in progress. Mark it `(in progress, DD/MM/YYYY HH:MM UTC)` and push that
  line before starting, so two runs do not take the same one. A mark older than 3 hours with no commits is free again.
- An item too large for one run is cut into slices that each work on their own. Write the slices under the item.
- Each slice lands with tests, with every scene it was built or tested with kept (small ones as unit scenes in
  `tests/unit_scenes/<context>/`, larger ones as examples in `examples/mantis/<context>/`), a look at it in the
  interface, and docs/MANTIS.md saying what it does.
- Examples are complex and finished, not bare (srlegrand, 15/12/2026). Keep the current examples, and with every
  new iteration also build more complex ones: many parts, real models, a rig that moves, a scene with a story.
  Not one cube, square or sphere standing alone. No example is grey: each has a mix of shaders with plain colours
  and shaders with textures, and the textures are both procedural and real images (made for the repo, or under a
  licence that allows it). The README's screenshots come from these, so a picture must show the point at once.
  Real production work is used for tests and looks as well: rigs the reference's users build, the open USD scenes
  studios have released (Disney and Pixar have published some), and free HDRIs for lighting. Read each licence
  first. What may be redistributed goes in the repo with the credit it asks for. What may not stays out of the
  repo (`tools/` fetches it into a folder git ignores) and is still used for tests and for the README's screenshots,
  which make the page far better to look at; tests skip when it is absent. What fails to load or looks wrong is
  fixed in the same slice or listed under Questions for srlegrand with the file's name.
  Small scenes made to test one thing are unit scenes, not examples (srlegrand, 15/12/2026): they go in
  `tests/unit_scenes/<context>/`, not in `examples/mantis/`. Keep every one of them, add hundreds more, and run them
  on each build. An example is one larger scene in which many things happen, and there are few of them.
  An example lands with its picture and words for the gallery (File > Examples > Browse, since 16/12/2026):
  `name.txt` beside it (`title:`, `text:`, optionally `order:`, `frame:`, `camera:`) and `name.thumb.png` made by
  `examples/tools/make_example_thumbnails.sh name`; `mantis_examples.rs` fails without them.
- Nothing here may break the reference's behaviour: `tools/compat/run.py` keeps passing what it passes.
- Stability comes first: Aztek does not crash, hang or lose work, whatever is asked of it. A crash or hang that
  srlegrand reports, or that a run meets, is fixed before the next new feature, with a test that would have caught
  it. Every slice is tried the wrong way as well as the right way before it lands (missing files, empty and huge
  inputs, cancelling half way, running twice, no project, no network, low memory) and what breaks is fixed in
  the same slice. Anything that can take long or use a lot of memory runs so that its failure cannot end the
  program.
- Mantis is a little apart from Aztek, not cut off from it (srlegrand, 14/12/2026). Heavy work (model runs,
  training, solves, renders, caches, builds) is done by worker processes that Aztek starts and watches, as the
  reference's own node-graph plug-in keeps its work apart from the application, so Aztek never freezes on it and
  never falls with it. What ties it in stays: the nodes are in the scene and saved with it, the commands run it,
  the Script Editor shows it, undo covers what it changes in the scene. Build new heavy work this way from the
  start, and move what exists as its item comes up.
- Done items move to Done at the bottom with the date and one line on what is left.
- A new product name is srlegrand's to give. Where an item says "name: ask", build under a working name kept in one
  place and list the question under Questions for srlegrand.

## 1. Contexts

3. Machine Learning: a run never takes Aztek down. srlegrand ran the picture of `a_texture_from_words` on
   14/12/2026 and Aztek crashed; his guess is that it ran out of memory. Reproduce it: run that example's `bricks`
   under Xvfb and in batch, watch the memory used, and find what ends the program (out of memory, a panic in the
   run's thread, something else). Then make it so that no model run can end the program: a run that would need more
   memory than there is stops before it starts and says how much it needs and how much is free; a failure inside a
   run is caught and becomes the node's status and a line in the Script Editor; the scene is as it was. A test for each way it failed.
   Model work runs in a process of its own, not in Aztek's (srlegrand, 14/12/2026): every model run (`mlRun`,
   text and pictures), every training (`mlDeformerTrain` and what comes after) and every download is done by a
   worker process that Aztek starts, feeds and watches. Aztek stays free to work in while it goes; progress, the
   result and any failure come back to the node, the Script Editor and the Context View; Cancel ends the worker;
   a worker that dies or runs out of memory is a failed run and nothing more. One worker keeps a model loaded
   between runs so a second run does not load it again, and is ended when its memory is wanted or Aztek closes.
   The commands and nodes stay as they are; only where the work happens changes. Batch mode uses the same
   workers. Tests end a worker half way and check Aztek and the scene.
   Slices:
   - a. A model run (`mlRun`, text and pictures) is done by a worker process, a run too large for the memory free
     is refused with both numbers, Cancel ends the worker, and every way a worker can go wrong is a status and a
     line: done 14/12/2026 (see Done).
   - b. One worker keeps a model loaded between runs so a second run does not load it again, and is ended when its
     memory is wanted or Aztek closes: done 14/12/2026 (see Done).
   - c. Training (`mlDeformerTrain`) in a worker: done 14/12/2026 (see Done).
   - d. Downloads (`modelFetch`) in a worker, with Cancel: done 15/12/2026 (see Done).
8. Richer examples across every context (srlegrand, 15/12/2026; the rule is under How an item is worked). Go
   through `examples/mantis/<context>/` and add complex, shaded, textured scenes beside the simple ones, which stay.
   Slices:
   - a. Shading, textures and light: a shared set of procedural textures, real images and HDRIs that may be
     redistributed (credits kept in `docs/` beside them), and a
     helper in `examples/tools/make_mantis_examples.mel` that gives an object a standard surface with a colour or a
     `file` or procedural texture on base colour. Every existing example that is grey gets one.: done 15/12/2026 (see Done)
   - b. Rig & Animation: complex rigs for the reference (skinned characters, constraints, control rigs) loaded with
     `load_ma` and `rig_diff`, what fails listed. A character example that moves, in the Context View. Rigs
     built with mGear count too, since it stays supported: build biped and quadruped rigs from the guide templates
     it ships, onto our own meshes, so what lands in the repo is our own output (check the licence of the
     templates first), and open rigs made by others that use mGear. Also rigs of cars and other vehicles.
     Candidates found on 15/12/2026 from their download pages, not yet downloaded or opened; read the licence in each
     file's own download before use, since a listing's licence is set by whoever uploaded it:
     - Listed as Creative Commons Attribution 4.0, so possibly redistributable with credit: Cyclops (Rig) and
       Mannequin_rig on Highend3d. Knight Spider on The Rookies is listed under a Creative Commons licence whose
       variant the page does not give.
     - Listed with a non-commercial or no-derivatives licence, so screenshots only and never in the repo: Jerry
       (CC BY-NC), Ox Cartoon (CC BY-NC), Ball Rig 7 (CC BY-NC-ND), the Animation Mentor squirrel rig, the Ultimate
       Venom rig (free for non-commercial use, built with Advanced Skeleton, a Marvel character, so check what a
       README picture of it needs), the STUDIOJOIN rig.
     - Terms not read yet: the Sony Pictures Animation zombie rig of 2014, the Applibot rig, the Vespa scooter rig.
     - A listing that says CC BY 4.0 for a film character (the BB-8 rigs) does not settle the character's own rights.
     If the run cannot download from these sites, list under Questions for srlegrand which files srlegrand is to
     put in the ignored folder by hand.
     On 15/12/2026 Highend3d gave its pages but the download of Cyclops (Rig) wants an account (Join / Login), so
     a run cannot fetch it; see Questions for srlegrand.
     Slices of 8b:
     - b1. Our own rigs that move, built by `make_mantis_examples.mel`: a walking character (a body of many skinned
       parts, IK legs with foot controls and pole vectors, a spine and arms, a keyed walk) and a car (four wheels
       that turn with the distance travelled, steering, a body that leans), shaded and textured, checked with
       `load_ma` and `rig_diff`: done 15/12/2026 (see Done).
     - b2. Rigs made for the reference by others, from the candidates above, once they can be fetched.
     - b3. mGear biped and quadruped rigs from its guide templates on our own meshes.
       Not taken on 15/12/2026: the scheduled run's GitHub access does not reach srlegrand/mgear, where the mGear
       built for Aztek is released, so Help > Install > mGear could not be tried from it.
   - c. USD: open production USD scenes from studios under open licences through `usdPrim` and the proxy, export
     and re-import them, and run the Compute USD export on them. Timing and memory noted for each.
     Slices of 8c:
     - c1. The USD Assets Working Group's Open Chess Set, Standard Shader Ball, Teapot and Mini Car Kit: done
       15/12/2026 (see Done).
     - c2. MaterialX documents referenced as layers (`@King_mat.mtlx@</MaterialX/Materials>`) read as USD materials,
       so the chess pieces draw, import and render with their textures: done 15/12/2026 (see Done).
     - c3. A proxy shape's `boundingBoxMin` and `boundingBoxMax` from its stage, so `exactWorldBoundingBox`, View Fit
       and Frame Selected frame a stage: done 15/12/2026 (see Done).
     - c4. Larger production scenes on a machine that can hold them: Animal Logic's ALab, Intel's 4004 Moore Lane,
       Disney's Moana Island (tens of gigabytes).
     - c5. Pixar's Kitchen Set in the tests (srlegrand, 15/12/2026: tests only, never in the repository, never
       pictured): done 15/12/2026 (see Done).
     - c6. Importing and exporting many small meshes cost more with every mesh: done 15/12/2026 (see Done).
     - c7. A single-sided mesh (`doubleSided` 0) was not drawn by the Vulkan viewport from the side its normals face:
       done 15/12/2026 (see Done).
     - c8. A mirrored shape (an odd number of negative scales) culled the right way round: done 15/12/2026 (see Done).
       Seen 15/12/2026, not looked into: in a playblast with the default lighting, the inside of the double-sided open
       box of `single_and_double_sided.ma` (a back face) is black with Vulkan and lit in its colour with OpenGL; and
       the OpenGL view draws a material's procedural or file texture as its flat colour (`mirrored_shapes_culled.ma`'s
       checker), since its material binding takes no textures.
   - d. Real-Time: complete small games (several textured and shaded items, a player, rules, sound once it exists)
     built in the Real-Time graph, each with a screenshot. The first, `catch_the_falling_fruit`: done 15/12/2026 (see
     Done). Next: a second game of another kind (a race round a track, a maze, a breakout), and sound in each once
     section 11 has it.
     - d2. A second game, a breakout: `knock_down_the_wall`: done 15/12/2026 (see Done). Next: a race round a
       track or a maze.
     - d3. A third game, a race round a track: `three_laps_round_the_lake`: done 15/12/2026 (see Done). Next: a maze.
     - d4. A fourth game, a maze: `out_of_the_hedge_maze`: done 15/12/2026 (see Done). Next: sound in each game once
       section 11 has it.
   - e. README and `docs/mantis-*.png` take their pictures from these scenes, from the production scenes and rigs
     that cannot be redistributed too.
9. Examples are few and rich, and small scenes become unit scenes (srlegrand, 15/12/2026). `examples/mantis/` has
   grown into a long list of what read as unit tests, behind a menu with submenus, which is not nice to use.
   Slices:
   - a. Move every small scene out of `examples/mantis/` into `tests/unit_scenes/<context>/`, none dropped. Keep the
     script that writes them (`examples/tools/make_mantis_examples.mel`, split in two: unit scenes and examples).
     `mantis_examples.rs` and `examples_open.rs` open every unit scene on each run and know new folders by
     themselves, so adding a scene needs no edit to a test.: done 15/12/2026 (see Done).
   - b. (done 16/12/2026, see Done) Unit scenes are written in the reference's `.ma` format today, and also as `.aza` (text) and `.azb`
     (binary) once section 4's format exists, so the same scene is held in each and compared. The folder takes
     hundreds of scenes: name them by what they test, and have the test report each failing scene by name.
   - c. For each context, build one or two rich examples that fold in what its small scenes showed: many parts,
     real shading and textures (item 8), things moving or running. Fewer examples than there are contexts times
     three, each worth opening.
     Slices of 9c:
     - c1. Simulation: one larger scene of its own (cloth, rigid bodies, particles and fields in one place, shaded),
       and `cloth_on_a_ball` and `rigid_bodies_on_cloth` back to `tests/unit_scenes/simulation/`: done 15/12/2026
       (see Done).
     - c2. Compute: the same: done 15/12/2026 (see Done).
     - c3. Machine Learning: one larger scene of its own, and `a_texture_from_words` and
       `two_deformers_fine_and_rough` back to `tests/unit_scenes/machine_learning/`: done 16/12/2026 (see Done).
   - d. (d1, d2 and d3 done 16/12/2026) File > Examples has one entry, Browse (srlegrand, 15/12/2026). It opens a gallery window: every example has a
     thumbnail that shows clearly what to expect from it, a title and a line or two of text. Each example offers
     three actions: import it into the current scene, reference it into the current scene, or open it outright. The
     thumbnail is a picture of the example itself, made by a script from the scene (under Xvfb, as the README's
     pictures are) and kept beside it, and an example without one is a failing test. The gallery reads its examples
     from the folder, so a new example needs no code. The examples the README shows come first.
     Slices of 9d:
     - d1. The gallery window (File > Examples > Browse, `AztekExamples`), a picture and words beside every example in
       `examples/` (Mantis's and `main`'s), the script that renders the pictures, and the test that fails on an
       example without them: done 16/12/2026 (see Done).
     - d2. Better pictures where Harold draws too little: done 16/12/2026 (see Done). Left: `nurbs_curves` is still
       rendered with Render Curve set just for the picture, and `ik_leg_reverse_foot` (joints only) takes its picture
       from the view.
     - d3. The Welcome screen's list of examples shows the same titles, and opens Mantis's into their context: done
       16/12/2026 (see Done).

## 2. Compute

3. More output nodes than Render and Cache: playblast, USD export, a script, a wait-for, a file copy or publish.
   Slices:
   - a. A script as an output: done 14/12/2026 (see Done).
   - b. A wait-for: done 14/12/2026 (see Done).
   - c. A file copy or publish of what other outputs wrote: done 15/12/2026 (see Done).
   - d. A USD export of the scene with the exporter's options: done 15/12/2026 (see Done).
   - e. A playblast: done 15/12/2026 (see Done).
4. Submit the queue and cloud modes to something live where a free one can be stood up in the session (Slurm in a
   container, Open MPI on the local machine, Kubernetes with kind). Say plainly which were only generated.
   Slices:
   - a. Open MPI on the local machine: a job in `mpi` mode run by a real `mpirun`: done 15/12/2026 (see Done).
   - b. Slurm on the local machine: done 15/12/2026 (see Done).
   - c. Kubernetes with kind: done 15/12/2026 (see Done). Deadline, AWS Batch, Azure Batch and Google Cloud Batch
     cannot be stood up here (paid services, or a licensed installer) and stay generated only.

## 3. Geometry

1. (done 16/12/2026: a, b and c) One modelling node that holds a whole run of edits (extrude, bevel, cut,
   move, delete), beside the per-edit nodes. The per-edit history the reference writes stays the default so files
   round-trip.
   Slices:
   - a. The node (working type name `azPolyEdits`) holding a list of edits that runs them in order, a command that
     folds a run of per-edit nodes feeding a mesh into one such node and one that unfolds it back into per-edit
     nodes, with undo, saved to and read from `.ma`: done 16/12/2026 (see Done).
   - b. New edits on a mesh whose history ends in the node join it instead of making a node of their own, when
     asked (a flag on the command, an option in the interface): done 16/12/2026 (see Done).
   - c. The Geometry context: the node shown with its edits as a list inside it, each edit's settings editable, an
     edit taken out, moved, or turned off: done 16/12/2026 (see Done).

## 4. The scene format

1. (a, b and c1 done 16/12/2026) Aztek's own format: `.aza` (text) and `.azb` (binary). The structure of `.ma` and `.mb`, able to hold what they
   cannot (the Mantis nodes, the modelling node, materials and compositing networks, Real-Time graphs).
   `.ma` and `.mb` stay read and written as now.
   Slices:
   - a. `.aza`, the text form: a file type of its own (working name `aztekAscii`) that `file -save`, `-open`,
     `-import`, `-reference`, `-exportAll` and `-exportSelected` know, with an Aztek header and no line that makes
     the reference take it for its own, offered in File > Save Scene As and the open and import dialogs. Every unit
     scene written as `.aza` and read back is the same scene as from its `.ma`: done 16/12/2026 (see Done).
   - b. `.azb`, the binary form, holding the same as `.aza`, read and written the same way: done 16/12/2026 (see
     Done).
   - c. What `.ma` cannot hold, held only in `.aza` and `.azb`.
     Slices of c:
     - c1. The modelling node's edits as a list in `.aza` and `.azb`: done 16/12/2026 (see Done).
     - c2. Compositing networks, once section 8 has them. Real-Time graphs and materials are plain nodes and
       connections, which `.ma` already holds.

## 5. Materials

1. (a, b and c done 16/12/2026) A Materials context: shading networks in the Context View, in step with the
   Hypershade, which stays. Built with Real-Time in mind: the same network drives Harold and the viewport.
   Slices:
   - a. The context (`materials`): textures and their placements, materials and shading groups read off the scene,
     with the objects each group is on at the edge; a Tab menu of the materials, textures and utilities the
     Hypershade makes (each with its shading group, as the Hypershade makes it); a wire dragged from a texture to a
     material asks which input; Assign to Selected on a material. An example and unit scenes: done 16/12/2026 (see
     Done).
   - b. A swatch on each material and texture node, drawn from the same network Harold and the viewport use: done
     16/12/2026 (see Done).
   - c. Going into a material: its own network alone, and the same network in the Hypershade's work area: done
     16/12/2026 (see Done).

## 6. Lighting

1. (a done 16/12/2026) Past a view of the lights: a USD lighting context. Layers and overrides as
   nodes, light linking, light filters, collections and pattern-based assignment, render settings and render passes
   as prims, variants, per-shot overrides on a shared sequence setup, a live Harold preview. Take the best of the
   node-based lighting tools that exist; nothing copied.
   Slices:
   - a. Light linking in the Lighting context: the line under each light says what it lights, a light that lights only
     some objects is wired to them, a wire dragged from a light to an object makes or breaks the link, the Tab menu
     makes and breaks links between the selected lights and objects, and Harold renders by it. An example and unit
     scenes: done 16/12/2026 (see Done).
   - b. Light filters (the reference renderer's blocker, gobo and decay) as nodes above the lights they act on, with
     Harold honouring them.
     Slices of b:
     - b1. The blocker and the decay: nodes on a light's `aiFilters`, Harold, files, the Lighting context, the
       viewport's outline of a blocker: done 16/12/2026 (see Done).
     - b2. The gobo (a texture through a spot light) and the reference renderer's barn doors: done 16/12/2026 (see Done).
     - b3. The filters in the light's Attribute Editor section, and in the viewport's own lighting.
       Slices of b3:
       - b3a. The light's Attribute Editor section lists its filters, makes and connects a new one, opens or
         takes one off: done 16/12/2026 (see Done).
       - b3b. (done 16/12/2026) The viewport's own lighting (Use All Lights) honours the blocker, the decay, the gobo
         and the barn doors.
         Slices of b3b:
         - b3b1. The blocker, the decay and the barn doors, in the Vulkan view's Realtime and Viewport 2.0 lighting,
           as the shared formula Harold's filters use: done 16/12/2026 (see Done).
         - b3b2. The gobo's slide as a texture the view's lighting samples: done 16/12/2026 (see Done).
   - c. Collections: a node that gathers objects by name or type pattern, which lights, links and overrides take: done
     16/12/2026 (see Done). Left: overrides take them once 6.1d has overrides.
   - d. Layers and overrides as nodes, read from and written as the reference's render setup, a render per layer.
     Slices of d:
     - d1. Render layers underneath: `createRenderLayer`, `editRenderLayerMembers`, `editRenderLayerGlobals
       -currentRenderLayer` and `editRenderLayerAdjustment`, a layer's members and adjusted values, switching layers
       setting and restoring the values, saved to and read from files, Harold rendering the current layer's members
       only: done 16/12/2026 (see Done).
     - d2. The layers and their overrides as nodes in the Lighting context, a layer made current from there: done
       16/12/2026 (see Done).
     - d3. The reference's render setup (layers, collections, overrides) read from and written to files on top of d1.
       Slices of d3:
       - d3a. The render setup's nodes (`renderSetup`, `renderSetupLayer`, `collection`, `renderSettingsCollection`,
         `simpleSelector`, `absOverride`, `absUniqueOverride`) read and written back, applied through the render
         layers they drive when read and when made current; render layer members written as the reference writes them
         (`layer.ri` into `object.rlio[k]`): done 16/12/2026 (see Done).
       - d3b. Making and editing a render setup: the reference's `renderSetup` commands and Python API, the basics of
         its window, the setup's nodes in the Lighting context.
         Slices of d3b:
         - d3b1. The Python API scripts use (`maya.app.renderSetup.model.renderSetup`: the instance, layers,
           collections, selectors, absolute overrides, switching layers), over the nodes of d3a, with undo: done 17/12/2026
           (see Done).
         - d3b2. The `renderSetup` MEL command and the other commands scripts call on a setup: done 17/12/2026 (see Done).
         - d3b3. The basics of the Render Setup window: done 17/12/2026 (see Done).
         - d3b4. The setup's nodes in the Lighting context: done 17/12/2026 (see Done).
       - d3c. Relative overrides, the light and AOV collections, and a setup layer that follows the scene while
         current.
         Slices of d3c:
         - d3c1. Relative overrides (`relOverride`, `relUniqueOverride`: a value times `multiply` plus `offset`) read,
           written, applied and made from the Python API: done 17/12/2026 (see Done).
         - d3c2. The light and AOV collections: done 17/12/2026 (see Done).
         - d3c3. A setup layer that follows the scene while current: done 17/12/2026 (see Done).
     - d4. A render per layer: `aztek -render -rl`, the Render View and Compute's render node.
       Slices of d4:
       - d4a. Batch renders by layer: `aztek -render -rl`, `hrender -batch` and `-renderLayer`, Render Sequence's
         Render layers, Compute's `azRenderOut.renderLayers`, a folder per layer, `renderSettings -layer`: done
         17/12/2026 (see Done).
       - d4b. The Render View: a layer chosen in its toolbar rendered without making it current in the scene, and its
         images kept by layer: done 17/12/2026 (see Done).
   - e. A stage's lighting: its lights, their links (USD's collections), render settings and products as prims,
     variants, and per-shot overrides on a shared sequence as layers.
     Slices of e:
     - e1. A stage's UsdLux lights light Harold's render by their light links (`collection:lightLink`), and stand in
       the Lighting context as rows under their stage, each turned off and on from there: done 17/12/2026 (see Done).
     - e2. Making and breaking a stage light's links from the Lighting context: done 17/12/2026 (see Done).
     - e3. Render settings and products as prims.
       Slices of e3:
       - e3a. A stage's `RenderSettings`, `RenderProduct` and `RenderVar` prims read (`usdRenderSettings`), Harold
         rendering a stage by them (camera, resolution, conform policy, each raster product to its file with the AOVs
         its vars name), and the settings and products as rows under the stage in the Lighting context: done
         17/12/2026 (see Done).
       - e3b. Making and editing them from the Lighting context: the Tab menu makes settings from the scene's render
         settings and camera, a product of the scene's AOVs; a row's settings edited in place: done 17/12/2026 (see Done).
       - e3c. Rendering by a stage's settings from Compute's render node and `aztek -render`, in a worker process: done
         17/12/2026 (see Done). Left: Cancel and a stall limit while the process renders.
     - e4. Variants and per-shot overrides on a shared sequence as layers.
       Slices of e4:
       - e4a. A stage's variant sets as rows under it in the Lighting context: the square steps to the next variant,
         the menu chooses any, with undo; Harold renders what the choice composes: done 17/12/2026 (see Done).
       - e4b. Per-shot overrides on a shared sequence as layers: a sequence layer the shots share, each shot's
         overrides a layer over it, the shot chosen from the Lighting context: done 17/12/2026 (see Done).
   - f. A live Harold preview in the context: done 17/12/2026 (see Done).

## 7. Harold in the viewport

1. (a done 16/12/2026; b, c and d done 17/12/2026) Harold renders in the viewport itself as a renderer choice in the panel's
   Renderer menu, progressive, with the manipulators and selection still working over it.
   Slices:
   - a. Harold in the Renderer menu: the view shows Harold's progressive picture through its own camera at its own
     size, started again when the scene, the frame, the camera or the size changes; the manipulators and guides drawn
     over it and clicking still selects. A translation that fails is a line in the Script Editor and the view goes on:
     done 16/12/2026 (see Done).
   - b. The selection drawn over the picture (outlines, components), and the grid hidden where Harold's surfaces are:
     done 17/12/2026 (see Done).
   - c. The render done by a worker process, as other heavy work is, so its failure cannot end Aztek. With it, Run on a
     Compute render node by the scene (not a stage's settings, which 6.1e3c did): today it renders in Aztek's process
     and the window does not answer until every frame is done (seen 17/12/2026, `a_night_of_renders`).
     Slices:
     - c1. Run on a Compute render node, by the scene or by a stage's settings, done in the background by a process of
       its own: the window stays free, the node says how far it is, Cancel ends it, a stall limit ends one that has
       stopped: done 17/12/2026 (see Done).
     - c2. The viewport's Harold picture made by a worker process: done 17/12/2026 (see Done).
   - d. The OpenGL viewport: Harold's picture in a view that draws with OpenGL, with the selection and guides over
     it: done 17/12/2026 (see Done). Left: a USD stage's prims drawn under the picture for their depth there.

## 8. Compositing

1. A Compositing context: read, merge, grade, transform, blur, keyer, shuffle of AOVs, write. Reads Harold's AOVs
   straight from a render node. GPU first.
   Slices:
   - a. The nodes (working type names `azCompRead`, `azCompMerge`, `azCompGrade`, `azCompTransform`, `azCompBlur`,
     `azCompKeyer`, `azCompShuffle`, `azCompWrite`) with their image operations on the processor in a crate with no
     scene dependency, a command that writes a Write node's image for a frame, saved in `.ma` as plain nodes and
     connections, and the Compositing context showing the network with a Tab menu: done 17/12/2026 (see Done).
   - b. A Write node's Run done by a worker process over a frame range, with progress and Cancel.
   - c. A Read wired to a Compute render node takes Harold's images and their AOV layers from it.
   - d. The picture at any node, shown in the Context View.
   - e. The same operations by Vulkan compute, the processor kept where there is no GPU.

## 9. The node language

1. A small compiled language for writing nodes (name: ask). Compiled at run time, typed, parallel over elements
   (points, pixels, particles, copies), no general scripting. New Context View nodes are written in it where they can
   be. It runs in the Real-Time graph every step. Study what the existing languages of this kind do well before
   designing; write up the design in docs/ before building.
   Slices:
   - a. The study and the design written up in docs/, no code: done 17/12/2026 (see Done).
   - b to h are the build, in the order docs/NODE_LANGUAGE.md section 6 gives. Not to be taken until srlegrand has
     read the design and answered its questions (see Questions for srlegrand).

## 10. Machine Learning

1. GPU first. Vulkan compute as the base that runs on NVIDIA, AMD, Intel and Apple; CUDA and Metal where speed
   matters. Warn where a backend has known limits. Light jobs (the learned deformer) may stay on the processor.
   Translation layers for CUDA are not the main route.
2. More kinds of model run: GGUF, other text families, other picture models, depth, segmentation, speech.

## 11. Real-Time

1. Render settings and post effects for the played view.
2. Sound in and out, MIDI in.
3. Video in and out.
4. Particles and physics driven from the graph.
5. A scripting node (the node language, once it exists).

## 12. Rig & Animation

1. The ragdoll pass: mesh colliders and joint limits.

## 13. Agents

1. A design first, in docs/: an assistant inside Aztek that works through commands, with a choice of model
   provider including ones run on the user's own machine. No code until srlegrand has read the design.

## 14. Script checks

1. PyMEL and cmdx still fail in `tools/compat/run.py`. PyMEL fails in its own code on Python 3.13; cmdx needs a
   class in the frozen Python API 2.0. Leave both unless that changes; add more open source scripts to the checks.

## Questions for srlegrand
- The node language 9.1a (17/12/2026): docs/NODE_LANGUAGE.md is the study and the design; nothing is built until you
  have read it. Its section 7 asks: the name of the language, its file extension, the node and the commands (working
  names `azk`, `azKernel`, `kernelCheck`); whether a kernel should transform elements and nothing else, with MEL and
  Python for scripts; 32-bit `float` on every back end so the processor and the GPU agree (Real-Time's nodes are 64-bit);
  whether a native back end may later add Cranelift (Apache-2.0 with the LLVM exception); and anything in the syntax
  to change before code is written.
- Lighting 6.1e4b (17/12/2026): a stage's shots are built under working names kept in
  `crates/aztek_usd/src/shots.rs`: the command `usdShot`, and the `customLayerData` keys `sequence` (on the sequence's
  layer) and `shot` (on each shot's layer) that say which layer is which. Pipelines mark such layers in many ways; are
  these the names you want, and should a layer also count as a shot by its file name alone (now only a shot layer whose
  file is missing is recognised that way, `sh` and digits, or `shot` in the name)? Also: a proxy's relative `filePath`
  is now read from the scene's folder when it is not found from where Aztek runs, and the stage's muted layers and edit
  target are kept with the scene relative to the root layer's folder; both read as the reference reads a path kept
  relative to the scene, but say if either should be left as it was.
- Lighting 6.1d3c2 (17/12/2026): the light and AOV collections are built from the reference's documented interface as
  remembered, not checked against it: the lights collection's selector picks every light (`*`, lights) so lights are
  in every layer that has one; a light's child collection names it in its static selection; the AOV child
  collection's selector is the reference renderer's `arnoldAOVChildSelector` with `arnoldAOVNodeName` (`.ann`); the
  Python names `lightsCollectionInstance`, `aovCollectionInstance`, their `has...` forms, `AOVChildSelector`'s
  `getAOVNodeName` and `setAOVNodeName`; and the collections made named `LightsCollection` and `AOVCollection`. A file
  the reference saved with a layer that turns a light off and an AOV off, put in the ignored folder, would settle it.
- Lighting 6.1d3c2: `aiAOV` nodes were not read from files at all (they were dropped, so a file's AOVs were lost); they
  are now read and written as plain nodes (`aztek_scene/src/ma_file.rs`, `main`'s file). Their attribute short names
  in `harold_nodes.rs` are the long names (`.name`, `.type`, `.enabled`); the reference's files are remembered to write
  `.aovn` and `.aovt`, not checked. Take the reading to `main`, and should the short names change there?
- Lighting 6.1d3b3 (17/12/2026): the Render Setup window is built from the reference's window as remembered, not checked
  against it: a `Scene` row first for the scene outside the layers, a Visible and an On tick on each row (On is a
  layer's Renderable), the property editor's Collection Filters and Include, Create Absolute Override asking for the
  attribute in a dialog (the reference takes an attribute dragged from the Attribute Editor), and its selection being
  the scene's. `renderSetupHighlight` marks the collections that pick the objects named. Right?
- Lighting 6.1d3b2 (17/12/2026): `renderSetup -query -renderLayers`, `renderSetupFind`, `renderSetupSelect`,
  `renderSetupLegacyLayer` and `renderLayerMembers` are built from the reference's documentation and its scripts as
  remembered, not checked against the reference: the layers are named by the setup layer (`beauty`, not `rs_beauty`);
  `renderSetupFind` lists a collection turned off that picks the object; `renderSetupSelect` selects in the scene
  until the Render Setup window exists; `renderLayerMembers` also takes plain render layers. Right?
- Lighting 6.1d3b2: `mayaHasRenderSetup` still answers no (`main`'s `aztek_host/src/sys_small.rs`). The reference
  answers yes since render setup became its default, and then Render Sequence calls `renderSetupLocalOverride -st off`
  when told to ignore overrides, whose meaning was not found here. Should it answer yes on `mantis` once that command
  is known, and what should `renderSetupLocalOverride` do?
- Lighting 6.1d3b4 (17/12/2026): a render layer made with `createNode renderLayer` has no id from the manager
  (`rlid` 0, the default layer's), and `editRenderLayerGlobals -crl` on it does nothing and says nothing. Should it
  give the layer an id then, fail with an error, or stay as it is? What the reference does here was not checked.
- Lighting 6.1d3b1 (17/12/2026): the render setup's Python model is written from the reference's documented interface
  as remembered, not checked against the reference: a new collection's selector picks nothing until given a pattern or
  names (`*` must be set, as scripts for the reference do), a pattern of `*` also picks the default cameras, a type
  filter is one of five numbers, and `createAbsoluteOverride` on an ordinary collection makes an `absOverride` (on the
  render settings collection an `absUniqueOverride`). Could a script for the reference that builds a setup, with the file
  it saves, be put in the ignored folder to check against?
- Lighting 6.1d4a (17/12/2026): a batch render of a scene with layers writes each layer's images into a folder named
  after the layer (`masterLayer` for the default one, a render setup's layer by its own name), unless the prefix has
  `<RenderLayer>`; a non-renderable layer named with `-rl` is rendered all the same. Both from memory of the
  reference, not checked against it. Right?
- Lighting 6.1d1 (16/12/2026): the reference's legacy render layers are written from memory of its files (`rlio` into
  `dsm`, `adjs[k].plg` and `.val`, the manager's `rlmi` and `crl`, the default layer's adjustments holding the values
  outside the current layer), and the viewport drawing only the current layer's members and new objects joining the
  current layer are as the reference is remembered to behave. Could one file saved by the reference in a layer with an
  adjustment be put in the ignored folder, to check against?
- Lighting 6.1b2 (16/12/2026): the gobo and the barn doors are built from the reference renderer's documentation as
  remembered, not checked against the reference: the attribute names (`slidemap`, `rotate`, `offset` with `offsetX`
  and `offsetY`, `density`, `filterMode`, `scaleS`, `scaleT`, `wrapS`, `wrapT`; `barndoorTopLeft` and the rest), that
  the gobo's `density` 0 shows the slide in full and 1 not at all, that `mix` does what `blend` does, that `file` and
  `missing` wrap as `periodic`, that `rotate` is a plain float in degrees (not an angle the scene's units convert),
  and that the barn doors' T runs from the top of the cone (0) to the bottom (1). If the reference differs, each is
  one line in `crates/aztek_render/src/lights.rs` (`Gobo`, `BarnDoor`) or `crates/aztek_scene/src/harold/lights.rs`.
- Lighting 6.1c (16/12/2026): collections are built under the working names `azCollection` (the node type, an
  object set underneath) and `collection` (the command), kept in `crates/aztek_scene/src/collections.rs`. Both names
  are yours to give. A `.ma` holding one does not open in the reference, as with the other Mantis nodes.
- Lighting 6.1c: `lightlink` with names and no flags took any set for lights; it now takes a set for lights only when
  it holds lights and nothing else (or is defaultLightSet), so `lightlink objectSet1 key` links the set's objects. It is
  `main`'s file (`aztek_scene/src/light_cmds.rs`): take it to `main`?
- Lighting 6.1b1 (16/12/2026): the blocker's `density` is 0 when made (as the reference renderer's documentation is
  remembered here; not checked against the reference). If the reference makes it 1, say so and it changes in one place
  (`harold_nodes.rs`, `light_filters`).
- Materials 1c (16/12/2026): the UberShade's own Input Connections button and Graph menu item still graph both ways
  four steps out (`main`'s), where the reference's graph only what feeds the selection. The new
  `HypershadeGraphUpstream` graphs upstream only, stopping at shapes. Make the button and menu item do the same, on
  `main`?
- Lighting 6.1a (16/12/2026): a light that lights more than 12 objects (and not all) is not wired to them, only its
  line says how many, since a row of dozens of objects runs off the view (`the_last_act`'s footlights light 37). Is
  12 right, or should such a light show what it is kept from instead?
- Lighting 6.1a: Harold now renders a light out of the default light set (Illuminates by Default off) dark until it
  is linked, also in a scene with no links at all; before, it lit everything there. It is `main`'s file
  (`aztek_scene/src/harold/mod.rs`): take it to `main`?
- Scene format 4.1a (16/12/2026): the text form is built under the working names `aztekAscii` (the `file -type` and
  translator name), `.aza`, the first line `//Aztek ASCII 1.0 scene` and `requires aztek "<version>"`, kept in
  `crates/aztek_scene/src/ma_file.rs` and `app/src/fileoptions.h`. The plan named the extensions; the type name and the
  header are yours to give. `translator -list` now names `aztekAscii` after the reference's two scene types, as a
  plug-in's translator would be listed; scripts that walk that list see one type more.
- 9d3, in `main`'s code: the Welcome screen's own close came back from the core as `appHome -visible 0` and closed a
  Welcome screen opened again within that moment (`app/src/welcome.cpp` now lets its own echoes by), and
  `MainWindow::open_file` now says whether the scene opened. `main`'s Welcome screen also lists no Mantis examples
  there, since it reads one folder deep. Take the echo fix to `main`?
- Scene format 4.1b (16/12/2026): the binary form is built under the working names `aztekBinary` (the `file -type`
  and translator name), `.azb` and the first bytes `89 41 5A 42 0D 0A 1A 0A` (`\x89AZB\r\n\x1a\n`), kept in
  `crates/aztek_scene/src/ma_file.rs`, `crates/aztek_scene/src/azb_file.rs` and `app/src/fileoptions.h`. Yours to
  give, as the text form's are. `translator -list` now names one type more again.
- Scene format 4.1c1 (16/12/2026): in `.aza` the modelling node's edits are statements named `polyEdit` (a working
  name, `STATEMENT` in `crates/aztek_scene/src/aza_edits.rs`), with `-setting "name" value` for each setting. The
  word is yours to give; the reference has no command of that name.
- Geometry 1a (16/12/2026): the modelling node is built under the working names `azPolyEdits` (node type) and
  `polyEdits -fold` / `-unfold` (command), kept in `crates/aztek_scene/src/poly_edits.rs`. Its names are yours to give.
- Geometry 1b (16/12/2026): new edits join the fold one behind, not at once: the newest edit stays a node of its own
  until the next edit or point move, so its manipulator, the Channel Box and the node name the command returns go on
  working as the reference's do. Joining at once would leave those with nothing to drive. Keep it one behind, or
  join at once and give up the manipulator on the newest edit? The flag is `polyEdits -joinNew` (working name).
- Geometry 1a: `.ma` and `.mb` hold the node as itself, so the reference cannot make a folded mesh from such a file.
  Should saving to `.ma` write the edits unfolded instead (the reference's nodes, with a `fileInfo` line naming the
  fold so Aztek folds them again on reading), or keep it as it is until the format of section 4 exists?
- 9d1, in `main`'s code: an imported or referenced scene now looks for its images in the `sourceimages` folder one
  level above it, as an opened scene does (`aztek_scene/src/shading.rs`, `ma_file.rs`), and an imported scene's folder
  is searched as a referenced one's was. Take it to `main`? And `--viewport-screenshot` now never asks to save on its
  way out (`app/src/main.cpp`), where a script that selected anything held it on the Save Changes box for ever.
- 9d1: the gallery takes Aztek's own examples (`main`'s) as well as Mantis's, and their pictures and words are now in
  `examples/` on this branch (72 pictures, 6 MB, built into the program as the examples are). Keep them all in one
  gallery, or Mantis's alone?
- Machine Learning (9c3): an example whose picture a node has not made yet (`the_smith_and_the_apprentice`'s sign,
  `a_texture_from_words`'s wall) opens with `Cannot find texture images/...png` in the Script Editor's line. Keep the
  warning, or say nothing of a file that an `azInfer` in the scene names as its `outputFile`?
- MaterialX (8c2): `openusd-mtlx`, which reads `.mtlx` layers and came in with Moho before this branch used it, embeds
  MaterialX's node definition libraries, which are Apache-2.0. THIRD_PARTY.md now says so. Apache-2.0 asks that a copy
  of its text go with the program: should the packages carry `libraries/LICENSE` from the crate (they do not today),
  or is that `main`'s call for every package?
- MaterialX (8c2): the chess pawns' glass tops (`transmission` 1) draw and render white, since the look Harold and the
  viewport take from a stage has a colour, roughness, metalness and opacity only. Imported into nodes they keep
  `transmission` on their standardSurface. Give a stage's look transmission, or leave it?
- Real-Time: saving while the graph plays now stops it first, so the file holds the scene at rest and not the play's
  copies (they were saved into the file before, and the next play made more on top). Autosave stops a game too. Keep
  it so, or write the scene at rest and let the play go on?
- Rigs for item 8b: Highend3d lets a page be read but a download needs an account. Put Cyclops (Rig) and
  Mannequin_rig (both listed CC BY 4.0) in the folder git ignores by hand, or give the run an account to use?
- Compute: `computeRun` in a queue or cloud mode returns once the queue has the jobs; `exitCodes` in `run.json` is the
  submission's, and the tasks' own ends are only in the queue (`sacct` for Slurm). Should it, or a `-wait` flag, stay
  until the cluster is done (`sbatch --wait`) and record each task's exit code, as a local run does?
- Compute: with the Slurm controller down, `sbatch` tries for about 9 seconds before it fails, and Run holds the
  interface that long. Enough, or should submissions run in the background like a model run?
- A playblast output draws without textures, in its drawing process's default view, so the mill's dailies
  (`the_mill_overnight`) are untextured while the scene is all textures; and with `showOrnaments` 0 the grid is still
  drawn (the camera's name is gone). Should the playblast output take a texture switch (the reference's playblast takes
  what the panel shows), and the grid follow `showOrnaments`?
- `playblast -showOrnaments 0` (`main`'s command) still draws the heads-up displays, the camera's name among them:
  the shell's playblast never reads the flag. The playblast output hides them itself in its own window. Fix the
  command on `main`?
- Compute: Run on a playblast's node holds the interface until its drawing process is done, as Run on a render or a
  cache does, and has no Cancel (closing the process's window should fail the run; not tried). Should outputs run in the
  background with a Cancel on their node, as a model run does?

- Seen while making the shaded examples (15/12/2026), all in `main`'s code and worked round in the examples:
  `polyPyramid` (and `polyPrism`, made the same way) comes out with soft edges, so Harold and the viewport shade its
  sides black where they turn from the light; the reference's are hard, as far as known. `checker` and `noise` have no
  `uvFilterSize`, so a place2dTexture's `outUvFilterSize` cannot be wired to them as the reference wires it. The 2D
  `cloth` texture cannot be made: its type name is the dynamics' `cloth`. Fix them on `main`?
- An instance's own shading group is not saved: the writer writes an instance through its source, so a material
  given to one instance alone is lost on save (`sets -e -forceElement` on an instance's path also changes nothing).
  Harold rendered an instance read from a file with no material at all; fixed on this branch in
  `aztek_scene/src/harold/mod.rs` (`main`'s file) so it renders with its source's, as the viewport draws it. Take
  the fix to `main`, and should an instance keep a material of its own?
- Harold with Poly Haven's `studio_small_09` HDRI on a dome: everything it lights is white, and at a twentieth of the
  strength still speckled, while its background reads dim. The HDRI was left out of the examples. Harold's dome
  sampling of small, very bright spots, or the HDRI as it is?
- The node language's name.
- `file -f -new` keeps the playback range of the scene before (seen writing the examples: a Lighting scene saved after
  a 96 frame Rig & Animation one is 1 to 96). The reference starts a new scene on the range its preferences give. It
  is `main`'s code: fix it there?
- `exactWorldBoundingBox` turns the object's own box into world space instead of taking the points, so a rotated
  mesh's box is larger than the mesh (a spinning tyre's reached 0.17 below the road); its `-calculateExactly` help says
  bounds are always exact. `main`'s code: make it take the points, as the reference's name says?
- A pole vector constraint did not survive a save: the writer wrote it as a scale constraint's targets (`.s`, `.pm`)
  and no output, so on opening the reader cut it from the handle and moving the pole did nothing (every rig with a
  pole vector, `a_leg_with_controls` among the examples). Fixed on this branch in `aztek_scene/src/ma_file.rs`
  (`main`'s file): its targets' positions and `ctx`/`cty`/`ctz` into the handle's `pvx`/`pvy`/`pvz`, as the
  reference writes them, with a test in `aztek_scene/tests/rig_more.rs`. Take it to `main`? The geometry, normal,
  pointOnPoly and tangent constraints go through the same writer under kinds it does not name and were not checked.
- Harold read a file texture's placement from the file node alone, so a place2dTexture wired by `outUV` alone (as
  `make_mantis_examples.mel` wires it) did not repeat the image. Fixed on this branch in
  `aztek_scene/src/harold/network.rs` (`main`'s file), with a test in `aztek_scene/tests/harold.rs`: take it to
  `main`? The viewport was not checked for the same.
- Selecting anything marks the scene as changed (`file -q -modified` is 1 after a `select`, and closing asks to
  save). Seen on this branch; `select` is `main`'s code. Is it what the reference does, or a bug to fix there?
- Compute lists the nodes every scene starts with (`defaultHaroldFilter`, the two default drivers,
  `defaultRenderLayer`), as Cache & Render did, so the context is never empty. Keep them, or show them only once
  something is wired to them?
- A generator's mesh leaves by `outMesh` here (`polyCube1.outMesh`); the reference calls it `output`, and
  `connectAttr polyCube1.output ...` fails. It is `main`'s code. Fix it there, or here?
- An edit made on a whole object records the ids it had (`f[0:5]`) where the reference records `f[*]`: raise a
  cube's subdivisions under a smooth and the new faces are not smoothed. Mantis now reads and keeps `f[*]` and the
  Context View sets it when it rewires; should the commands record it from the start (it changes what `getAttr`
  gives on `main`)?
- An edit handed component ids its mesh no longer has stopped the program (a cube's subdivisions lowered under a
  Quadrangulate). Fixed on this branch in `aztek_scene/src/history.rs`, which is `main`'s file: take it to `main`?
- A loose end (an edit cut out of a history) is not written to `.ma` and not read from one; saving now warns. The
  reader and writer are `main`'s. Should files keep loose ends?
- A mesh the dynamics do nothing with stands at the edge of the Simulation network while it is selected, so it can be
  dragged; unselected it is only in the menus a port opens. Keep it so, or show every mesh, or none?
- Seen while making the Simulation examples, in `main`'s solver and left alone: a silk flag nailed at two points
  under a uniform field of magnitude 8 stretches to four times its width, and a box pinned under a passive one hangs
  and swings some 90 units below where it was pinned. Wanted, or bugs to fix there?
- Compute: a dispatcher's `scene` used to mean this scene's path on the far side. With a copy per run it now names a
  file already there that runs in place of a copy, and `remoteProject` (new) says where the far side sees the
  project. `computeRun -force` is gone, since nothing asks for a save. Right, or other names and meanings?
- Compute: `sceneInMetadata` is off unless set, so no image changes until someone asks. Should a new render node
  have it on?
- Compute: the image names the copy by the path `run.json` has, the one on the machine that started the run, also
  when `remoteProject` gives the farm another path. Right, or the farm's path, or both?
- Compute: two renders in one job through different cameras write the same file under the default file name prefix
  (`<Scene>`); the three renders of `five_outputs_one_job` do. A prefix with `<Camera>` in the render settings
  avoids it. Should a render node name its files by its camera, or by its own name, when the prefix has neither?
- Real-Time: a scene just opened shows what each `out` held when the file was saved; after a Stop the graph is worked
  out once at time 0, so the same scene can look different before its first Play and after it. Should opening a
  scene work the graph out once too (it would write values on open), or is saving after a Play and Stop the way?
- `workspace` in Python: `cmds.workspace(path, openWorkspace=True)` leaves the project where it was, where the MEL
  form `workspace -openWorkspace path` sets it. It is `main`'s command. A bug to fix there?
- Compute: runs are kept for good (`compute/<job>/<time>/`, a copy of the scene each). Leave clearing to the user, or
  add a limit or a command that clears old runs?
- Compute: an output wired after one that is not in the same job is an error (`job: pack starts after geo, which is
  not wired into job's outputs`). Right, or should the job run that one too, or take it as done?
- Compute: Run on one output's node (`outputRun node`) runs that node and not the ones it is after. Right, or should
  it run what it waits for first?
- Compute: slurm, deadline, awsBatch, gcpBatch and kubernetes keep the order a stage at a time, so an output can be
  held back by one in the row above that it is not wired after. Enough, or exact waiting for the tools that can
  (Slurm, Deadline and AWS Batch take a list of ids)?
- Machine Learning: the small window at the end of a download is a plain one with OK that stops nothing and stays
  until it is closed, over the window in use. Right, or one that goes by itself after a few seconds?
- Machine Learning: a download's lines come every two seconds. Right, or less often for the large models?
- Machine Learning: `mlRun -force` starts a run the memory check refused. The worker makes that safe for Aztek, but
  a machine short of memory can slow to a crawl before the system ends the worker. Keep `-force`, or no way round
  the check? `mlDeformerTrain -force` is the same question.
- Machine Learning: `mlDeformerTrain` stays until the training is done, as it always did, and `-background` leaves
  Aztek free; `mlRun` is the other way round (free unless `-wait`). Train Learned Deformer in the Tab menu trains in
  the background. Keep it so, or should the command be free by default too (it would then return the deformer's name
  alone, and scripts that read the error and the counts would need `-wait`)?
- Machine Learning: a training that fails or is cancelled in the background leaves its deformer on the mesh with no
  model, saying so (it was made by the command, as one undo step, and passes the mesh through). Right, or should the
  deformer be taken off again when its training ends badly?
- Machine Learning: `mlDeformerTrain -file` given a name or a relative path writes under the project's `data` folder,
  by the rule of item 5. The right folder for a model, or another (a `models` folder of the project)?
- Machine Learning: a worker that never answers is ended by Cancel and by nothing else, since a picture on the
  processor can take an hour. Right, or a time limit on the node?
- Machine Learning: the pictures in docs/ show the interface only. The brick texture the 1.5 model made in the check
  (384 by 384) was not put in the repository: the model's licence (CreativeML OpenRAIL-M) is its publisher's. May
  pictures a model made be shown in the docs and the README?
- Machine Learning: on a machine with less than about 6 GB free, `a_texture_from_words` is now refused as it stands
  (512 by 512 needs about 5.9 GB). Leave the example at 512, or make it 384 (about 4.9 GB, now that the model's
  largest part stays loaded through a run)?
- Machine Learning: a text run that wants an output file could not be made to happen. Read as it was, the code of
  a text run worked out a default picture path and wrote nothing; in the interface no window, error or line asks for
  a file with `outputFile` empty, set, or set where nothing can be written, with a project and with none. What did
  Aztek show on 14/12/2026 when `ask_a_small_model` wanted one (a dialog, an error line, the node's status)?
- Machine Learning: the worker kept with a model loaded stays for as long as nothing wants its memory (3.3 GB for
  the 1.5 picture model), however long nobody runs anything. Right, or let it go after some minutes idle?
- Machine Learning: with the picture model's largest part kept through a run, a picture holds up to 0.5 GB more at
  its most than it did, and the estimates rose with it (384 by 384 from 4.2 to 4.9 GB, 256 by 256 from 3.6 to 4.3).
  Right, or should a run let the largest part go before the last one when memory is short, and load it again for
  the next picture?
- Machine Learning: `mlRun -loaded` and `mlRun -unload` are flags of `mlRun` that name no node, and Unload is the
  entry in the model node's menu. Right names and place, or a command of their own?
- The default project: with the reference's own user folder chosen as the user folder, the default project is that
  folder's `projects/default`, the one the reference uses (what `internalVar -userWorkspaceDir` answers, plus
  `default`). Right, or always in Aztek's own folder?
- The default project: `aztek -render` given no `-rd` now writes to the project's `images` (the default project's
  when none is named) where it wrote to `images` in the folder it was started in; the Render View's sequence passes
  `-rd` and is as before. It is `main`'s command line. Right here, and take it to `main`?
- The default project: `workspace -q -rd` on a fresh start gives the default project in the application, `--batch`
  and `-render`. A session made by a test or an embedding (`Core::new` alone) still has the working folder, so
  `main`'s tests are as they were. Should every session have it?
- A cache given a bare name goes to `cache/` in the project, where an empty name already went. The reference has a
  rule for it (`alembicCache`, `cache/alembic`). Follow the rule when the project has one?
- File attributes: a file already there is taken by the save dialog with no question about replacing it, since
  choosing writes nothing and the node writes when it runs. Right, or ask?
- File attributes: a model's `file` can be a folder that holds a model, and its folder button opens files only, so a
  folder has to be typed. A second button for a folder, or leave it?
- File attributes: a wait-for's folder button puts the one file chosen in place of everything `files` held. Right, or
  add it to the list when the list is not empty?
- File attributes: the reference's own nodes were left as they were, the ones that write included (the render
  settings' log file, `aiOptions.log_filename`, still asks for a file that is there). They are `main`'s. Mark those
  there as written too?
- Machine Learning: a text answer is printed after `mlRun -wait` too, so in the Script Editor it stands twice there:
  as the comment line with the node's name and as the command's `// Result:`. Keep both, or the result alone?

- Compute: Open MPI will not start as root unless `OMPI_ALLOW_RUN_AS_ROOT=1` and `OMPI_ALLOW_RUN_AS_ROOT_CONFIRM=1`
  are set (farms in containers often run as root). Aztek passes nothing for it, so they are set where Aztek starts.
  Leave it so, or should an `mpi` dispatcher pass `--allow-run-as-root` when Aztek runs as root (it is Open MPI's
  own flag; other launchers would refuse it)?

- Compute: a `kubernetes` dispatcher's new `mounts` attribute takes `source:path` entries and the words `<program>`
  and `<project>`, and with `program` empty a job in that mode names the bundle's `AppRun`. Right names and
  meanings, or would a farm rather name one PersistentVolumeClaim for everything?
- Compute: a `kubernetes` job of several stages holds the interface until every stage but the last is complete (one
  stage returns at once), as `gcpBatch` does. Same question as for the Slurm submission above: should it run in the
  background?

- Real-Time: a graph's scene reads (`azRtDistance`, an input wired from a translate) see where the driven objects stood
  when the step began. On the first Play of a graph whose wires were just made, the driven objects still stand at the
  origin, so `out_of_the_hedge_maze` counted the ghost's touch at once until its script played it twice. A file
  opened and played is not touched by it. Should the first step of a Play be worked out twice, once to place and
  once to read, or is it left to the graph's maker?

## Done
- 17/12/2026: Stability pass, Geometry, all 16 scenes, with every view in Harold so each edit went to the view's
  render process (`AZTEK_VIEW_RENDERER=harold context_stability.py geometry geometry` under Xvfb, about 95 minutes on
  two cores). Aztek was there at the end, no dialog came up, no render process was left. All 234 error lines were the
  memory check refusing an edit pressed again and again; no line came from Harold in the view. Aztek held up to 3.8 GB
  while meshes of hundreds of thousands of faces were drawn in software, and the view's process 1.3 GB; not looked
  into further.
- 17/12/2026: Compositing 8.1a, the nodes and their operations on the processor. `crates/aztek_comp` (layered float
  images; EXR with every channel, PNG, JPEG, TIFF, HDR; merge by twelve operations, grade, transform, blur, keyer,
  shuffle), the nodes `azCompRead` ... `azCompWrite` (working type names, in `aztek_host/src/comp.rs`) as plain nodes
  in `.ma`, `.aza` and `.azb`, `compRun` and `compInfo`, and the Compositing context (lines, Run, Tab menu that wires
  a new node after the selected one, wires onto a Merge asking which input, no loops). Example `a_boat_for_the_bay`
  with two plates rendered by Harold from the repository's scenes; six unit scenes, one of what goes wrong. Wrong ways
  tried and tested: missing and broken files, no file, nothing wired, a loop, a bad file type, a folder in the way, too
  little memory, a run twice. Left: frames are worked out in Aztek's process (8.1b moves them to a worker), and the
  Attribute Editor shows a message input as a number.
- 17/12/2026: The node language 9.1a, the study and the design (docs/NODE_LANGUAGE.md), no code. What VEX, Blender's
  fields, Niagara, OSL, the shading languages, Slang, ISPC, Halide, Taichi and Futhark each do well and what is taken
  from each; the language (the run-over domain first, `param`, `attr`, `state`, `out` with reductions, images and a
  second mesh as inputs, shader types and maths, no recursion, no unbounded loop, nothing outside its inputs); how it
  runs (a compiler with no scene dependency, unconnected params folded per node, a safe batch interpreter on every
  core, the GPU through `naga` and Vulkan, a native back end later only if measured to be needed); how it never
  crashes, hangs or runs out of memory; the `azKernel` node in each context; the build cut into slices b to h. Left:
  all of the build, waiting on srlegrand's answers.
- 17/12/2026: Harold 7.1c2, the viewport's Harold picture made by a process of its own (`crates/aztek_host/src/view_worker.rs`).
  Each view with Harold chosen has a worker, `aztek --batch --script view.py` at a lower priority, fed lines on its
  input: a copy of the scene when it changed (written quietly, at most every 0.3 s), the frame, the view's eye and size.
  It renders with `haroldPreview`, which takes `-viewMatrix`, `-horizontalFieldOfView`, `-orthographic`,
  `-orthographicWidth` and writes a `.pam` with alpha, and says each picture on its output. A worker that ends, is
  killed, or says nothing for 120 s with work (`AZTEK_VIEW_RENDER_STALL`) is one line in the Script Editor; a new one
  starts at the next change, 3 s at least after; three in a row with no picture stop the view trying until Harold is
  chosen again. It ends with its view, with Aztek's input closing, and on Linux with Aztek. Found on the way and fixed: a
  worker found gone as the view changed lost that change, so no worker started again (the test now kills one while it
  waits). Checked: `view_worker` (6 tests: stand-ins that end, stall, fail, hand over a broken picture and noise, a
  missing program; the real program for a picture, an edit, a camera move, kills while waiting and half way, a new scene,
  a view wider than 4096, two views at once), `harold_preview` (2 new), `harold_view_over_picture` (Vulkan and OpenGL
  under Xvfb), `tools/ui_checks/harold_in_view.py`, `tools/ui_checks/harold_view_worker.py` under Xvfb (the picture, an
  edit reaching it, the worker killed from outside, the camera moved and the picture back, ten edits, frames, F, a new
  scene and the scene again, no worker left after Aztek closed; the window's longest wait was 0.27 s), `mantis_examples`,
  `scene_format`, `examples_open`, `context_graph`, `tools/compat/run.py` (7 of 9, as expected). Unit scene
  `tests/unit_scenes/viewport/harold_view_in_its_own_process`. Left: a worker killed while the view is idle is found at
  the next change, not at once; the Lighting context's preview (`haroldPreview` from the Context View) still renders in
  Aztek's process.
- 17/12/2026: Stability pass, Compute, the render scenes again after 7.1c1 (`AZTEK_STABILITY_SCENES='*render*'
  context_stability.py compute compute` under Xvfb). All 8 scenes passed and Aztek was there at the end, in 36 minutes
  where the pass of the morning did not get past `a_night_of_renders` in 25: each render node's Run started a process
  of its own and the next press, on the same button, cancelled it (lines say which frames were kept); a node deleted
  by the pass ended its process. No dialog; the only error lines were `renderJob`'s 34 tasks failing with exit 127,
  as its hosts (render01 to render04) do not exist here. No render process was left when the pass ended.
- 17/12/2026: Stability pass, Lighting, the five scenes of a stage's shots (`a_terrace_in_three_shots` and the unit
  scenes `a_live_preview_through_the_shot_camera`, `a_stage_sequence_alone`, `a_stage_shot_chosen_over_the_sequence`,
  `a_stage_shot_whose_layer_is_missing`), run with the views drawing with OpenGL and in Harold (`AZTEK_VIEWPORT=opengl
  AZTEK_VIEW_RENDERER=harold`, `AZTEK_STABILITY_SCENES='*shot*'` then `'*sequence*'`). Every button, menu entry, Tab
  entry and drag pressed; Aztek was there at the end of both runs and the Script Editor got no error line. Nothing found.
- 17/12/2026: Harold 7.1c1, a render node's Run in the background (`crates/aztek_host/src/render_bg.rs`). Run on an
  `azRenderOut` is `outputRun -background`: a copy of the scene as it is, named as the scene, rendered a frame at a
  time by `aztek --batch --script` at a lower priority; the command returns at once, the idle step reads how far it is,
  the button is Cancel and the line under the node counts the frames, the Script Editor says how it ended and the files
  are noted for a copy output after it. `-cancel`, `-running`, `-imagesFolder`; `stallLimit` (1800 s) ends a process
  that finishes no frame; a new scene, the node deleted or Aztek closing end it (on Linux the system ends it with
  Aztek). A failure, death, kill or silence is an error line, the frames done kept, the scene untouched. Checked:
  `render_bg` (8 tests: stand-ins that render, stall, fail, die, say nothing and name a missing file; Cancel; a new
  scene; the node deleted; wrong nodes before anything starts; the real program against a batch render, and killed half
  way), `stage_render_out`, `pipeline`, `copy_out`, `script_out`, `context_graph`, `mantis_examples`, `scene_format`,
  `tools/compat/run.py` (7 of 9, as expected), and under Xvfb on two screens `tools/ui_checks/render_in_background.py`
  (Run and Cancel by the pointer, Run twice, Cancel twice, a camera that is not one, a new scene while it renders, no
  process left) and `stage_render_out.py`. The window's longest wait while rendering was 7.8 s against 6.8 s for the
  same edit with nothing rendering: the software view's redraw of a textured scene, not the render (two frames took
  23 s). Unit scene `a_render_in_the_background`. Left: `outputRun` without `-background` still renders a node by the
  scene in Aztek's own process and waits; the viewport's picture is 7.1c2.
- 17/12/2026: Harold in the view, 7.1d: Harold in a view that draws with OpenGL (no Vulkan, or `AZTEK_VIEWPORT=opengl`).
  The Renderer menu offers Harold there (Default stays greyed); the OpenGL renderer has a `picture` program and texture
  (`crates/aztek_host/src/gl.rs`, `draw_picture`) that draws the progressive picture as the Vulkan view does, a quad
  depth tested and writing no depth, with the selection, components, faces' tint and grid over it, then the guides; the
  pixels go to the driver only when a new pass is in; a picture the driver cannot take is said once and the view goes
  on. The views ask to be drawn again while it refines with OpenGL too (`app/src/viewport.cpp`). Checked:
  `harold_selection_over_picture.py --opengl` (new flag; run by `harold_view_over_picture.rs` beside the Vulkan run)
  passes under Xvfb, its pictures the same as Vulkan's; both runs now also check the picture is Harold's by putting the
  views in Legacy, that every view's Renderer menu offers Harold and greys Default only with OpenGL, and the wrong way
  (Harold and Legacy in turn ten times, the camera moved and the window resized while rendering, four views rendering
  at once). `harold_in_view.py` with `AZTEK_VIEWPORT=opengl` passes (a click on an apple selects it over the picture).
  `gl.rs` unit tests: the picture program parses, a picture that does not fit says why. Not done: a USD stage's prims
  under the picture for their depth in the OpenGL view; speed was not measured (software drawing only here).
- 17/12/2026: Lighting 6.1e4b, per-shot overrides on a shared sequence as layers (`crates/aztek_usd/src/shots.rs`, rows
  in `aztek_host/src/context_graph.rs`). A sublayer whose `customLayerData` has `sequence` is the sequence's and one with
  `shot` a shot's (working names, see Questions); their time codes are their frames. `usdShot -choose` mutes every other
  shot's layer, unmutes the one chosen and makes it the edit target, one undo step; `-choose ""` is the sequence alone,
  `-next` steps round, `-add` makes a shot's layer beside the sequence's (authored relative in the parent's
  `subLayers`) and chooses it, `-query` and `-list` read. Rows in the Lighting context for the sequence and each shot
  (frames, overrides, `edits go here`): a shot's square chooses it, the chosen one's goes back to the sequence alone,
  menus for Next, Set Frame Range and New Shot over the Sequence, three Tab entries, the stage's line says which shot is
  chosen. Harold renders what the choice composes. Also: a proxy's relative `filePath` is read from the scene's
  folder when not found from where Aztek runs (`stages::resolve_file`; the open scene's folder is now recorded on open,
  save and rename), and a proxy's muted layers, locked layers and edit target are kept relative to the root layer's
  folder, so a scene and its stage moved together keep their state. Example `a_terrace_in_three_shots` (a café terrace,
  its stage in `examples/mantis/usd/a_terrace_in_three_shots/`, afternoon, dusk and night as three shot layers); unit
  scenes `a_stage_shot_chosen_over_the_sequence`, `a_stage_sequence_alone`, `a_stage_shot_whose_layer_is_missing` (stage
  in `tests/unit_scenes/usd/two_shots/`). Tests `aztek_usd/tests/stage_shots.rs` (nine, among them the wrong ways: an
  unknown shot, no stage, two stages, no sequence, a missing shot file, a file that is another shot's, twenty steps and
  undos, sixty shots, the scene and stage moved elsewhere together, the stage's folder gone) and
  `aztek_host/tests/context_graph.rs`; Xvfb check `tools/ui_checks/context_stage_shots.py`. Found on the way: adding a
  sublayer whose layer the stage still held from an undone add failed (`insert_layer` refuses a layer the registry has);
  the add now authors the parent's `subLayers`, which takes it. Left: choosing a shot does not set the frame range by
  itself (Set Frame Range does); shots inside a layer's own sublayers are found, but a shot's own sublayers are not
  walked.
- 17/12/2026: Stability pass, Compute, the render scenes (`AZTEK_STABILITY_SCENES='*render*' context_stability.py
  compute compute` under Xvfb). `a_cache_a_render_and_a_script` passed (8 menus, 4 buttons, no dialog). The pass did not
  finish in 25 minutes: in `a_night_of_renders` Run on a plain render node (no stage settings) renders its 96 frames in
  Aztek's own process, and the window answers nothing until it is done (two cores, no GPU). Not a crash, but a render
  node by the scene, as by a stage's settings since 6.1e3c, should be done by a process of its own; listed as the next
  slice of 7.1c.
- 17/12/2026: Lighting 6.1e3c, rendering by a stage's settings from Compute and `aztek -render`. `azRenderOut` has
  `usdRenderSettings` (`proxy,/path` or the proxy alone); Run in the application writes a copy of the scene and renders
  it by `aztek --batch --script` in a process of its own, a failure, panic, kill or out of memory there a failed run and
  nothing more; a batch process (a job's task) renders in place, a share numbered by frame. `aztek -render
  -usdRenderSettings name` with `-s`, `-e`, `-b`, `-rd`. `usdRenderSettings` takes
  `-numbered` and `-imagesFolder`. The Compute context draws the stage wired into the node, says `by gallery's
  statueShot` under it, and a stage dropped on a render node offers Render by this stage's settings
  (`crates/aztek_host/src/stage_render_out.rs`). Checked: `aztek_host` `stage_render_out` (seven tests: wrong names
  before anything starts, stand-ins that fail, die, say nothing or name a missing file, the real program against an
  in-process render, `aztek -render` right and wrong), `context_graph`, `pipeline`, `playblast_out`,
  `default_project`, `mantis_examples`, `scene_format`, and `tools/ui_checks/stage_render_out.py` under Xvfb on two
  screens (three Run buttons pressed with xdotool, twelve files, no hidden folder left, the scene and its time as they
  were). Unit scene `a_render_by_a_stages_settings_in_a_job`; `a_gallery_after_hours` has `statueSweep`. Fixed on the
  way: `make_mantis_examples.mel` stopped at the race game (`$blue` declared twice at the top level), so the examples
  after it were not written. Left: Cancel and a stall limit while the process renders.
- 17/12/2026: Stability pass, Lighting, the two render settings scenes (`AZTEK_STABILITY_SCENES='*render_settings*'
  context_stability.py lighting lighting` under Xvfb, after 6.1e3b and the merge of 6.1e2 and 6.1e4a). Aztek was there
  at the end, no dialog came up and no error line was written; 0 and 1 row menus opened, the Tab menu and the node
  buttons pressed in both. Not reached: the pass finds a node's rows by their squares, and a stage's render settings
  and product rows have none, so their menus were pressed only by `context_stage_render_settings_edit.py` and
  `context_stage_render_settings.py`, which passed. Seen: in `a_stage_with_render_settings` the settings node's live
  preview was a dark square with no line under it at the pass's end, while the Render View beside it showed the
  finished render; not looked into.
- 17/12/2026: Lighting 6.1e3b, making and editing a stage's render settings from the Lighting context
  (`crates/aztek_usd/src/render_settings_edit.rs`; `usdRenderSettings -create`, `-addProduct`, `-removeProduct`, `-edit
  -setting`). Settings from the scene's own size, motion blur and render camera (written into the stage under
  `Cameras`), a product of the scene's AOVs sharing the vars the stage has, the settings' and products' values edited
  in place from their rows (double click), Make Default and Take Out in the rows' menus, two Tab entries; every change
  one step of undo, every value checked before any is written. Tests: `stage_render_settings_edit.rs` (6, right and
  wrong ways), `context_graph.rs`'s Tab entries, the unit scene `render_settings_made_from_the_scene`, and
  `tools/ui_checks/context_stage_render_settings_edit.py` under Xvfb (passed). Found on the way: the built-in
  plug-ins load once a thread, so a second `Core` in one thread (tests only) had no USD commands; the Tab entries'
  test now runs each entry on its own thread. Seen, not changed: `undoInfo -q -undoName` gives an empty name for
  every USD stage edit (`stages.rs` records no label). Left: e3c (Compute, `aztek -render`, a worker process).
- 17/12/2026: Lighting 6.1e4a, a stage's variant sets in the Lighting context (`crates/aztek_usd/src/variants.rs`,
  rows in `aztek_host/src/context_graph.rs`). Each variant set of a stage's prims is a row under its lights: the prim,
  the set, the chosen variant and the others; the square steps to the next variant, the menu has Next, Choose for each
  other variant and Select; each choice is `usdPrim -setVariant`, one undo step; a set with nothing or an unknown
  variant chosen is struck out; the stage's line counts the sets; past 40 rows a last row says how many more. Harold
  renders what the choice composes. `a_gallery_after_hours` gained an `evening` set (`afterHours`, chosen, and
  `openingNight`: a warm fill and two track spots); unit scenes `a_stage_lighting_rig_by_variant` and
  `a_stage_variant_not_in_its_set`. Tests in `aztek_usd/tests/stage_lights.rs` and `aztek_host/tests/context_graph.rs`;
  Xvfb check `tools/ui_checks/context_stage_variants.py` (the square, the menu by pointer, undo and redo, ten fast
  clicks and ten undos, an unknown variant, the scene opened again, the stage file taken away and back, a new scene).
  Found and fixed on the way: `aztek -render` (Render Sequence and Compute's render node with it) loaded no built-in
  plug-ins, so a scene's USD stages were left out of a batch render (no prims, no stage lights); test
  `aztek_host/tests/render_batch.rs` through the program, failing on the program before. Seen, not fixed: a batch
  render of a Mantis example looks for its `sourceimages/` under the default project, so the gallery's bench legs
  render untextured there. Left: 6.1e4b, per-shot overrides on a shared sequence as layers.
- 17/12/2026: Lighting 6.1e2, a stage light's links made and broken from the Lighting context. `usdPrim -lightLink`,
  `-breakLightLink` (repeatable, a bare path or `proxy,/path`, `/` for everything), `-linkSelection`,
  `-breakSelection` (the selected stage lights and prims, or one light named) and `-q -lightLinks`; `Links::light`,
  `unlight` and `apply` in `harold/external.rs` write the fewest entries (`crates/aztek_usd/src/prim_cmds.rs`,
  `lights.rs`). A light's row menu has Light or Stop Lighting for each selected prim of its stage, both for several,
  Light Everything and Light Nothing; the Tab menu has Make and Break Stage Light Links. One undo step each; the
  stage's file is not written until saved. A row's whole text now shows over it, since the node's width cuts it short
  (`app/src/contextview.cpp`). Not done: wires. A stage's prims are not nodes of the context, so there is nothing to
  wire to; the links are on the row and its menu. Checked: `aztek_usd` `stage_lights` (four new tests: the fewest
  entries, undo and redo with Harold following, the selection and the wrong ways (no light, no prim, a prim not
  there, a light that is not one, another stage's prim, a bare name, the stage's file gone, twice), a hundred prims
  at once), `aztek_host` `context_graph` (the row menu and Tab entries, undo, the wrong ways), and
  `tools/ui_checks/context_stage_lights.py` under Xvfb on two screens (Light head picked from the vase spot's menu
  with xdotool, undone, the tooltip). Unit scenes `a_stage_light_turned_to_the_other_prim` and
  `a_stage_light_kept_from_two_picked_prims`. Tests ran as release builds in the app's cargo folder, since a second,
  debug build would not fit in the run on two cores.
- 17/12/2026: Lighting 6.1e3a, a stage's render settings: `RenderSettings`, `RenderProduct` and `RenderVar` prims read
  (`crates/aztek_usd/src/render_settings.rs`, `usdRenderSettings -list`, `-query`, `-render`), Harold rendering by them
  through the stage's camera at their resolution, each raster product to its file with the AOVs its vars name, and the
  settings and products as rows under the stage in the Lighting context with Render and Select. Tests:
  `stage_render_settings.rs` (7, right and wrong ways), `tools/ui_checks/context_stage_render_settings.py` under Xvfb.
  Left: e3b (making and editing them from the context) and e3c (Compute, `aztek -render`, a worker process); the
  render runs in Aztek's process and holds the interface while it runs (about 50 s for the gallery's two products on
  two cores).
- 17/12/2026: Lighting 6.1f, a live Harold preview in the context (`crates/aztek_scene/src/harold/commands.rs`
  `haroldPreview`, `view_render.rs` `update_through_camera`, `app/src/contextview.cpp`). The renderer's settings node
  shows Harold's progressive picture through the render camera at the settings' shape, started again at every change,
  with a line on the camera and the pass; Render and Render Settings buttons; Pause and Resume Live Preview in its menu
  (optionVar `azContextPreviewPaused`); no camera, a picture too large and a failed render are its line and one
  warning. Tests in `aztek_scene/tests/harold_preview.rs` and `context_graph.rs`, two unit scenes, Xvfb check
  `tools/ui_checks/context_live_preview.py`. Left: a larger preview, choosing its camera on the node, the preview by
  render layer. Seen: on two cores with no GPU a change holds the interface up to 2.2 s with the preview running
  against 0.7 s paused (the render and the software view share the cores); the render threads could run at a lower
  priority, which needs a field on `aztek_render`'s `JobOptions`.
- 17/12/2026: Stability pass, Rig & Animation, all 7 scenes (2 examples, 5 unit scenes; the fourth pass over this
  context), after 7.1b: `context_stability.py rig_and_animation rig` under Xvfb, about 28 minutes on two cores. Aztek
  was there at the end and no dialog came up; 8, 8, 8, 7, 5, 2 and 2 menus opened. The error lines are the same as on
  16/12/2026, once in each scene: the Tab menu's entries with nothing fit selected (`ikHandle`, `skinCluster`, the five
  constraints) and `delete: BaseAnimation goes when the last layer does`. Nothing new found; nothing fixed.
- 17/12/2026: Lighting 6.1e1, a stage's own lights (`crates/aztek_usd/src/lights.rs`, `harold/external.rs`'s light
  sources). Harold renders a proxy's UsdLux lights (sphere and spot, distant, rect, disk, cylinder, dome with its image)
  at the stage's time, with colour temperature, normalize, diffuse, specular and shadows, by `collection:lightLink`;
  `visibility` turns one off. The Lighting context lists them as rows under the stage, a square turning each off and
  on. Found and fixed on the way: Harold ignored light links for an area light or the dome met by a ray a surface's
  BSDF sent out, so a surface linked away from one was still lit (scene light links too); and Harold rendered the
  small glyphs the view draws for a stage's lights and cameras. Left: a rect light's texture, shadow links, the dome's
  other formats, filters on stage lights, the viewport's own lighting taking stage lights, editing links from the
  context (e2). Example `a_gallery_after_hours`, unit scenes `a_stage_light_kept_from_one_prim` and
  `a_stage_light_turned_off`, UI check `tools/ui_checks/context_stage_lights.py`.
- 17/12/2026: Harold in the view, 7.1b: what the view lays over a surface is drawn over Harold's picture
  (`crates/aztek_host/src/viewport.rs`, `Over` and `draw_over_picture`). A selected object's wire, Wireframe on Shaded,
  a mesh's points, edges and selected faces' tint in component mode, the symmetry tint and a live surface's wire are
  kept back while the surfaces are drawn and drawn after the picture against the surfaces' depth; the grid too, so it
  shows round the objects over Harold's background and not through them. A USD stage's prims are now drawn under the
  picture for their depth. Not taken: Lighting 6.1e2 to e4 follow e1, which another run had in progress. Checked: the
  unit scene `tests/unit_scenes/viewport/selection_over_harold.ma` (with its `.aza`, `.azb` and `.mel`) under Xvfb with
  `tools/ui_checks/harold_selection_over_picture.py`, run by `aztek_host`'s `harold_view_over_picture` (it fails on the
  code before: the ball's wire is not seen), with the wrong ways (every face of every mesh selected, the selection
  changed ten times while it renders, the grid off and on in component mode, Wireframe on Shaded, a new scene with
  components selected); `tools/ui_checks/harold_in_view.py` again; `mantis_examples`, `scene_format`,
  `viewport_culling`. Left: the grid on a floor at the grid's own height shows through it as it does without Harold;
  where Harold's surfaces differ from the view's (displacement, subdivision) the depth is the view's.
- 17/12/2026: Stability pass, Geometry, the scenes the pass of 16/12/2026 did not reach (`the_same_edits_in_the_other_order`,
  `two_branches_into_one`) and the example `a_lighthouse_on_the_rocks` (`AZTEK_STABILITY_SCENES='t[hw]*'` and
  `'a_lighthouse*'` with `context_stability.py geometry geometry` under Xvfb, about 8 and 19 minutes on two cores):
  every button, node menu entry, Tab entry and drag pressed; Aztek still there at the end, no dialogs. All 83 error
  lines were the memory check refusing an edit pressed again and again (`polySmooth: the result would have about 1.6
  million faces ...`), which is right. Seen, not fixed: after many edits pressed on one mesh, the new nodes stack on top
  of each other at the head of the chain in the Context View until it is laid out again.
- 17/12/2026: Lighting 6.1d4b, the Render View by layer (`crates/aztek_scene/src/harold/commands.rs`,
  `app/src/renderview.cpp`). The view's toolbar has a Layer field once the scene has layers (Current layer, each layer
  by the name its images go by, Every renderable layer), and Render > Render All Layers. A layer chosen renders without
  being left current: it is made current while the scene is read for Harold and the layer before is current again
  before the render starts, off the undo stack, so nothing is left to undo, the scene is not modified and IPR does not
  restart on the switch. A run of layers renders one after the other from the view's poll, each image kept as a
  snapshot under its layer's name; Stop or a new render ends the run, a stopped render is not kept, a layer deleted
  while waiting ends the run with a line. `hrender -async -renderLayer`, `-ipr start -renderLayer` (one layer only)
  and a waited `hrender -renderLayer a,b` (a file each, in each layer's folder). Found and fixed: a batch render's layer
  switches went on the undo stack, leaving the scene modified. Checked: `aztek_scene` `render_view_layers` (six new
  tests, the wrong ways among them), `render_layers`, `harold`, `harold_view`, `render_setup*`, `aztek_host`
  `pipeline`, `mantis_examples`, `batch`, `tools/compat/run.py`, and under Xvfb `tools/ui_checks/render_view_layers.py`
  on `layers_rendered_one_by_one` (one layer, every layer, Stop half way, twice in a row). Left: the Render Layer
  Editor.
- 17/12/2026: Stability pass, Lighting, the four render setup scenes made before 6.1d3c2 landed here, the new
  `a_render_setup_layer_that_follows_the_scene` among them (`AZTEK_STABILITY_SCENES='*render_setup*'
  context_stability.py lighting lighting` under Xvfb, about 19 minutes on two cores, with the setup layers following
  the scene after every press): every button, menu entry, Tab entry and drag pressed; Aztek still there at the end, no
  error lines, no dialogs. Found while testing, fixed: two sessions made at once on two threads could panic
  registering `azCollection` (and `azPolyEdits` the same way).
- 17/12/2026: Lighting 6.1d3c3, a setup layer that follows the scene while current (`render_setup::follow`, run after
  each command inside its undo step): objects made, renamed, reparented or deleted join and leave it as its collections
  pick, overrides, selectors and collections changed by any command take effect at once, a value set by hand on a plug
  whose override did not change is kept, each warning said once. Worked out again only when the setup's nodes, the
  scene's names or its connections changed. On the way: a colour attribute a file adds with children of its own names
  (`attrValueR`, `multiplyG -dv 1`) keeps them and their defaults when read and written, and the Python model names an
  override's colour children after the plug's. Tests `render_setup_follow.rs`, `ma_file.rs`; unit scene
  `a_render_setup_layer_that_follows_the_scene`; Xvfb check `tools/ui_checks/render_setup_follow.py`. Left: an
  animated value driving an override's `attrValue` is taken only when the layer is made current again; a script that
  makes thousands of objects in a setup layer is about four times slower than outside one (1000 lights: 2.04 s against
  0.52 s, release, two cores).
- 17/12/2026: Stability pass, Lighting, the four render setup scenes (`AZTEK_STABILITY_SCENES='*render_setup*'
  context_stability.py lighting lighting` under Xvfb, about 16 minutes, the new
  `a_render_setup_with_light_and_aov_collections` among them): every button, menu entry, Tab entry and drag pressed;
  Aztek still there at the end, no error lines, no dialogs.
- 17/12/2026: Lighting 6.1d3c2, the light and AOV collections (`crates/aztek_scene/src/render_setup.rs`). A layer's
  `lightsCollection` picks every light, so each is in the layer; a `lightsChildCollection` under it picks one light (its
  transform named stands for its light) and holds the overrides on it. A layer's `aovCollection` holds an
  `aovChildCollection` for each AOV it changes, whose `arnoldAOVChildSelector` names the `aiAOV` node; an override on
  `enabled` turns that AOV off for the layer, and `aztek -render -rl` then writes no image of it there. Read, written
  (`.ma`, `.aza`, `.azb`), applied when made current and when saved in the layer; AOV nodes are no members; the lights
  and AOV collections do not narrow what is under them. Python: `lightsCollectionInstance`, `aovCollectionInstance`,
  `hasLightsCollectionInstance`, `hasAOVCollectionInstance`, `LightsCollection.createCollection`,
  `AOVCollection.createCollection`, `AOVChildSelector`; Lighting context lines `AOV aiAOV_diffuse, picks 1`. Found and
  fixed: `aiAOV` nodes were dropped when a file was read; a selector filtered to shapes or lights that named a transform
  picked nothing. Wrong ways checked: an AOV selector naming a missing node, a mesh, or nothing; a light child naming a
  mesh; an AOV child with no selector; a light child and its parent in a loop; collections turned off; the AOV node
  deleted while the layer is current, and that undone (under Xvfb); opened twice in the layer; a new scene. Tests
  `crates/aztek_scene/tests/render_setup_lights_aovs.rs`, the end of `crates/aztek_host/tests/render_setup_api.py`;
  unit scene `a_render_setup_with_light_and_aov_collections`; Xvfb check
  `tools/ui_checks/context_render_setup_lights_aovs.py`; pictures `docs/mantis-lighting-render-setup-lights-aovs.png`
  and `-lights-aovs-harold.png`. Checked: `aztek_scene` `render_setup*`, `render_layers`, `ma_file`, `examples_open`,
  `harold`; `aztek_host` `render_setup_api`, `context_graph`, `mantis_examples`, `scene_format`, `batch`, `pipeline`;
  `tools/compat/run.py`. The Render Setup window (6.1d3b3, landed beside it) lists them as collections, an AOV's
  with an AOV field (`docs/mantis-lighting-render-setup-window-lights-aovs.png`). Left: d3c3.
- 17/12/2026: Stability pass, Compute, the example `the_mill_overnight` only (`AZTEK_STABILITY_SCENES='the_mill*'
  context_stability.py compute compute` under Xvfb on a machine of two cores): stopped by its own 15 minute limit
  while still pressing (the last was Run on `setToUsd`), since each Run renders, draws or exports in turn. Aztek had not
  crashed. The error lines are those seen before: `finals` fails its tasks with exit 127 (no machines named render01
  to render04 here), and `toEditorial` run alone says `dailies` has not run yet. The 46 unit scenes were not passed
  over.
- 17/12/2026: Lighting 6.1d3b3, the basics of the Render Setup window (`app/src/rendersetupwindow.cpp`, Windows >
  Rendering Editors > Render Setup, `RenderSetupWindow`): the scene and the setup's layers, collections and overrides
  as a tree with Visible and On ticks, a property editor (a collection's filter, pattern and named objects, an
  override's value), the context menu and toolbar (create, rename, delete, set visible, select members, create
  absolute override), all through the Python model, so each change is one undo step; its selection is the scene's.
  `renderSetupHighlight` and `maya.app.renderSetup.model.utils.nameToUserNode` came with it, so the Outliner's Find
  in Render Layers runs to the end. Found and fixed on the way: quitting Aztek with any window opened by name (Skin
  Tools, the Spread Sheet, Render Setup) crashed it, as the main window's list of them was gone before they were;
  `batch.rs` now opens eleven of them and quits. And `renderSetupFind` failed for Find in Render Layers on one
  layer, which glues `-includeLayers` to the flag's own value (`-inRenderLayers beauty-includeLayers`). Left:
  dragging (to reorder, an attribute onto a collection), the isolate tick, the window's own selection, JSON import
  and export, and the rest of 6.1d3c. Relative overrides (6.1d3c1, landed beside it) show and edit in the window.
- 17/12/2026: Stability pass, Lighting, the three render setup scenes (`AZTEK_STABILITY_SCENES='*render_setup*'
  context_stability.py lighting lighting` under Xvfb, the new `a_render_setup_that_dims_and_tints` among them): every
  button, menu entry, Tab entry and drag pressed; Aztek still there at the end, no error lines, no dialogs.
- 17/12/2026: Lighting 6.1d3c1, relative overrides (`crates/aztek_scene/src/render_setup.rs`). `relOverride` and
  `relUniqueOverride` are node types of `aztekRenderSetup`, read and written as the reference writes them, and applied:
  the value before them (an earlier override's in the layer, else the plug's outside any layer) times `multiply` plus
  `offset`, part by part for a colour, rounded for a whole number. Made current again, or saved and opened in the layer,
  they do not scale twice. Python: `createRelativeOverride` on a collection and on the render settings collection,
  `RelOverride` and `RelUniqueOverride` with `finalize`, `setMultiplyVal`, `setOffsetVal`, `getMultiply`, `getOffset`,
  `multiplyPlugName`, `offsetPlugName`, undoable. Lighting context: `intensity × 0.5 + 0.05`. Wrong ways checked: no
  multiply or offset, a bool, an enum or a text, a colour factor on a number, a node not there, made current twice,
  saved and read twice in the layer, huge and NaN factors, a bare override never finalized, a new scene with the
  context up. Tests `crates/aztek_scene/tests/render_setup_relative.rs`, the end of
  `crates/aztek_host/tests/render_setup_api.py`; unit scene `a_render_setup_that_dims_and_tints`; Xvfb check
  `tools/ui_checks/context_render_setup_relative.py` (clicks Make Current, edits and undoes while current, reopens);
  pictures `docs/mantis-lighting-render-setup-relative.png` and `-relative-harold.png` (`aztek -render -rl`). The
  Python names `setMultiplyVal`, `setOffsetVal` and the attribute names `multiply` and `offset` are from the reference's
  documented interface as remembered, not checked against it. Left: d3c2 and d3c3.
- 17/12/2026: Stability pass, Materials, all 13 scenes (the example `the_apothecarys_shop` and 12 unit scenes;
  the third pass over this context): `context_stability.py materials materials` under Xvfb, about 55 minutes. Aztek
  was there at the end and no dialog came up. The error lines are Assign's refusals seen before (nothing selected, or
  a material just made from Tab selected). In `the_apothecarys_shop` and `swatches_of_every_kind` no node button was
  pressed: framed whole, the buttons are too small to find. Nothing else found.
- 17/12/2026: Lighting 6.1d3b2, the commands scripts call on a render setup
  (`crates/aztek_scene/src/render_setup_cmds.rs`, registered by `aztekRenderSetup`): `renderSetup -query
  -renderLayers`, `renderSetupLegacyLayer`, `renderSetupFind` (with the reference's Outliner menu's call as it builds
  it), `renderSetupSelect` (one undo step, `-query` of layers, collections and overrides) and `renderLayerMembers`.
  Left: `renderSetupHighlight` and `RenderSetupWindow` with the window (6.1d3b3), `renderSetupLocalOverride` (a
  question above).
- 17/12/2026: Lighting 6.1d3b4, the render setup's nodes in the Lighting context. Each `renderSetupLayer` stands for
  the render layer it drives (no longer shown itself), with Make Current and Select Members, over its collections in
  order; a collection over the collections and overrides under it and wired to what it picks (objects at the edge, up
  to 12), its selector a part of it, its button Select What It Picks; an override's line says what it sets to what,
  and one of a named node is wired to it and selects it. Lines say `off` and `off above`. Tried the wrong ways: a
  setup layer driving none, no selector, collections in a loop, an override with no attribute or value, one naming a
  missing node, an unknown type filter, twenty picks, made current twice, picks deleted, the setup layer deleted while
  current, a new scene. Tests in `aztek_host/tests/context_graph.rs`; checked under Xvfb by
  `tools/ui_checks/context_render_setup.py`; picture `docs/mantis-lighting-render-setup.png`. Left: a wire dragged to a
  collection to add to it, and editing from the nodes, which wait for d3b2.
  Found: a `renderLayer` made with `createNode` (no `renderLayerManager.rlmi` id, so `rlid` 0 as the default layer's)
  cannot be made current: `editRenderLayerGlobals -crl` says nothing and the default layer stays current. Listed
  under Questions for srlegrand.
- 17/12/2026: Stability pass, Lighting, the two render setup scenes (`AZTEK_STABILITY_SCENES='*render_setup*'
  context_stability.py lighting lighting` under Xvfb, `a_render_setup_made_by_a_script` among them): every button,
  menu entry, Tab entry and drag pressed; Aztek still there at the end, no error lines.
- 17/12/2026: Lighting 6.1d3b1, the render setup's Python model for scripts
  (`crates/aztek_host/python/render_setup_api.py`): `maya.app.renderSetup.model.renderSetup`, `renderLayer`,
  `collection`, `selector`, `override` and `typeIDs` make, link, edit, rename, delete and switch layers, collections,
  selectors and absolute overrides over the nodes of d3a, one undo step a call, the visible layer brought in line at once
  (`editRenderLayerGlobals -currentRenderLayer` on the current layer now does that for a layer the setup drives). Tests
  `aztek_host/tests/render_setup_api.rs` (made, switched, edited while visible, undo, saved and opened, deleted while
  visible, 40 layers, empty and repeated names, a missing plug, a relative override refused, a deleted handle, a new
  scene); unit scene `a_render_setup_made_by_a_script`, written by the model from `make_mantis_unit_scenes.mel`; its three
  layers rendered by Harold (`docs/mantis-lighting-render-setup-script.png`); in the interface under Xvfb, a script
  switching to `warm` with the Script Editor open (`docs/mantis-lighting-render-setup-script-editor.png`). Checked: `render_layers`, `render_setup`,
  `examples_open`, `ma_file`, `mantis_examples`, `scene_format`, `context_graph`, `python`, `batch`,
  `tools/compat/run.py` (7 of 9, as before). Left: d3b2 to d3b4; `encode` and `decode`, `names()`, relative overrides.
- 17/12/2026: Lighting 6.1d4a, batch renders by layer. `aztek -render`, `hrender -batch` and `render -batch` render
  once for each renderable layer (each made current in turn, the one current before current again at the end, also
  after a failure), each into a folder named after it unless the prefix has `<RenderLayer>`; `-rl` (and `hrender
  -renderLayer`) names the layers, `masterLayer` the default one, `on` and `off` as the reference takes them; a wrong
  name renders nothing. Render Sequence has Render layers; Compute's `azRenderOut` has `renderLayers`;
  `renderSettings -layer` names a layer's images; a render setup's layer goes by its own name (`beauty`, not
  `rs_beauty`) in folders and in `-rl`. Found and fixed: Render Sequence's output folder was the first
  image's folder, so a prefix with folders in it was taken twice. Unit scene `layers_rendered_one_by_one`. Checked:
  `aztek_scene` `render_layers` (six new tests) and `harold`, `aztek_host` `pipeline` (one new test), `mantis_examples`,
  `scene_format`, `batch`, `tools/compat/run.py`, the command line the wrong ways (an unknown layer, `-rl` with no
  name, a missing file, a layer not renderable named), and under Xvfb `tools/ui_checks/render_sequence_layers.py`.
  Left: the Render View (6.1d4b).
- 17/12/2026: Stability pass, Lighting, the five render layer scenes (`AZTEK_STABILITY_SCENES='*layer*'
  context_stability.py lighting lighting` under Xvfb, `layers_rendered_one_by_one` among them): every button, menu
  entry, Tab entry and drag pressed; Aztek still there at the end, no error lines.
- 16/12/2026: Lighting 6.1d3a, the reference's render setup in files (`crates/aztek_scene/src/render_setup.rs`).
  `renderSetup`, `renderSetupLayer`, `collection`, `renderSettingsCollection`, `simpleSelector`, `absOverride` and
  `absUniqueOverride` are node types of the built-in plug-in `aztekRenderSetup` (found as `renderSetup.py`), read and
  written by the reference's short names; each setup layer's collections (static selection, pattern, type filter,
  collections under collections, items turned off) and overrides become the members and adjustments of the render
  layer it drives, when the file is read and when the layer is made current. Render layer members are now written as
  the reference writes them (`layer.ri` into `object.rlio[k]`, seen in a file the reference saved); the older form is
  still read, and the five lighting unit scenes with layers were written again. Tests `aztek_scene/tests/render_setup.rs`
  (round trip through `.ma`, `.aza`, `.azb`, saved in a setup layer, overrides changed, broken setups that warn and do
  not hang, an import over a scene with one); unit scene `a_render_setup_of_two_layers`; checked under Xvfb by
  `tools/ui_checks/context_render_setup.py` (each layer's Make Current clicked, undo and redo, opened twice, a new scene),
  picture `docs/mantis-lighting-render-setup.png`. A real lighting file with a render setup (from GitHub, not kept)
  loaded with `load_ma` with no warning about its setup. Left: d3b and d3c; the long names where files give only the
  short are Aztek's; nothing checked against the reference itself.
- 16/12/2026: Lighting 6.1d2, render layers in the Lighting context. Each layer is a node (the default one too once
  there is another), wired to what it holds up to 12 and to its overrides, each a node of its own between the layer and
  what it overrides with its value in the layer and outside; Make Current on a layer's button, Add and Remove Selected
  Objects and Select Members in its menu, Remove Override on an override; a wire between an object and a layer puts it
  in or takes it out; Tab makes layers and overrides of the selected lights. The default layer's bookkeeping
  adjustments are not shown as overrides, and connections into a layer no longer draw wires back into it. Unit scene
  `three_layers_and_their_overrides`. Checked: `context_graph` (two new tests), `mantis_examples`, `scene_format`,
  `pipeline`, `rt_graph`, `batch`, `examples_open`, `tools/compat/run.py` (7 of 9, as expected), and under Xvfb
  `tools/ui_checks/context_layers.py` (each Make Current button clicked, values checked, undo), the two-screen pictures,
  and `context_stability.py lighting lighting` on the new scene (Aztek still there, no error lines). Left: editing an
  override's value from its node; the render setup's nodes (6.1d3).

- 16/12/2026: Lighting 6.1b3a, a light's filters in its Attribute Editor. The Harold section of a point, spot,
  directional or area light ends with Light Filters (a section of its own on the ai lights): the filters on it in
  `aiFilters` order with the Lighting context's line on each, Add Filter (a new Blocker or Decay, and on a spot a new
  Gobo or Barn Doors; under In the Scene the filters elsewhere that can go on it), Select or a double click to show a
  filter's tab, Remove to take it off this light alone. Each button is one undo; the tab rebuilds when a filter goes on
  or off from anywhere, since the filters ride in the light's tab of the snapshot. Tried the wrong ways: a name that
  is no light, a mesh, a plug, the transform for the shape, Remove run twice, a filter on the light twice, the filter
  and the pinned light deleted under an open tab, undo of a new gobo with its checker. Tests in
  `aztek_host/tests/context_graph.rs`; the unit scene `four_filters_on_a_spot_one_shared`; the picture
  `docs/mantis-ae-light-filters.png`. Left: b3b, the viewport's own lighting.
- 16/12/2026: Lighting 6.1b3b2, the gobo in the viewport's own lighting, Realtime and Viewport 2.0. The slide is
  baked as a render bakes it (`harold::lights::view_slide`, kept until something feeding `slidemap` changes; images
  found from the scene and project), sent in a storage buffer beside the light block (`lighting::SlideTexels`, 4
  slides of 256 a side for a view, a plain colour one texel), and sampled by `filter_gobo` in GLSL as `Gobo::at`.
  Tried the wrong ways: the slide's image missing, its texture deleted, a ramp put on it, scale 0, rotate 1e30,
  density -4 and NaN, a grid shorter than it says, five textured gobos (the fifth left out whole, the next light's
  plain gobo too once full), a gobo on a point light, a light deleted and undone under the lit view: no crash, no
  error line. Tests: `aztek_host` `lighting` (`the_views_gobo_is_harolds`, `too_many_slides_stop_at_the_views_end`)
  and `render`, `aztek_scene/tests/light_parity.rs` (`gobo_lights`, `the_views_slide_is_baked_once`). Unit scenes
  `gobos_in_the_lit_view` and `more_slides_than_the_view_holds`; the picture `docs/mantis-view-gobos.png`. Found and
  fixed on the way: the view read the filters' textures with no scene or project, so an image named relative to the
  scene was not found; `lights::scene_light_in` and `lighting::chosen` now take both. Left: the OpenGL view.
- 16/12/2026: Lighting 6.1b3b1, the blocker, the decay and the barn doors in the viewport's own lighting (Use All
  Lights, Use Selected Lights), in the Vulkan view's Realtime renderer and its Viewport 2.0 path, as Harold applies
  them: `lights::filter_factor` (Harold's `Filter::at`, the filters read by `harold::lights::view_filters`) in
  `viewport_diffuse`, the same in GLSL in both lit shaders (`light_filters_glsl!`), the filters in view space in the
  light block (`lighting::encode_filters`, 512 rows for all the view's lights; past them a light's later filters are
  left out whole). Directional, point, spot and area lights take them; ambient and volume lights are left unfiltered
  in the view. Tried the wrong ways: a hundred blockers on one light (85 taken, nothing written past the block, no
  error), a gobo, barn doors on a point light and a material on `aiFilters` (passed over without a word, since the view
  asks every frame), a light with no filters. Tests: `aztek_scene/tests/light_parity.rs` (`filtered_lights`,
  `filters_the_view_passes_over`), `aztek_host` `lighting` and `render` unit tests. Unit scenes
  `filters_in_the_lit_view` and `more_filters_than_the_view_holds`; the picture `docs/mantis-view-light-filters.png`,
  both paths looked at under Xvfb. Seen, not changed: in `filters_in_the_lit_view` Harold's planks repeat finer than
  the viewport's, and Harold's floor is brighter overall. Left: b3b2, the gobo; the OpenGL view has no light block and
  takes no filters.
- 16/12/2026: Stability pass, Lighting, the four scenes with render layers (`the_night_market` and the three render
  layer unit scenes, `saved_in_a_render_layer` opening in its layer), `context_stability.py lighting lighting` under
  Xvfb after the merge with the gobos and barn doors: Aztek still there at the end, no error lines. Wrong ways tried in
  the tests and in batch: names that are no layer, the default layer edited or adjusted, a driven plug, a mesh plug, a
  plug that is not there, adjusting and switching twice, undo and redo of a switch, a current layer deleted, an import
  saved in a layer into a scene with a layer of the same name, and 2000 objects with 1000 adjustments (made in 0.6 s,
  switched in 0.03 s).

- 16/12/2026: Lighting 6.1d1, render layers underneath (`aztek_scene/src/render_layers.rs`). `createRenderLayer`,
  `editRenderLayerMembers`, `editRenderLayerGlobals -currentRenderLayer` and `editRenderLayerAdjustment` with the
  reference's flags; members by `message` into `dagSetMembers`, adjustments as plugs into `adjustments[k].plug` with
  the layer's value beside; switching keeps the leaving layer's values, puts back those outside it (held by the default
  layer meanwhile) and sets the new one's, as one undo step. Harold renders and the viewport draws the current layer's
  members only. Read from and written to `.ma`, `.aza` and `.azb` as the reference writes a legacy layer (`rlio` into
  `dsm`, `adjs[k].plg` and `.val`, `rlmi` and `crl`), from memory of its files, not checked against the reference.
  `the_night_market` has two layers; three unit scenes. Left: d2 to d4, adjusting a
  connection or a material assignment, the Render Layer Editor.
- 16/12/2026: Lighting 6.1b2, the gobo and the barn doors. `aiGobo` puts a slide on a spot light: `slidemap` takes a
  colour or any texture the materials take, baked on a grid 256 across through the same network, turned, scaled,
  moved and wrapped as asked, met with the light by blend, replace, add or sub, faded by density. `aiBarndoor`'s four
  flaps cut the cone from the top, right, bottom and left along slanted edges, softened by their edge widths. Both act
  only on spot lights; on another light they are said and passed over. `.ma`, `.aza` and `.azb` keep them; Tab has
  Gobo and Barn Doors on the selected spots; the Lighting context's line says what each does and when it is on no spot.
  Tried the wrong ways: a point light, a slide from a missing image, rotate 1e30, density -4, scale 0 and -1e9, an
  offset of 1e20, enums at their last value, flaps past each other and edges of -3 and 1e9, a cone of 0, a spot
  scaled to nothing, a grid with fewer texels than it says, made twice with nothing selected, the spot deleted under
  them and undone. Tests in `aztek_render`'s lights, `aztek_scene/tests/harold_gobo_barndoor.rs` and
  `context_graph.rs`; four unit scenes; `the_last_act` gets a window gobo (the image `gobo_window.png`, drawn for the
  repository) and leafy light through a noise gobo cut by barn doors. Found on the way and fixed: a float named
  `rotate` on any node was taken for an angle and stored in radians, so the gobo's turn came out wrong;
  `unit_tables.rs` now leaves the gobo's `rotate` and `offset` as plain numbers. Left: the filters in the Attribute
  Editor and the viewport's lighting (b3); the attribute names and senses are as remembered (see Questions).

- 16/12/2026: Lighting 6.1c, collections (`aztek_scene/src/collections.rs`, working names `azCollection` and
  `collection`). An object set that gathers by a name pattern (`*`, `?`, `-` to leave out, `|` for paths) and a type
  filter each time it is asked, beside members added by hand. Light links take it at either end, so Harold, the
  viewport's lights and `lightlink -q` light what it gathers now; `LinkTable` works out each linked set's members once.
  Saved in `.ma`, `.aza` and `.azb` with its pattern and types, its gathered members not written. In the Lighting
  context: its line, wires to what it holds and from the lights linked to it, drags to light it, add to it, take out
  or leave out, Tab > Collections. The example `the_night_market` and three unit scenes. Left: overrides (6.1d).

- 16/12/2026: Lighting 6.1b1, the light blocker and the light decay. `aiLightBlocker` (a shape under a transform,
  box, sphere, plane or cylinder, with density, colour, soft edges, roundness and a ramp) and `aiLightDecay` (near and
  far fades by distance) act on the lights whose `aiFilters` their message feeds; Harold applies them to direct light,
  to area, mesh and dome light met along a ray, and to fog. `.ma`, `.aza` and `.azb` keep them. In the Lighting
  context a filter stands over its lights with a line on what it does; a drag between a filter and a light offers
  Filter or Stop Filtering; Tab makes either on the selected lights. The viewport draws a blocker as its shape.
  Tried the wrong ways: a node on `aiFilters` that is no filter (said, passed over), a blocker scaled to nothing
  (said), out-of-range and NaN values (no panic), a filter on no light and a light deleted from under one (its line
  says on no light), undo. Tests in `aztek_render`'s lights, `aztek_scene/tests/harold_light_filters.rs` and
  `context_graph.rs`; four unit scenes; `the_last_act` gets a cloud's shadow over the moon and fading footlights;
  pictures by `context_pictures.py lighting` under Xvfb. Left: gobo and barn doors (b2), the Attribute Editor and
  viewport lighting (b3). The defaults are from the reference renderer's documentation as remembered, not checked
  against the reference (see Questions).

- 16/12/2026: Materials 1c, going into a material. A double click, Enter or I on a material in the Materials context
  shows its own network alone: what feeds it however far up, what it feeds however far down (its groups, their
  objects); a texture shared with another material stays, the other material does not. The path reads
  `Materials / <material>`; a root that is not a material, or one deleted while inside, shows the whole context.
  Graph in UberShade (a button over the view inside a material, the Tab menu, the material's menu) selects the
  material's groups and the material and runs the reference's `HypershadeGraphUpstream`, which graphs them and all
  that feeds them, stopping at the shapes. The reference's `HypershadeGraphUpDownstream`,
  `HypershadeGraphMaterialsOnSelectedObjects`, `HypershadeGraphAddSelected` and `HypershadeGraphClearGraph` came in
  with it (`app/src/runtime.cpp`, `hypershade.cpp`, `nodeeditor.cpp`, which are `main`'s files; see Questions).
  Tests in `context_graph.rs`; the unit scene `two_materials_share_a_texture`; `tools/ui_checks/context_material_dive.py`
  under Xvfb goes in with I, presses the button twice, closes the UberShade and presses it again, deletes the
  material while inside and undoes, opens a new scene while inside, goes into a texture by name and back out with U.
  Found on the way and fixed: the roots were laid out alone before what feeds them, so the material and its group
  stood over the placements in the UberShade's graph.

- 16/12/2026: Stability pass, Real-Time, all 9 scenes (4 games, 5 unit scenes; the third pass over this context):
  `context_stability.py real_time realtime` under Xvfb, about 48 minutes. Aztek was there at the end and the Script
  Editor got no error line; Play and Build... pressed in each, the Build into dialog came up and was closed. As on
  15/12/2026, `knock_down_the_wall` and `out_of_the_hedge_maze` were framed too small for the pass to find a node
  (Tab and 23 clicks in empty space only), and on the other seven a node's menu offered only Play, so no drags were
  tried. Nothing new found; nothing fixed.

- 16/12/2026: Scene format 4.1c1, the modelling node's edits as a list: in `.aza` (and so `.azb`) each edit of an
  `azPolyEdits` node is a `polyEdit` statement, its kind first, its fields as flags and each setting on a line of its
  own; reading turns the list back into the string `.ma` carries, so the three forms hold the same scene. A list is
  written only when it reads back to the very string; otherwise the `.ma` line stays. A statement that cannot be read
  is left out with a warning naming the node and the line, and the rest are kept. Tried the wrong ways: lists cut at
  every byte and with bytes changed (no panic), broken values, a kind that is not a string, a `polyEdit` outside the
  node, hand-written JSON, empty lists, twenty thousand edits, open, import and reference. `aza_edits.rs`, its tests,
  `tools/ui_checks/fold_list_file.py`, unit scene `scene/a_modelling_node_as_a_list.aza`; the fold unit scenes' `.aza`
  and `.azb` written again. Left: compositing networks once section 8 has them (c2); the statement's name under
  Questions.

- 16/12/2026: Harold in the view, 7a: the Renderer menu has Harold beside Default and Legacy. The view shows Harold's
  progressive render through the view's own camera at the view's own size (not the render settings'), started again
  on a change to the scene, the frame, the camera or the size, and not on what its own translation does to the scene;
  the picture through the view transform as the Render View shows it, none of the view's own lighting over it. The
  surfaces are still drawn under the picture, so a click selects and the guides and manipulators drawn after it meet
  their depth. A picture too large for the free memory is refused with both figures, a translation that fails is
  said once, a render whose thread panics ends as a failed render said once; each is a Script Editor line and the
  view goes on. Any Harold render's thread panicking (the Render View's too) now ends that render only, and its locks
  no longer stop the caller (`aztek_render/src/render.rs`). `crates/aztek_scene/src/harold/view_render.rs`, tests in
  `aztek_scene/tests/harold_view.rs`, `tools/ui_checks/harold_in_view.py` under Xvfb (the still life through its
  camera, the Move tool's manipulator over the picture, an apple clicked and selected, then ten moves while it
  renders, frame changes, the window resized, F, a new scene and the example opened again: Aztek still there, no
  Harold line in the Script Editor). Found on the way: the picture's quad set a millionth inside the near plane was
  clipped away by float precision with the camera far from the origin; it is now given in clip space. Left: the
  selection drawn over the picture and the grid hidden by Harold's surfaces (7b), the render in a worker process
  (7c), the OpenGL viewport (7d). Not measured: how fast it refines or follows a tumble with a GPU; here it draws in
  software, and each camera move translates the scene again.

- 16/12/2026: Stability pass, Materials with swatches, all 12 scenes (the example and 11 unit scenes, the two swatch
  scenes among them): `context_stability.py materials materials` under Xvfb, about 37 minutes. Aztek was there at the
  end and no dialog came up. The error lines are the refusals of Assign seen before (nothing selected, or a material
  just made selected). In `swatches_of_every_kind` (55 nodes in one wide row) no node button was pressed: framed whole,
  the buttons are too small to find. Nothing else found.

- 16/12/2026: Materials 1b, swatches. Every material and texture node in the Materials context shows Harold's
  picture of it under its name (`haroldSwatch`, as the Hypershade's swatches): a material on a ball, a texture flat.
  They are drawn on a thread of their own (`haroldSwatch -background`, at most two at once, a panic in one a failure
  and nothing more), only once on screen and again only when the node's signature changes. Unit scenes
  `swatches_of_every_kind` and `swatches_of_missing_images`; tests in `context_graph.rs`; `context_swatches.py` under
  Xvfb changes, deletes, undoes, leaves the context, opens new scenes and closes the view while swatches draw. The
  longest the interface was held was about 0.3 s, the same with the Scene context shown, so the software viewport's
  redraw and not the swatches (no GPU here, speed not otherwise measured). Left: a material's own network (1c).

- 16/12/2026: Stability pass, Lighting, all 9 scenes (3 examples, 6 unit scenes, `the_last_act` and the three light
  linking scenes among them): `context_stability.py lighting lighting` under Xvfb. Aztek was there at the end and no
  dialog came up; 3 to 6 menus opened in each. The one error line, once a scene, was Make Light Links from the Tab
  menu with no light selected; its message now says what to select (`lightlink: select at least one light and one
  object`). Nothing else found.

- 16/12/2026: Lighting 6.1a, light linking in the Lighting context (`aztek_host/src/context_graph.rs`). The line
  under each light says `lights all N`, `lights n of N` or `lights none`; a light that lights some but not all, and
  no more than 12 (`LINKS_SHOWN`), is wired to each object it lights, at the edge; an object selected in the scene
  stands at the edge; a drag between a light and an object offers Light or Stop Lighting; Tab has Make and Break Light
  Links for the selection. Harold now leaves a light out of the default light set dark until it is linked, also with
  no links in the scene (it lit everything before; `aztek_scene/src/harold/mod.rs`). Example `the_last_act`, unit
  scenes `a_light_that_lights_one_object`, `a_light_kept_from_the_floor`, `a_light_that_lights_nothing`. Tests in
  `context_graph.rs`, `mantis_examples.rs` and `aztek_scene/tests/harold.rs`. Left: the viewport was not checked for
  a light out of the default set with no links (`aztek_host/src/lighting.rs` handles it by its own code); shadow links
  are not shown.

- 16/12/2026: Contexts, 9b: every unit scene is kept as `.ma`, `.aza` and `.azb` side by side (126 scenes, 252 new
  files), written by `examples/tools/save_unit_scenes_in_every_form.py` at the end of `make_mantis_unit_scenes.mel`.
  `scene_format.rs`'s new test opens the three files of each, fails on a warning in opening, compares them saved as
  `.ma`, and names each failing scene, a missing form and a form whose `.ma` is gone. The tests now see the file
  reader's warnings (`aztek_host::install_logger`), which they never had: that found `a_skinned_arm_with_ik.ma`
  warning `polyCylinder1.out -> transformGeometry1.ig` on opening, a connection the reference writes into a
  transformGeometry in a mesh's history, now left to the history chain that already made it (`ma_file.rs`,
  `ma_file/history_io.rs`; tests in `aztek_scene/tests/rig_files.rs`). The two `scene_format.rs` tests run one at a
  time, since the playback range is the process's and two Cores at once mixed it. Seen and not fixed: a file of
  junk bytes named `.ma` opens as an empty scene with no error (an `.aza` of junk is refused).

- 16/12/2026: Stability pass, Rig & Animation, all 7 scenes (2 examples, 5 unit scenes; the third pass over this
  context): `context_stability.py rig_and_animation rig` under Xvfb, about 28 minutes. Aztek was there at the end and
  no dialog came up; 8, 8, 8, 7, 5, 2 and 2 menus opened. The error lines are the same as on 15/12/2026, once in each
  scene: the Tab menu's entries with nothing fit selected (`ikHandle`, `skinCluster`, the five constraints) and
  `delete: BaseAnimation goes when the last layer does`. Nothing new found; nothing fixed.

- 16/12/2026: Stability pass, Materials (`context_stability.py materials materials` under Xvfb, the example and the
  nine unit scenes): every button, node menu entry, Tab and drag pressed. Aztek was there at the end. The error lines
  were all refusals of Assign: with nothing selected (`hyperShade: nothing selected to assign ...`), or with the
  material the Tab menu had just made selected (`standardSurface2 can't take a material`). Both are right.

- 16/12/2026: Materials 1a, the Materials context (`materials`, between Rig & Animation and Lighting): placements,
  textures and utilities into materials, materials into shading groups, the objects under their groups at the edge
  (three or more as one node), rows counted from the bottom so each network is a column. Tab makes the materials,
  Harold's shaders, textures and utilities with their groups and placements in one undo; drags between nodes offer
  the inputs (main colour first), bumps, placements and assignments; a drag to nothing from a material offers textures
  for its colour, from a texture new materials fed by it; a material's button is Assign. Example
  `the_apothecarys_shop`, nine unit scenes. Left: swatches (1b), a material's own network (1c). Seen and not fixed:
  in Harold the marble counter (a fractal through a gamma of 2.2) reads plain white and the floor's checker of planks
  and stone reads as stone alone at that distance; `every_tool_of_every_context_runs` fails on the learned deformer's
  entry when the model worker is not built beside the test, as it did before this slice.

- 16/12/2026: Scene format 4.1b, `.azb`: Aztek's own binary scene file (working names `aztekBinary`, `.azb`), holding
  the `.aza` text byte for byte (words once and then by number, numbers as numbers, deflated, a CRC-32 and both
  lengths in the header) and read back through the same reader. `file -save`, `-open`, `-import`, `-reference`,
  `-exportAll`, `-exportSelected`, `-saveReference`, `-compress` and `translator` know it; File > Save Scene As, Open
  Scene, Import, Export, Create Reference, the options windows and a drop offer it. A file cut off, damaged, of a
  later version or asking for more memory than is free fails with a message and leaves the open scene. Every unit
  scene and Mantis example is saved as `.azb` too and compared on each run; one unit scene is kept as `.azb`. 4.2 to
  6.3 times smaller than the text on the scenes measured. Left: what `.ma` cannot hold (4.1c).

- 16/12/2026: Stability pass, Scene, all 6 scenes (1 example, 5 unit scenes, the new `.aza` one among them; the third
  pass over this context): `context_stability.py scene scene` under Xvfb, about 25 minutes. Aztek was there at the
  end and the Script Editor got no error line; 8, 3, 5, 1, 4 and 4 menus opened, Tab, drags and drops made in each.
  Still seen, not fixed: in `a_village_street` after the pass, nodes lie on top of group1, group2, group4 and group5
  ("4 inside" over "3 inside"), as on 15/12/2026. The layout (`context_graph.rs`, `layout`) gives every item its own
  place; what the view keeps is `placed_` in `contextview.cpp`, positions of dragged nodes by id, which a node made
  again under a name another had (Delete and undo, Tab's Empty Group) would take over. To look into with a test that
  deletes, undoes and checks `sitting_on_another` against the view's own positions.
- 16/12/2026: Scene format 4.1a, `.aza`: Aztek's own scene text (working names `aztekAscii`, `.aza`), the statements of
  `.ma` under a header of Aztek's (`//Aztek ASCII 1.0 scene`, `requires aztek`), taken by `file -save`, `-open`,
  `-import`, `-reference`, `-exportAll`, `-exportSelected`, `-saveReference` and `-compress`, by `translator`, and by
  File > Open Scene, Save Scene As, Import, Export, Create Reference, the options windows and a drop. A scene opened
  from one saves as one; a reference to one is written `-typ "aztekAscii"`. Every unit scene and Mantis example saved
  as `.aza` reads back the same as from `.ma` (`aztek_host/tests/scene_format.rs`); `aztek_scene/tests/aza_file.rs`
  (8 tests, the wrong ways among them); `tools/ui_checks/scene_format.py` through the dialogs under Xvfb; unit scene
  `tests/unit_scenes/scene/a_scene_in_aztek_text.aza`; docs/SCENE_FORMAT.md. Found and fixed on the way: scene text
  cut off inside a quoted string (a file cut short, or junk bytes) ran the reader past its end and the panic ended
  Aztek, for `.ma` as well. Left: `.azb` (4.1b) and what `.ma` cannot hold (4.1c); the names under Questions.

- 16/12/2026: Stability pass, Geometry, the three folds (`AZTEK_STABILITY_SCENES='*fold*' context_stability.py geometry
  geometry` under Xvfb): `a_fold_with_an_edit_after_it`, `edits_of_a_fold_changed_one_by_one`, `new_edits_joining_a_fold`,
  every button, node menu entry, Tab and drag pressed, and the squares of the rows clicked (two bevel and point move rows
  were left off). Aztek was there at the end; all 56 error lines were the memory check refusing an edit pressed again
  and again, which is right. The rows' own menus were not reached by the pass (its right click lands on the node's
  name); `tools/ui_checks/fold_rows.py` presses them.

- 16/12/2026: Geometry 1c, the modelling node's edits one by one: `polyEdits -e -index i` with `-on`, `-setting name
  value` (multi-use, read as the kind the setting holds), `-moveTo` or `-remove`, each one step of undo, and `-q -index
  i` with `-on`, `-settings` or `-components`. In the Geometry context the node lists its edits inside it (a square
  that turns each on or off, a short name, struck through when off), a right-click menu per row (Turn Off, Settings...,
  Move Up, Move Down, Take Out) and a settings window with a field per setting; the node is as tall as its rows and the
  layout makes room. Tried the wrong ways: indexes out of range, unknown settings, words, NaN, infinity and fractions
  where numbers or whole numbers go, a name with no value, a pair right and a pair wrong in one command, a point move's
  settings, every edit taken out, a setting too large for the memory (kept, the edit passes the mesh through), 180
  edits in one node (40 rows and a line for the rest), Cancel, and a wrong value typed into the window. Tests:
  `aztek_scene/tests/poly_edits.rs` (7 new), `aztek_host/tests/context_graph.rs` (2 new), `tools/ui_checks/fold_rows.py`
  (xdotool under Xvfb); unit scene `tests/unit_scenes/geometry/edits_of_a_fold_changed_one_by_one.ma`. Left: an edit's
  components are not editable from the row; settings beyond the first 40 rows are reached by the command only.

- 16/12/2026: Geometry 1b, new edits joining the modelling node: `azPolyEdits` has `joinNewEdits` (off by default),
  set by `polyEdits -fold -joinNew 1`, `polyEdits -e -joinNew 0|1` (the node, or a mesh with the node anywhere in the
  run of edits feeding it) and read by `-q -joinNew`; Tab > History > Fold Edits and Join New Ones and Join New Edits /
  Stop Joining New Edits in the node's right-click menu; the node's line ends in "joins new". The edits after such a
  node join it when the next edit or point move is made (`history::insert` and `history::tweak_node` call
  `poly_edits::join_trailing`), so the newest stays a node of its own; moves in a row share one polyTweak. The mesh is
  the same point for point as with per-edit history (tested against a session without the fold); undo takes a join
  back; a fold turned off, an edit driven by a connection or feeding two meshes, stops the join and never the edit;
  `.ma` and `.mb` keep the setting. Tests: `aztek_scene/tests/poly_edits.rs` (7 new), `aztek_host/tests/context_graph.rs`
  (MEL forms and the menu). Unit scene `tests/unit_scenes/geometry/new_edits_joining_a_fold.ma`; example
  `examples/mantis/geometry/a_lighthouse_on_the_rocks.ma` (modelled that way, shaded, a boat that rows across a sea
  rolled by a wave). Left: 1c, the edits shown and changed one by one in the Geometry context; the question under
  Questions for srlegrand on joining at once.
- 16/12/2026: Stability pass, Simulation, after 9d2's particle changes (`context_stability.py simulation simulation`
  under Xvfb, stopped by the run's 45 minute limit in `particles_and_a_field`, the 8th of 13 scenes; then
  `particles_rendered_as_disks_and_spheres` alone). Aztek was there at every scene, with no panic. Every error line
  (169 in all) was a menu's Cloth, Collider or Rigid Body entry pressed with no mesh selected (`createCloth: select a
  mesh`, `collider: ...`, `rigidBody: ...`), which is right. Not reached: `particles_wired_by_dragging`,
  `rigid_bodies_on_cloth`, `two_rigid_bodies_to_pin`.
- 16/12/2026: Contexts, 9d3: the Welcome screen lists the examples by the gallery's titles, order and headings (Start
  here opened first), shares `list_examples` and `example_context` with the gallery, and opens Mantis's into their
  context; Browse with pictures opens the gallery. An example that fails to open leaves the scene and the Context
  View as they were. Fixed on the way, in `main`'s `welcome.cpp`: the Welcome screen closed and opened again before
  its close had gone round the core (Help > Welcome Screen at once) was closed by that echo. Mantis examples were
  missing from the Welcome screen before (it read one folder deep). Checked by `tools/ui_checks/welcome_examples.py`
  under Xvfb and `the_interface_opens_each_mantis_folder_into_its_context`. Left: nothing.
- 16/12/2026: Contexts, 9d2: Harold renders particles, as disks (the reference's renderer's default) or spheres, by
  `aiRenderPointsAs`, with `aiRadiusMultiplier`, `aiMinParticleRadius` and `aiMaxParticleRadius` on the shape and the
  material of its shading group (docs/HAROLD.md, Particles). So `particles_bouncing`, `particles_vortex` and
  `particles_fields` now take their pictures from Harold, as coloured spheres, and the rain of `washing_day_in_a_gale`
  is in its picture; `rig_arm`'s picture is taken through a camera its words make (`before:`). Found and fixed on the
  way: particles could not be given a material (`sets -forceElement`), and a file did not keep that; particles made
  with positions (`nParticle -p`) were lost on saving, as the file did not hold them (now `pos0`, as the reference's
  files do); and of several particle shapes made with positions in one solver, only the last kept its particles. Tried
  with no particles, a hidden shape, a radius of 0, NaN and infinite positions, ten thousand points, and a save and
  load twice. Also found: `connectDynamic -em $emitter $particles` in MEL wired nothing (the two values read as one
  list for -em; the particles at its end are now the body), and two examples' generators made their emitter with the
  floor selected, so the floor emitted and was moved up with the emitter (`particles_bouncing`, `particles_fields`,
  and the unit scene `particles_and_a_field`). Left: per-particle colour and opacity (`rgbPP`, `opacityPP`), motion blur from velocity, quads.

- 16/12/2026: Stability pass, Geometry (`context_stability.py geometry geometry` under Xvfb, stopped by its 40 minute
  limit): `a_market_stall` and 10 unit scenes, the two folds among them (Unfold pressed, every node's menu and entry,
  Tab, drags); Aztek was there at every scene. All 331 error lines were the memory check refusing an edit pressed
  again and again (`polySmooth: the result would have about 2.0 million faces ...`), which is right. Not reached:
  `the_same_edits_in_the_other_order` and `two_branches_into_one`.
- 16/12/2026: Geometry 1a, the modelling node: `azPolyEdits` holds a run of edits (per-edit nodes, point moves, other
  folds) and runs them in order; `polyEdits -fold` / `-unfold` / `-q`, one undo step each; `.ma` and `.mb` keep it;
  Tab > History > Fold Edits Into One Node and an Unfold button in the Geometry context. Left: slices b (new edits
  joining it) and c (its edits shown and changed one by one); UV edits and deformers stop a fold, they are not folded.
- 16/12/2026: Contexts, 9d1: File > Examples has one entry, Browse, which opens the Examples window
  (`app/src/examplegallery.cpp`, `AztekExamples`): every example in `examples/`, Mantis's and `main`'s, 72 in all, as a
  card with a picture, a title, a line or two of text, and Open, Import and Reference; those the README shows first,
  then Mantis's contexts, then the rest; a box finds them by their words. Beside each scene, `name.thumb.png` (Harold's
  render at 480 by 270 by `examples/tools/make_example_thumbnails.sh`) and `name.txt`; `mantis_examples.rs` fails on
  an example without them. Tried under Xvfb with xdotool: Open with a changed scene (Cancel keeps it, Don't Save opens
  into Real-Time), Reference twice and Import of the same game, a picture that is not an image, a scene with no words,
  a 300 kB words file, and the box. Found and fixed on the way: an imported or referenced example did not find its
  images (`sourceimages` one folder up), and `--viewport-screenshot` hung on the Save Changes box after a script that
  changed the scene. Left: d2 and d3.
- 16/12/2026: Stability pass, Machine Learning, the new example alone (`AZTEK_STABILITY_SCENES=the_smith_and_the_apprentice
  context_stability.py machine_learning ml` under Xvfb): 8 presses, 8 menus and their entries, Tab, drags; Aztek was
  still there at the end. The error lines were all right ones: downloads refused with no network, runs and Read on
  models with no file, and Train Learned Deformer from Tab with nothing selected. The 24 unit scenes were not passed
  over in this run.
- 16/12/2026: Contexts, 9c3: `the_smith_and_the_apprentice`, Machine Learning's larger example. Two smiths strike two
  anvils, four blows in 96 frames; the master's hammer arm swells and tightens through two clusters in front of its
  skin, and the apprentice's is plain skin with `learnedSwing`, a learned deformer trained from the master's arm by
  `make_mantis_examples.mel` (96 poses, 10 shapes, off by 0.0008). A chat model with a question and a picture model
  that paints the sign over the yard (its file node reads `images/smithy_sign.png`) stand ready, not downloaded. Brick,
  cobbles, rust, bark, planks and wood images, noise, fractal and checker textures, plain colours, the orchard sky.
  `a_texture_from_words` and `two_deformers_fine_and_rough` went back to the unit scenes (their blocks to
  `make_mantis_unit_scenes.mel`; `picture_project.py` and `file_browse.py` open the first from there).
  `the_smith_and_the_apprentice_strikes` in `mantis_examples.rs` checks the learned arm against the master's and the
  plain skin, the hammers on the anvils at each blow and never into them, a jump to the end first, played twice, a run
  of the picture with no model (fails, scene kept) and a save half way opened again. `context_pictures.py` takes it at
  frame 12 (`docs/mantis-example-smith.png`, in the README). Left: the sign shows the colour of a missing texture and
  the Script Editor warns that `images/smithy_sign.png` is not found until the picture is made, as
  `a_texture_from_words` does; whether opening an example should say nothing of a picture a node will write is a
  question for srlegrand. Seen on the way: `context_graph`'s `every_tool_of_every_context_runs` fails in a fresh
  debug build unless `AZTEK_ML_WORKER` names the worker, which it looks for in the test's own build folder.
- 15/12/2026: Stability pass, Scene, all 5 scenes (1 example, 4 unit scenes; the second pass over this context).
  `context_stability.py scene scene` under Xvfb: Aztek was still there at the end and the Script Editor got no error
  line; 8, 5, 1, 4 and 4 menus opened, Tab, drags and drops made in each. It took about 50 minutes in software
  drawing. Found, not fixed: after the pass, in `a_village_street`, nodes lie on top of one another in the Context
  View, so the lines under group1, group2, group4 and group5 read as two counts written over each other ("4 inside"
  over "3 inside"); the titles hide it, being alike. Each node draws its own line once (`contextview.cpp`), so two
  nodes share a place: likely the layout of a node made or reparented by a drop ("Parent under group1") or by Tab's
  Empty Group, not looked into further.
- 15/12/2026: Contexts, 8c8: a mirrored shape (an odd number of negative scales in its world matrix) with Double Sided
  off or under Backface Culling is drawn from the side it faces and left out from behind, where it was drawn from both
  sides. Vulkan has culling pipelines whose front faces wind clockwise (`Kind::*Mirrored` in
  `aztek_host/src/render.rs`), OpenGL sets its front face per draw, and `cull_back` in `viewport.rs` picks them by the
  sign of the world matrix's determinant. Tests: `aztek_host/tests/viewport_culling.rs` on a new unit scene
  `tests/unit_scenes/viewport/mirrored_shapes_culled.ma` (mirrored by a parent, a half turn by two negative scales,
  mirrored in Z, mirrored with a checker texture, mirrored twice), both views, both sides, Backface Culling off and
  on, and the mirrored plane of `single_and_double_sided.ma` now checked from behind; `cull_tests` in `viewport.rs`.
  Left: the two things seen beside it, under 8c8.
- 15/12/2026: Contexts, 9c1: `washing_day_in_a_gale`, Simulation's larger example. Three cotton sheets pegged at three
  points on a line blow out in a uniform field, four rigid crates fall onto a heavy denim tarp nailed over a cart (a
  collider), rain from an omni emitter is blown by a turbulence and the gale and bounces on the cobbles and the cart,
  and a lantern swings on a spring under the bracket of its own post; 120 frames, under the orchard HDRI and a sun.
  `cloth_on_a_ball` and `rigid_bodies_on_cloth` went back to `tests/unit_scenes/simulation/` (their blocks moved to
  `make_mantis_unit_scenes.mel`). `washing_day_in_a_gale_plays_out` in `mantis_examples.rs` plays it and checks the
  pegs hold, the sheets blow out, the crates end on the tarp, it rains and the lantern clears its post; the wrong
  ways: a jump to the last frame and back first, played twice, and saved half way with a field deleted and the
  delete undone, then opened and played again. `context_pictures.py` takes it at frame 60
  (`docs/mantis-example-washing-day.png`, in the README). Seen and changed while building it: the lantern, first hung
  from the washing line's post, swung through the post (the spring holds at the bracket's nearest point, not under
  the lantern), so it has a post of its own on the far side. Left: the rain comes from one point and reads as a
  fountain column; a volume emitter over the yard would read as rain.
- 15/12/2026: Examples 9c2, Compute's larger example: `the_mill_overnight` in `examples/mantis/compute/`. A brick
  windmill whose sails turn, a barn, a fence along a cobbled lane, three trees, a cart of flour sacks with the miller
  walking beside it, gulls circling, under the sky HDRI, over 96 frames; plain colours, procedural textures and images.
  `tonight` (this machine) caches the sails and the cart in four tasks, writes the set to USD, playblasts the shot
  after the cache, writes notes and publishes the playblast and the notes; `finals` (four machines over ssh) renders
  the shot and a close look at the sails, waits for `data/approved.txt` and delivers. `a_night_of_renders` and
  `five_outputs_one_job` went back to `tests/unit_scenes/compute/` (109 unit scenes, 14 examples).
  `the_mill_overnight_plans_and_runs` in `mantis_examples.rs` checks both plans, runs the cache, the set and the notes
  in-process twice, a render whose camera was deleted (fails, says why, undo brings it back), and with `AZTEK_BIN`
  runs all of `tonight` for real (eight tasks in about 19 seconds here, exit codes all 0, 24 frames and the notes
  published). Found: the playblast draws untextured and keeps the grid (see Questions). Left: `finals` was planned
  only, there are no render machines here.
- 15/12/2026: Stability pass, Compute, `the_mill_overnight` alone (`AZTEK_STABILITY_SCENES=the_mill_overnight`), under
  Xvfb on two cores with software drawing. Run on `millCache`, `tonight` (twice), `notes`, `dailies`, `setToUsd` and
  `finals` all came back; `toEditorial` alone said that `dailies` had not run yet and how to run them together;
  `finals` failed its 15 render tasks with exit 127 (no machines named render01 to render04 here) and named the two it
  did not start. Aztek did not crash. The pass then ran out of its 15 minutes on the next press, Run on a render of
  the shot, which renders 96 frames with Harold inside Aztek and holds the interface meanwhile: the case already in
  Questions (outputs run in the background with a Cancel). Not fixed in this run. Seen: the error counts the two tasks
  not started among the failed ("17 of 17 failed"); a wording to look at with the background runs.
- 15/12/2026: Stability pass, Simulation again, with the new example: `context_stability.py simulation simulation`
  under Xvfb pressed through 6 of the 11 scenes (`washing_day_in_a_gale`, `a_flag_in_the_wind`, `a_spring_and_a_pin`,
  `a_wind_to_wire_to_a_flag`, `cloth_on_a_ball`, `meshes_to_drop_on_two_solvers`) before the run's own 50 minute
  limit stopped it; Aztek was still running when stopped and no crash or hang was seen, but the error lines it
  gathers were lost with the stop. The one on screen after `washing_day_in_a_gale` was `createCloth: select a mesh`
  from Tab's first entry with nothing selected, which is right. The other 5 scenes were passed on 15/12/2026 before.

- 15/12/2026: Contexts, 8c7: single-sided meshes are drawn from the side they face. Every Vulkan culling pipeline
  took a clockwise winding on screen for the front; the projection's y and the framebuffer's both run down, so a face
  toward the eye stays counter-clockwise, as OpenGL's views had it. One `FRONT_FACE` in `aztek_host/src/render.rs`
  holds it now; glass's back-face pass was drawing front faces for the same reason. A mirrored shape is drawn from
  both sides under culling so it is never lost. Test: `aztek_host/tests/viewport_culling.rs`, the real program with
  Vulkan and OpenGL on the unit scene `tests/unit_scenes/viewport/single_and_double_sided.ma`, both sides, Backface
  Culling off and on; before the fix twelve of its sixteen cells were wrong with Vulkan. Left: mirrored shapes culled
  the right way round (c8). Found on the way: `file -save` wrote the name of the file it writes first (`.name.ma.tmp`) in the
  header's `//Name:` line; it names the scene's file now (`a_saved_file_names_itself_in_its_header` in
  `aztek_scene/tests/ma_file.rs`). 129 scenes in the repository still carry the old line until they are written again.
- 15/12/2026: Stability pass, Lighting, all 5 scenes (2 examples, 3 unit scenes; the first pass over this context).
  `tools/ui_checks/context_stability.py lighting lighting` under Xvfb on a 3840x1080 screen: a right click on each node
  and every entry of its menu, Tab and its first entry, wires dragged, a box over everything, Delete, undo. Aztek did
  not crash or hang, no dialog came up and the Script Editor got no error line. Seen, not changed: as in Simulation, a
  right click on a node offers the context's whole Tab menu (the light types) and nothing about that node; the undo at
  the end says "There are no more commands to undo", so the pass undoes more steps than it made. The scenes have no
  buttons, so none was pressed. It took 18 minutes here (software drawing on two cores).

- 15/12/2026: Contexts, 9a: small scenes are unit scenes. 104 of the 119 scenes in `examples/mantis/` moved to
  `tests/unit_scenes/<context>/`, none dropped; File > Examples > Mantis keeps 16: `a_village_street`,
  `a_market_stall`, `a_courtyard_at_noon`, `a_still_life`, `a_robot_that_walks`, `a_car_that_drives` and the four
  games (the maze came in beside this), and two small ones each for Simulation (`rigid_bodies_on_cloth`, `cloth_on_a_ball`), Compute
  (`a_night_of_renders`, `five_outputs_one_job`) and Machine Learning (`a_texture_from_words`,
  `two_deformers_fine_and_rough`), which have no larger scene yet. The script is split in three:
  `make_mantis_examples.mel`, `make_mantis_unit_scenes.mel` and `mantis_scene_procs.mel`, which both source. A unit
  scene names the examples' images from three folders down, so they are kept once. Both scripts were run again: the
  scenes came out as they were but for the playback range a few inherit from the scene written before them (the
  `file -f -new` question below). `mantis_examples.rs` opens every example and every unit scene, finds new folders by
  the contexts' labels, reports each failing scene by name, and checks that every image a scene names is found (opening
  a scene with a missing image or with no scene in it at all says nothing, so the test looks itself; tried with both).
  `context_stability.py` passes over a context's examples and then its unit scenes; the other UI checks open the
  scenes where they now are. Left: 9b to 9d; the README's context pictures of Geometry, Simulation, Machine Learning
  and Real-Time are still taken from scenes that are now unit scenes, to be taken again from examples.

- 15/12/2026: Contexts, 8c6: many small meshes cost each the same. Profiled with `perf`: each imported mesh's
  `sets -forceElement` asked every shading group for its members by name, and a name walks every node of the same
  short name; export asked every group again for each shape. Groups and sets are now kept by the graph until a node
  is made or deleted, a group is asked for its bound ids before its members are named, a set's names are reused while
  no node is made, deleted, renamed or moved, and the importer gives materials by id. The Kitchen Set in Aztek: import
  1.62 s (8.6 s), `azUsdOut` 0.53 s (8.0 s), import back 1.04 s (6.1 s). Tests: `many_small_meshes_cost_the_same_each`
  and the unit scene `props_named_alike_shade_and_round_trip.usda` in `aztek_usd/tests/import.rs`, three assignment
  cases in `aztek_scene/tests/shading.rs`. Left: an import of 1,000 props named alike still takes 5 times as long as
  one of 250 (creating nodes of one name); single-sided meshes do not draw (c7).
- 15/12/2026: Contexts, 8d4: a fourth game, a maze, `out_of_the_hedge_maze` (245 nodes): hedges that hold through the
  limits of two running totals, three keys and a gate, a ghost, and a day that ends. Left: sound, once section 11 has
  it.
- 15/12/2026: Stability pass, Simulation, all 10 scenes (the first pass over this context).
  `tools/ui_checks/context_stability.py` under Xvfb: a right click on each node and every entry of its menu (the first
  12), Tab and its first entry, a wire dragged from under a node to nothing and dropped on the next, a box over
  everything, Delete, undo. Aztek did not crash or hang and no dialog came up; memory stayed under 0.9 GB. The only error
  lines, in every scene, are the menu's entries pressed with nothing fit selected (`createCloth`, `collider`,
  `rigidBody`: select a mesh). Seen, not changed: a right click on a node offers the context's whole Tab menu (cloth,
  colliders, emitters, fields) and nothing about that node, where other contexts list what the node itself offers.
  The scenes have no buttons, so none was pressed. It took 67 minutes here (software drawing on two cores).

- 15/12/2026: Contexts, 8c2: MaterialX documents referenced as layers. Every stage Aztek opens reads `.mtlx` through
  `openusd-mtlx` as the reference's usdMtlx lays it out; the viewport and Harold draw a `standard_surface`'s colour or
  image, and `mayaUSDImport` makes a `standardSurface` with file nodes and a tangent space `bump2d` for its normal map.
  The Open Chess Set draws, imports and renders textured. A layer that is not there, and a document that cannot be
  read, are now warning lines. Left: MaterialX nodes other than images and normal maps, `open_pbr_surface`, and the
  transmission of the pawns' glass tops in the viewport's and Harold's look of a stage.

- 13/12/2026: Contexts, Cache & Render folded into Compute. One tab and one key (`compute`); the nodes and commands
  are unchanged; the examples are in `examples/mantis/compute/`. A render now shows the camera it names, and a
  dispatcher sits in the row above its job. Left: an object or camera that feeds no output yet does not show in
  Compute, so its first wire is made from the Attribute Editor or a script, not by dragging.
- 14/12/2026: Contexts, Object renamed to Geometry: the tab, the key (`geometry`; `object` is no longer a key), the
  examples folder (`examples/mantis/geometry/`, one scene more) and the docs. Left: nothing.
- 14/12/2026: Contexts, the Outliner and the Context View show one selection. It did work for a plain object, both
  ways; four things were wrong and are fixed. Two objects of one name under different groups both lit; a selected
  shape or component lit nothing; an object inside a group lit nothing at the levels above it (the group now carries
  a pale ring); a joint lit its skeleton in Rig & Animation but not at the edge of a skinned object's Geometry
  network. Shift click now adds to or takes from the scene's selection instead of replacing it, and F frames what is
  selected. `tools/ui_checks/context_selection.py` checks both directions. Left: the view does not pan by itself to
  a selected node that is out of sight (F does it); a shape selected with the Outliner's shapes hidden has no row
  to light there.
- 14/12/2026: Contexts, Geometry: drag from a port to connect or to add a node. A wire pulled from the dot under a
  node, or the one above it, to nothing opens a menu of the edits that can go there, and the one picked lands in
  that place in the history; at the end of the history the menu is the Tab menu's. A wire dropped on a node feeds
  it. Nodes a rewire cuts out stay in sight as loose ends. One drag is one undo. Left: a loose end does not survive
  a save (see Questions); undo by key did not reach the main window from a floating Context View under Xvfb, which
  has no window manager (to confirm on a desktop; Edit > Undo works); other contexts
  offer nothing from a port yet (Simulation is the next item).
- 14/12/2026: Contexts, Simulation: dragging offers fields, colliders and emitters as well as constraints. A wire
  pulled from a node's dot to nothing opens a menu: for a body, a new field of each kind, the scene's fields, the
  meshes to hit, and for particles emitters and surfaces to emit from; for a field the bodies, for an emitter the
  particles, for a plain mesh what it can become. A wire dropped on a node offers what the two can be to each other
  (a field acting, an emitter feeding, a collider, a mesh joining a solver, a pin, hinge or spring between rigid
  bodies), then the rig's constraints as before. A constraint and a passive rigid body now show the objects they
  name. The menus name their groups, and several nodes made by one entry stack in the order they flow. Left: a
  body is not moved between solvers by a drag; cloth constraints on chosen points still start from a component
  selection; curves are not offered as emitters; no `tools/ui_checks` script repeats the drags (they were done with
  xdotool by hand).
- 14/12/2026: Contexts, a node's button (Run, Download, Read) no longer sits under the node beside it. The button
  reached 42 to 73 units past its node and the next node began 34 away. The host now places the button and counts it
  in the room its node takes, in a wired row and in the rows of nodes with no wire; the view frames it with the
  network and draws it over the nodes, so a node moved beside another does not hide it and the click stays the
  button's. `tools/ui_checks/context_buttons.py` checks it. Left: the line of text under a node (a model's source, a
  run's state) is not counted in the room, so two long ones side by side can meet; a click on a button zoomed far
  out, where it is a pill with no word, was not tried by hand.
- 14/12/2026: Compute, no save before dispatch. `computeRun` (and Run on a job) writes its own copy of the scene as
  it is, unsaved work included, into `compute/<job>/<time>/` in the project with `run.json` (job, mode, times, the
  copy's SHA-256, the scene it came from, the tasks and their exit codes) and a log per task; the scene's file, name
  and unsaved state are untouched, and a scene never saved runs too. The folders are kept and `computePlan -runs`
  lists them. A task that opens a copy works as the first scene: same project, same name for renders, references
  beside the first scene found. `computePlan -write` writes copy, record and submission files to hand in. Left: a
  reference written by name alone logs a warning before it is found; a dispatcher that names its own `scene` runs
  that file with no word about unsaved changes here; a queue or cloud has to see the project's folder
  (`remoteProject`), nothing is uploaded; Deadline's line does not quote a path with spaces (as before); old runs
  are not cleared (see Questions).
- 14/12/2026: Compute, the scene in the EXR's metadata. A render with `sceneInMetadata` on writes the path of the
  run's copy of the scene and the SHA-256 of the file the task opened into the header of each EXR it writes in a
  job's run (`aztek:scene`, `aztek:sceneSha256`); `imageScene file.exr` gives them back and says whether the copy is
  the same, changed or missing. Found on the way and fixed: a task of one frame wrote its image with no frame number,
  so the one-frame tasks of a job all wrote one file; a share of a longer range is now numbered as the whole range
  is. Left: `outputRun` and a dispatcher with its own `scene` have no copy and write nothing (a warning says so);
  the 8 bit formats carry nothing; renders through different cameras can still write one file (see Questions);
  no other program was at hand to list the header, the bytes were read directly.
- 14/12/2026: Compute 3a, a script as an output. `azScriptOut` holds MEL or Python (`script` with `language`, or a
  `file`) and a frame range; `runs` is once (one task in a job), eachTask (once in each share of the frames) or
  eachFrame (at every frame, the time set to it). The script reads `azOutput`, `azFirstFrame`, `azLastFrame`,
  `azByFrame` and `azFrame` and adds what it wrote to `azFiles`, which `outputRun` and `computeTask` return. The
  Tab menu makes one, its node has Run and says its language and how often it runs, and the Attribute Editor gives
  the script a box of several lines. The line under a node now stands beside a wire that leaves it. Four scenes in
  `examples/mantis/compute/`. Left: a script in a job does not wait for the job's other tasks (slice b); MEL
  variables a script declares at the top level stay from one run to the next in a session, as in the Script Editor;
  the box has no colouring and loses the caret when it applies; no `tools/ui_checks` script repeats the clicks
  (done with xdotool by hand); with hosts, mpi, the queues and the clouds only the plans were read, the command a
  task runs being the same.
- 14/12/2026: Compute 3b, a wait-for. Every output has `after`: the outputs wired into it are done before it starts,
  in a job and when `outputRun` runs them together. `azWaitOut` writes nothing and is the point several are waited
  for at; it can also wait for `files`, up to `timeout` seconds. A job numbers its tasks so none comes before what
  it waits for (`computePlan -after`), a failed task holds back only what waits for it, and every mode keeps the
  order: local and hosts task by task, mpi an `mpirun` a stage (`computeTask -rank -stage`), slurm, deadline and
  awsBatch a job a stage tied to the one before, azureBatch by `dependsOn` on each task, gcpBatch and kubernetes by
  a script that waits for each stage. The Tab menu makes a Wait, a wire dropped from one output on another offers
  Start ... after ..., and the waiting shows as wires. Four scenes in `examples/mantis/compute/`. Left: nothing was
  submitted to a live queue (item 4), the submit scripts were run against stand-ins that note how they are called;
  that `deadlinecommand` prints `JobID=` is from memory; the modes that go by stage hold a whole row back (see
  Questions); the submit scripts are `sh`, so not for a Windows machine; an Azure task that waits for a great many
  others can pass the 64,000 characters its ids may take; the gcpBatch and kubernetes scripts stay running until the
  last stage is submitted; in the view the line under a wait-for is crossed by the wires that leave it to the right,
  a node put by hand above what it waits for gets a wire that loops, the Attribute Editor shows `after` as a number
  field, and a wire pulled from a port to nothing offers nothing in Compute; no `tools/ui_checks` script repeats the
  clicks (done with xdotool by hand).
- 14/12/2026: Contexts 1, Real-Time's Play and Build as buttons. They stand at the top left of the Context View in
  the Real-Time context, over the network and still when it is panned or zoomed, in the yellow and with the round
  ends of a node's button at the size of any other button; Play reads Stop while the graph plays, whatever started
  it. The menu keeps its entries. The host names them (`bar` of `contextNetwork`), and a network is framed under
  them. Found on the way and fixed: a number wired into a rotation showed no wire (a unit conversion stands between);
  another scene opened in the same context was left wherever the last one had been panned to, and took the places
  its nodes had been dragged to where names matched; `rtStop` from a script or the button could log `rtStep: nothing
  is playing` once. Two scenes more in `examples/mantis/real_time/`; `tools/ui_checks/context_play_buttons.py`
  checks it. Left: the buttons did not light under the pointer before the first click in the window under Xvfb, which
  has no window manager (to confirm on a desktop); with software drawing Stop showed about a second after the click
  in the smallest scene and four to five in `a_coin_game`, not measured on a GPU; the script check does not press
  Build... (it opens a dialog; pressed by hand with xdotool, the build was written); a scene just opened and one
  stopped can look different (see Questions).
- 14/12/2026: Machine Learning, a download says how far it is. While `modelFetch` runs, from a node's Download
  button or a script, the Script Editor gets a comment line about every two seconds (the model's name, what is here
  out of all its files together, the percentage) and a last one: downloaded and where, already here, or as an error
  line that it failed and why. The node's `file` is set as soon as the download is done with no further click: it
  did not happen with the Context View closed (only the view asked), so the host's idle step now does it. A small
  window says the model downloaded successfully. Found on the way and fixed: one model asked for by its catalog name
  and by its repository was downloaded twice at once into the same files; a download waited for while the same one
  ran in the background started a second. `tools/ui_checks/model_download.py` checks it under Xvfb against a
  stand-in for the hub, and three scenes are in `examples/mantis/machine_learning/`. Left: nothing was downloaded
  from the real hub by Aztek in this run (the session's network lets only its own tools out; that the hub answers a
  size for a file before it is fetched was read with curl on 14/12/2026); the download still runs on a thread of
  Aztek's, not in a worker process (item 3), and has no Cancel; `-wait` writes its lines when it returns, not
  while it runs; sizes are whole megabytes, so a model under 10 MB reads coarsely; the small window sits in the
  middle of the window in use and can cover the node; a connection that fails names its address twice in the error.
- 14/12/2026: Machine Learning 3a, a run never takes Aztek down. What was found: `bricks` of `a_texture_from_words`
  holds 5.5 GB at its most (512 by 512, measured), and the run was done inside Aztek, on a thread. On a machine
  without that much free the system ends the process that holds the memory, with no word: that process was Aztek.
  Seen here with the worker in Aztek's place, in batch and under Xvfb with the real model: with 5.4 GB free the
  system ended the worker (its log names it) and Aztek went on. An error inside a run would have left the node
  saying running for good, since nothing caught it (read off the code, not run). Now a run is done by a worker process (`aztek-ml-worker`, beside
  `aztek`; `aztek_ml/src/worker.rs`, `aztek_host/src/ml_worker.rs`): Aztek stays free, the node and the Script Editor
  say how the run ended (done with its time and memory, cancelled, failed and why), the button reads Cancel while
  it goes (`mlRun -cancel`), and a node deleted, a scene closed or Aztek closing ends the worker. A run that needs
  more memory than is free is not started and says how much it needs, how much is free and what a smaller picture
  needs (`aztek_ml/src/estimate.rs`, fitted to eight measured runs; a container's limit counts); `-force` runs it all
  the same. Batch and `-wait` use the same workers. Found on the way and fixed: two sessions in one program took each
  other's runs for their own when their nodes had one name; a run's result could land in a node of the same name in
  another scene opened meanwhile; a picture was written straight to its file, so a run ended while writing left half
  a picture; a picture that could not be written (no such folder, an ending no format has) was found out after the
  run and not before; a prompt longer than a model holds gave an error in the library's words. Three scenes more in
  `examples/mantis/machine_learning/`; `tools/ui_checks/model_run.py` checks Run, Cancel and a worker ended from
  outside. Left: slices b, c and d (the model is loaded again for every run; training and downloads are still done
  inside Aztek); the earlier program was not run again to watch it fall, the cause is read off the same run measured
  in a process of its own; sizes over 512 by 512 were not measured and their estimate follows the curve; the memory
  free is read on Linux here, macOS and Windows go through the same library call and were not run; the most memory a
  run held is said on Linux only; `-wait` stays for as long as its worker does, so a script that waits on a worker
  that never answers waits for good; Windows and macOS builds of the worker were not made here (no workflow builds
  this branch).
- 14/12/2026: Machine Learning 4, a text answer is printed in the Script Editor. When a text run is done (Run beside
  the node, `mlRun`, with `-wait` or without) the answer is written as comment lines with the node's name
  (`// ask: ... //`), a line for each of its lines, and goes into `text` as before; each run prints once, before
  the line that says the run is done, and an answer of nothing says so. A text run reads no `outputFile` and asks the
  project for no folder. Tests in `crates/aztek_host/tests/ml_text.rs`
  write a stand-in model, so they run with no download; `tools/ui_checks/text_answer.py` presses Download and Run on
  `ask_a_small_model` under Xvfb, with a project and with none. Three scenes more in
  `examples/mantis/machine_learning/`. Left: the run that wanted a file was not reproduced (see Questions); no real
  model answered in this run (the session's network does not reach the hub), the stand-in recites one sentence
  through the real tokenizer, network and sampler; a long answer with no line ends is one long line; a node deleted while it runs has its
  worker ended and its answer is not said (3a); the tests were run in the release build's folder (`build/cargo`), not as a debug build; that the new tests fail on the
  code as it was, was not run.
- 14/12/2026: Machine Learning 3b, a model stays loaded between runs. The worker of the last run that ended well is
  kept, idle, with its model in it, and the next run of the same model (from any node, in any scene opened since)
  goes to it: its line ends `the model was loaded already`, the model's node reads `loaded` in the Context View,
  `mlRun -loaded` names what is kept and `mlRun -unload` (Unload in the model node's menu) lets it go. One worker is
  kept. It is ended when a run of another model starts, when the machine's free memory falls under a mark (a line
  says so), when its run is cancelled or fails, and with Aztek; one the system ended meanwhile is no error, the run
  goes to a new worker. A text model is kept whole, a picture model's largest part (3.3 GB of the 1.5 model). What
  the kept worker holds counts as free in the next run's memory check. Found on the way and fixed: in Aztek's own
  program a write to a worker that had ended would have ended Aztek (a closed pipe's signal, which a Rust test
  program sets aside and Aztek's did not), caught by a test that goes through the program; a worker kept 400 to 600
  MB of freed memory, now handed back after each run; the memory estimate was fitted again to runs with the model
  kept (docs/MANTIS.md has the table). Three scenes more in `examples/mantis/machine_learning/`;
  `crates/aztek_host/tests/ml_keep.rs` and `tools/ui_checks/model_keep.py` check it, the test with the real 1.5
  model too where `AZTEK_TEST_MODELS` has it. Left: slices c and d; a picture holds up to 0.5 GB more at its most
  than before and the kept worker has no time limit (see Questions); the free memory mark was tried only by setting
  it, not by filling a machine; the picture model was run from tests and by hand, not from the Run button under
  Xvfb; the line under a model's node is cut short after `loaded, text: 135M parame` and is crossed by the wires to
  its questions; Windows and macOS were not run (there the allocator is not asked to hand memory back, and what a
  worker holds reads 0, so its memory is not counted as free); two Aztek programs open at once each keep a worker. The stability pass
  (`tools/ui_checks/context_stability.py`) was run again over the 18 Machine Learning scenes with this in, with no
  network: Aztek was still there at the end and every error line was a download with no network or a Run on a model
  not fetched; no run reached a worker in it, since no model was there.
- 14/12/2026: Machine Learning 5, a picture never lands in the folder Aztek is installed in or started from. On a
  fresh start `workspace -q -rd` gave the folder Aztek was started in; it now gives the default project,
  `projects/default` in the user folder, in the application, `--batch` and `-render`. It is made with the
  reference's primary folders and a `workspace.mel` whenever it is not there: at every start, and again when
  something is about to be written under it and it, or part of it, was deleted meanwhile; what is there is left
  alone (`aztek_host/src/default_project.rs`). `outputFile`: a full path is used as written, a name or a relative
  path goes under the folder the project's `images` rule names, empty is `ml/<node>.png` there; `mlRun -outputPath`
  says the file and runs nothing. The other outputs, checked against the same rule: a cache given a name wrote where
  Aztek was started and now goes under the project's `cache`; `rtBuild -output` given a name did the same and is
  now a folder of the project; a render given no folder goes to the project's `images` (as before, the project now
  being the default one). `a_texture_from_words` has a standard surface on the wall with a file node on its base
  colour reading `images/bricks.png`; when a picture's run is done file nodes look at the disk at once. Tests in
  `crates/aztek_host/tests/default_project.rs` (11, one through the program itself);
  `tools/ui_checks/picture_project.py` checks it under Xvfb; two scenes more in
  `examples/mantis/machine_learning/`. Left: no model made a picture in this run (the picture model is not in the
  session), so the wall was checked in the viewport and in Harold with a stand-in picture written where the run
  writes, and the node's `text` and `status` set as the end of a run sets them; a script output writes where its
  own code says, a relative path in it is the script's; the Attribute Editor's folder button on `outputFile` is
  item 6; a default project that cannot be made is a warning at start and was tried with a file in the way, not
  with a disk that is full or read only; Windows and macOS were not run; see Questions.
- 14/12/2026: Stability pass, Machine Learning. `tools/ui_checks/context_stability.py` opens every example scene
  of a context under Xvfb and presses what can be pressed (see docs/MANTIS.md). Over the 12 Machine Learning scenes,
  run twice, with no network: Aztek did not crash or hang, and every error line was one that should be there (a
  download with no network, Run on a model not fetched, Run on a question with no model wired). Found and fixed:
  the lines under two nodes side by side ran into each other when both were long (three failed downloads in
  `models_to_choose_from`); a line now stops half way to the next node. Left: the pass finds a node by its button,
  so the nodes of `a_learned_deformer_trained`, which have none, got only the right click on nothing, Tab, the box
  and Delete; a wire dragged from under a node opened no menu in any scene, and whether the drag caught the port was
  not confirmed by eye; an entry that opens the system's file dialog (Build...) is passed over; a download's error
  still names its address twice.
- 14/12/2026: Stability pass, Compute, a part only. `tools/ui_checks/context_stability.py` over
  `examples/mantis/compute/` reached 4 of its 22 scenes in 30 minutes on two processor cores with software drawing
  and was ended by hand in the fifth. In the four (`a_cache_a_render_and_a_script`, `a_copy_or_a_published_scene`,
  `a_farm_that_sees_another_path`, `a_job_on_this_machine`) Aztek did not crash, and every error line was one that
  should be there (a job whose dispatcher names a scene or a project on a far side that is not on this machine:
  its tasks fail with exit 127). The runs wrote under the default project's `compute` folder, nothing where Aztek
  was started. Found and not fixed: in the fifth, `a_night_of_renders`, Aztek used more than one core with no task
  process beside it for 12 minutes and the pass got no further; it was not told apart whether that is a long render
  done inside Aztek or a hang. Either way the interface does not answer meanwhile, which is against the rule that
  heavy work is done by workers: a run started by Run on a node should not hold the interface. Left: the other 18
  scenes; the pass needs a limit on how long one press may take, and smaller renders in the scenes it presses.
- 14/12/2026: Machine Learning 3c, a training is done by a worker. `mlDeformerTrain` reads the poses off the scene
  (a pose after another to a file, so Aztek never holds them all), hands the file to a worker of its own
  (`aztek-ml-worker`, a job of kind `train`) and reads back the model the worker writes. The arithmetic moved to a
  crate with no scene (`aztek_mldeform`), which the scene and the worker both use: the same model to the last bit
  wherever it is trained. The command waits and returns what it always did; `-background` returns at once with the
  deformer on the mesh and no model yet, the line under it says how far the training is, its button reads Cancel
  (`mlDeformerTrain -cancel node`), and the model lands as one undo step with a line in the Script Editor. Train
  Learned Deformer in the Tab menu trains in the background. A training too large for the memory free is refused
  with both numbers (`-force` trains all the same); a worker that fails, is ended by the system or is cancelled is
  an error or a status and a line, with the scene as it was; a deformer deleted or undone, a scene closed or Aztek
  closing ends the worker; a model kept loaded by another worker stays loaded. `-file` given a bare name goes under
  the project's `data`. Found on the way and fixed: a deformer went on using a model that had been taken away again
  (an undo of its landing); poses that are all the same gave a shape made of rounding; a training that failed while
  it read the frames left the current frame where it had got to; a range and step giving a thousand million poses
  were read until someone gave up (2 to 100,000 now, said before a frame is read); a model's file is written whole
  or not at all; a pose with a number that is none (a point at infinity) is refused. Tests in
  `crates/aztek_mldeform/tests/model.rs` (6), `crates/aztek_ml/tests/worker.rs` (3 more) and
  `crates/aztek_host/tests/ml_train.rs` (12); `tools/ui_checks/model_train.py` does it from the Tab menu under Xvfb
  with xdotool; three scenes more in `examples/mantis/machine_learning/`. Left: slice d; nothing comes after
  `mlDeformerTrain` yet to move with it; the frames are read inside Aztek and cannot be cancelled (0.7 seconds for
  200 frames of 55,402 points here; a heavy rig takes as long as playing its range); waited for, a training keeps
  the command and the interface until it ends, as before, and only `-background` has Cancel; a deformer left
  without a model is not trained again in place, the next training puts another after it; in the Context View
  every joint is wired to every deformer, so three deformers on one mesh are a tangle, the network of
  `a_training_to_cancel` is laid out one way before the first training and another after, and a long reason for a
  failure is cut short under the node (the status and the Script Editor have it whole); the memory estimate was
  set against one measured training (515 MB held, 617 estimated); a deformer renamed while it trains was not tried;
  a folder of poses left by an Aztek that was ended while it trained stays a day; Windows and macOS were not run;
  that every new test fails on the code as it was, was seen for the undo of a model's landing only; see Questions.
- 14/12/2026: Contexts 6, a file a node writes is browsed for as a file to save. The folder button beside a file
  attribute always asked for a file that is there, so `bricks.png`, not yet made, could not be accepted. An
  attribute's definition now says whether its node writes the file (`flags::FILE_WRITTEN`), waits for it
  (`flags::FILE_AWAITED`) or reads it. Written (`azInfer.outputFile`, `azCacheOut.file`): a dialog to save, any name
  taken, the button reading Save, a name with no ending given the kind's, starting in the folder the file would go
  to with the name it would have. Waited for (`azWaitOut.files`): any name, the button reading Open. Read
  (`azModel.file`, `azScriptOut.file`, the reference's nodes): the open dialog as before, for Aztek's own nodes
  starting in the project with the kinds of file listed. The path the dialog gives is set in full. Found on the way
  and fixed: the default project has no `cache` folder until a cache is written, so a cache was browsed for in the
  project's top folder and a name accepted there went beside `workspace.mel` and not where a bare name goes; the
  kind's folder is now made when the button is pressed. `aztek_host/src/file_browse.rs`; tests in
  `crates/aztek_host/tests/file_browse.rs`; `tools/ui_checks/file_browse.py` presses the buttons with xdotool under
  Xvfb (the case of 14/12/2026, a typed name, no ending, cancelled, a file already there, a folder not there, the
  project deleted with the editor open). Three scenes more in `examples/mantis/`. Left: tried with Qt's own dialog
  only, which is what Xvfb gives; a desktop's own dialog (GTK, KDE, Windows, macOS) was not run, and whether each
  takes a name not there for the waited-for file is not known; Render and Real-Time builds have no file attribute, so
  nothing changed there; `file -q -modified` is 1 straight after `file -modified 0` in batch, seen while testing and
  left alone (see the question on `select`); see Questions.
- 14/12/2026: Stability pass, Lighting. `tools/ui_checks/context_stability.py` over the 3 scenes of
  `examples/mantis/lighting/` under Xvfb: Aztek did not crash or hang and the Script Editor got no error line. Left:
  the pass finds a node by its button and Lighting's nodes have none, so each scene got only the right click on
  nothing (a menu of 9 entries, closed), Tab with its first entry, the box, Delete and undo; no node's own menu was
  opened and no wire was dragged.
- 15/12/2026: Contexts 7, the README. `README.md` on `mantis` is about Mantis: what it is and its rules, a short
  paragraph on Aztek with a link to `main`, the build steps for this branch, the Context View, each context with a
  two-screen picture of one of its examples, the workspace and theme, the examples, the checks, what comes next and
  the licence. Every `docs/mantis-*.png` is shown in it with a caption. The eight context pictures are new, taken by
  `tools/ui_checks/context_pictures.py`. Left: from here each slice that changes what Mantis does updates the README.
- 15/12/2026: Stability pass, Rig & Animation. `tools/ui_checks/context_stability.py` over the 4 scenes of
  `examples/mantis/rig_and_animation/` under Xvfb. The pass now finds a node by its two port dots, not by its button,
  so Rig & Animation's nodes (and Lighting's) are right clicked and dragged from: 10, 7, 2 and 2 nodes, a menu on
  each of the first 8 and its first 12 entries pressed, a wire dragged to nothing and onto the next node. Aztek did
  not crash or hang and no dialog came up. The error lines are what the entries say with nothing fit selected
  (`ikHandle`, `skinCluster`, the five constraints), and `delete: BaseAnimation goes when the last layer does` when
  the box over everything takes the animation layer made by the menu's Layer. Left: a right click on a node opens
  the context's menu, the same as on nothing; past the 12th entry (Bake Selected) nothing was pressed, so the
  motion capture entries were not; a drag from a port offers nothing in this context yet. A pass takes about 7
  minutes a scene on two cores, and the harness now allows 10 and writes Aztek's lines to a file as they come.
- 15/12/2026: Context View, a wire that runs back up. A node driving one above it (`shown` hides `coin` in
  `a_coin_game`) had its wire drawn straight up through the nodes between, where it hid behind them. It now goes out
  beside them. Seen in the README's Real-Time picture.
- 15/12/2026: Compute 3c, a copy or publish. `azCopyOut` copies what the outputs wired into its `after` wrote (through
  a wait-for too) and the files it names (`*` and `?` in a name) into `destination`: with `versioned` on, a new
  `vNNN` folder each run with a `manifest.json` (source, size, SHA-256), put together under a hidden name and named
  only once whole; off, files replaced in one folder, put in place only once all are copied. What each output wrote
  is noted in the session and, in a job, in the run's `written/` folder, so a copy that is the job's last task finds
  what other processes wrote. Leftovers of a run killed half way are removed by the next run. Run on the node copies;
  its menu has Run With What It Copies. The destination's folder button asks for a folder (`flags::FOLDER`). Five
  scenes in `examples/mantis/compute/`; `tools/ui_checks/copy_out.py` presses it all with xdotool. Found on the way and
  fixed first: Aztek crashed (SIGSEGV) when a node's menu in the Context View ran a Python script output while a
  script waited in `processEvents`: PySide lets go of the GIL behind pyo3's back, and pyo3 then ran Python with no
  thread state. `python::attach` now takes the thread's state back when the interpreter says it is not held, and an
  exception is read into text while Python is held (`attach_str`); `tests/python_detached.rs` crashed before the fix.
  Left: a dispatcher with a `scene` of its own has no run folder, so there a copy finds only the files it names;
  a copy's frames are not filtered (it copies everything its outputs wrote last); other places in `python.rs` that
  keep a Python object or error past `attach` (plug-in commands and data) were not changed.
- 15/12/2026: Compute 3d, a USD export as an output. `azUsdOut` writes the scene, or the objects wired into it or
  named, through the USD exporter, with the exporter's options as attributes of its own names and defaults and an
  `options` string in the export dialog's form for the rest (it wins; an unknown name is a warning, `file` and
  `selection` an error). `animation` off is one static sample at the current time, on the node's frames into one file;
  in a job it is one task. A name goes under the project's `scenes`, where the export dialog starts. The file is
  written beside its place and moved over it whole, so a failed export leaves the old file and nothing else. Tab
  menu USD Export, Run on its node, a line under it, Export this object when an object is dropped on it, a save
  dialog on its folder button. Tests in `crates/aztek_host/tests/usd_out.rs` (8); `tools/ui_checks/usd_export.py`
  under Xvfb; six scenes in `examples/mantis/compute/`; a job of a cache, the export and a script run on this
  machine in batch. Left: the export runs inside Aztek on Run, as Render and Cache do, so a large one holds the
  interface while it writes (a 250,000 face sphere took 0.1 s here); a task's process ended half way leaves its
  `.writing-` file beside the target (the target itself is untouched); `frameSample` and the other list options go
  through `options` only; the Attribute Editor names the first `Default U S D Format`; low memory was not tried.
- 15/12/2026: Stability pass, Compute, the six USD export scenes. `tools/ui_checks/context_stability.py` over them under
  Xvfb (every button pressed twice, each node's menu and its entries, Tab, the box, Delete, undo): Aztek did not crash
  or hang, no dialog came up, and the only error lines were the three `usd_exports_that_fail` is there for. Found and
  fixed in the harness: a scene's Python script output runs in `__main__`, where the pass runs too, and the
  `a_usd_export_in_a_job` script's `path` replaced the pass's own loop variable, which ended the pass (not Aztek).
  Left: the other 29 Compute scenes; a wire dragged from a port in Compute offers nothing yet.
- 15/12/2026: Machine Learning 3d, downloads in a worker. `modelFetch` hands a download to a worker of its own
  (`aztek-ml-worker`, a job of kind `fetch`): the listing of a repository, the sizes and the files are all fetched
  there, and each line the worker writes carries the amount beside the words, so the Script Editor's lines, the line
  under the node and `-status` read as before. The worker keeps no model loaded and ends none that is kept. While a
  download goes the node's button reads Cancel (`modelFetch -cancel -node node`, or `-cancel name`): the worker is
  ended, the `.part` stays, the node's summary reads `fetch cancelled`, one line says it carries on when asked again,
  and asked again it does. A worker ended from outside, an error inside it, an abort or an exit is a failed download
  with one error line and the node's summary; with `-wait` the command's error says it once; a missing worker program
  is the command's error; a worker that never answers is ended by Cancel. The download code moved from the host to
  `aztek_ml::fetch` (`plan`, `fetch_model`). Tests: `crates/aztek_ml/tests/worker.rs` (1 more),
  `crates/aztek_host/tests/ml_fetch.rs` (5 more, the 8 there before unchanged and passing through the worker);
  `tools/ui_checks/model_download.py` presses Download, Cancel and Download again under Xvfb with xdotool; two scenes
  more in `examples/mantis/machine_learning/`. Left: a download still goes on when its node is deleted or another
  scene is opened (as before); no real hub was reached from here (no network to it), the stand-in servers were used;
  low memory and a full disk were not tried by hand beyond a folder that cannot be written. Item 3 is done.
- 15/12/2026: Stability pass, Machine Learning, all 26 scenes, after downloads moved to workers.
  `tools/ui_checks/context_stability.py` under Xvfb with downloads pointed at an address nothing answers on: Aztek did
  not crash or hang, no dialog came up, and every error line was one the scene is there for (a model not downloaded,
  a question wired to no model, a training with nothing selected). Found and fixed: a download's error named the
  server's address twice. Left: nothing new.
- 15/12/2026: Compute 3e, a playblast as an output. `azPlayblastOut` holds the reference's playblast's options
  (`camera`, `file`, `format` image or movie, `compression`, `width`, `height`, `percent`, `quality`,
  `showOrnaments`, `framePadding`) over its frames, and `stallTimeout`. It never draws in the process that runs it:
  that writes a copy of the scene as it is into a hidden folder beside the frames and starts Aztek again as
  `aztek --view-only WxH --script ...` (new: a window that is one view of that size and nothing else, with no
  prompts, leaving the saved window and session state alone), which opens the copy, looks through the camera, writes
  the frames and quits; the frames are moved into place once all are there. A process that fails, dies, hangs past
  `stallTimeout` or writes some frames is one error line, the old frames and the scene untouched; a camera that is not
  one, a size out of bounds or a movie with no ffmpeg is said before anything starts; with no display it runs under
  `xvfb-run`, and with neither it says so. In a job it is one task. Tab menu Playblast, Run on its node, its camera
  wired above it, Playblast through this camera on a camera dropped on it, a save dialog on its folder button. Found
  on the way, read off the code and changed: `--play` set the session as running and never cleared it, so the next
  start would offer an autosave (not run); it and the playblast's window now leave it alone. Tests in `crates/aztek_host/tests/playblast_out.rs`
  (8: six with a stand-in process, two with the real program under `xvfb-run`, one a movie from a job's task in
  `aztek --batch` with no display); `tools/ui_checks/playblast.py` under Xvfb with xdotool; four scenes in
  `examples/mantis/compute/`. Left: Run holds the interface while the frames are drawn and has no Cancel (see
  Questions); the drawing process's window shows on the desktop meanwhile; a view larger than the screen under a
  window manager was not tried (Xvfb has none), and where the window comes out smaller the pictures are scaled to the
  size asked for; references written with a relative path are found from the copy's hidden folder, not tried;
  Windows and macOS were not run; drawing speed is software drawing's here (24 frames at 640 by 360 in about 9 s in
  batch, 14 s from the button), not measured on a GPU.
- 15/12/2026: Stability pass, Compute, the four playblast scenes. `tools/ui_checks/context_stability.py` over them under
  Xvfb (every button pressed twice, Run on the job, each node's menu and its entries, Tab, the box, Delete, undo):
  Aztek did not crash or hang, no dialog came up, and the only error lines were the three `playblasts_that_fail` is
  there for. Left: the other Compute scenes not passed since the USD ones; a wire dragged from a port in Compute
  offers nothing yet.
- 15/12/2026: Compute 4a, `mpi` run live. Open MPI 4.1.6 installed on this machine and its own `mpirun` run the jobs
  (`crates/aztek_host/tests/live_mpi.rs`, run when `AZTEK_BIN` is set and `mpirun` is found): two ranks over a stage
  of two scripts and a five-part cache, a second `mpirun` for the stage after, the unsaved work in each task's copy;
  four ranks on `localhost`; a failing rank; no `mpirun` (exit 127). Found and fixed: more ranks than hosts was
  refused by `mpirun` (a host named alone has one slot), so hosts are now written with their share (`render01:4`)
  unless their slots are given; a rank's share of a stage was counted from task 0 of the job, so a stage of one task
  at an odd number went to rank 1 and a stage of two could fall to one rank while the other idled; it is now counted
  from the stage's first task. `tools/ui_checks/mpi_run.py` runs it from the interface by xdotool. Two scenes:
  `open_mpi_on_this_machine`, `more_ranks_than_hosts`. Left: Kubernetes (4c) live.
- 15/12/2026: Stability pass, Compute, the two `mpi` scenes. `tools/ui_checks/context_stability.py` over
  `open_mpi_on_this_machine` and `more_ranks_than_hosts` under Xvfb with a real `mpirun`: Aztek did not crash or hang
  and no dialog came up; the only error lines were `rankJob`'s, whose hosts do not exist here (exit 255), which is
  what that scene shows. The `a_script*` scenes were started and ended by hand for time, not for a fault. Left: the
  other Compute scenes not yet passed.
- 15/12/2026: Compute 4b, Slurm on the local machine. `tools/slurm/local-cluster.sh` makes this machine a cluster of
  one (Ubuntu's Slurm 23.11 needs `slurmdbd` and MariaDB, or every job is held as InvalidAccount); a two stage job ran
  live from `computeRun` and from the job's Run button. Found and fixed: a staged submission printed no ids and left
  earlier stages queued when a later one was refused, `computeRun` reported a refused submission as only an exit code,
  and info lines (Slurm, playblast, copy) never reached the Script Editor. Left: the tasks' own exit codes are not
  brought back (question above).
- 15/12/2026: Stability pass, Scene, the five scenes with their new looks. `tools/ui_checks/context_stability.py` over
  them under Xvfb: Aztek was still there at the end and the Script Editor got no error line. Right clicks, Tab, drags
  from ports and drops were made in each (8, 5, 1, 4 and 4 menus); the Scene context has no node buttons to press.
  Left: with textures on in software drawing the pass took about 20 minutes, not measured on a GPU.
- 15/12/2026: Contexts 8a, no example is grey. Seven CC0 images from Poly Haven (six colour maps at 1k: brick, wood,
  cobbles, fabric, rusty metal, forest ground; a clear sky HDRI at 1k) in `examples/mantis/sourceimages/`, credited
  in `docs/MANTIS_ASSETS.md` and fetched again, MD5 checked, by `tools/mantis_assets.py`. `make_mantis_examples.mel`
  has `mantisColor`, `mantisImage`, `mantisPattern` (checker, grid, noise, fractal) and `mantisDome`, and
  `mantisSave` dresses every mesh left grey from its name or from a row that mixes the three kinds; all 111 examples
  were written again with it (114 with the Kubernetes scenes merged in). Five new scenes: `a_village_street` (Scene), `a_market_stall` (Geometry),
  `a_courtyard_at_noon` and `a_still_life` (Lighting), and `a_tail_that_swings` (Rig & Animation), a skinned tail
  of five joints keyed in a wave. `no_mantis_example_is_grey` in `mantis_examples.rs` fails on a grey mesh, an image
  not found from the scene and a folder without all three kinds. Found and fixed: Harold rendered an instance read
  from a file with no material (a test in `aztek_scene/tests/harold.rs`). `context_pictures.py` now shows the
  examples textured through their camera; the README has the eight context pictures again and four Harold renders.
  Left: the instance, pyramid, texture and HDRI findings under Questions; a pyramid's black underside is worked
  round with `polySoftEdge -a 0`; the viewport does not draw the sky dome's HDRI behind the scene; the Compute,
  Machine Learning, Simulation and Real-Time examples were dressed by name and row only, with no scene built for
  their look (slices b to e); the Machine Learning examples whose wall waits for a model's picture stay that colour
  until it runs; renders were looked at for the four new scenes only.
- 15/12/2026: Stability pass, Compute, the three Slurm scenes, with a live cluster. `tools/ui_checks/context_stability.py`
  over `a_job_for_a_local_slurm`, `a_slurm_job_that_fails_half_way` and `a_slurm_partition_that_is_not_there` under
  Xvfb (every button pressed twice, Run on the jobs, each node's menu and its entries, Tab, drags, Delete, undo): Aztek
  did not crash or hang, no dialog came up, nothing was left queued, and the only error lines were the ones those
  scenes are there for (a cache that cannot be written, run here; a partition the cluster does not have). Left: the
  other Compute scenes not passed since the USD ones.
- 15/12/2026: Compute 4c, Kubernetes with kind. `tools/kind/local-cluster.sh` makes a cluster of one node in Docker
  (kind 0.27.0, Kubernetes 1.32.2) and the task image `aztek-task:local`; this machine refuses a negative
  `oom_score_adj` to root, so no pod started until the node's runc was wrapped (`tools/kind/runc-clamp`). A two stage
  job ran live from `computeRun` and from the job's Run button. Found and fixed: a second run of a job was refused
  (`kubectl apply` of a Job of the same name with another spec), so each run's Jobs now carry the run's time; a task's
  container saw neither the program nor the scene, so the dispatcher has `mounts`; a container that cannot start or a
  cluster that stops answering left Run waiting for ever, so both now end the run with the reason; the tasks' logs
  were only in `kubectl logs`, so each is also written beside the run's copy. Left: nothing of the item; the other
  queue and cloud modes stay generated only.
- 15/12/2026: Stability pass, Compute, the four Kubernetes scenes, with a live kind cluster.
  `tools/ui_checks/context_stability.py` over `a_job_for_a_local_kubernetes`, `a_kubernetes_job_that_fails_half_way`,
  `kubernetes_turns_a_job_away` and `mpi_slurm_and_kubernetes` under Xvfb (every button pressed twice, Run on the
  jobs, each node's menu and its entries, Tab, drags, Delete, undo): Aztek did not crash or hang, no dialog came up,
  every Job ended (6 complete, 3 failed as meant), and the only error lines were the ones those scenes are there for
  (a cache that cannot be written, a namespace and an image that are not there; `mpirun` and `sbatch` not installed
  for `mpi_slurm_and_kubernetes`, whose Kubernetes dispatcher names no image). A pass takes about 11 minutes here.
- 15/12/2026: Richer examples 8d, the first game. `catch_the_falling_fruit` in `examples/mantis/real_time/`: A and D
  move a crate, three fruits fall from places picked at random, caught ones score and speed the fruit up, three on the
  grass end it (hearts go, a flag springs up), R starts again; grass, planks and bark from CC0 photographs (Poly Haven,
  in the shared `sourceimages/`, credited in docs/MANTIS_ASSETS.md), ramps, a noise and a checker, a sky image of a citrus orchard. `rt_graph.rs` plays
  it (a player that follows the lowest fruit catches five or more; left alone it ends; R starts it again) and
  `tools/ui_checks/fruit_game.py` plays it in the interface and as a build. Found and fixed: a build left out the
  pictures its scene reads, so a built game was grey anywhere else (`rtBuild` now copies them into `textures/`, tiled
  names and name clashes too, and warns of one it cannot find); the player window showed no textures and was titled
  `scene`; in a loop the graph works nodes out in the order they were made, so the game's end, made before the
  counters, came back one step after R (the example now makes its sums after the counters). Found in the stability pass
  over Real-Time and fixed: a graph kept playing through `file -o` and `file -new` (the next scene got the old play's
  put-back and had undo off), and a save while playing wrote the play's copies into the file. Left: with no GPU here a
  frame takes seconds and the game plays in slow motion, so its speed was not judged.
- 15/12/2026: Richer examples 8d2, the second game. `knock_down_the_wall` in `examples/mantis/real_time/`: a breakout
  in a castle courtyard, made of the graph alone. A and D move a cart, an iron ball turns at the walls, the cart and
  21 bricks, a brick touched falls and scores, the ball speeds up with the score, three misses lose, every brick down
  wins, R starts again; cobbles, brick, planks, rust and a clear sky from the shared CC0 images, a noise, a checker,
  ramps and plain colours. `rt_graph.rs` plays it (a cart after the ball wins with no miss; left alone it is lost; R;
  steps of 0 to 1000 seconds keep the ball in the court; Stop) and `tools/ui_checks/breakout_game.py` plays it in the
  interface and as a build. Found and fixed while making it: R put the bricks back one step before the ball was served,
  so the ball knocked one down from where the last game left it; the serve and a shared reach are now worked out before
  the ball and the bricks. Left: a ball turns by its axis only (no angle from where it meets the cart); a ball between
  two bricks can take both; with no GPU the build plays in slow motion, so its speed was not judged.
- 15/12/2026: Stability pass, Real-Time, all 6 scenes. `tools/ui_checks/context_stability.py` under Xvfb (Play, Build...,
  each node's menu, Tab, drags, Delete, undo): Aztek did not crash or hang and no error line came up. It found that a
  graph left playing went on through the next scene opened, so every scene after the first was passed while playing
  (right clicks and Tab are the graph's then, so no menus opened); fixed above, with tests. A pass takes about 25
  minutes here, the view drawing in software. Left: a second pass now that each scene opens stopped.
- 15/12/2026: Contexts 8b1, our own rigs that move. `a_robot_that_walks` (a robot of skinned legs on RP IK under foot
  controls with pole vectors, a skinned torso and arms, parts riding on joints, a hips control; three steps of a walk
  with planted feet and swinging arms) and `a_car_that_drives` (wheels spun by an expression from the distance, front
  wheels steered and the body leant by a `steer` attribute, a keyed swerve round a crate), both shaded and textured, in
  `examples/mantis/rig_and_animation/`. `crates/aztek_host/tests/mantis_rigs.rs` checks the motion frame by frame and
  again after a save and reopen. `load_ma` opens each with no warning and nothing stuck (its stored and bind checks flag
  every rotated transform and posed joint, the default cameras too, as they do for `a_tail_that_swings`); `rig_diff`
  of each against a copy saved again finds 0 transforms apart under a pose. Found and fixed: a pole vector constraint
  was lost on save, so after opening the pole moved nothing (`rig_diff` showed the constraint only in the first file);
  Harold ignored a place2dTexture wired to a file by `outUV` alone (both under Questions). The examples were written
  again with the fixed writer. Left: rigs by others (b2,
  blocked on downloads) and mGear (b3); the walk was looked at in single frames and Harold renders, not played at speed
  (software drawing); the walk has no heel roll or toe bend; the car's wheels turn by `tz`, so a turn of the whole road
  would need the distance along the path.
- 15/12/2026: Stability pass, Real-Time again, all 7 scenes (the breakout too), each now opened stopped. Aztek did not
  crash or hang and no error line came up; a pass took about 29 minutes. Left: in `knock_down_the_wall` the pass
  pressed Play, Build... and Tab (23 empty-space clicks) but found no node to right-click or drag from, since its 236
  nodes are framed small; on the other six a node's menu offered only Play and Tab opened nothing, so drags were not
  tried there either. The probe's reading of those menus is to look at next.
- 15/12/2026: Stability pass, Rig & Animation, all 7 scenes with the robot and the car.
  `tools/ui_checks/context_stability.py` under Xvfb: Aztek did not crash or hang and no dialog came up. The error lines
  are the same as in the pass of the 4 scenes, in every scene: the menu's entries with nothing fit selected
  (`ikHandle`, `skinCluster`, the five constraints) and `delete: BaseAnimation goes when the last layer does`. Left: as
  in that pass (entries past the 12th not pressed, no drag offers in this context). It took about 28 minutes here.
- 15/12/2026: Contexts, 8c1: open production USD scenes. `tools/mantis_usd_scenes.py` fetches four of the USD Assets
  Working Group's scenes (CC BY 4.0 and CC0) into the ignored `tests/production/usd/`; `aztek_usd`'s
  `production_scenes.rs` and `tools/mantis_usd_check.py` (the Compute USD export in Aztek with no window) read, draw,
  switch variants, import, export and import them again, with timing and memory in docs/MANTIS.md. Fixed: instance
  sources of one name were written as one (every chess pawn's top came back as its body); `xform -q` on a shape ended
  Aztek. Left: MaterialX layers (c2), proxy bounds (c3), larger scenes (c4).
- 15/12/2026: Contexts 8d3, a third game, a race: `examples/mantis/real_time/three_laps_round_the_lake.ma`, 103 nodes
  of the graph. Three start lights, a car driven by W, S, A and D whose heading becomes a direction through two
  standing sine waves, grip from where it is (asphalt, grass, lake), laps counted at the line after the far side, a
  rival at a steady pace on the inside lane, a lap board, a clock, a crowd that jumps at each lap, a chase camera.
  `asphalt.jpg` added to the shared images (CC0, Poly Haven). Tested in `rt_graph.rs` (won, lost, slowed, fenced,
  restarted, wrong step sizes, Stop) and played under Xvfb with `tools/ui_checks/race_game.py`, as a build too.
  Found on the way and fixed in the scene: R left a little speed in the car's lag, so it crept off the grid after the
  next lights. Left: no sound (section 11), the track is a circle (the graph has no distance to a curve), the rival
  does not race back at you; in the build under Xvfb the lights had not gone out when the picture was taken (software
  drawing plays in slow motion).
- 15/12/2026: Stability pass, Geometry, all 11 scenes (the first pass over this context).
  `tools/ui_checks/context_stability.py` under Xvfb (every entry of every node's menu, Tab, drags, Delete, undo). It
  found two ways Aztek ended, both fixed with tests: pressing every edit of the menu again and again (Smooth, Bevel,
  Extrude, Subdivide, Mirror) grew one mesh until the system killed Aztek for want of memory, and an edit is now
  refused with both figures when its result would not fit (`mesh_budget.rs`); Delete over a selection holding
  deformers and the Orig shape they read reached a node the delete had just removed. The pass then ran to the end with
  Aztek still there; its 245 error lines are all the refusals. Left: a scene takes 2 to 10 minutes here, the view
  drawing meshes of a million faces in software; how much memory the view itself holds per corner was not measured
  apart from the rest (an edit wants room for six copies of its result).
- 15/12/2026: Contexts, 8c5: Pixar's Kitchen Set in the tests, as srlegrand decided (tests only, on the machine that
  fetched it, never in the repository and never pictured). `tools/mantis_usd_scenes.py` fetches the zip into the
  ignored `tests/production/pixar/` and checks its SHA-256; `kitchen_set` in `production_scenes.rs` draws it (1,788
  items, 536,949 triangles), unloads and reloads a prop's payload with undo, checks the instanced version draws the
  same, and imports, exports and imports both again with the same meshes and faces; `tools/mantis_usd_check.py` runs
  the Compute USD export on it. All pass. Left: import and export take about 7 s each (c6).
- 15/12/2026: Contexts, 8c3: a proxy shape's box. A stage has the box of what it draws (its time, `primPath`,
  `excludePrimPaths`, purposes, hidden prims), through a bounds hook in `aztek_scene/src/node_bounds.rs` that
  `aztek_usd/src/scene_cache.rs` fills; the viewport and the bounds share one reading of the stage. So
  `boundingBoxMin`/`Max`/`Size`, `center`, `exactWorldBoundingBox` and `xform -q -boundingBox` have it. Tested in
  `aztek_usd/tests/bounds.rs` (with missing, junk, empty and anonymous stages), against each production scene's import
  in `production_scenes.rs` (a stage in metres is a hundredth of its import, which turns it into centimetres), and
  under Xvfb with `tools/ui_checks/usd_frame.py` (F, A, View Fit from a camera thrown far off, F on a missing file).
  Left: a box asked for reads the whole stage at once, so on a very large stage it waits as View Fit already did.
- 15/12/2026: Stability pass, Simulation, all 10 scenes (the first pass over this context).
  `tools/ui_checks/context_stability.py` under Xvfb (every entry of every node's menu, Tab and its first entry, a wire
  dragged to nothing and onto another node, Delete, undo). Aztek did not crash or hang and no dialog came up. The
  only error lines, three in each scene, are the menu's Cloth, Collider and Active from Selected pressed with nothing
  selected (`createCloth`, `collider`, `rigidBody`: select a mesh), which is right. Left: the context has no buttons
  beside its nodes, so none were pressed; in `a_spring_and_a_pin` after the pass the nodes of the top row lay over one
  another (`particle1` and `dragField1`, `particle2` and `dragField2`, `turbulenceField3` over `floor`), so names are
  hidden until the view is laid out again. It took about 80 minutes here.
