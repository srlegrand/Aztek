# Mantis

<p align="center"><img src="docs/mantis-two-screens.png" alt="Mantis on two screens: the view on one, an object's Geometry network in the Context View on the other"></p>

Mantis is the branch of Aztek that goes past the reference without breaking it. Everything the reference does is
still done the reference's way: its commands, flags, files, menus, shelves, editors, hotkeys and the General
workspace. What Mantis adds is extra, and nobody has to open it. Three rules hold for all of it:

1. A script, plug-in or scene that works on `main` works the same here. `tools/compat/run.py` checks this with open
   source scripts people use with the reference.
2. The reference's ways stay as they are. What Mantis adds sits beside them.
3. What Mantis adds stores nothing of its own where a scene's own nodes can say it. A scene built in the Context View
   and one built from the menus are the same scene, saved as `.ma` as before.

Stability comes first: Aztek does not crash, hang or lose work, whatever is asked of it. Heavy work (model runs,
training, renders, caches) is done by processes Aztek starts and watches, so it never freezes on them and never falls
with them.

This is a branch of [Aztek](https://github.com/srlegrand/Aztek/tree/main), which behaves like the reference
application: modelling, UVs, rigging, animation, dynamics and the Harold renderer. `main` stays that, matched to the
reference; its README says what is in it. Mantis takes everything `main` has and adds what is below.
[docs/MANTIS.md](docs/MANTIS.md) is the full account of what is here, and [docs/MANTIS_PLAN.md](docs/MANTIS_PLAN.md)
what comes next.

## Build and run this branch

Linux:

    git clone -b mantis https://github.com/srlegrand/Aztek.git
    cd Aztek
    ./build.sh --deps --run

Windows, from PowerShell, with Visual Studio 2022:

    git clone -b mantis https://github.com/srlegrand/Aztek.git
    cd Aztek
    .\build.bat -Run

macOS:

    git clone -b mantis https://github.com/srlegrand/Aztek.git
    cd Aztek
    ./build-macos.sh --run

`--deps` installs the build tools once (apt, dnf or pacman); on a machine with no desktop, run
`tools/install-build-deps.sh` first. The first build fetches Qt 6.8.3, Python 3.13 and PySide6 6.8.3 into `build/`
and builds against them; nothing comes from the system's Qt or Python. Run what was built with `build/Aztek/AppRun`
(`build\dist\aztek.exe` on Windows). The build also makes `aztek-ml-worker`, the program that does model runs and
training beside `aztek`. No packages are made from this branch: build it.

With no window, for scripts and checks:

    ./build/Aztek/AppRun --batch --script file.py

## The Context View

Windows > Context View, a panel's Panels menu, or the `ContextView` runtime command. It shows the scene one context
at a time, each as a network that flows top down. It has no data of its own: it is read off the scene's dependency
graph and hierarchy, and everything done in it runs the command a menu or script would, so the Script Editor's
history reads the same. Its selection is the scene's: select in the Outliner and the node lights here; click here and
the Outliner and the Attribute Editor follow.

| Do | How |
| --- | --- |
| Add a node | Tab or right click: a menu of what the context makes; type to narrow it, Enter takes the first |
| Go into a node, or up | Double click, Enter or I; U, or the path above the network |
| Select | Click, Shift click, or drag a box |
| Connect | Drag from the dot under a node to another node, or up from the dot above it |
| Add from a port | In Geometry and Simulation, drag from a node's dot to nothing: a menu of what can go there |
| Hide, or bypass | The blue flag on a node's right (`visibility`); the yellow flag on its left (`nodeState`) |
| Move, pan, zoom | Drag; middle drag or Alt drag; wheel. F frames the selection, A everything, L lays it out again |
| Delete | Delete |

A node that can do something on its own has a button to its right (Download, Read, Run, Cancel); a right click lists
everything it offers. A node of another context stands at the edge of a network, dashed: double click it to go there.
From a script, `contextView -context rig` shows a context, and `contextView -nodes -context geometry -root pCube1`
lists a network's nodes.

![A box selected in the Outliner: the group around it carries the ring in the Context View](docs/mantis-selection.png)
*Selecting in the Outliner lights the same nodes in the Context View; the groups above a selected object carry a pale ring.*

![Three downloads that failed with no network: each node's line is cut short before the next one's](docs/mantis-ml-node-lines.png)
*The line under a node may reach past it, but only half way to the next node: three downloads that failed with no network.*

## The contexts

Each picture is the application at 1920 by 1080 on the left and the Context View filling a second screen on the
right, in the Mantis - Two Screens workspace, with one of the context's example scenes open.

### Scene

Objects. A wire means one drives another: a constraint, a connection. Double click a group to go in.

![The Scene context: a village street's groups, the cart driving its load through a constraint, beside the textured street in the view](docs/mantis-context-scene.png)
*`a_village_street`: the houses, trees, lamps, cart and load as groups, the street, the sky dome and the sun; the wire is the parent constraint by which the cart carries its load.*

### Geometry

The inside of one object: what makes its geometry, its history top down, ending in its shape. Drag from the dot under
a node to nothing and pick an edit: it lands straight after that node, in the middle of the history if that is where
the node is. Drag from one node onto another and the second takes its mesh from the first. Edits cut out of the
history stay as greyed loose ends, to be wired back or deleted. An edit whose result would not fit in the memory free
(smoothing a mesh of a million faces again, say) is refused with both figures instead of letting the system end Aztek.

![The Geometry context: two deformed spheres blended into a third through a blend shape](docs/mantis-context-geometry.png)
*`two_branches_into_one`: inside `hero`, its own sphere and two deformed copies meet in a blend shape, `mix`.*

![An edit dragged out of polyCube1's port: Bevel lands between the cube and the smooth](docs/mantis-ports.png)
*An edit dragged out of a cube's port: Bevel lands between the cube and the smooth that was already there.*

A whole run of edits can live in one node: `polyEdits -fold` (or Tab > History > Fold Edits Into One Node) puts the
bevels, extrudes, point moves and deleted faces feeding a mesh into one `azPolyEdits` node that makes the same mesh,
and its Unfold button gives the reference's one node per edit back. The per-edit history stays the default.

![A cube's four edits folded into one node, with its Unfold button](docs/mantis-geometry-fold.png)
*`a_run_of_edits_in_one_node`: a bevel, an extrude, a point move and a deleted face in one node, `boxEdits`.*

A fold can also take the edits made after it (`polyEdits -fold -joinNew 1`, Tab > History > Fold Edits and Join New
Ones, or Join New Edits in the node's menu). The newest edit stays a node of its own while its manipulator and the
Channel Box work on it, and joins the fold when the next edit or point move is made.

![A fold that takes new edits: boxEdits holds four edits and says it joins new ones, the newest edit sits after it](docs/mantis-geometry-join.png)
*`new_edits_joining_a_fold`: the extrude, the point moves and the bevel made after the fold joined it; the deleted
face, made last, waits under it for the next edit.*

The fold lists its edits inside it, one row each, and each can be worked on alone: the square at the left of a row
turns that edit off or on, and its right-click menu moves it up or down, takes it out, or opens its settings in a small
window. Each is one `polyEdits -e -index` command, so it is in the Script Editor and one step of undo, and a value of
the wrong kind is refused with an error that changes nothing.

![Two screens: a box modelled by five edits folded into boxEdits, the edits listed inside the node, the second extrude turned off and struck through](docs/mantis-geometry-fold-rows.png)
*`edits_of_a_fold_changed_one_by_one`: the bevel's offset and segments changed, the point move moved up before the
extrudes, the second extrude turned off.*

![The right-click menu of the smooth's row inside boxEdits: Turn Off, Settings..., Move Up, Take Out](docs/mantis-geometry-fold-row-menu.png)
*The menu of one row: what can be done to that one edit.*

![The settings of the bevel inside boxEdits: a field for each, a check box for each switch, offset typed in as 0.2](docs/mantis-geometry-fold-settings.png)
*Settings... on the bevel's row (or a double click on it): offset typed in; OK runs one command with what changed.*

![Two screens: offset typed in as lots; the Script Editor and the line at the bottom say offset takes a number, and the fold is as it was](docs/mantis-geometry-fold-setting-refused.png)
*A wrong value typed in: `offset takes a number, not lots`, and nothing changes.*

### Simulation

The dynamics: one solver for cloth, particles and rigid bodies, the fields and emitters that act on them, and the
meshes they hit. A wire says one node acts on another. Drag from a body's dot to nothing for a menu of new fields,
fields already in the scene, colliders, emitters and constraints; drag one node onto another for what the two can be
to each other (`wind acts on flag`, `Pin weight to anchor`). Each runs the command the Dynamics menus run.

![The Simulation context: particles with their emitters, a field, a solver and a floor collider](docs/mantis-context-simulation.png)
*`particles_wired_by_dragging`: `drops` fed by a point emitter and by one on the ball's surface, a turbulence acting on them and the floor as a collider, each wired by a drag.*

![Washing day in a gale at frame 60: sheets blown out on the line, crates on a sagging tarp, rain, a lantern on a spring, and the whole solve in the Context View](docs/mantis-example-washing-day.png)
*`washing_day_in_a_gale` at frame 60: three cloth sheets pegged to a line in a gale, four rigid crates fallen onto a tarp nailed over a cart, rain blown about by a gust, a lantern swinging on a spring; on the right, the one solver and everything it acts on.*

![Fifteen particles in Harold over a checked floor, in three rows: flat disks, spheres, and spheres at twice their radius](docs/mantis-render-particles-disks-and-spheres.png)
*Particles in Harold: drawn as disks or spheres by the shape's Render Points As, sized by its radius settings, in the material of their shading group (`tests/unit_scenes/simulation/particles_rendered_as_disks_and_spheres.ma`). The rain of `washing_day_in_a_gale` is rendered the same way.*

![Particles dragged out to nothing on the second screen: fields, emitters, and the meshes to hit or emit from](docs/mantis-simulation-drag.png)
*Dragged out of the particles to nothing: new fields, fields already in the scene, emitters, and the meshes to hit or emit from.*

### Rig & Animation

Skeletons (one node each), skin and other deformers, constraints, IK, Humanoid IK, and each animated node's curves as
one node. The context's menu has motion capture clean-up: `mocapTPose` zeroes a skeleton into its T pose, and
`mocapCollide` is a ragdoll pass where bones become capsules the capture drives, held apart from each other and the
floor, bone lengths and twist kept.

![The Rig & Animation context: the walking robot's IK handles, controls, animation, skinned meshes and constraints](docs/mantis-context-rig.png)
*`a_robot_that_walks`: the legs' IK handles under their foot controls, each control's animation as one node, the skinned legs, arms and torso with their skin clusters, the hips' parent constraint and the knees' pole vectors.*

![A robot walking down a cobbled lane past crates and a lamp post, in Harold](docs/mantis-render-a-robot-that-walks.png)
*`a_robot_that_walks` at frame 19, in Harold: skinned legs on IK with planted feet, arms swinging against them; grid, noise, plain and glowing surfaces, cobble, brick and wood images under the sky HDRI.*

![A red car swerving round a crate on a cobbled street between brick houses, in Harold](docs/mantis-render-a-car-that-drives.png)
*`a_car_that_drives` at frame 40, in Harold: wheels turned by the distance driven, the front ones steering, the body leaning out of the swerve round the crate.*

### Materials

Shading networks, in step with the Hypershade: placements and textures into materials, each material into its shading
group, and under the group the objects it is on (a group on three or more shows them as one node). Tab makes
materials, Harold's shaders, textures and utilities as the Hypershade makes them, each with its group or placement. A
texture dragged onto a material asks which colour or number it goes into; a material dragged onto an object assigns
it; a material's Assign button puts it on what is selected. Every material and texture shows its swatch, drawn by
Harold from the same network it renders: a material on a ball, a texture flat. Swatches are drawn on a thread of their
own as they come on screen and again only when their network changes, so the view stays free to use.

![The Materials context: the apothecary's shop's networks, every shading group in one row and its objects under it, beside the shop in the view](docs/mantis-context-materials.png)
*`the_apothecarys_shop`: the floor's checker of planks and stone with its bump, the bumped brick wall, one wood on nine shelves and brackets, three glasses, the marble's fractal through a gamma correction, Harold's glass and flat shader.*

![A closer look at the left of the network: the floor's planks and stone into a checker and a bump, the brick wall's image and its bump, the marble's fractal through a gamma correction, one wood on nine objects, ten objects of green glass](docs/mantis-materials-networks.png)
*Each network a column: placements at the top, then textures, the material, its group, and what the group is on.*

![Every material the Tab menu makes on a ball and every texture flat, each a swatch under its name, beside the balls and tiles in the view](docs/mantis-materials-swatches.png)
*`swatches_of_every_kind` (a unit scene): standard surface, OpenPBR, lambert, blinn, phong, surface shader and Harold's two materials, then checker, grid, noise, fractal, ramp, bulge, brownian, rock and an image, each into a material of its own.*

![A closer look: the checker and grid flat over the UV square, and the materials they feed on balls](docs/mantis-materials-swatches-close.png)
*Harold's swatches up close: a texture flat over its UV square, the material it feeds on a ball under a key light.*

A double click (or I) on a material goes into it: the view shows that material's own network alone, everything that
feeds it and the groups and objects it is on, and the path above reads `Materials / shopFloorSurface`. Graph in
UberShade, a button over the view, shows the same network in the Hypershade's work area through the reference's
`HypershadeGraphUpstream`.

![Inside the shop floor's material: the planks' image and the stone's noise into a checker and a bump, the material, its group and the floor](docs/mantis-materials-into-a-material.png)
*Inside `shopFloorSurface` of `the_apothecarys_shop`: its textures and placements, the material, its group and the floor, and nothing of the other materials.*

![The same network in the UberShade's work area, beside the shop in the view](docs/mantis-materials-in-ubershade.png)
*Graph in UberShade: the floor's network in the Hypershade's work area, the material and its group selected.*

![A shop counter with a copper pot, a brass scale, a crystal ball and a candle before shelves of glass bottles and jars, in Harold](docs/mantis-render-the-apothecarys-shop.png)
*`the_apothecarys_shop` at frame 40, in Harold.*

### Lighting

Lights, USD stages and the renderer's settings, and what each light lights. The line under a light says how many of
the scene's objects it lights; a light that lights only a few is wired to each of them. Drag from a light to an
object to light it or stop lighting it, or use Make and Break Light Links in the Tab menu. Harold renders by the same
links. Light filters, the blocker, the decay, the gobo and the barn doors, stand over the lights they are on: drag one
onto a light to put it on, or make one on the selected lights from the Tab menu. A gobo throws any texture, an image
or a procedural one, through a spot light's cone; barn doors cut the cone from each side, straight or slanted, hard or
soft. A light's Attribute Editor lists its filters too, and makes, adds and removes them. The viewport's own
lighting (Use All Lights) honours the blocker, the decay, the gobo and the barn doors as Harold does, so the view
shows what a render will, a gobo's image or procedural slide included. Collections gather objects by name and type when asked (`lamp* -lampBroken`, mesh), and a light linked to one
lights what it gathers now, whatever the scene adds later; each collection stands in the network wired to what it
holds, with its pattern on its line. Render layers are there underneath, with the reference's commands
(`createRenderLayer`, `editRenderLayerMembers`, `editRenderLayerAdjustment`, `editRenderLayerGlobals`): a layer holds
some objects and lights and its own values for some plugs; making it current sets them, Harold renders and the view
draws only what it holds, and files keep it as the reference's do. Each layer stands in this context as a node, wired
to what it holds and to its overrides, each a node of its own that gives its value in the layer and outside it; a
layer's button makes it current, a wire dragged between an object and a layer puts it in or takes it out, and Tab makes
layers and overrides of the selected lights. A file holding the reference's render setup opens with it working: its
layers, collections (picking by name, pattern, path and kind) and overrides are kept and saved back as the reference
writes them, and each setup layer drives its render layer, so making `rs_beauty` current shows and renders what the
setup says. Scripts make and edit a render setup through the reference's Python model
(`maya.app.renderSetup.model.renderSetup` and the modules beside it): layers, collections, selectors and overrides,
each call one undo step, the visible layer changing at once. In this context the setup shows as its own nodes: each
setup layer, with its Make Current button, over its collections, each collection over the collections and overrides
under it and wired to what it picks, with a line that says what it picks by and how many, and each override with what
it sets to what. Relative overrides scale and shift a number or a colour from its value outside the layer
(`intensity × 0.5 + 0.05`), from files and from the model's `createRelativeOverride`, and are worked out again each
time the layer is made current, so they never apply twice. A layer's lights collection takes every light in, with a
collection under it for each light the layer puts out, dims or tints, and its AOV collection turns the renderer's AOVs
on or off for that layer alone, so a layer's render writes only the AOVs it wants; both come from files and from the
model's `lightsCollectionInstance` and `aovCollectionInstance`. While a setup layer is current it follows the scene: a
light hung, an object renamed into or out of a pattern, or an override, selector or collection changed by any command
takes effect at once, inside that command's undo step. The commands the reference's scripts call on a setup answer here (`renderSetup -query -renderLayers`,
`renderSetupFind`, `renderSetupSelect`, `renderSetupLegacyLayer`, `renderLayerMembers`). The Render Setup window (Windows >
Rendering Editors > Render Setup) shows the scene and each setup layer over its collections and overrides, with ticks
for the visible layer, renderable and on; beside it the selected item's selector or value, to change in place; its
menus and toolbar make, rename and delete layers, collections and overrides, each one undo step, and the Outliner's
Find in Render Layers selects and marks there the collections that pick an object. A batch render (`aztek -render`,
`hrender -batch`, Render Sequence, Compute's render node) renders once for each renderable layer, each into a folder
named after it, or the layers `-rl` names. The Render View renders the layer chosen in its toolbar without making it
current in the scene, and Every renderable layer renders them one after the other, keeping each image under its
layer's name. A USD stage's own lights light Harold's render without being imported:
sphere and spot, distant, rect, disk, cylinder and dome lights, keyed ones moving, each lighting only the prims its
light links take in, and they stand as rows under the stage in this context, each turned off and on with one click.
With prims of the stage selected, a light's row menu lights them or stops lighting them, or lights everything or
nothing, and the Tab menu does the same for the stage lights and prims selected (`usdPrim -lightLink`), one undo each.
The stage's variant sets stand there too, so a lighting rig held as variants (day or night, after hours or opening
night) is chosen with a click on its row and Harold renders the rig chosen.
A stage can hold the lighting of a whole sequence as layers: one the shots share and a layer per shot over it, each
with its own frames. The shots stand as rows under the stage; a click on a shot's square chooses it (the other shots'
layers muted, edits going to its layer), another goes back to the sequence alone, and the menu steps to the next shot,
sets the frame range to the shot's or makes a new shot's layer over the sequence (`usdShot`), each one step of undo.
The renderer's settings node shows Harold's live picture of the scene through the render camera under its name, refined pass by pass and started again at every change, so a light moved,
recoloured or linked is seen in the context at once; its menu pauses it for a heavy scene, and its buttons render in
full and open the settings. A stage's
own render settings, products and render vars are read as a renderer reads them: `usdRenderSettings -render` (or Render
on their row under the stage) renders through the stage's camera at its resolution and writes each product to its file
with the layers its vars name (beauty, albedo, normals, depth, the diffuse part). They are made and edited here too:
the Tab menu makes settings from the scene's own (its size, its render camera written into the stage, a product of its
AOVs), a double click on a settings or product row opens its values to edit in place, and its menu adds a product,
takes one out or makes the settings the stage's default, each one step of undo. A Compute render node renders by them
too (`usdRenderSettings` on the node), in a process of its own so a render that fails or runs out of memory cannot take
Aztek down, and so does `aztek -render -usdRenderSettings proxy,/Render/settings file.ma`.

![Two screens: a fruit bowl on a wooden table in the view, and in the Lighting context the key and fill lights wired into Harold's settings, which show Harold's picture of the bowl through shotCam](docs/mantis-lighting-live-preview-two-screens.png)
*`a_live_preview_through_the_shot_camera` (a unit scene): the settings node's live preview through `shotCam`, done in 3 s on two cores with no GPU.*

![The Lighting context: a sun, a sky dome lit by an HDRI through a file node, and Harold's settings, beside the courtyard in the view](docs/mantis-context-lighting.png)
*`a_courtyard_at_noon`: the sun, the sky dome with the HDRI that lights it, and the settings Harold renders with.*

![Harold's render of a gallery at night: a marble statue in a warm spot, a blue vase in a cool one, a bronze head, paintings on a brick wall under a wall wash, a bench, a rope barrier and a night guard whose torch lights the floor](docs/mantis-lighting-stage-lights-harold.png)
*`a_gallery_after_hours` at frame 60: every light is a USD stage's, and each spot lights its own sculpture alone by its light links.*

![Two screens: the gallery in the view with the bronze head selected and its attributes in the Attribute Editor, and in the Lighting context the stage's node listing its eight lights, the cleaners' light off, the vase spot's row showing it lights the vase and the head](docs/mantis-lighting-stage-lights.png)
*The stage's lights as rows in the Lighting context: kind, intensity and what each lights; a square turns one off. Here the head has just been lit by the vase's spot from its row menu (Light head), so the spot lights `only vase, head`, the row's whole text showing under the pointer.*

![Harold's render of the marble statue close up through the stage's own camera, the paintings behind it out of focus](docs/mantis-lighting-render-settings-preview.png)
*The gallery stage's render settings `statueShot`, rendered by them: the statue through the stage's `closeUp` camera with its depth of field, the preview product at its own 480 x 270.*

![Two screens: the gallery in the view with a render product's attributes in the Attribute Editor, and in the Lighting context the stage's node listing its lights, then its render settings and two products](docs/mantis-lighting-render-settings.png)
*A stage's render settings and products as rows under its lights; right click renders by them or selects the prim.*

![Two screens: the gallery in the view, and in the Lighting context the stage's node with new settings made from the scene, the default at 160 x 90 with two products, above statueShot and its own](docs/mantis-lighting-render-settings-edit.png)
*Settings made from the scene with Tab, set to 160 x 90 in place, made the default and given a second product of the scene's AOVs: the vars the stage already had are shared.*

![The settings window over the Lighting context: resolution, pixel aspect ratio, conform policy, camera, motion blur, depth of field and default for the settings made from the scene](docs/mantis-lighting-render-settings-edit-window.png)
*A double click on the settings' row: their values as USD names them, changed in place and undone in one step.*

![Two screens: the gallery in the view, and in the Lighting context the stage's node listing its lights with the opening night's fill and two track spots added, its evening variant set on openingNight as the last row, and Harold's live preview of the warm room under the settings node](docs/mantis-lighting-stage-variants.png)
*The stage's `evening` variant set as the last row: one click on its square chose `openingNight`, which adds a warm fill and two track spots, three more rows.*

![Harold's render of the gallery on opening night: the same statue, vase, head, paintings, rope and guard, now in a warm fill and two warm track spots](docs/mantis-lighting-opening-night-harold.png)
*`a_gallery_after_hours` with `openingNight` chosen, at frame 60, by `aztek -render`.*

![Three renders of a café terrace side by side: late afternoon in a low warm sun, dusk with the street lamp on and a cold sky, night with the lamp, the café's window and a candle on the table](docs/mantis-lighting-shots-harold.png)
*`a_terrace_in_three_shots` at frame 1030 by `aztek -render`, once per shot: sh010, sh020 and sh030, each a layer of light over the same sequence layer.*

![Two screens: the terrace at dusk in the view, and in the Lighting context the stage's node listing its lights, then the sequence and its three shots with sh020 chosen, and Harold's live preview under the settings node](docs/mantis-lighting-stage-shots.png)
*The stage's sequence and shots as its last rows: sh020 chosen, its frames and its overrides beside it, edits going to its layer.*

![Two screens: the last act at frame 60, the king walking to his throne under the follow spot, and the Lighting context with each light wired to the objects it alone lights](docs/mantis-lighting-links.png)
*`the_last_act` at frame 60: the follow spot is wired to the king's three parts, the moon to the backdrop and the painted moon, the candle to the jester and his table; the footlights and the house lights light too many to wire, and their lines say how many. Over the moon and the footlights stand their filters: the cloud drawn in orange over the painted moon, and the footlights' fade.*

![Two screens: a ball between two point lights, a sphere blocker selected in the view, and in the Lighting context the blocker and a shared decay standing over the lights they act on, with a blocker on no light below](docs/mantis-lighting-filters.png)
*Light filters: `tint`, a sphere blocker, over the right light; `sharedFade` over both lights, saying how it fades; `unused`, on no light, says so.*

![Four coloured spot lights on a plank floor, each with a black shadow cut by a blocker: a box, a sphere, a plane and a cylinder](docs/mantis-render-light-filters.png)
*`every_kind_of_blocker` in Harold: a box, a sphere, a plane and a cylinder blocker, each on a spot light of its own.*

![Three renders: an arched window thrown on a wall by a spot through a gobo, a grid gobo turned on a floor beside a spot tinted by a gobo in add mode, and a spot cut to a slanted shape by barn doors on cobbles](docs/mantis-render-gobos.png)
*Gobos and barn doors in Harold: `a_window_gobo_on_the_wall` (an image as the slide), `a_gobo_of_a_texture_turned` (a grid texture turned 30 degrees at half density, and a colour added) and `barn_doors_on_a_spot` (four flaps, the top one slanted).*

![Two screens: the last act at frame 60 with the dappled light's barn doors selected, and in the Lighting context the window gobo, the leaf gobo and the barn doors standing over their spot lights with a line on what each does](docs/mantis-lighting-gobo.png)
*`the_last_act` at frame 60 with `dappledDoors` selected: over `windowLight` its gobo, whose slide is the image `windowSlide`; over `dappledLight` the leaf gobo and the barn doors, whose line says which flaps are in.*

![The follow spot's Attribute Editor: in its Harold section the Light Filters list with a blocker, a decay, a gobo and barn doors, and the Add Filter menu open on New Blocker, New Decay, New Gobo, New Barn Doors and, in the scene, the card blocker; beside it the view through the shot camera with the spot's pool of light on the plank stage](docs/mantis-ae-light-filters.png)
*`four_filters_on_a_spot_one_shared`: a light's filters in its Attribute Editor, with what each does; Add Filter makes a new one on it or puts on one already in the scene, Select shows a filter's own tab and Remove takes it off this light.*

![Three pictures of a plank floor with three posts: the viewport with the filters left out, where a spot makes a round pool; the viewport now, where a sphere blocker casts a dark disc under a bulb, barn doors cut the spot's pool square and a tinted plane blocker throws a blue patch; and Harold's render, which shows the same three](docs/mantis-view-light-filters.png)
*`filters_in_the_lit_view` through `shotCam`: the viewport as it was, with the filters left out; the viewport now, with the bulb's sphere blocker, the spot's barn doors and fade and the sun's tinted awning; and Harold.*

![Three pictures of a brick wall over a plank floor: a moonlit arched window thrown on the wall, a warm pool crossed by a turned lattice round a checked trunk, and a pale pool round a crate; in the Realtime view, in Viewport 2.0 and in Harold's render, which agree](docs/mantis-view-gobos.png)
*`gobos_in_the_lit_view` through `shotCam`: gobos in the viewport's own lighting, an image slide and a procedural one; the Realtime view, Viewport 2.0, and Harold.*

![Two screens: the night market at frame 60, lanterns over a lane of stalls, and the Lighting context with the lantern glow, the stall lamps, the moon and the street lamps each wired to the collection it lights](docs/mantis-lighting-collections.png)
*`the_night_market` at frame 60: the lantern glow is wired to `lanterns` (`lantern*`), the stall lamps, a collection of lights, to `stallGoods` (every stall's goods but the closed stall's), the moon to `rooftops` (`*Roof*`) and the street lamps to `laneAndCart`.*

![The night market in Harold: stalls of bread, fruit and cloth under checked roofs, lanterns over the lane, a cart coming down it](examples/mantis/lighting/the_night_market.thumb.png)
*`the_night_market` rendered by Harold: each light lights what its collection gathers.*

![The night market rendered by Harold in three render layers: as it is at dusk, at midnight with the sky all but gone and the moon bluer, and the stalls alone](docs/mantis-render-layers.png)
*`the_night_market` in its three render layers: `defaultRenderLayer`; `midnight`, a global layer whose own values dim the sky and brighten the lantern glow and the moon; `stallsOnly`, the stalls with their lamps and nothing else.*

![Three renders of one scene written by one batch render, one per render layer, each in a folder named after it: masterLayer with the ball, the crate and the cone on a checked floor; ballAlone with the ball alone under a warmer, stronger key; crateAlone with the crate alone](docs/mantis-render-per-layer.png)
*`aztek -render` on `layers_rendered_one_by_one`: one image per renderable layer, each in its own folder. `ballAlone` turns the key up and warmer, `crateAlone` renders with more samples, and `markerOnly`, which is not renderable, is passed over.*

![The Render Sequence window with Render layers set to Every renderable layer, and its log naming the three images it wrote, one in each layer's folder](docs/mantis-render-sequence-layers.png)
*Render Sequence offers every renderable layer, the current layer, or one layer by name.*

![The Render View with its Layer field set to Every renderable layer, the crate scene rendered, and beside it three kept images named masterLayer, ballAlone and crateAlone](docs/mantis-render-view-layers.png)
*The Render View's Layer field: each renderable layer rendered in turn and kept under its name, while `crateAlone` stays the scene's current layer.*

![Aztek with the night market open at frame 60 in the stallsOnly render layer: the view draws the stalls and their lamps, and the lane, the walls, the lanterns and the cart are gone from it](docs/mantis-render-layers-view.png)
*The same scene in the view with `stallsOnly` current: only what the layer holds is drawn.*

![Two screens: a gold ring on a plinth alone in the view, and the Lighting context with four render layers, statueAlone current and wired to the plinth, the statue and the key light and to three overrides, each giving its value in the layer and outside it, and Make Current buttons beside the other layers](docs/mantis-lighting-layers.png)
*`three_layers_and_their_overrides` in `statueAlone`: the layer holds the plinth, the statue and the key light, and overrides the key's colour and intensity and Harold's samples (`320, outside 200`); `noFill` holds all and turns the fill off; `fence` holds 14 posts, too many to wire. Make Current beside a layer switches to it.*

![Two screens: the night market at frame 60, and the Lighting context with its render layers midnight and stallsOnly beside the collections, midnight wired to its overrides of the sky dome, the lantern glow and the moon](docs/mantis-lighting-layers-market.png)
*`the_night_market` with `midnight` selected: its overrides of the dome, the lantern glow and the moon stand between it and the lights they change.*

![Two screens: a ball and a box in the view, the beauty layer of a render setup current, and in the Lighting context the setup layers beauty and shadow over their collections and overrides, each collection wired to what it picks](docs/mantis-lighting-render-setup.png)
*`a_render_setup_of_two_layers` (a unit scene) in the Lighting context: `beauty`, current, lists `props` (the ball and box by name, with `propShapes` under it turning their shadows off) and `keys` (the key light by pattern and kind, set to 400 instead of 120); `shadow` holds the floor by path, sets the picture's width to 320, and has a collection turned off.*

![Three Harold renders of a still life of a vase, a bowl and two apples: outside the render setup, in its warm layer with the key light orange and the apples casting no shadow, and in its rimOnly layer lit by the cool rim light alone](docs/mantis-lighting-render-setup-script.png)
*`a_render_setup_made_by_a_script` (a unit scene) whose setup a Python script made with the reference's model, rendered by Harold outside the setup, in `warm` and in `rimOnly`.*

![Aztek with the Script Editor over the view: a Python script that takes the render setup's instance, switches to its warm layer and prints the layers, the visible one, the key light's orange colour and the apples casting no shadow](docs/mantis-lighting-render-setup-script-editor.png)
*The same scene in the interface: a script switches to `warm` through the model, and the Script Editor shows what the layer set.*

![Two screens: a café table with a cup, a carafe and two candles in the view, and in the Lighting context the setup layer lateNight over its collections, each relative override's line saying what it multiplies by and adds](docs/mantis-lighting-render-setup-relative.png)
*`a_render_setup_that_dims_and_tints` (a unit scene) in `lateNight`: the key at a third, the fill at a half plus 0.05, the candle flames redder by a colour multiply, the picture half as high, all relative overrides made by a script.*

![Two Harold renders of the café table: outside the render setup, and in lateNight, dimmer and warmer](docs/mantis-lighting-render-setup-relative-harold.png)
*The same scene rendered by Harold with `aztek -render -rl masterLayer,rs_lateNight`.*

![Two screens: a writing desk with a book and a mug through the shot camera, and in the Lighting context the setup layers lampOnly and moonOnly, each over a collection of props and a lights collection with a collection for each light it changes, moonOnly also over an AOV collection whose diffuse collection is wired to the AOV node](docs/mantis-lighting-render-setup-lights-aovs.png)
*`a_render_setup_with_light_and_aov_collections` (a unit scene) in the Lighting context: each layer's lights collection picks every light, and a collection under it for one light puts it out or tints it; `moonOnly`'s AOV collection turns the diffuse AOV off.*

![Six Harold renders of the desk: outside the setup, in lampOnly and in moonOnly, and below each its diffuse AOV, with none for moonOnly](docs/mantis-lighting-render-setup-lights-aovs-harold.png)
*The same scene with `aztek -render -rl masterLayer,lampOnly,moonOnly`: `lampOnly` is lit by the lamp alone, `moonOnly` by a bluer moon alone, and `moonOnly` writes the beauty and the specular AOV but no diffuse.*

![The Render Setup window with the desk scene: moonOnly visible, over its props, its lights collection with a collection for the lamp and one for the moon, and its AOV collection with the diffuse collection selected, whose property editor names the AOV node aiAOV_diffuse](docs/mantis-lighting-render-setup-window-lights-aovs.png)
*The same setup in the Render Setup window: the AOV collection's `diffuse` names its AOV node, which can be changed in place.*

![Two screens: a ball and a box in the view, the Script Editor answering renderSetup -query -renderLayers, renderSetupLegacyLayer, renderSetupFind and renderLayerMembers, and in the Lighting context the setup layer beauty and its collection props drawn selected by renderSetupSelect](docs/mantis-lighting-render-setup-commands.png)
*`a_render_setup_of_two_layers` asked about from MEL: the setup's layers, the render layer `beauty` drives, the collections that pick the ball's shape and the floor, which objects `beauty` holds, and `renderSetupSelect beauty props` selecting a layer and a collection in the Lighting context.*

![Two screens: a market stall at night under red-orange lanterns in the view, the Render Setup window over it counting five lanterns in festival's collection, and in the Lighting context the setup layer festival over its collections stall and lanterns, lanterns wired to the five lanterns and to its colour and intensity overrides](docs/mantis-lighting-render-setup-follow.png)
*`a_render_setup_layer_that_follows_the_scene` (a unit scene) in `festival`: `lanternE`, hung from MEL while the layer is current, is red-orange and doubled at once, the window counts it and the context wires it to `lanterns`; the bulb, outside the pattern, keeps its own blue-white.*

![The Render Setup window over Aztek: on the left the scene in bold as the visible one, the layer beauty over its collections props, propShapes, keys and extras and their overrides, and the layer shadow over the render settings collection, catcher and a collection turned off in grey; on the right the collection propShapes with its filter Shapes, its pattern and what it picks, and props marked in gold](docs/mantis-lighting-render-setup-window.png)
*The Render Setup window on `a_render_setup_of_two_layers` after the check's clicks (a collection `extras`, an override of `visibility` and a layer `layer1` made from the window): `propShapes` selected with its selector (shapes, among what `props` picks) beside the tree, and `props` marked by Find in Render Layers for the ball.*

![The last act in Harold: the king lit by the follow spot alone, the jester by the candle in dappled light cut square by barn doors, a window of moonlight thrown on the backdrop, the moon dimmed by a cloud's shadow, the seats under the house lights](examples/mantis/lighting/the_last_act.thumb.png)
*`the_last_act` rendered by Harold: each light lights only its own part of the stage; a cloud's shadow crosses the painted moon, a gobo throws an arched window on the backdrop, and the jester's corner is dappled as if through leaves, cut square by barn doors.*

### Compute

Everything a scene writes and what runs it, on this machine or on many: a render farm manager's work from inside the
scene. Outputs (`azRenderOut` a Harold render, `azCacheOut` an Alembic or USD cache, `azScriptOut` a MEL or Python
script, `azWaitOut` a wait-for of other outputs and of files, `azCopyOut` a copy or publish of what other outputs
wrote, `azUsdOut` a USD export of the scene with the exporter's options, `azPlayblastOut` a playblast through a camera as
frames or a movie) are wired into jobs (`azJob`) cut into tasks, and each
job's dispatcher (`azDispatcher`) says where the tasks run: processes here, machines over `ssh`, Open MPI, Slurm,
Deadline, AWS Batch, Azure Batch, Google Cloud Batch or Kubernetes. An output wired into another's `after` waits for
it. Nothing has to be saved before a run: each run keeps a copy of the scene as it was, with a `run.json` and a log
per task, and a render can name that copy in its images.

![The Compute context: three renders and two caches wired into one job, with its dispatcher](docs/mantis-context-compute.png)
*`five_outputs_one_job`: three renders through three cameras and two caches of two objects, wired into one job run on this machine; each has its Run button.*

![The mill overnight at frame 48: the windmill with its sails turning, the cart and the miller on the lane, and its two jobs in the Context View](docs/mantis-example-mill.png)
*`the_mill_overnight` at frame 48: a windmill on a hill whose sails turn while a cart of flour rolls down the lane; on the right, `tonight` caches, exports the set to USD, playblasts, writes notes and publishes here, and `finals` renders on four machines, waits for an approval and delivers.*

![Frame 49 of the mill's dailies, drawn by the playblast task of a real run of tonight](docs/mantis-compute-mill-dailies.png)
*Frame 49 of the dailies `tonight` published, drawn by its playblast task in a process of its own during a real run: the playblast draws without textures, and the grid stays with `showOrnaments` off.*

![A render and two caches wired into a wait-for, and two scripts wired after it](docs/mantis-compute-wait.png)
*A render and two caches wired into a wait-for, and two scripts that start once all three are done.*

![Two screens: the floor and the stage's post and ball in the view, and in the Compute context the stage wired into two render nodes, by shots's default render settings and by shots's draft, both wired into a job with its dispatcher](docs/mantis-compute-stage-render.png)
*`a_render_by_a_stages_settings_in_a_job` (a unit scene): two renders by a USD stage's own render settings, each Run in a process of its own, and a job that cuts them into tasks of two frames.*

![Two screens: a still life in the view, and in the Compute context the turntable render node with a Cancel button and the line "rendering in the background, 2 of 48 frames done" under it](docs/mantis-compute-render-in-the-background.png)
*`a_render_in_the_background` (a unit scene): Run on a render node renders in the background by a process of its own, so the window goes on answering; the button is Cancel while it goes, the line under the node counts the frames, and the Script Editor says how it ended. A render that finishes no frame for the node's `stallLimit` is ended.*

![The plan from above that the stage's topPlan product wrote: the post and the ball seen from over them, lit by the stage's sky](docs/mantis-compute-stage-render-plan.png)
*Frame 3 of the stage's `topPlan` product, rendered through its own orthographic camera at its own 128 x 128 by the render process, shown larger.*

![The Compute context: cameras and an object, three renders and a cache, two jobs and their dispatchers](docs/mantis-compute.png)
*Two jobs, each with its dispatcher in the row above it, beside the outputs wired into it.*

![A cache with no file named: the dialog starts in the project's cache folder and offers the node's name as an Alembic file](docs/mantis-file-save-cache.png)
*A cache with no file named yet: its folder button starts in the project's `cache` folder and offers the node's name.*

![Two screens: a wait-for's file is taken under any name, here one that is not there yet, and the button reads Open](docs/mantis-file-waited-for.png)
*A file a wait-for looks for is taken under any name, there yet or not.*

![Two screens: a_publish_of_a_cache_and_notes after Run With What It Copies and Run on dailies, which published v001 and v002](docs/mantis-compute-publish.png)
*`a_publish_of_a_cache_and_notes`: dailies publishes what the cache and the script wrote, into a new `vNNN` folder with a `manifest.json` each run.*

![Two screens: a publish as the last task of a job, after computeRun published the cache's three parts and the stamp](docs/mantis-compute-publish-job.png)
*`a_publish_as_the_last_task_of_a_job`: the publish is the job's last task and finds what the other tasks wrote in the run's folder.*

![Two screens: three USD exports of one scene, each with its own options, run from their buttons; underWorld selected, its options in the Attribute Editor](docs/mantis-compute-usd.png)
*`usd_exports_with_options`: three USD exports of one scene, each with the exporter's options on its node, run from their Run buttons; `underWorld` is selected and the Attribute Editor shows its options.*

![Two screens: three USD exports that fail; the error line of missing, which names an object that is not in the scene](docs/mantis-compute-usd-fail.png)
*`usd_exports_that_fail`: each Run gives an error line with the node's name, writes nothing and leaves the scene as it was.*

A playblast is drawn by Aztek started again as a window that is one view of the size asked for and nothing else
(`aztek --view-only`), from a copy of the scene as it is: a drawing that fails, hangs or runs out of memory ends that
process and is one error line here. With no display, as on a farm, it is drawn under `xvfb-run`.

![Two screens: a playblast through shotCam, the camera wired above it, after Run wrote its 24 frames; dailies selected, its options in the Attribute Editor](docs/mantis-compute-playblast.png)
*`a_playblast_through_a_camera`: Run on `dailies` wrote `movies/dailies.0001.png` to `.0024.png` at 640 by 360 through `shotCam`, shown above it as a render's camera is.*

![Frames 1, 7, 13 and 19 of the playblast: the ball bouncing across the ground, seen through shotCam](docs/mantis-compute-playblast-frames.png)
*Four of the frames it wrote, here in `aztek --batch` with no display, through `xvfb-run`.*

![Two screens: three playblasts that fail; notACamera selected](docs/mantis-compute-playblast-fail.png)
*`playblasts_that_fail`: a camera that is not there, an object that is not a camera, a view too wide; each Run is an error line with the node's name, and nothing is started or written.*

The `mpi` mode has been run live with Open MPI's own `mpirun` on one machine (15/12/2026): ranks share each stage
from its first task, a stage that waits runs in an `mpirun` after the one before, and with more ranks than hosts each
host is named with its share of slots.

![Two screens: open_mpi_on_this_machine after Run on mpiJob under a real mpirun; the Script Editor's result line names the run's folder](docs/mantis-compute-mpi.png)
*`open_mpi_on_this_machine` after Run on `mpiJob`: two ranks wrote the cache's four parts and the notes, then a second `mpirun` ran `stack`, which waits for the cache.*

![Two screens: more_ranks_than_hosts after Run on rankJob; the error line says the run failed and where its logs are](docs/mantis-compute-mpi-hosts.png)
*`more_ranks_than_hosts`: eight ranks on two hosts are written `render01:4,render02:4`; run here, where those hosts do not exist, the job fails with an error line and the scene is as it was.*

Slurm has been run live, on a cluster of one machine that `sudo tools/slurm/local-cluster.sh start` stands up. Run on a
job in `slurm` mode submits an array a stage from the run's folder and returns once the cluster has them; the Script
Editor and `run.json` name the jobs, and each task's log lands beside the run's copy of the scene. A stage that fails
cancels the ones after it, and a submission the cluster refuses is an error line with `sbatch`'s own words.

![Two screens: a_job_for_a_local_slurm after Run on job, which submitted the cache and the script to Slurm; job selected](docs/mantis-compute-slurm.png)
*`a_job_for_a_local_slurm`: Run on `job` submitted the cache's three tasks and the script after them as two Slurm array jobs; the cluster wrote the three parts, then the script's file.*

![Two screens: a Slurm job sent to a partition the cluster does not have; the error line at the bottom names it](docs/mantis-compute-slurm-refused.png)
*`a_slurm_partition_that_is_not_there`: the cluster refuses the submission and the error line says why; nothing is left queued.*

Kubernetes has been run live too, on a kind cluster of one node in Docker that `sudo tools/kind/local-cluster.sh
start` and `image` stand up. Run on a job in `kubernetes` mode makes an indexed Job a stage, named by the job and the
run so every run is Jobs of its own, waits for each to be complete before the next, and returns once the last is made.
The dispatcher's `mounts` (`<program>, <project>`) gives each task's container the program and the project. A stage
that fails, a container that cannot start (its Job is deleted) or a cluster that stops answering ends the run with an
error line that says which.

![Two screens: a_job_for_a_local_kubernetes after Run on job; the cluster ran the cache's three tasks, then the script](docs/mantis-compute-kubernetes.png)
*`a_job_for_a_local_kubernetes`: Run on `job` made the cache's Job, waited for it, then made the script's; the pods wrote the three parts, the script's file and a log each beside the run's copy of the scene.*

![Two screens: a Kubernetes job whose image the node cannot fetch; the error line says the container cannot start](docs/mantis-compute-kubernetes-refused.png)
*`kubernetes_turns_a_job_away`: Run on `onNoImage` names an image the node cannot fetch; the Job is deleted and the error line gives the reason.*

`outputRun`, `computePlan` and `computeRun` run and show it from a script. The local runner, `mpi`, `slurm` and
`kubernetes` are tested with real runs; Deadline, AWS Batch, Azure Batch and Google Cloud Batch write what their tools
document and have only been run against stand-ins, since none of them can be stood up here.

### Compositing

Images read, worked on and written, top down: Read (`azCompRead`, every channel of an EXR, so a render's AOVs come in
as layers), Merge (over, plus, multiply, screen and eight more), Grade, Transform, Blur, Keyer (a green or blue backing
taken away), Shuffle (an AOV into the picture) and Write (`azCompWrite`, EXR, PNG, JPEG or TIFF a frame). An image
goes down a wire from one node's `message` into the next one's input, so the network is plain nodes and connections
saved with the scene. Tab makes a node and wires it after the one selected; a wire dropped on a Merge asks whether
it is the background or the foreground. The Write's Run writes its frames (`compRun`), each at its own time so keyed
moves and grades take the frame's values; `compInfo` says what the image at any node holds. A missing file, an
unknown layer, a loop of wires or a frame too large for the memory free stops the run with a line that names the node
and says why, and Aztek goes on.

![Two screens: the boat for the bay in the view on its green stage at frame 24, and in the Compositing context its network from the two plates down to the postcard, the keyer selected](docs/mantis-context-compositing.png)
*A boat for the bay: the steamboat shot on green in the view, and its network on the second screen, the keyer's settings in the Attribute Editor.*

![Frames 1, 24 and 48 of the postcard: the toy steamboat keyed off the green, warmed and sailing across the lighthouse bay with its shadow on the water](docs/mantis-compositing-postcard.png)
*Frames 1, 24 and 48 the network writes.*

![Two screens: a network that cannot be written, after each Write's Run: under each Write the frame that failed, the node and why (a plate that is not there, two nodes wired round into each other, nothing wired in)](docs/mantis-compositing-fail.png)
*What cannot be made says which node and why, under the Write and in the Script Editor, and Aztek goes on.*


### Machine Learning

Models, what is asked of them, and learned deformers with the geometry they move. `azModel` stands for any model: a
name from the catalog, a repository on Hugging Face or a file on disk. No model comes with Aztek; the catalog's small
chat models are a click away (Download on the node), with progress in the Script Editor and under the node.
`azInfer` asks something of a model: text models of the llama and qwen2 families answer in the Script Editor, and
Stable Diffusion 1.x makes a picture (the sign over the forge in `the_smith_and_the_apprentice`). `mlDeformerTrain` learns what a
slow deformation does that a fast one does not, and puts the result on the fast mesh as an `azMLDeformer` saved in the
scene.

![The Machine Learning context: one model asked three questions](docs/mantis-context-ml.png)
*`one_model_three_questions`: a model not downloaded yet, with its Download button, and three questions wired to it, each with its Run button.*

![Two screens: two smiths strike two anvils in a forge yard, and the Machine Learning context with two models, their questions and the learned deformer on the apprentice's arm](docs/mantis-example-smith.png)
*`the_smith_and_the_apprentice` at the first blow: the master's arm swells and tightens through two clusters, the apprentice's is plain skin with a deformer that learned it from the master's; a chat model and a picture model wait to be downloaded, the picture one to paint the sign.*

A run never takes Aztek down. Every model run, every training and every download is done by a worker process, `aztek-ml-worker`:
Aztek stays free to work in, Cancel ends the worker, and whatever happens to a worker (an error, running out of
memory, ended from outside) is the node's status and a line in the Script Editor, with the scene as it was. A run
that needs more memory than is free is refused before it starts, with both numbers. The worker of the last run is kept
with its model loaded, so the next run starts at once, and is let go when its memory is wanted.

![A run going in the Machine Learning context: the node's button reads Cancel and Aztek has made a cube meanwhile](docs/mantis-ml-run-going.png)
*A run going: the node's button reads Cancel, and Aztek has made a cube meanwhile.*

![A worker ended from outside: the node says why, the Script Editor has the error, and Aztek and the scene are still there](docs/mantis-ml-run-worker-ended.png)
*The worker ended from outside: the node says why, the Script Editor has the error, and Aztek and the scene are still there.*

Downloads are done by a worker process as well. While one goes, its node's button reads Cancel; pressed, the worker
ends, what came stays on disk, and Download again carries on from there. A download whose worker fails or is ended
from outside is a failed download and nothing more.

![A download under way in a worker, its node's button reading Cancel](docs/mantis-ml-download-cancel.png)
*A download under way in a worker: 2 MB of 6 MB, Cancel on the node.*

![The same download after Cancel: Download again, the node says cancelled, and the Script Editor says it carries on when asked again](docs/mantis-ml-download-cancelled.png)
*After Cancel: Download is back, and asked again it carries on from what had come.*

![Run on a question: the answer as a comment line in the Script Editor, with the node's name](docs/mantis-text-answer.png)
*A text answer in the Script Editor, each line starting with the node's name.*

![Two questions on one model, run one after the other: the second run's line says the model was loaded already, and the model's node reads loaded](docs/mantis-ml-model-kept.png)
*Two questions on one model: the second run finds the model loaded already.*

![The model node's right-click menu while a worker holds it: Read and Unload](docs/mantis-ml-model-unload.png)
*Unload, in the model node's right-click menu, ends the worker that holds it and gives its memory back.*

![The picture model at work on a wall's texture at 384 by 384, after 512 by 512 was refused for want of memory: step 2 of 8, Cancel on the node, the refusal's numbers in the Script Editor](docs/mantis-ml-picture-run.png)
*A picture at 384 by 384 on its way, after 512 by 512 was refused for want of memory: the refusal's numbers are in the Script Editor.*

![The Tab menu of the Machine Learning context with Train Learned Deformer under the pointer, the fast mesh, the slow mesh and the root joint selected](docs/mantis-ml-train-menu.png)
*Train Learned Deformer in the Tab menu, with the fast mesh, the slow mesh and the root joint selected.*

![A training going: the new deformer says pass 211 of 600, its button reads Cancel, and Aztek has made a cube meanwhile](docs/mantis-ml-train-going.png)
*A learned deformer training in the background: pass 211 of 600, Cancel on the node.*

![A training left alone: the model has landed, the deformer says how far off it is, and the Script Editor has the line](docs/mantis-ml-train-trained.png)
*The training done: the model has landed in the deformer, which says how far off it is.*

![A training's worker ended from outside: the deformer says why, the Script Editor has the error, and Aztek and the scene are still there](docs/mantis-ml-train-worker-ended.png)
*A training's worker ended from outside: the deformer says why, and Aztek and the scene are still there.*

A picture a node writes goes where its file attribute says: a full path as written, a name under the project's
`images` folder. There is always a project (a default one when none is set), so nothing lands where Aztek was
started. The folder button beside a file a node writes asks for a file to save, in the folder it would go to.

![The wall of a_texture_from_words with the picture on it, read from the default project's images folder; the picture here is a stand-in drawn by the check, not a model's](docs/mantis-picture-on-the-wall.png)
*`a_texture_from_words`: the wall reads its texture from the project's `images` folder. The picture is a stand-in drawn by the check, not a model's.*

![The same wall rendered by Harold through wallCam with aztek -render, started in an empty folder with no project named: the texture is found under the default project and the image is written to its images folder](docs/mantis-picture-harold.png)
*The same wall rendered by Harold with `aztek -render` from an empty folder: the texture is found under the default project, and the image goes to its `images` folder.*

![Two screens: the folder button beside Output File of bricks in a_texture_from_words asks for a file to save, in the project's images folder, with bricks.png, which is not there yet, ready to accept](docs/mantis-file-save-picture.png)
*The folder button beside a picture's file asks for a file to save, in the project's `images` folder.*

### Real-Time

A graph of small nodes worked out every step while it plays: inputs (time, keys, the pointer), generators (waves,
beats, random numbers, copies of an object), numbers and logic. Each node gives one number wired into any attribute
of the scene. Play, at the top left of the view, starts it and Stop puts the scene back as it was. Build... writes a
folder with a launcher that plays the scene in a bare window.

![The Real-Time context: the graph of a small game, with Play and Build... at the top left](docs/mantis-context-realtime.png)
*`a_coin_game`: two keys steer the player, a distance, a compare and a latch take the coin, and a clock moves a ring of copies of the brick. The wire on the right runs back up: `shown` hides the coin above it.*

![Real-Time: Play and Build at the top left of the Context View](docs/mantis-real-time-buttons.png)
*Play and Build... stay at the top left of the view however the network is panned or zoomed.*

`catch_the_falling_fruit` is a whole game made of the graph alone. A and D move a crate under an orchard; an apple,
an orange and a pear fall from places picked at random, each one caught scores and makes the fruit faster, three on
the grass end the game (the hearts go, a chequered flag springs up) and R starts again. Grass, planks and bark are
photographs, the leaves and the score bar are ramps, the orange's peel is a noise and the flag a checker, lit by a sky
image of a citrus orchard (CC0, from Poly Haven). Build... writes it with its pictures beside it, so the build looks
the same anywhere.

![Two screens: catch_the_falling_fruit playing through gameCam on the left, four caught and the score bar up, with its graph of 74 nodes in the Context View on the right](docs/mantis-fruit-game.png)
*The game playing on the left, its graph on the right: steering, three fruits that fall, are caught or land, the counters, the lives and the flag.*

![The game as a build: a bare window through gameCam, the crate of planks on the grass, the hearts, the fruit falling between the trees](docs/mantis-fruit-game-build.png)
*The same game as a build, played by its launcher in a window of its own, with the textures it carried.*

`knock_down_the_wall` is the second game, a breakout in a castle courtyard. A and D move a cart; an iron ball rolls
off the side walls, the cart and a wall of 21 bricks, each brick it touches falls and scores, and the ball speeds up
with the score. Three misses lose it, every brick down wins it, R starts again. Cobbles, brick, planks and rust are
photographs, the towers a noise, a row of bricks a checker, the roofs and the score bar ramps, lit by a clear sky.

![Two screens: knock_down_the_wall playing through gameCam on the left, four bricks down, with its graph of 236 nodes in the Context View on the right](docs/mantis-wall-game.png)
*The breakout playing on the left, its graph on the right.*

![The breakout as a build: a bare window through gameCam, the courtyard, the wall of bricks, the cart and the ball](docs/mantis-wall-game-build.png)
*The breakout as a build, in a window of its own.*

`three_laps_round_the_lake` is the third game, a race round a lake. Three lights come on over the line and go out;
W drives, S brakes, A and D steer. The car keeps its speed on the asphalt, slows on the grass and all but stops in
the water. The rival keeps to the inside lane at a steady pace: three laps first wins (a chequered flag), the rival's
three first loses (a dark one). A board lights a lamp for each lap, a clock counts the seconds, the crowd jumps at
each lap and the camera follows the car. Asphalt, grass, planks and bark are photographs, the kerbs and the line
checkers, the hay a noise, the trees ramps, the cars and the crowd plain colours, under a clear sky.

![Two screens: three_laps_round_the_lake playing through the chase camera on the left, a lap done, with its graph in the Context View on the right](docs/mantis-race-game.png)
*The race playing on the left, its graph on the right: the lights, the pedals and the wheel, the heading turned into a direction by two standing sine waves, the laps, the rival, the crowd.*

![The race as a build: a bare window through the chase camera, the car on the asphalt between the kerbs, the lake and the grandstand](docs/mantis-race-game-build.png)
*The race as a build, in a window of its own, the two cars on the grid under the lights, the board and the crowd beside the line.*

`out_of_the_hedge_maze` is the fourth game, a maze in a garden. W, A, S and D walk a gardener between the hedges.
Three golden keys lie in dead ends; with all three the gate swings open and through it, by the fountain, the game is
won. A ghost drifts up and down the middle path: touched, the gardener is back at the start and a lantern goes out,
and with three gone it is lost. So it is when the sun is down: over two minutes the light sinks, the lanterns glow
brighter and the candle by the gate burns down. The hedges hold the gardener with nothing but the graph: the ends of
each cell's paths, picked by the cell it stands in, are the limits of its two running totals. Forest ground, grass,
brick, cobbles, planks and bark are photographs, the hedges a fractal, the urns and the flower beds a noise, the
gardener, the keys and the glowing ghost plain colours, under a clear sky.

![Two screens: out_of_the_hedge_maze playing through the camera over the gardener on the left, the three keys found and the gate open, with its graph of 245 nodes in the Context View on the right](docs/mantis-maze-game.png)
*The maze playing on the left, the three keys found, the gate open and the sun going down; its graph on the right: where the gardener stands, the four chains that pick its path's ends, the keys, the ghost, the day.*

![The maze as a build: a bare window through the camera over the gardener, among the hedges](docs/mantis-maze-game-build.png)
*The maze as a build, in a window of its own.*

## Aztek's own scene format

Beside the reference's `.ma` and `.mb`, Mantis saves and opens a scene format of its own, in two forms (since
16/12/2026): text, `.aza`, and binary, `.azb`. File > Save Scene As offers aztekAscii (*.aza) and aztekBinary
(*.azb), and Open Scene, Import, Create Reference, Export All and Export Selection take both, as do `file -save -type
"aztekBinary"`, `file -o`, `file -i` and `file -r`. The text holds what `.ma` holds, statement for statement, under a
header of Aztek's own, so the reference never takes it for one of its files. The binary holds that same text byte for
byte in a quarter to a sixth of the bytes: words written once, numbers held as numbers, the whole compressed. A
binary file cut off, damaged or asking for more memory than is free is refused with a message and the open scene
stays. Every unit scene and example reads back from both the same as from `.ma`. What `.ma` can carry only as one
long string is written out: a modelling node's edits are a list, one `polyEdit` statement per edit and one line per
setting, so a file shows how a mesh was made and a change to one setting is a change to one line. A statement that
cannot be read is left out with a warning naming the node and the line, and the node keeps the rest.
[docs/SCENE_FORMAT.md](docs/SCENE_FORMAT.md) says what is in each file.

![Save Scene As with aztekAscii (*.aza) chosen as the file type, over the lighthouse example](docs/mantis-scene-format-save-as.png)
*`a_lighthouse_on_the_rocks` saved as `.aza` from Save Scene As.*

![The lighthouse opened again from lighthouse.aza, the file named in the title bar](docs/mantis-scene-format-opened.png)
*The same scene opened from `lighthouse.aza`: every part, its fold of edits and its shading back.*

![Save Scene As with aztekBinary (*.azb) chosen as the file type and lighthouse_binary typed with no ending](docs/mantis-scene-format-azb-save-as.png)
*The lighthouse saved as `.azb`: 8 KB, where its `.aza` is 52 KB.*

![The lighthouse opened from lighthouse_binary.azb, the file named in the title bar](docs/mantis-scene-format-azb-opened.png)
*Opened from `lighthouse_binary.azb`, the same scene as from the text.*

![A well-house opened from a_modelling_node_as_a_list.aza, its walls' fold of five edits listed in the Geometry context on the second screen, the subdivide off](docs/mantis-scene-format-list-opened.png)
*`tests/unit_scenes/scene/a_modelling_node_as_a_list.aza` opened: the walls' five edits, read from five `polyEdit`
statements, listed in the Geometry context with the subdivide off.*

![The same scene with the point move's statement broken: the fold lists four edits and the command line shows the warning naming wallEdits and line 185](docs/mantis-scene-format-list-broken.png)
*A copy with the point move's statement broken by hand: it opens with four edits and a warning naming `wallEdits`
and the line.*

## Harold in the view

A view's Renderer menu has Harold beside Default and Legacy (since 16/12/2026). The view then shows the scene as Harold
renders it, through the view's own camera at the view's own size: a coarse picture at once, then pass after pass until
the samples are in. Tumble, pan, change the scene, the frame or the window, and it starts again from the coarse
picture. The manipulators, guides, gates and heads up display stay over the picture, and a click selects what it is
over. A picture too large for the memory free, a scene that cannot be translated or a render that fails is a line in
the Script Editor, and the view goes on. Since 17/12/2026 the selection is drawn over the picture as well: a selected
object's wire, Wireframe on Shaded, a mesh's points, edges and selected faces in component mode, and the grid round
the objects, each hidden behind what stands in front of it. Since 17/12/2026 a view that draws with OpenGL, on a
machine with no Vulkan, has Harold too, with the selection and guides over the picture as in a Vulkan view. Since
17/12/2026 the render is done by a process of its own for each view, fed a copy of the scene as it changes: a render
that fails, runs out of memory or is killed is one line in the Script Editor, the view goes on, and a new process
takes the next change.

![Harold in the view: the still life through its camera, the sky HDRI behind it, refined in the view](docs/mantis-harold-in-the-view.png)
*`a_still_life` with Harold chosen in the view's Renderer menu.*

![A fruit stall in the view: a wooden crate on cobbles, a checkered cloth, a blue vase and apples in a brass bowl, rendered by Harold in a process of its own](docs/mantis-harold-view-worker.png)
*The unit scene `harold_view_in_its_own_process`, its picture made by the view's own worker process. The check that took
it kills the worker from outside, and the picture comes back with the next change.*

![Two screens: the lighthouse on the rocks refining in Harold in the view, and the tower's folded edits in the Geometry context](docs/mantis-harold-view-worker-two-screens.png)
*`a_lighthouse_on_the_rocks` during the Geometry stability pass with every view in Harold: the picture is the worker's,
still refining, while the pass presses the tower's edits in the Context View.*

![The teapot selected with the Move tool: the manipulator drawn over Harold's picture](docs/mantis-harold-in-the-view-move.png)
*The Move tool's manipulator over the picture, on the teapot.*

![The red ball selected: its wire over Harold's picture, and the grid running on round the floor](docs/mantis-harold-selection-over-picture.png)
*The unit scene `selection_over_harold` with the ball selected: its wire over the render, the grid round the floor and
hidden behind the objects.*

![The green box's front and top faces selected in face mode, their tint over Harold's picture](docs/mantis-harold-faces-over-picture.png)
*The box's front and top faces selected in face mode: their tint and the box's edges over the render.*

![Harold in a view drawn with OpenGL: the still life, the teapot selected with the Move tool](docs/mantis-harold-opengl-in-the-view.png)
*`a_still_life` with Harold in a view that draws with OpenGL (`AZTEK_VIEWPORT=opengl`): the same picture, the
manipulator and the teapot's wire over it.*

![The red ball selected over Harold's picture in a view drawn with OpenGL](docs/mantis-harold-opengl-selection-over-picture.png)
*`selection_over_harold` in an OpenGL view: the ball's wire and the grid over the render, as with Vulkan.*

![The green box's faces selected in face mode over Harold's picture in a view drawn with OpenGL](docs/mantis-harold-opengl-faces-over-picture.png)
*The box's selected faces tinted over the render in an OpenGL view.*

## The Mantis workspace and theme

The Mantis workspace is the one a first start shows: the view, the Outliner on its left, and on the right the
Attribute Editor over the Context View. Mantis - Two Screens puts the Context View alone on a second screen, as in the
pictures above. The Mantis theme is the look a first start shows: charcoal panels with orange for what is picked.
General, the reference's other workspaces and Classic are one pick away.

![The Mantis workspace, with an object's history in the Context View's Geometry tab](docs/mantis-workspace.png)
*The Mantis workspace on one screen.*

![The Mantis theme on a first start](docs/mantis-theme.png)
*The Mantis theme.*

## Examples

File > Examples > Browse opens the Examples window: every example scene, each with its picture, its title and a line
or two on what it shows, and Open, Import and Reference beneath it. The ones this page shows come first; then a section
per context; then Aztek's other examples. Opening one of Mantis's shows its context in the Context View. A box at the
top finds an example by its words.

![The Examples window: the first six of the Mantis examples, each with a picture rendered by Harold from the scene](docs/mantis-examples-gallery.png)

*File > Examples > Browse.*

![The Examples window with breakout typed in its box: the one game that matches](docs/mantis-examples-gallery-find.png)

*Finding an example by its words.*

The Welcome screen lists the same examples by the same titles, and a double-click opens one of Mantis's into its
context.

![The Welcome screen's Examples list: Start here opened, then the Mantis contexts](docs/mantis-welcome-examples.png)

*The examples on the Welcome screen.*

Mantis has 20 examples: a village street (Scene), a market stall and a lighthouse on the rocks (Geometry), washing day in a gale (Simulation), the
apothecary's shop (Materials), a courtyard at noon, a still life, the last act, the night market, a gallery after hours and a terrace in three shots (Lighting), a robot that walks and a car that drives (Rig & Animation), the mill
overnight (Compute), a boat for the bay (Compositing), the smith and the apprentice (Machine Learning), and four games (Real-Time). They live in `examples/mantis/<context>/` and are written by `examples/tools/make_mantis_examples.mel`.
Beside each scene lie its picture (`name.thumb.png`, rendered by `examples/tools/make_example_thumbnails.sh`) and its
words (`name.txt`); the tests fail for an example that lacks either.

The small scenes each context was built and tested with, 181 of them, are unit scenes in `tests/unit_scenes/<context>/`,
written by `examples/tools/make_mantis_unit_scenes.mel`; the tests open every one on each run. Each is kept three
times over (since 16/12/2026): `X.ma`, `X.aza` and `X.azb` side by side, written by
`examples/tools/save_unit_scenes_in_every_form.py` at the end of that script, and the tests open all three and fail by
name on a scene whose forms do not agree or that lacks one.

    ./build/Aztek/AppRun --batch --script examples/tools/make_mantis_examples.mel
    ./build/Aztek/AppRun --batch --script examples/tools/make_mantis_unit_scenes.mel
    examples/tools/make_example_thumbnails.sh --missing

![A unit scene opened in Aztek: a cobbled ground, a brick tower, a ring and a red ball, with the Scene context's groups, camera and light as nodes](docs/mantis-unit-scene-textured.png)

*A unit scene, `tests/unit_scenes/scene/groups_and_a_constraint.ma`: its images are the examples', found from three
folders down.*

![The skinned arm unit scene opened from its .azb: the arm in the viewport, its IK handle selected, and its rig as nodes in the Context View on the second screen](docs/mantis-unit-scene-azb.png)
*`tests/unit_scenes/rig_and_animation/a_skinned_arm_with_ik.azb`, the binary form kept beside the `.ma`, opened into
Rig & Animation. Its `.ma` used to warn on opening (`polyCylinder1.out -> transformGeometry1.ig`); keeping the forms
found it.*

No example is grey. Every mesh has a standard surface: plain colours, procedural textures (checker, grid, noise,
fractal) and photographs, with a sky dome lit by an HDRI where it helps. The images are CC0 from Poly Haven, in
`examples/mantis/sourceimages/`, credited in [docs/MANTIS_ASSETS.md](docs/MANTIS_ASSETS.md). These are Harold's
renders of the scenes made for it, at 960 by 540, four samples a pixel:

![A courtyard in Harold: brick walls, cobbles, a well with a tiled roof, crates, barrels, a checked awning, under a cloudy sunset sky](docs/mantis-render-a-courtyard-at-noon.png)
*`a_courtyard_at_noon` (Lighting): brick, cobble, wood and rusty metal images, checker, grid and noise textures, plain colours, a sky dome lit by an HDRI and a sun.*

![A still life in Harold: a teapot, a vase, apples, coins and a tin on a checked cloth on a wooden table, the sky behind](docs/mantis-render-a-still-life.png)
*`a_still_life` (Lighting): the same sky at half strength and an area light as the key.*

![A village street in Harold: two houses, a cart with its load, lamps and trees on cobbles](docs/mantis-render-a-village-street.png)
*`a_village_street` (Scene): groups, copies and a cart that drives down the street carrying its load through a constraint.*

![A market stall in Harold: a wooden counter with crates of apples and lemons under a checked canopy](docs/mantis-render-a-market-stall.png)
*`a_market_stall` (Geometry): the counter is one mesh with its history, extruded, bevelled and twisted.*

![A lighthouse in Harold: a red and white tower with its gallery and lantern on an island with rocks and a brick cottage, a rowing boat on the sea](docs/mantis-render-a-lighthouse-on-the-rocks.png)
*`a_lighthouse_on_the_rocks` (Geometry): the tower's gallery, lantern room and cap are one modelling node that took
each edit as the next was made; the boat rows across a sea rolled by a wave.*

### Open production USD scenes

Four open scenes of the Academy Software Foundation's USD Assets Working Group (the Open Chess Set, the Standard Shader
Ball, the Teapot and the USD Mini Car Kit, CC BY 4.0 and CC0) are opened as stages, drawn, switched between variants,
imported into nodes, written by the Compute context's USD export and imported again on each check. They are fetched by
`python3 tools/mantis_usd_scenes.py` into a folder git ignores; credits in
[docs/MANTIS_USD_SCENES.md](docs/MANTIS_USD_SCENES.md), timing, memory and what they found in
[docs/MANTIS.md](docs/MANTIS.md). The chess set's 723,568 faces import in a third of a second and export in a fifth.
Many small meshes cost each the same: Pixar's Kitchen Set, used in the tests only and never pictured, imports its
1,788 props in 1.6 s and exports them in half a second, where both took about 8 s before.

![120 small props named alike, imported from a USD stage, each shaded by one of twelve materials or by its display colour](docs/mantis-usd-props-named-alike.png)
*The unit scene `props_named_alike_shade_and_round_trip.usda`: 120 props, each `Prop_<i>|Geom|Prop`, imported in
0.04 s with each in its material's group, every one single-sided as the file has them.*

A single-sided mesh (Double Sided off, which every USD mesh is unless its file says otherwise) is drawn from the side
its faces are turned to and left out from behind, in the Vulkan and OpenGL views alike, and the panel's Backface
Culling does the same to every mesh. A mirrored mesh (an odd number of negative scales, so its faces wind the other
way on screen) is culled the right way round too. Until 15/12/2026 the Vulkan view had single-sided meshes the wrong
way round, so an imported production stage drew nothing from the front, and a mirrored mesh was drawn from both
sides in either view.

![A unit scene of single-sided and double-sided planes and open boxes, seen from in front and from behind](docs/mantis-viewport-single-sided.png)
*The unit scene `tests/unit_scenes/viewport/single_and_double_sided.ma`. Red: a single-sided plane; green: the same
double-sided; orange, above: the red plane mirrored; blue and yellow: boxes open toward +Z, single-sided and
double-sided. Left, seen from in front; right, from behind, where the mirrored plane is left out as the red one is.
Back faces are lit black here.*

![A unit scene of mirrored single-sided planes, seen from in front and from behind](docs/mantis-viewport-mirrored.png)
*The unit scene `tests/unit_scenes/viewport/mirrored_shapes_culled.ma`, every plane single-sided and made facing +Z.
Red: mirrored by its parent's scale; orange, above: mirrored by its parent and again by itself; green: scaled -1 in X
and Y, a half turn; blue: mirrored in Z, so it faces -Z; checker: mirrored in X, with a procedural texture.*

The chess set's materials are MaterialX documents referenced as layers. Aztek reads them as the reference's USD
plug-in does: the viewport and Harold draw each piece with its images, and an import makes `standardSurface`
networks with file textures and normal maps. A material document that is missing or broken is named in a warning
line, and the rest of the stage still opens.

![The Open Chess Set rendered by Harold, black and white pieces on a marble board, textured from their MaterialX documents](docs/mantis-usd-chess-harold.png)
*The Open Chess Set (CC BY 4.0, the Academy Software Foundation; artwork by Moeen Sayed and Mujtaba Sayed) as one
proxy, rendered by Harold with its MaterialX textures.*

![The Open Chess Set as a proxy in the viewport, every piece and the board textured](docs/mantis-usd-chess.png)
*The same proxy in the viewport.*

![Four proxies of the USD Mini Car Kit side by side, the variant set to tractor, ambulance, formula and van, textured from the kit's images](docs/mantis-usd-vehicles.png)
*The USD Mini Car Kit by Robin-Yann Storm after Kenney (CC0): four stages, each with its own vehicle variant.*

A stage has the box of what it draws, so `exactWorldBoundingBox`, `boundingBoxMin` and `boundingBoxMax`, F (Frame
Selected), A (Frame All) and View Fit take it in, at the stage's time and under its prim path and purposes. Each
scene's stage box is the box of the same file imported into nodes, once the import's change of units is allowed for.

![The Open Chess Set as a USD stage, framed by F from a camera thrown far off, textured from its MaterialX documents, its box drawn round it](docs/mantis-usd-frame-selected.png)
*The Open Chess Set as a stage, selected and framed with F from a camera thrown far off; the box round it is the
stage's.*

## Checking it

- `crates/aztek_host/tests/mantis_examples.rs` opens every example and checks it shows something in its context.
- `crates/aztek_host/tests/scene_format.rs` saves every unit scene and example as `.ma` and as `.aza`, reads both back
  and checks they give the same scene; `tools/ui_checks/scene_format.py` does it through the File menu's dialogs.
- `tools/ui_checks/` drives the interface under Xvfb with xdotool and takes the pictures above;
  `context_pictures.py` takes the pictures of the contexts, and `context_stability.py` opens every example of a context
  and presses everything that can be pressed.
- `tools/compat/run.py` runs open source scripts made for the reference and fails when one that passed stops passing.
- `crates/aztek_usd/tests/production_scenes.rs` and `tools/mantis_usd_check.py` read, draw, import, export and import
  again the open production USD scenes, and skip those not fetched.
- `crates/aztek_scene/tests/harold_view.rs` renders through a view's camera and tries each way Harold in the view can
  fail; `tools/ui_checks/harold_in_view.py` opens the still life with Harold in the view, selects, clicks and resizes;
  `tools/ui_checks/harold_selection_over_picture.py` (run by `crates/aztek_host/tests/harold_view_over_picture.rs`)
  looks for the selection, the selected faces and the grid over the picture, with Vulkan and (`--opengl`) with OpenGL.
- `crates/aztek_host/tests/view_worker.rs` tries the view's render process with stand-ins that end, stall, fail or
  hand over a broken picture, and with the real program; `tools/ui_checks/harold_view_worker.py` kills it under Xvfb
  and checks the picture comes back and no process is left behind.
- `crates/aztek_host/tests/viewport_culling.rs` draws the unit scenes of single-sided and mirrored meshes in the real
  program, with Vulkan and with OpenGL, and checks which faces each view leaves out.

## What comes next

From [docs/MANTIS_PLAN.md](docs/MANTIS_PLAN.md), in order: compositing networks in Aztek's own scene format once
there are any; the rest of a USD lighting context; the Lighting context's preview in a process of its own; the rest
of the Compositing context (a Write's Run in a worker process, Harold's AOVs straight from a render node, the picture
at any node, the operations on the graphics card); a small compiled language for writing nodes, whose study and design are in
[docs/NODE_LANGUAGE.md](docs/NODE_LANGUAGE.md) waiting to be read before it is built; models on the GPU and more kinds of them; sound, video, physics and a scripting node in Real-Time; mesh
colliders and joint limits in the ragdoll pass; and a design for an assistant inside Aztek that works through
commands.

## Licence

[MIT-0](LICENSE): use, copy, change, sell, re-host and redistribute it however you like, with no attribution required.
One table of binary file type ids in it comes from an MIT project; its notice is in [THIRD_PARTY.md](THIRD_PARTY.md).
Copies on any other host are welcome. It comes with no warranty of any kind.
