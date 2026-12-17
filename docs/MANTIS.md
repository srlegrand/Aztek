# Mantis

The `mantis` branch is where Aztek goes past the reference. `main` stays what it is: the reference's commands, API and
files, matched. Mantis adds to that and takes nothing away. Three rules hold for everything here:

1. A script, plug-in or scene that works on `main` works the same on `mantis`. `tools/compat/run.py` checks this with
   open source scripts people use with the reference.
2. Everything the reference does is still done the reference's way: the menus, shelves, editors, hotkeys and the General
   workspace are unchanged. The look a first start shows is the Mantis theme; Classic is one pick away. What Mantis adds is extra, and nobody has to open it.
3. What Mantis adds stores nothing of its own where a scene's own nodes can say it. A scene built in the Context View
   and one built from the menus are the same scene.

![The Mantis workspace, with an object's history in the Context View's Geometry tab](mantis-workspace.png)

## The MEL engine

The MEL procedures that come with Aztek (`scripts/`) are built into the program and parsed once per session, at start
on a background thread; `source` and a call by name run the parsed program. No package installs the files. A script of
the same name on `MAYA_SCRIPT_PATH` or `AZTEK_SCRIPT_PATH` wins over the built-in one, so a studio's own copy replaces it.

## The Context View

Windows > Context View, a panel's Panels menu, or the `ContextView` runtime command. It shows the scene one context at
a time, each as a network that flows top down:

| Context | Key | What its network is |
| --- | --- | --- |
| Scene | `scene` | Objects. A wire means one drives another (a constraint, a connection). Double click a group to go in. |
| Geometry | `geometry` | The inside of one object: what makes its geometry, its history, top down, ending in its shape. Scene is the level above it. Called Object until 13/12/2026. |
| Simulation | `simulation` | The dynamics: solver, cloth, particles, rigid bodies, fields, and what they act on. |
| Rig & Animation | `rig` | Skeletons (one node each), skin and other deformers, constraints, IK, Humanoid IK, and each animated node's curves as one node. |
| Materials | `materials` | Shading networks: placements, textures and utilities into materials, materials into shading groups, and under each group the objects it is on. |
| Lighting | `lighting` | Lights, USD stages and the renderer's settings, and what each light lights. |
| Compute | `compute` | What the scene writes and what runs it: renders and geometry caches with the objects and cameras that feed them, the jobs they are cut into, and the dispatchers that run the jobs. |
| Compositing | `compositing` | Images read from files, worked on (merged, graded, moved, blurred, keyed, shuffled) and written, top down from the reads to the writes. |
| Machine Learning | `ml` | Models, what is asked of them, and learned deformers with the geometry they move. |
| Real-Time | `realtime` | The graph that runs every step while it plays, and what in the scene it drives. |

A node that can do something on its own has a button to its right (Download, Read, Run); a right click on the node
lists everything it offers (a job's Show Plan). The button is part of the room its node takes: the next node in the
row starts past it, the view frames it with the network, and it is drawn over the nodes, so a node moved beside
another does not hide its neighbour's button. Zoomed far out it is a pill with no word, still there to click. The
host places it (`button` on each node of `contextNetwork`: x, y, width and height from the node's corner).
`tools/ui_checks/context_buttons.py build/Aztek/AppRun` checks this under Xvfb.

The line under a node (a model's source, a run's state, why a download failed) may reach past its node on both
sides, but only half way to the next node in its row: two long lines side by side are each cut short with an
ellipsis and never run into each other.

![Three downloads that failed with no network: each node's line is cut short before the next one's](mantis-ml-node-lines.png)

`tools/ui_checks/context_stability.py build/Aztek/AppRun machine_learning ml` is a stability pass over one context:
it opens every example scene of the folder under Xvfb and presses what can be pressed with the pointer and the keys
(each node's button twice, a right click on each node and every entry of its menu, Tab and its first entry, a wire
dragged from under a node to nothing and onto the next node, a box over everything and Delete, undo), with downloads
pointed at an address nothing answers on. It finds a node by its two port dots with the node's body between them, so
the nodes of a context with no buttons (Lighting, Rig & Animation) are right clicked and dragged from too (since
15/12/2026; before that it found nodes by their buttons). It passes when Aztek is still there at the end, and prints the error
lines the Script Editor got, by scene, to be read by a person.

`tools/ui_checks/context_pictures.py build/Aztek/AppRun docs` takes the README's picture of each context on a
3840 by 1080 Xvfb screen (the application on the left half, the Context View filling the right, in Mantis - Two
Screens): one example scene each, framed with A and a node selected, and `washing_day_in_a_gale` at frame 60 as well. It fails when a context shows no node, the same
scene opened twice shows different nodes, or the Script Editor gets an error; an unknown context is refused.

A context can also keep buttons of its own at the top left of the view, over the network: they stay where they are
when the network is panned or zoomed, and a network is framed under them. They have the yellow and the round ends of
a node's button at the size of any other button. Real-Time has two, Play (Stop while it plays) and Build...; the Tab
and right-click menu keeps the same entries. The host names them (`bar` of `contextNetwork`: label and MEL for each),
and they take no keys, so Tab, F and the rest stay the network's.
`tools/ui_checks/context_play_buttons.py build/Aztek/AppRun` checks this under Xvfb.

![Real-Time: Play and Build at the top left of the Context View](mantis-real-time-buttons.png)

A wire that runs back up, from a node to one above it (in Real-Time, `shown` in `a_coin_game` hides the coin
whose distance it reads), leaves its node downwards, goes up beside the nodes between and comes in from above; drawn
straight it hid behind them (until 15/12/2026).

A wire is drawn through a unit conversion (a number driving a rotation): from what feeds the conversion to what it
feeds. Another scene, opened or new, is framed as a new network even in the same context (`scene` of
`contextNetwork` says which scene a network was read off), and where the last scene's nodes were dragged to is
forgotten.

The networks are read off the scene's dependency graph and hierarchy by `crates/aztek_host/src/context_graph.rs`
(queries `contextNetwork`, `contextConnect` and `contextOffer`); the panel is `app/src/contextview.cpp`. A node that belongs to another
context stands at the edge of a network, dashed: double click it to go to its own context.

| Do | How |
| --- | --- |
| Add a node | Tab or right click: a menu of what the context makes; type to narrow it, Enter takes the first. In Geometry and Simulation, drag from a node's dot to nothing: the menu is of what can go there (see Ports, and Dragging in Simulation) |
| Go into a node / up | Double click, Enter or I / U, the arrow, or the path above the network |
| Select | Click, Shift click (the node joins the selection or leaves it), drag a box (Shift adds). The scene's selection follows, so the Attribute Editor shows the node and the Outliner its row |
| Hide or show an object | The blue flag on a node's right (its `visibility`) |
| Bypass a node | The yellow flag on a node's left (its `nodeState`: has no effect) |
| Connect | Drag from the dot under a node to another node, or from the dot above a node up to the one that should feed it; where it can mean several things, a menu asks |
| Move nodes, pan, zoom | Drag; middle drag or Alt drag; wheel. F frames what is selected (everything when nothing here is), A frames everything, L lays the network out again |
| Delete | Delete |

### Selection

The view has no selection of its own: it shows the scene's. Whatever selects (the Outliner, the view, a script, the
Context View itself) lights the same nodes here, with a white outline, and a click here selects in the scene, so the
Outliner's row and the Attribute Editor follow. The host works it out on the nodes, not their names, so two objects
of one name under different groups are told apart (`selected` and `holds` on each node of `contextNetwork`).

| Selected in the scene | Lit in the Context View |
| --- | --- |
| A node the network shows | That node |
| A shape, or components of it | Its object, where the object stands for the shape (every network but the object's own) |
| An object, in its own Geometry network | The shape the network ends in |
| A joint or an effector of a chain | The skeleton's node, in Rig & Animation and at the edge of a skinned object's Geometry network |
| An animation curve | The animation node of what it drives |
| Something inside a group | A pale ring around the group, at every level above it, as the Outliner tints the rows above a selected one |

![A box selected in the Outliner: the group around it carries the ring in the Context View](mantis-selection.png)

A click on a skeleton's node selects all its joints; on an animation node, its curves. A node of the dependency
graph that is not an object (a `polyCube1`, a skinCluster) has a row in the Outliner only with its Display > DAG
Objects Only off, as in the reference.

### Ports

A node has a dot above it, where its input comes in, and a dot under it, where its output leaves. The dot under the
pointer lights. A wire can be pulled from either; it always ends up running from a lower dot to an upper one.

In Geometry a wire is the mesh itself, and a drag does one of two things (since 14/12/2026):

| Drag | What it does |
| --- | --- |
| From the dot under a node to nothing | A menu of the edits that can follow that node. The one picked lands straight after it, in the middle of the history when that is where the node is, and where the wire was let go |
| From the dot above a node to nothing | The same, for the edit that comes before that node |
| From the last node's lower dot, or the shape's upper one | The end of the history: everything the Tab menu has (edits and deformers), run as the plain command |
| From one node onto another | Feed: the node dropped on takes its mesh from the node dragged from (`connectAttr -f`). Not offered where it would make a loop or is already so |

![An edit dragged out of polyCube1's port: Bevel lands between the cube and the smooth](mantis-ports.png)

An edit's command puts its node at the end of the history and works out its components on the mesh it finds there. So
for a place in the middle the view makes that place the end while the command runs, then puts the wires back: the
lines in the Script Editor are `connectAttr -f` either side of the usual command, and a script can run them as they are.

An edit made on a whole object keeps the list of the components the object had then (`f[0:5]`). When the mesh above
such an edit is about to change, by an edit put in before it or another feed, the view first turns that list into
`f[*]`, every face the mesh has whatever their number, so a smooth after a new bevel still smooths all of it. An edit
made on some components keeps them. `setAttr -type "componentList"` sets such a list from a script, `.ma` keeps
`f[*]` (`.mb` is not checked yet), and an id the mesh no longer has is left out (it used to stop the program: fewer subdivisions on a cube
under a Quadrangulate did it).

Feeding a node from somewhere else can cut nodes out of the history. They stay in the network as loose ends, greyed,
with a dashed outline and "leads nowhere yet" under them, so they can be wired back or deleted. A loose end lasts for
the session: a scene file holds the history that reaches a shape, and saving says which edits it left out.

Limits: Geometry and Simulation offer nodes from a port; the other contexts do not yet. A node the Tab menu makes
from the whole object still records the components of that moment, as on `main`; it becomes `f[*]` only when
something is about to change above it. An edit moved to another feed by hand works on the ids it was made with.
Edits and meshes have these ports; a deformer's own inputs (a lattice, a handle) are wired by its command.

Everything it does runs the command a menu or script would, so the Script Editor's history reads the same.
`contextView -context rig` shows a context from a script; `contextView -nodes -context geometry -root pCube1` lists a
network's nodes and `-wires` its wires.

### Dragging in Simulation

In Simulation a wire is not a mesh: it says one node acts on another. A drag does one of two things (since
14/12/2026), each by the command the Dynamics menus run, so the Script Editor reads the same.

From a dot to nothing, a menu of what can be added to that node and what in the scene it can be wired to. The dot
above and the dot under a node give the same menu.

| Dragged from | The menu |
| --- | --- |
| Cloth, particles or a rigid body (the body's node or its object) | New Field: one of each kind, made acting on it (`gravity`, `air`, `drag`, `newton`, `radial`, `turbulence`, `uniform`, `vortex`, `volumeAxis`). Fields in the Scene: those that do not act on it yet. Colliders: each mesh it can be made to hit (`connectDynamic -c`) |
| Particles, as well | Emitters: a new one (a point, whatever is selected) and those that do not feed them yet. Emit from a Surface: each mesh (`emitter -type surface -particles`) |
| A rigid body, as well | Constraints: Nail where it is (`dynamicConstraint -type nail`) |
| A field | Bodies: each one it does not act on yet (`connectDynamic -f`) |
| An emitter | Particles: new ones fed by it, and those it does not feed yet (`connectDynamic -em`) |
| A solver | Particles: new ones in it (`nParticle -solver`) |
| A mesh the dynamics do nothing with yet | Make it: Cloth, Collider, Active or Passive Rigid Body. Particles: emitted from its surface |

The meshes listed are the scene's, the ones the network does not show included, 40 at most; the Search box narrows
them. A collider is left out when it is already in the body's solver, where everything meets.

From one node onto another, what the two can be to each other, then the rig's constraints as before. A field, an
emitter, a collider and a solver mean the same whichever end the drag starts from; a constraint holds the node
dragged from to the node dropped on.

| Between | Offer | Runs |
| --- | --- | --- |
| A field and cloth, particles or a rigid body | `wind acts on flag`; once wired, `Stop wind acting on flag` | `connectDynamic -f`, with `-d` to stop |
| A field and a mesh the dynamics do nothing with yet | `Make flag cloth, wind acting on it`, or a rigid body | `createCloth` or `rigidBody -active`, then `connectDynamic -f` |
| An emitter and particles | `spout emits into drops`; once wired, `Stop spout emitting into drops` | `connectDynamic -em`, with `-d` to stop |
| A mesh and particles | `Emit drops from the surface of ball` | `emitter -type surface -particles` |
| A mesh (plain, or a collider of another solver) and a body | `drops collides with floor` | `connectDynamic -c` |
| A plain mesh and a solver | `Make crate cloth in moon`, a collider, an active or a passive rigid body | `createCloth`, `collider` or `rigidBody` with `-solver` |
| Two rigid bodies | `Pin weight to anchor`, Hinge, Spring | `dynamicConstraint -type pin`, `hinge` or `spring` |

![Particles dragged out to nothing on the second screen: fields, emitters, and the meshes to hit or emit from](mantis-simulation-drag.png)

Three things show in the network that are not connections in the scene, so that the nodes can be seen and dragged:

- A dynamic constraint is wired from each object it names (`members`, `targets`).
- A passive rigid body is wired from the object it reads, as a mesh is to its collider.
- A mesh the dynamics do nothing with has no place in the network. While it is selected in the scene it stands at
  the edge, dashed, and can be dragged from or dropped on; once wired it stays.

The groups of the Tab menu and of these menus are named in the menu (the themes drew them as bare lines).

Limits: a body is not moved from one solver to another by a drag. The pin, hinge and spring are the ones
`dynamicConstraint` makes between whole bodies; constraints on chosen points of cloth still start from a selection
of components and the Constraints menu. Curves are not offered as emitters.

The scenes to try it on are unit scenes in `tests/unit_scenes/simulation/`: `a_wind_to_wire_to_a_flag`,
`particles_an_emitter_and_a_floor_to_wire`, `two_rigid_bodies_to_pin` and `meshes_to_drop_on_two_solvers`, with
`a_flag_in_the_wind`, `particles_wired_by_dragging` and `a_spring_and_a_pin` as the same scenes after the drags.
The Simulation example, `washing_day_in_a_gale` (File > Examples > Browse), is where all of it acts at once.

Particles render in Harold (since 16/12/2026): each a disk or a sphere of its radius, as the shape's Render Points As
says, in the material of the shading group it is put in (`sets -e -forceElement`, which particles now take, and
which a file keeps). Particles made with positions (`nParticle -p`) keep them through a save, written as the
reference's files hold them (`pos0`), and several such shapes in one solver each keep theirs.
`tests/unit_scenes/simulation/particles_rendered_as_disks_and_spheres.ma` holds a row of each look.
`crates/aztek_host/tests/context_simulation.rs` runs every offer and every entry.

## The Mantis workspace

The first workspace in the Workspace box, and the one a first start shows: the view, the Outliner on its left, and on
the right the Attribute Editor (tabbed with the Channel Box) over the Context View. General and the reference's other
workspaces are as they were; a user who had one keeps it.

### Two screens

Mantis - Two Screens, the second workspace in the box, is for a desk with two monitors: the view on one, with the
Outliner on its left and the Attribute Editor on its right, and the Context View alone on the other, filling it. With
one screen the Context View floats over the right half.

![Two screens: the view and the Attribute Editor on one, an object's Geometry network on the other](mantis-two-screens.png)

## The Mantis theme

Mantis, in the Themes box, is the theme a first start shows. It is Shaq a step lighter all through (charcoal panels,
dark grey fields, the same type and corners) with orange for what is picked, and dark text on the orange. A tool
that is on gets an orange frame and a thin wash, so its icon still reads. Classic, the reference's look, and every
other theme are in the box as before, and a theme picked there is kept.

Settings from a build without Mantis hold Classic whether it was picked or not, since every start saved the theme in
use. The first start of a build with Mantis moves a saved Classic to Mantis, once; any other saved theme is left
alone, and Classic picked after that stays. `tools/ui_checks/mantis_theme.py build/Aztek/AppRun` checks this under Xvfb.

![The Mantis theme on a first start](mantis-theme.png)

## Examples

Mantis holds a few larger scenes for every context, in which many things happen, in `examples/mantis/<context>/`.
Opening one shows its context in the Context View. The small scenes the contexts were built and tested with, each
showing one thing, are unit scenes (since 15/12/2026): they are in `tests/unit_scenes/<context>/`, not in the menu,
and the tests open every one of them on each run. Every scene a context is built or tested with lands in one or the
other. Two scripts write them, sharing their procedures in `examples/tools/mantis_scene_procs.mel`:

    ./build/Aztek/AppRun --batch --script examples/tools/make_mantis_examples.mel
    ./build/Aztek/AppRun --batch --script examples/tools/make_mantis_unit_scenes.mel

`crates/aztek_host/tests/mantis_examples.rs` opens each example and each unit scene, checks that it opens without a
warning, shows something in the context its folder is named for, has no node on another, and plays the Real-Time
ones, and reports every failing scene by name. A folder is named for a context by its label (`Rig & Animation` is
`rig_and_animation`), so a new folder or scene needs no change to the test; every context has at least one example.
Every context has a larger scene of its own now: Simulation and Compute since 15/12/2026, Machine Learning since
16/12/2026 (`the_smith_and_the_apprentice`). Their small ones (`cloth_on_a_ball`, `rigid_bodies_on_cloth`,
`a_night_of_renders`, `five_outputs_one_job`, `a_texture_from_words`, `two_deformers_fine_and_rough`) went back to
the unit scenes.

Every unit scene is kept in all three scene forms (since 16/12/2026): beside `X.ma` lie `X.aza` and `X.azb`, the
`.ma` opened and saved in each form by `examples/tools/save_unit_scenes_in_every_form.py`, which the unit scenes'
script runs at its end (alone: `./build/Aztek/AppRun --batch --script examples/tools/save_unit_scenes_in_every_form.py`
from the repository root; it saves only scenes newer than their forms, all of them with `AZTEK_ALL_FORMS=1`, and
names any scene that will not save). `crates/aztek_host/tests/scene_format.rs` opens the three files of every unit
scene, fails on a warning in opening any of them, saves each as `.ma` and fails by name where they differ, where a
`.ma` lacks a form, or where a form's `.ma` is gone. The other checks (`mantis_examples.rs`, `context_stability.py`)
take a kept `.aza` or `.azb` as its `.ma`. The tests now see what the file reader warns of, as the application's
Script Editor does (`aztek_host::install_logger`); before, a warning on opening went by them unseen.

### The gallery

File > Examples has one entry, Browse (since 16/12/2026). It opens the Examples window: every example scene in
`examples/`, Mantis's and the rest, as a card with its picture, its title and a line or two on what it shows, and three
buttons. Open opens it in place of the scene (asking to save a changed scene first) and, for one of Mantis's, turns
the Context View to its context, as the menu did. Import brings its nodes into the scene. Reference references it
under a namespace of its name. The examples the README shows come first, under Start here; then Mantis's contexts in
the Context View's order; then the other folders; then the scenes at the top of the folder; then the example scripts,
whose buttons load them into the Script Editor. The box at the top keeps the cards whose title or text hold every word
typed. `AztekExamples;` opens the window from a script.

The window reads the folder each time it is shown, so a new example needs no code. Beside `name.ma` lie:

- `name.thumb.png`, its picture: Harold's render of the scene at 480 by 270, made with no display by
  `examples/tools/make_example_thumbnails.sh` (all of them; `--missing` for those not made yet, or a part of a path to
  make only those). A scene is played from its start up to the frame its words name, so a simulation has run, and
  rendered through its own renderable camera, else `persp`. Harold renders particles as disks or spheres (since
  16/12/2026, docs/HAROLD.md, Particles), so the particle examples and the rain of `washing_day_in_a_gale` are in
  their pictures, as coloured spheres.
- `name.txt`, its words: `title:`, `text:`, and optionally `order:` (a place under Start here), `frame:` and `camera:`
  for the picture, `before:` (a line of MEL run just before it, such as a camera made for the picture alone, as
  `rig_arm` has) and `picture: view`, for a scene whose point Harold does not draw (joints alone, as
  `ik_leg_reverse_foot`): the picture is then the view's, taken under Xvfb.

`every_example_has_a_picture_and_words` in `mantis_examples.rs` fails, naming the example, when a picture or the words
are missing, when a picture is not 16 by 9 at 320 by 180 or more or is one flat tone, when one of Mantis's is grey,
when a text runs past 170 characters, when two examples share an order, and when a picture is left with no scene.
A picture that cannot be read shows "No picture yet" in its card rather than failing the window, and an examples
folder that cannot be written says so at the top.

The Welcome screen (Help > Welcome Screen, and at start-up) lists the same examples under Examples (since
16/12/2026): by the gallery's titles, in its order and under its headings, Start here opened and first, then the example
scripts. An example's text is its tooltip. A double-click opens it as Open in the gallery does, a Mantis example into
its context; one of Aztek's own leaves the Context View as it was. A heading does nothing. Browse with pictures, beside
the heading, closes the Welcome screen and opens the gallery. The two share `list_examples`, `example_section_title`
and `example_context` (`app/src/examples.cpp`); `the_interface_opens_each_mantis_folder_into_its_context` in
`mantis_examples.rs` fails when that table misses a folder under `examples/mantis/` or names one that is not there.
An example that does not open (its file gone since the list was made) leaves the scene and the Context View as they
were, with the reason in the Script Editor. `tools/ui_checks/welcome_examples.py` checks all of it under Xvfb, with
the wrong ways: a heading double-clicked, a file gone, the save question cancelled (nothing opens and the Welcome
screen stays), the same example opened twice, the Welcome screen asked for twice.

Import and Reference take an example's images with it: a scene imported or referenced from a folder of scenes finds
its images in the `sourceimages` folder one level up, as it does when opened (`examples/mantis/sourceimages/`), and
an imported scene's folder is searched as a referenced one's is.

### No example is grey

`mantisSave` gives every mesh a look before it saves a scene. The helpers, in `mantis_scene_procs.mel`:

- `mantisColor(obj, r, g, b, roughness, metalness)`: a standard surface of a plain colour.
- `mantisImage(obj, image, repeat, roughness)`: an image from `examples/mantis/sourceimages/` on base colour, through a
  file node and a place2dTexture repeating it.
- `mantisPattern(obj, type, colourA, colourB, repeat, roughness)`: a checker, grid, noise or fractal texture in two
  colours on base colour.
- `mantisDome(name, image, intensity)`: an aiSkyDomeLight lit by an HDRI from `sourceimages/`.
- `mantisDress()`, called by `mantisSave`: a mesh the scene left on the default grey gets a look from its name (floor,
  ground, road, street: cobbles; wall, tower, house: brick; crate, barrel, table, bench, post, plank: wood; flag,
  cloth, sheet, sail: fabric; wheel, pipe, drum, gear: rusty metal; coin, gold: gold), otherwise the next of a row of
  plain colours, procedural textures and images, so a scene of several objects has all three. An instance is
  dressed once.

The images are twelve from Poly Haven under CC0: ten colour maps at 1k (brick, wood, cobbles, fabric, rusty metal,
forest ground, aerial grass, planks, bark, a race track's asphalt) and two HDRIs at 1k (a clear sky with clouds at
sunset, a citrus orchard). `docs/MANTIS_ASSETS.md` credits them and
`tools/mantis_assets.py` fetches them again and checks each against the MD5 Poly Haven gives. A file node writes
`sourceimages/<file>`; a scene in `examples/mantis/<context>/` finds it in the `sourceimages` folder one level up, by
the same search the reference does, also where File > Examples has unpacked the examples into the user's data folder
and in a Compute run's copy of the scene (which looks from where the first scene was). A unit scene names the same
images from three folders down (`../../../examples/mantis/sourceimages/<file>`), so they are kept once.

The scenes built for it: `a_village_street` (Scene: two houses grouped wall, roof and door, three trees copied from
one, a cart whose load a parent constraint holds, lamps; the cart drives down the street over 72 frames),
`a_market_stall` (Geometry: the counter's whole history, extruded, bevelled, smoothed and bent, under a checked canopy
on posts, crates of apples and lemons), `a_lighthouse_on_the_rocks` (Geometry: a striped tower whose gallery, lantern
room, cap and point went into one modelling node that joins new edits, a railing of rusty iron, a brick cottage with a
tiled roof, rocks of noise and fractal, a rowing boat that crosses the bay over 96 frames on a sea rolled by a wave,
under the clear sky; since 16/12/2026), `a_courtyard_at_noon` (Lighting: brick walls, cobbles, a well with water, crates,
barrels, a bench, an awning, rusty pipes, a pot and a shrub, under a clear sky dome and a sun) and
`a_still_life` (Lighting: a teapot of four parts, a vase, apples, coins and a tin on a cloth on a wooden table, under
the sky HDRI at half strength and an area light), `washing_day_in_a_gale` (Simulation: three sheets pegged on a line
blow out in a gale, four crates knocked off a stack tumble onto a tarp nailed over a cart, rain blown about by a gust
bounces on the cobbles and the cart, and a lantern swings on a spring under its bracket; cloth, rigid bodies,
particles and fields in one solve, over 120 frames; `washing_day_in_a_gale_plays_out` in `mantis_examples.rs` plays it and checks each of those, played twice and saved half way). `the_mill_overnight`
(Compute: a brick windmill whose four sails of spar and canvas turn, a barn, a fence along a cobbled lane, three trees,
a cart of flour sacks rolling down the lane with the miller beside it, gulls circling the cap, under the sky HDRI and a
sun, over 96 frames. Two jobs: `tonight` on this machine caches the sails and the cart in four tasks, writes the set to
USD, playblasts the shot once the cache is written, writes notes on what was written, and publishes the playblast and
the notes to `publish/dailies`; `finals` sends the shot and a close look at the sails to four machines over ssh, waits
for `data/approved.txt`, then delivers the renders. `the_mill_overnight_plans_and_runs` in `mantis_examples.rs` checks
both plans, runs the cache, the set and the notes here twice in a project of its own, and runs a render whose camera
was deleted, which fails and says so.) `the_smith_and_the_apprentice` (Machine Learning: two smiths strike two anvils, the
apprentice's hammer arm moved by a learned deformer trained from the master's muscles; see The smith and the
apprentice). `a_tail_that_swings` (Rig & Animation) is a striped tail skinned to five
joints, each keyed a little after the one before so a wave runs down it, out of a crate beside a mossy rock.

An instance draws what its source draws: `mantisDress` leaves instances to their source, and Harold renders an
instance with no shading group of its own with its source's material (it rendered with none once read from a file).

`no_mantis_example_is_grey` in `mantis_examples.rs` opens every example and fails on a mesh left on the default grey,
on an image a file node names that is not found from the scene's folder, and on a folder whose scenes do not have,
between them, plain colours, procedural textures and images.

### Rigs that move

Two rigs of our own in `examples/mantis/rig_and_animation/`, built by `make_mantis_examples.mel` (since 15/12/2026):

- `a_robot_that_walks`: a robot walks three steps down a lane between crates towards a lamp post, 72 frames. Each
  leg is a mesh skinned to hip, knee and ankle and turned by an RP IK handle under a foot control (the shoe rides on
  the control, so it stays flat), with a pole vector in front of the knee; the torso is skinned to four spine joints,
  the arms to shoulder, elbow and wrist, and the head, eyes, antenna, hands and pelvis ride on their joints. The hips
  control carries the body on at one speed, lowest at each contact; a foot that is down stays where it was put (linear
  keys on its travel, flat on its lift); the arms swing against the legs and the chest turns with them.
- `a_car_that_drives`: a car drives down a street and swerves round a crate fallen in its lane, 96 frames. `carCtl`
  carries the car: an expression turns the four wheels by the distance over the radius (`carCtl.tz / 0.6` in degrees),
  a second turns the front wheels by `carCtl.steer` and leans the body out of the turn, and keys on `tx`, `ry` and
  `steer` make the swerve. Each wheel is a steer group over a spin group over the tyre and a six-sided hub, whose
  checker shows the turning.

`crates/aztek_host/tests/mantis_rigs.rs` checks what they claim, frame by frame: each ankle on its control, the knees
bent towards their pole vectors, no foot sliding while down, the skinned legs going down the lane with the body, the
arm swing; the wheels' spin against the distance, the steering and lean, every tyre point on the road, the car clear of
the crate at every frame, and all of it again from a saved and reopened file.

Harold now repeats a file texture as its place2dTexture says when the two are wired by `outUV` alone, as these
helpers wire them; it read the file node's own placement only, so every image on the examples rendered once across
each face (until 15/12/2026). The reference's full set of placement connections renders as before.

Saving lost a pole vector constraint's hold on its handle (until 15/12/2026): the file had neither its target's
position nor its output into the handle's pole vector, so on opening, moving the pole moved no knee. The writer now
writes both, as the reference does, and the robot's test moves a knee aim in the example and in a copy saved again.

![The Rig & Animation context of the walking robot: its legs' IK handles, the foot and hips controls and their animation, the skinned meshes and their skin clusters, the constraints](mantis-context-rig.png)

### Open production USD scenes

Four scenes from the Academy Software Foundation's USD Assets Working Group are read, drawn, switched, imported,
exported and imported again on each check: the Open Chess Set (references, inherits, a point instancer of pawns, a
shading variant on every piece), the Standard Shader Ball (sublayers, many materials, EXR maps), the Teapot (payloads,
a model variant that swaps the Utah teapot for a textured one behind a node graph) and the USD Mini Car Kit (a variant
set that swaps whole vehicles). `python3 tools/mantis_usd_scenes.py` fetches them at a fixed revision into
`tests/production/usd/`, which git ignores; their credits and licences are in
[MANTIS_USD_SCENES.md](MANTIS_USD_SCENES.md). The checks skip a scene that is not there.

Pixar's Kitchen Set is fetched by the same script into `tests/production/pixar/` and used by the tests only: its
licence allows testing USD on the machine that has it, and no picture of it is made (srlegrand, 15/12/2026). The test
draws its 1,788 props, unloads a prop's payload and undoes it, checks the instanced version draws the same, and imports
and exports both.

- `crates/aztek_usd/tests/production_scenes.rs`: each scene as a proxy, drawn whole as the viewport reads it; the
  chess king's shading variant and the teapot's model variant switched through `usdPrim` and undone; every vehicle of
  the kit drawn in turn; then `mayaUSDImport` into nodes, `mayaUSDExport` to `.usdc` and to `.usda`, and each imported
  again with as many meshes and faces as went out.
- `tools/mantis_usd_check.py build/Aztek/AppRun`: the Compute context's USD export (`azUsdOut`, with materials and
  UVs) run on each imported scene in Aztek with no window, the file imported again and counted, then the scene as a
  stage written by an `azUsdOut` with `exportStagesAsRefs` into a layout that references it. One Aztek per scene, so
  each one's memory is its own.

Timing and memory on 15/12/2026, a release build on two cores with no GPU, one Aztek per scene (resident memory after
the step, the application's own included):

| Scene | Size | Import into nodes | `azUsdOut` (`.usdc`) | Import back | Peak |
|---|---|---|---|---|---|
| Open Chess Set | 49 meshes, 723,568 faces, 1.4 million triangles drawn | 0.33 s | 0.19 s, 12 MB | 0.34 s | 455 MB |
| Standard Shader Ball | 12 meshes, 7,998 faces | 0.05 s | 0.01 s, 169 KB | 0.02 s | 177 MB |
| Teapot | 1 mesh, 1,236 faces (12,144 triangles for the Fancy variant) | 0.01 s | under 0.01 s, 31 KB | under 0.01 s | 158 MB |
| USD Mini Car Kit | 6 meshes, 1,988 faces; seven vehicles | 0.02 s | 0.01 s, 126 KB | 0.01 s | 167 MB |
| Pixar's Kitchen Set (tests only) | 1,788 meshes, 275,656 faces, 536,949 triangles drawn | 1.62 s (8.6 s before 8c6) | 0.53 s, 7.5 MB (8.0 s before) | 1.04 s (6.1 s before) | 1.2 GB |

What they found, and what is fixed:

- Fixed: two instanced shapes of one name under different parents (every imported chess piece's `RenderShape`) were
  written as one instance source, so every pawn's top came back as its body (723,568 faces out, 1,015,426 back). A
  source whose name is taken is now named from the path of the first prim that instances it, as the reference names
  its sources from the DAG path (`instance_sources_of_one_name_stay_apart` in `tests/export.rs`).
- Fixed: `xform -q` on a shape (a proxy shape's bounding box, here) read the transform's `matrix` slot, which a shape
  uses for something else, and the panic ended Aztek. A shape's own matrix is the identity
  (`xform_query_on_a_shape_does_not_end_the_program` in `aztek_scene/tests/bake_pivot.rs`).
- Fixed (8c2, 15/12/2026): the chess pieces' materials are MaterialX documents referenced as layers
  (`@./King_mat.mtlx@</MaterialX/Materials>`), which were not read, so the pieces drew and imported untextured. See
  MaterialX documents as layers below.
- Fixed: a proxy shape's `boundingBoxMin` and `boundingBoxMax` stayed at zero, so `exactWorldBoundingBox`,
  `xform -q -boundingBox` and the box of a stage's transform were empty. A stage now has the box of what it draws:
  at the proxy's time, under its `primPath`, without its `excludePrimPaths`, hidden prims or purposes it does not
  draw. The box comes from the same reading of the stage the viewport draws (`aztek_usd/src/scene_cache.rs`, shared
  by both), so it is read once. A stage on a file that is missing, not USD or empty has no box and adds nothing to
  others'. `crates/aztek_usd/tests/bounds.rs` on the unit scene `tests/unit_scenes/usd/a_stage_and_its_box.usda`,
  `a_stage_has_the_box_of_its_import` in `production_scenes.rs` (each scene's stage box against the box of the
  same file imported into nodes) and `tools/ui_checks/usd_frame.py` (F, A and View Fit on the chess set from a
  camera thrown away, and F on a stage whose file is missing).
- Fixed (8c6, 15/12/2026): many small meshes cost more with every mesh already there. The Kitchen Set's 1,788 meshes
  took about 8 s to import and 9 s to export, where the chess set's 49 large ones take a third of a second. Profiled
  with `perf`: giving each imported mesh its material (`sets -forceElement`) asked every shading group of the scene
  for its members by name, and naming a node walks every node of the same short name, which a production set has by
  the hundred (`Geom`, `Prop`); export asked every group again for each shape. Now the graph keeps its list of
  shading groups and of sets until a node is made or deleted (`Graph::nodes_where`), a group is asked for the ids its
  members are bound to before their names (`holds_any`, as new meshes joining the default group already were), a
  shape no group holds joins one without the group's members being named again, a set's member names are reused
  while no node is made, deleted, renamed or moved (`Graph::names_epoch`), and the importer gives materials by id.
  In the tests on two cores: the Kitchen Set imports in 1.2 to 1.6 s and exports in 0.5 to 1.2 s; the whole test
  went from 65 s to 17 s. `many_small_meshes_cost_the_same_each` in `crates/aztek_usd/tests/import.rs` imports and
  exports 250 and 1,000 props named alike (`Prop_<i>|Geom|Prop`, twelve materials and a display colour) and fails
  when four times the props take more than nine times as long: before, export took 39 times as long. The unit scene
  `tests/unit_scenes/usd/props_named_alike_shade_and_round_trip.usda` holds 120 of them.
- Fixed (8c7, 15/12/2026): a single-sided mesh (Double Sided off, which USD's `doubleSided` is unless a file says
  otherwise) was drawn by the Vulkan viewport from behind only, so an imported production stage drew nothing from the
  side its faces were turned to, and the panel's Backface Culling left out the front faces of every mesh. Every
  culling pipeline took a clockwise winding on screen for the front, where the projection and Vulkan's downward
  framebuffer keep a face toward the eye counter-clockwise, as the OpenGL views already had it. One setting now holds
  it for every pipeline (`FRONT_FACE` in `aztek_host/src/render.rs`). Glass's second interface, drawn from the back
  faces, was drawing the front faces for the same reason. A mirrored shape (an odd number of negative scales) winds
  the other way: until 8c8 it was drawn from both sides, so it was never lost.
  `crates/aztek_host/tests/viewport_culling.rs` draws the unit scene
  `tests/unit_scenes/viewport/single_and_double_sided.ma` (written by the `.mel` beside it) in the real program with
  Vulkan and with OpenGL, from in front and from behind, Backface Culling off and on, and checks which of a
  single-sided and a double-sided plane and open box are drawn and that the mirrored plane is. Before the fix the
  Vulkan view had twelve of the sixteen wrong (every single-sided case, and every case with Backface Culling on).
- Fixed (8c8, 15/12/2026): a mirrored shape (its world matrix has an odd number of negative scales, so its faces wind
  the other way on screen) with Double Sided off, or under the panel's Backface Culling, was drawn from both sides.
  It is now culled the right way round: drawn from the side its faces are turned to and left out from behind, in the
  Vulkan and OpenGL views alike. The Vulkan view has a culling pipeline of each kind whose front faces wind clockwise
  (`Kind::ShadedCullMirrored`, `MaterialCullMirrored`, `MaterialBlendCullMirrored` in `aztek_host/src/render.rs`),
  and the OpenGL view sets its front face per draw (`gl.rs`); `cull_back` in `aztek_host/src/viewport.rs` picks them
  from the sign of the shape's world matrix. Two negative scales are a turn, not a mirror, and keep the usual ones.
  The ground plane's reflection pass draws both sides as before. `viewport_culling.rs` now checks the mirrored plane
  of `single_and_double_sided.ma` from behind as well, and draws the unit scene
  `tests/unit_scenes/viewport/mirrored_shapes_culled.ma` (written by the `.mel` beside it): planes mirrored by a
  parent's scale, half turned by two negative scales, mirrored in Z so they face -Z, mirrored with a checker texture,
  and mirrored twice, each checked from both sides with Backface Culling off and on, in both views.
- A scene whose referenced files are missing imports with nothing in it; since 8c2 each missing file is named in a
  warning line. A garbage `.usdc`, an empty
  `.usda` and a missing file are errors that name the file, and Aztek goes on.

#### MaterialX documents as layers

A reference, payload or sublayer naming a `.mtlx` file reads it as a USD layer, as the reference's usdMtlx plug-in
does: each `surfacematerial` is a `Material` at `/MaterialX/Materials/<name>`, its shader a `Shader` whose `info:id`
is the MaterialX node definition (`ND_standard_surface_surfaceshader`), its node graphs `NodeGraph`s, and the shader's
inputs connected through the material's interface inputs. The reading is the `openusd-mtlx` crate's, registered with
every stage Aztek opens (a proxy's and `mayaUSDImport`'s). The image paths stay relative to the `.mtlx`.

- Drawn and rendered: a material whose surface is a `standard_surface` shows its `base_color` image or colour, scaled
  by `base` (0.8 unless set), with its `specular_roughness`, `metalness` and `opacity`. The viewport and Harold read
  the same look. A UsdPreviewSurface as before.
- Imported: a `standard_surface` becomes a `standardSurface`, each input set on the attribute of its name in camel
  case (`specular_roughness` is `specularRoughness`). An input fed by an image is a `file` node with a
  `place2dTexture`, one for each image however many inputs it feeds, in sRGB when the document says
  `srgb_texture` and Raw otherwise, `uaddressmode` and `vaddressmode` on the placement's wrap and mirror; a colour
  input reads its `outColor`, a number its `outColorR`. A `normalmap` fed by an image is a `bump2d` in tangent space
  (`bumpInterp` 1) on `normalCamera`, its `scale` on `bumpDepth`. An input fed by any other node is listed in the
  import's warnings and left at its value. Inputs of UsdPreviewSurface that come through a material's interface (a
  UsdPreviewSurface written as MaterialX) are read the same way.
- Tried the wrong way (`crates/aztek_usd/tests/materialx.rs`): a document that is missing, cut off half way, empty,
  not XML at all, or that includes itself, and one whose images are not there. In each the stage opens and draws both
  meshes, the import makes them, and nothing ends. A document that is not there gives `USD: <file> is not found` and
  one that cannot be read `USD: MaterialX document <file> not read: <why>` in the Script Editor; before, both were
  passed over in silence. Any layer, reference or payload a stage names that is not there now gives the first line,
  once for each file. The same document imported twice makes two networks named apart.
- The Open Chess Set: 15 looks, 13 of them textured, drawn in 0.41 s (a debug build); imported, 22 standardSurface networks, 19
  reading their colour image (the pawns' glass tops are a colour and a transmission), every one with its normal map.
- Not read: MaterialX nodes other than images and normal maps feeding a `standard_surface` (a `mix`, a `noise`), other
  surface shaders (`open_pbr_surface`, `gltf_pbr`), displacement, and `<look>` assignments, which usdMtlx does not
  read either. An image's `texcoord`, `uvtiling` and `uvoffset` are not carried to the placement.
- The unit scene `tests/unit_scenes/usd/materialx_layer/` (a pedestal with three images and a normal map, a floor of
  values) is opened by the tests.

![The Open Chess Set as a proxy, the pieces drawn with their MaterialX textures](mantis-usd-chess.png)
*The Open Chess Set (CC BY 4.0, the Academy Software Foundation; artwork by Moeen Sayed and Mujtaba Sayed, contributed
by SideFX) as one proxy: every piece and the board drawn with the colour images its MaterialX document names. The
pawns' glass tops draw white: the viewport and Harold's look of a stage do not read transmission.*

![The Open Chess Set rendered by Harold from the proxy, with a sky dome and a directional light](mantis-usd-chess-harold.png)
*The same proxy rendered by Harold at 960 by 540 with a sky dome and a directional light, in 66 s on two cores with no
GPU (`render persp` in Aztek with no window).*

![The Open Chess Set as a stage and a cube set apart, both framed by A from a camera thrown far off](mantis-usd-frame-all.png)
*`tools/ui_checks/usd_frame.py`: A frames the chess set's stage and a cube beside it, from a camera thrown far off.*

![Four proxies of the USD Mini Car Kit, each with its own stage, the vehicle variant set to tractor, ambulance, formula and van, textured from the kit's images](mantis-usd-vehicles.png)
*The USD Mini Car Kit by Robin-Yann Storm after Kenney (CC0): four proxies, `shareStage` off so each holds its own
variant (tractor, ambulance, formula, van).*

## The modelling node

One node, `azPolyEdits` (a working name), holds a whole run of a mesh's edits and runs them in order: extrudes,
bevels, cuts, smooths, deleted faces, point moves, any edit that makes a node of the reference's kind here. The
reference's one node per edit stays the default; the run is folded into one node when asked, and unfolded again when
asked, so the reference's history can be had back at any time (since 16/12/2026).

| Do | How |
| --- | --- |
| Fold | `polyEdits -fold box` (or the object selected), or Tab > History > Fold Edits Into One Node in the Geometry context. The edits nearest the mesh, up to the first node that is not one (the creator, a stored mesh, a UV edit, a deformer), go into one node in their place. `-n` names it |
| Unfold | `polyEdits -unfold boxEdits` (the node, or the mesh it feeds), or the Unfold button beside the node in the Geometry context. The edits come back as per-edit nodes, named afresh, in the same order |
| List | `polyEdits -q box` gives each edit's type, source first; `-q -count` how many |
| Join new edits | `polyEdits -fold -joinNew 1 box`, or `polyEdits -e -joinNew 1 boxEdits` on a fold already made (the node, or the mesh it feeds, past edits made since), or Tab > History > Fold Edits and Join New Ones, or Join New Edits in the node's right-click menu. `-joinNew 0`, or Stop Joining New Edits, turns it off; `-q -joinNew` says. The node's `joinNewEdits` holds it and is saved |
| Turn one off | `polyEdits -e -index 2 -on 0 boxEdits` (0 is the first edit, nearest the source), or the square at the left of its row in the Geometry context. An edit that is off passes the mesh on as it came; `-q -index 2 -on` says |
| Change its settings | `polyEdits -e -index 0 -setting "offset" 0.1 -setting "segments" 2 boxEdits`, named as the edit's command's flags, or Settings... in the row's right-click menu (or a double click on the row), a field for each. `-q -index 0 -settings` gives names and values in pairs |
| Move it | `polyEdits -e -index 3 -moveTo 1 boxEdits`, or Move Up and Move Down in the row's menu |
| Take it out | `polyEdits -e -index 2 -remove boxEdits`, or Take Out in the row's menu |

![Geometry: a cube's bevel, extrude, point move and deleted face folded into one node, with its Unfold button](mantis-geometry-fold.png)

In the Geometry context the node lists its edits inside it, one row each, source first, under its name: a square that
is lit while the edit is on, a number and a short name with the components it works on (`2. Extrude Face f[1]`,
`4. Point Move (1 point)`). An edit that is off is struck through and its square dark. A right click on a row gives
Turn Off (or On), Settings..., Move Up, Move Down and Take Out; each runs one `polyEdits -e -index` command, so the
Script Editor shows it and undo takes it back as one step (since 16/12/2026). Settings... opens a small window with a
field for each setting (a check box for a switch) and runs one command with the ones that changed. The node is as tall
as its rows and the network is laid out round it. A node of more than 40 edits shows the first 40 and a last row that
says how many more there are; the command reaches them all.

![Two screens: a box modelled by five edits folded into boxEdits, the edits listed inside the node in the Geometry context, the second extrude turned off and struck through](mantis-geometry-fold-rows.png)

A change that cannot be is an error that names the edit and changes nothing: an index the node does not have, a
setting the edit has not got (the error lists those it has), a value of the wrong kind (`offset` takes a number,
`segments` a whole number, a vector its three numbers; not a number, infinite and NaN are refused), a name with no
value, a setting of a point move, a move past the end of the list. Several settings in one command land together or
not at all. A value that the edit cannot make in the memory there is (a bevel of fifty million segments) is kept, and
the edit passes its mesh on with the warning the memory check gives, as any edit asked for too much does, until the
value is lowered. A node whose every edit was taken out passes its mesh through and unfolds into nothing.

The node makes the same mesh as the nodes it replaced, point for point, and stays live: the creator's settings above
it still change the mesh. Folding a mesh whose history already has a fold puts the old fold's edits and the new ones in
one node. An edit that was off (its `nodeState` has no effect) stays off in the fold and comes back off. Undo takes a
fold or an unfold back as one step. Each edit is a JSON entry in the node's `edits`, source first, with its settings
named as its command's flags; an edit that fails, or a list that is not one, passes the mesh on as it came, with a
warning, so the scene still draws.

What is not folded, and why the command says so: an edit whose setting a connection drives (a key, another node), an
edit that feeds more than one mesh, a blocking one, and a mesh with no edits at all. Nothing is changed then.

A fold that joins new edits takes them in one behind (since 16/12/2026). The newest edit stays a node of its own while
it is worked on: the command returns it as the reference's does, and its manipulator, the Channel Box and `setAttr`
change it. When the next edit or point move on the mesh is made, the edits sitting right after the fold go into it,
in order, and the new one sits after it in turn. Point moves in a row go into one polyTweak, which joins as one edit.
The mesh is the same, point for point, as with the reference's history. The node's line in the Context View ends in
"joins new". Undo of the edit that made a join puts the one before it back as its own node. Nothing joins, and the
edit is still made, when the fold is turned off (its `nodeState`), when an edit after it has a setting driven by a
connection, or when one feeds more than one mesh; edits after such an edit stay apart. Off is the default, so the
reference's history is what an edit makes unless asked.

Files: `.ma` and `.mb` hold the node as itself (`createNode azPolyEdits`, its `edits` as a string) in the mesh's
history, and read it back there. The reference has no such node, so it cannot make that mesh from such a file:
unfold before saving for a file the reference is to open. `.aza` and `.azb` hold its edits as a list, one
statement per edit (below, Aztek's own scene format).

Code: `crates/aztek_scene/src/poly_edits.rs`. Tests: `crates/aztek_scene/tests/poly_edits.rs`. Unit scenes:
`tests/unit_scenes/geometry/a_run_of_edits_in_one_node.ma`, `a_fold_with_an_edit_after_it.ma`,
`new_edits_joining_a_fold.ma`, `edits_of_a_fold_changed_one_by_one.ma`. Example:
`examples/mantis/geometry/a_lighthouse_on_the_rocks.ma`, whose tower was modelled into a fold that joins new edits. The
rows in the Context View: `rows` in `crates/aztek_host/src/context_graph.rs`, drawn and clicked in
`app/src/contextview.cpp`.

## Aztek's own scene format

Beside the reference's `.ma` and `.mb`, Aztek saves and opens a format of its own in two forms: text, `.aza`, and
binary, `.azb` (since 16/12/2026; `aztekAscii`, `aztekBinary`, `.aza` and `.azb` are working names). The text holds
what `.ma` holds, statement for statement, under a header of Aztek's (`//Aztek ASCII 1.0 scene`, `requires aztek`),
so the reference never takes it for its own file. The binary holds that same text byte for byte in far fewer bytes:
words written once and named by number after, numbers held as numbers, the whole compressed. Reading an `.azb` gives
back its `.aza` text and the same reader reads it, so the two forms cannot hold different scenes. What `.ma` can
carry only as one string is written out in Aztek's forms: the modelling node's edits are a list (since 16/12/2026).
docs/SCENE_FORMAT.md says what is in each file.

| Do | How |
| --- | --- |
| Save | File > Save Scene As, type aztekAscii (*.aza) or aztekBinary (*.azb); or `file -rename "shot.azb"; file -save;`, or `file -save -type "aztekBinary"` (a bare name gets `.azb`; `aztekAscii` gives `.aza`) |
| Open, import | File > Open Scene, Import, a drop on the window; `file -o`, `file -i` |
| Reference | File > Create Reference, the Reference Editor; `file -r`. The reference is written with `-typ "aztekAscii"` or `-typ "aztekBinary"` |
| Export | File > Export All, Export Selection, with File type aztekAscii or aztekBinary; `file -ea`, `file -es` |
| Query | `file -q -type` gives the type of the file a scene was opened from; `translator -q -extension aztekBinary` is `azb` |

A scene opened from an `.aza` or `.azb` is saved in the same form again; one saved under a `.ma` name is the
reference's file again. The reader goes by what is in a file, so each form opens under any of the three names. A file
that is not there, an empty one, one cut off half way and one of junk bytes are tried in the tests: an open that fails
leaves the scene as it was, and a save into a folder that is not there fails and leaves the file saved before. An
`.azb` cut off anywhere, with a byte changed anywhere, of a later version, or whose header asks for more memory than
is free (refused before anything is read, with both figures) fails with a message and the scene open stays.

The modelling node's edits as a list (since 16/12/2026). `.ma` carries an `azPolyEdits` node's edits as one string
of JSON, the only way the reference's format can carry them. In `.aza` (and so in `.azb`) each edit is a statement of
its own under the node, its kind first, its fields as flags and each setting on a line of its own:

    createNode azPolyEdits -n "wallEdits";
    	polyEdit "polyBevel3" -components "e[4:7]" -on true -symmetryAxis -1 -symmetryOffset 0.0
    		-setting "offset" 0.15
    		-setting "segments" 2;
    	polyEdit "polySubdivideFacet" -components "f[0]" -on false
    		-setting "divisions" 1;
    	polyEdit "polyTweak" -on true -points [[2,0.0,0.3,0.0]];

So a file shows which edits a mesh was made with, a change to one setting is a change to one line, and a merge of two
versions of a file meets on lines, not inside one long string. Reading turns the list back into the string, so a
scene reads the same from `.ma`, `.aza` and `.azb`. A list is written only when it reads back to the very string it
came from; an edits string that would not (one written by hand with spaces in it, one that is not a list) stays as
the `.ma` line, and an empty list stays `"[]"`. A statement that cannot be read (a value that is not one, a cut-off
line, a kind that is not a string) is left out with a warning naming the node and the line, in the Script Editor and
from `file -o`, and the node keeps the other edits; an edit of a kind this Aztek does not know is kept and passed
over when the mesh is made, as from `.ma`. Code: `crates/aztek_scene/src/aza_edits.rs`, called from `to_aza_text`
and the scene reader in `ma_file.rs`. Tests: `crates/aztek_scene/tests/aza_edits.rs` (the list written and read in
`.aza` and `.azb`, through open, import and reference; an edit turned off; strings that stay strings; broken
statements; the list cut off at every byte and with bytes changed; twenty thousand edits). Unit scene:
`tests/unit_scenes/scene/a_modelling_node_as_a_list.aza`, two folds, one edit turned off and one fold that joins new
edits.

Found on the way: a scene file cut off inside a quoted string (a save that stopped half way, or bytes that are not a
scene) ran the reader past the end of the text, and the panic ended Aztek. The reader now stops at the end, reads
what is there, and the file opens as far as it goes; `a_scene_file_cut_off_anywhere_never_panics` cuts a scene at
every quote, semicolon and comment and checks. This was in `.ma` reading as well.

Every unit scene and every Mantis example is saved as `.ma`, `.aza` and `.azb`, each read back and saved as `.ma`
again, and the three must match; the `.azb` must also hold the `.aza`'s text (`crates/aztek_host/tests/scene_format.rs`).
Code: `crates/aztek_scene/src/ma_file.rs` (`Format::Aza`, `Format::Azb`, `to_aza_text`) and
`crates/aztek_scene/src/azb_file.rs`. Tests: `crates/aztek_scene/tests/aza_file.rs` and `azb_file.rs`. Unit scenes:
`tests/unit_scenes/scene/a_scene_in_aztek_text.aza` and `a_scene_in_aztek_binary.azb`. Interface check:
`tools/ui_checks/scene_format.py`.

## Harold in the view

A view's Renderer menu has Harold beside Default and Legacy (since 16/12/2026, plan item 7a). With it, the view shows
the scene as Harold renders it: through the view's own camera, at the view's own size, a coarse picture at once and
then one pass after another until the render settings' samples are in. Tumbling, panning, a change to the scene, the
frame or the view's size start the render again from the coarse picture; nothing else does, and the render's own
translation of the scene does not count as a change. The render settings' size is not used: the view's is. The
picture is through the scene's view transform, as the Render View shows it, and none of the view's own lighting
(occlusion, contact shadows, reflections, depth of field) is laid over it.

Over the picture stay the manipulators, the joints, curves and other guides, the heads up display, the gates and the
ViewCube. The surfaces are still drawn underneath, unseen, so a click selects what it is over, and the guides drawn
after the picture still meet the surfaces' depth.

What the view lays over a surface is drawn over the picture too (since 17/12/2026, plan item 7.1b): a selected
object's wire in the selection's colours, Wireframe on Shaded, the components of a mesh in component mode (its points,
its edges, the tint of its selected faces), the mirror tint of symmetry and a live surface's wire. They are kept back
while the surfaces are drawn and drawn once the picture is down, against the surfaces' depth, so they show where the
render shows the object and are hidden behind what stands in front of it, as without Harold. The grid is drawn after
the picture the same way: it runs on round the objects over Harold's background and is hidden where a surface is in
front of it. A USD stage's prims are drawn under the picture for their depth as the scene's own surfaces are, so the
grid and the guides are hidden behind them too. Where Harold's surfaces differ from the view's (a displacement, a
subdivision the view does not draw) the depth is the view's.

![The red ball selected over Harold's picture: its wire, and the grid round the floor](mantis-harold-selection-over-picture.png)

![The green box's front and top faces selected in face mode, tinted over Harold's picture](mantis-harold-faces-over-picture.png)

A view through a light renders through the scene's camera moved to where the view is. A picture larger than the memory
that is free is refused before it starts, with both figures; a scene that cannot be translated is said once, with the
reason; a render whose thread fails (a fault in the renderer) ends as a finished render with the reason said once, and
the next change renders again. Each of these is a line in the Script Editor (`// Warning: Harold in the view: ... //`)
and the view goes on. A panic in any Harold render's threads (the Render View's too) now ends that render and nothing
else: the render keeps what it had, its status says why, and the interface asking for its status or picture never
stops on a lock the failed thread held (`crates/aztek_render/src/render.rs`).

![The still life with Harold in the view, through its camera](mantis-harold-in-the-view.png)

![The Move tool's manipulator over Harold's picture, on the teapot](mantis-harold-in-the-view-move.png)

While the render refines, the view draws itself again ten times a second (`aztek_view_busy`); once it is done, only a
change does.

### Harold's picture made by a process of its own

The render is not done in Aztek's process (since 17/12/2026, plan item 7.1c2). Each view that shows Harold has a worker
of its own: Aztek started again with no window (`aztek --batch --script view.py`), below the application's priority, fed
what the view looks at as lines on its input and saying how far it is on its output. The worker holds a copy of the
scene as it is here, unsaved changes and all, written into a temporary folder when the scene changes (at most every
0.3 s while something is dragged) and opened there under the scene's own name, so textures are found as here. It
renders the copy with `haroldPreview` through the view's eye at the view's size, and writes each refined pass as a
picture the view reads. A change of camera, frame or size needs no new copy, only a new line. Until the first picture
of a worker is in, the view draws as Legacy does; after that a change leaves the last picture up until the next is in.

Whatever happens to the worker is a line in the Script Editor and a view without Harold's picture, and nothing more:
it ends on an error, runs out of memory and is ended by the system, is killed from outside, or says nothing for two
minutes while it has work (`AZTEK_VIEW_RENDER_STALL` sets the seconds). The scene here is never touched by it. A new
worker starts when the scene, the frame, the camera or the size next changes, three seconds at least after the last
ended; after three that ended in a row with no picture between, the view stops trying and says so, until Harold is
chosen again in its Renderer menu. A picture larger than the memory that is free, a scene that cannot be translated
and a render whose thread fails are said by the worker and become the same line here, once each. The worker ends with
its view (another renderer chosen, the view closed), when its input closes as Aztek closes, and on Linux with Aztek
however Aztek ends. Its folder (the copies, the pictures, its log) is removed with it.

`haroldPreview` takes the view's place for this: `-viewMatrix` (16 numbers, camera to world, column by column),
`-horizontalFieldOfView`, `-orthographic`, `-orthographicWidth`, and a `-file` ending in `.pam` keeps the picture's
alpha, which the view needs to tell the surfaces from what is behind them. A place that is wrong (not 16 numbers, a
matrix that cannot be inverted, a field of view outside 0 to 180 degrees) is the preview's failed status.

What it costs: the copy is written in Aztek's process, as a save writes it, at most every 0.3 s while the scene
changes; tumbling writes none. A worker takes a few seconds to start (an Aztek with Python and no window), so the
first picture comes that much later than it did in Aztek's process.

![Harold's picture of the fruit stall in a view, made by a process of its own](mantis-harold-view-worker.png)

### Harold in the OpenGL view

A view that draws with OpenGL (a machine with no Vulkan, or `AZTEK_VIEWPORT=opengl`) has Harold in its Renderer menu too
(since 17/12/2026, plan item 7.1d); only Default stays greyed there. The picture is the same render as the Vulkan view's,
through the view's camera at its size, refining pass after pass, and it is drawn the same way: a quad over the whole
view, depth tested and writing no depth, with the surfaces drawn underneath for their depth, then the selection's wires,
the components, the selected faces' tint and the grid over it, hidden behind what stands in front, then the
manipulators and guides. A click still selects what it is over. The picture's pixels are sent to the driver only when a
new pass is in. A picture the driver cannot take (larger than its largest texture, or one whose pixels do not fill its
size) is said once in the Script Editor (`// Warning: Harold in the view: the OpenGL view cannot show ... //`) and the
view goes on drawing the rest. What the OpenGL view still lacks beside Harold's picture: a USD stage's prims are not
drawn under it for their depth, so the grid and guides are not hidden behind a stage's prims there.

![Harold in an OpenGL view: the still life through its camera, the teapot selected with the Move tool](mantis-harold-opengl-in-the-view.png)

![The red ball selected over Harold's picture in an OpenGL view: its wire, and the grid round the floor](mantis-harold-opengl-selection-over-picture.png)

![The green box's front and top faces selected in face mode, tinted over Harold's picture in an OpenGL view](mantis-harold-opengl-faces-over-picture.png)

`crates/aztek_host/src/view_worker.rs` starts, feeds and watches each view's worker, which runs
`crates/aztek_scene/src/harold/view_render.rs` through `haroldPreview`; `crates/aztek_host/src/view.rs`
(`update_harold`) asks for it each frame and `viewport.rs` (`draw_picture`) draws the picture. Tests in
`crates/aztek_scene/tests/harold_view.rs`; `tools/ui_checks/harold_in_view.py build/Aztek/AppRun docs` takes the
pictures below under Xvfb and checks a click still selects; `tools/ui_checks/harold_selection_over_picture.py
build/Aztek/AppRun docs` opens the unit scene `tests/unit_scenes/viewport/selection_over_harold.ma` and checks that the
selected ball's wire, the box's selected faces and the grid show over the picture and that the grid does not show
through the ball (run by `crates/aztek_host/tests/harold_view_over_picture.rs` when `AZTEK_BIN` is set).
`AZTEK_VIEW_RENDERER=harold` starts the views in Harold, for tests. `crates/aztek_host/src/gl.rs` (`draw_picture`, the
`picture` program) draws the picture in the OpenGL view; `harold_selection_over_picture.py --opengl` runs the same check
with the views drawing with OpenGL, puts the views in Legacy at the end to check the picture was Harold's, checks that
Harold can be chosen and Default cannot in every view's Renderer menu, and tries it the wrong way (Harold and Legacy in
turn ten times, the camera moved and the window resized while it renders, four views rendering at once); it is run by
`harold_view_over_picture.rs` too. `crates/aztek_host/tests/view_worker.rs` tries the worker with stand-ins that end
at once, say nothing, hand over a broken picture, fail, or are not there, and with the real program when `AZTEK_BIN`
names it (a picture, an edit reaching it, the camera moved, killed half way and started again, a new scene, a view
wider than a picture may be, two views at once); `crates/aztek_scene/tests/harold_preview.rs` tries `-viewMatrix` and
the `.pam`. `tools/ui_checks/harold_view_worker.py build/Aztek/AppRun docs` opens the unit scene
`tests/unit_scenes/viewport/harold_view_in_its_own_process.ma` under Xvfb, kills the worker from outside, and checks
the picture comes back, the window goes on answering and no worker is left when Aztek closes.

## A mesh edit never takes Aztek down

Smoothing, dividing, extruding, bevelling and mirroring multiply a mesh's corners, so a few in a row, or one with many
divisions, could ask for more memory than the machine has, and the system ended Aztek (found in the stability pass
over Geometry on 15/12/2026, which pressed every edit of a node's menu again and again on one mesh). Before such an
edit is made, `crates/aztek_scene/src/mesh_budget.rs` works out the corners it would make from its settings and the
faces it works on (a corner costs about 200 bytes, and room is wanted for six copies of the result: the history's,
the deformers' after it, the view's buffers, what the edit works with on the way) and compares them with the memory
free, the process's control group limit included. Under a limit, what is free is the limit less what the group's
programs hold of their own, in either layout of control groups, as the model workers read it (one function for both
since 15/12/2026): the files the system caches for the group are given back when memory is wanted and do not count.
Before, only the newer layout was read, and with the files cached counted as used:

- A command that would not fit is refused with both figures and makes no node. Four levels of smoothing on a sphere
  of 400 faces with 64 MB free: `polySmooth: the result would have about 99840 faces and need about 457 MB of memory,
  and 64 MB is free; nothing was changed`.
- Past what a mesh's 32-bit indices can hold (`polySubdivideFacet -dv 30` on a cube) it is refused whatever is free.
- A history node asked for too much later (its divisions raised in the Channel Box, its input grown upstream) passes
  its input through with a warning, so the scene still draws; lowering the setting or freeing memory brings the edit
  back.
- An edit that adds no faces (Quadrangulate, Reduce) still makes a whole new mesh, so it is checked too: a mesh grown
  past a sixth of the memory free can be looked at but not edited until memory is freed. Edits whose result needs
  less than 64 MB are not checked. Only faces narrow the estimate: an edit on ten faces of a large mesh is made when
  one on the whole of it would not be.

Tests in `crates/aztek_scene/tests/mesh_budget.rs`, the stability pass's case among them.

The same pass then selected everything in a node's history and pressed Delete: the deformers, their handles and the
Orig shape they read. Closing the chain removed the Orig shape before its turn came, and reading the gone node ended
Aztek. Now what is already gone is passed over (`deleting_deformers_with_their_orig_shape_selected_does_not_end_the_program`
in `deform_handles.rs`).

## Materials

The Materials context (since 16/12/2026) shows the scene's shading networks, read off the scene as the Hypershade
reads them, so the two are always in step and the Hypershade stays as it was. Each network flows down: a placement
into its texture, textures and utilities into a material's colours and numbers, the material into its shading group,
and under the group the objects it is on, at the edge (a face assignment puts the object under each of its groups).
A group on three objects or more shows them as one node (`10 objects`): a click on it selects them, and a material
dropped on it renders the group. The rows count up from the bottom: every shading group stands in one row, the
objects under it, and each network rises over its group as far as it reaches, so each is a column of its own.
A light lit through a texture (a sky dome's HDRI) stands at the edge below the texture. The default material and its
group (`lambert1`, `initialShadingGroup`) are always there; the scene's other default shading nodes (the standard
surface, the particle cloud and its group) come in once something uses them. A utility of any kind wired into a
network (a gamma correction between a fractal and a lambert) is part of it; one wired to no shading node is not. The
lists every shading node is put on and the colour management every image reads are left out.

| Node | The line under it |
| --- | --- |
| Shading group | What it is on: `on 3 objects`, `on nothing yet` |
| Material | Where its main colour comes from: `colour from tiles`, or the colour itself |
| File texture | The image it reads, or `no image yet` |

Every material and texture shows its swatch under its name (since 16/12/2026): Harold's own picture of it, drawn
from the same network Harold renders and the viewport shows, as the Hypershade's swatches are (`haroldSwatch`). A
material is seen on a ball under a key light, a texture flat over the UV square. A swatch is drawn again only when
the node or something that feeds it changes, one at a time while the view stays free to use, and only once it is on
screen, so a network of hundreds of materials costs nothing until it is looked at. The old picture stands until the
new one is ready. A node with nothing to show (a texture Harold does not shade) has a dark square that says `no
picture`; a file texture whose image is missing or not set yet is drawn as Harold renders it, and nothing fails.
Shading groups, placements and utilities have none.

A material's button is Assign: it puts the material on what is selected, as the Hypershade's Assign does
(`hyperShade -assign`), and says so when nothing is. Its right-click menu also has Select Objects and Graph in
UberShade.

### Going into a material

A double click on a material (or Enter, or I) goes into it (since 16/12/2026): the view shows its own network alone,
laid out as the whole one is. That is everything that feeds the material, however far up (textures, their
placements, the utilities between), and everything it feeds, however far down (its shading groups and the objects
they are on). A texture it shares with another material stays; the other material, its group and its objects do not.
The path above the view reads `Materials / paint`, and U, the arrow or `Materials` there goes back out. A name that is not a material, or a
material deleted while the view is inside it, shows the whole context again.

Inside a material a button at the top left, Graph in UberShade (also in the Tab menu and on the material's
right-click menu), shows the same network in the Hypershade's work area: it selects the material's shading groups
and the material and runs the reference's `HypershadeGraphUpstream` (Graph > Input Connections), which graphs them
and everything that feeds them, the shapes the groups are on included and their history left out. The reference's
other Graph runtime commands are there too and open the window when it is shut: `HypershadeGraphUpDownstream`,
`HypershadeGraphMaterialsOnSelectedObjects`, `HypershadeGraphAddSelected` and `HypershadeGraphClearGraph`.
The Hypershade's own Input Connections button is as it was (both ways, four steps out).

| Do | How |
| --- | --- |
| Make a material, texture or utility | Tab or right click on nothing: Materials (standard surface, OpenPBR, lambert, blinn, phong, surface shader), Harold (its standard surface and flat shader), 2D and 3D textures, utilities. A material comes with its shading group, a 2D texture with its place2dTexture, a 3D one with its place3dTexture, wired as the Hypershade wires them, and one undo takes it back |
| Wire a texture into a material | Drag from the texture's dot to the material: a menu of the material's colours (its main colour first) and of the numbers an alpha usually drives (`Alpha into Specular Roughness`). Onto another texture, its colours (`Into Color1`) |
| Bump | Drag a texture onto a bump2d (`Bump from noise`), then the bump onto the material (`Bump paint`) |
| Place a texture | Drag a place2dTexture or place3dTexture onto it |
| Assign | Drag a material onto an object, or an object onto a material, or a shading group onto an object |
| Render a group with a material | Drag the material onto the group |
| A texture for a material's colour | Drag from the material's dot to nothing: every texture, made with its placement and wired into the main colour |
| A material from a texture | Drag from the texture's dot to nothing: every material, made with its group and fed by the texture |

Every drag runs the commands the Hypershade or the Attribute Editor runs for it, so the history reads the same.
What means nothing (a material onto a material, a group onto a texture, a node onto itself) offers nothing.

`examples/mantis/materials/the_apothecarys_shop.ma` is the example: a tiled floor whose tiles are an image and a
noise with a bump, a brick wall bumped by its own image, three shelves of one wood, bottles of three glasses, a crate
with a paper label on one face, copper whose roughness is a noise's alpha, marble from a fractal through a gamma
correction, a crystal ball in Harold's glass turning on its stand, a sign in Harold's flat shader and a candle whose
flame flickers. The unit scenes in `tests/unit_scenes/materials/` each show one network;
`swatches_of_every_kind` has one of each material and texture the Tab menu makes, and `swatches_of_missing_images`
file textures whose images are missing or not set.
`two_materials_share_a_texture` has two materials that share a checker beside a third apart, for going into one.

![Materials: the apothecary's shop, its green glass selected](mantis-context-materials.png)

![Each network a column: placements, textures, the material, its group and what it is on](mantis-materials-networks.png)

## Lighting

The Lighting context shows the lights, USD stages and the renderer's settings, every light wired into the settings.

### Light linking

Since 16/12/2026 the context shows what each light lights, by the scene's light links (`lightlink`, the
`lightLinker` relationships of a `.ma`, Illuminates by Default):

- The line under a light ends in what it lights of the objects there are (those with a mesh or a NURBS surface that is
  not an intermediate object): `lights all 12`, `lights 3 of 12`, `lights none`. A scene with no such objects says
  nothing of it.
- A light that lights only some of them is wired to each one it lights, and they stand at the edge. A light that
  lights them all has no such wires, or every light would be wired to everything, and nor has one that lights more
  than 12 (`LINKS_SHOWN`): its line says how many, and a row of dozens of objects would run off the view.
- An object selected in the scene stands at the edge as well, so a light can be dragged to it.
- A wire dragged from a light to an object, or from an object to a light, offers `Light <object>`
  (`lightlink -make`) when the light does not light it and `Stop Lighting <object>` (`lightlink -b`) when it does,
  before the constraints the drag offered already. A drag between two lights, or to a camera, offers no link.
- Tab has Make Light Links and Break Light Links, between the selected lights and the selected objects
  (`lightlink -make` or `-b` with `-useActiveLights -useActiveObjects`). With nothing selected the command fails with
  its error line and nothing changes.
- Undo takes a link back, as for any command.

Harold renders by the links. A light out of the default light set (`-exclusive`, Illuminates by Default off) now
lights nothing until it is linked, also in a scene with no links at all, as the reference renders it; before, Harold
read the links only when there were some, and such a light lit everything (`aztek_scene/src/harold/mod.rs`, `main`'s
file).

`the_last_act` (Lighting) is the example: a theatre stage where a follow spot lights the king alone and follows him
to his throne through an aim constraint, a blue moon lights only the backdrop and the painted moon, the footlights
light all but the backdrop, the moon and the house, a candle lights the jester's table and the jester, and the house
lights light the seats. The unit scenes `a_light_that_lights_one_object`, `a_light_kept_from_the_floor` and
`a_light_that_lights_nothing` hold one case each.

### Collections

Since 16/12/2026 a collection gathers objects by name and type when asked, and lights and links take it as they take a
set (`crates/aztek_scene/src/collections.rs`). The node type `azCollection` and the command `collection` are working
names.

- A collection is an object set (an `objectSet` underneath) with a `pattern` and a `types` filter. `pattern` is names
  split by spaces or commas, with `*` and `?`; a name starting with `-` leaves out what it matches (`lamp* -lampBroken`).
  A name is matched against an object or any shape under it, without its namespace unless it gives one (`ns:*`), or
  against the full path when it holds `|`. `types` is type names (`mesh`, `nurbsSurface`, `light`, `camera`, `joint`)
  split the same way, with `-` to leave one out; empty allows any. An empty pattern gathers nothing; the default
  cameras are never gathered.
- What it gathers is worked out each time it is asked, so an object made, renamed or deleted later is in or out at
  once, and undo is undo of what changed the scene. Members added by hand (`sets -add`) stay beside what it gathers;
  `sets -remove` of a gathered one fails and says to change the pattern, and `sets -clear` takes out only those added
  by hand.
- `collection -n lamps -pattern "lamp* -lampBroken" -types mesh` makes one; `-fromSelection` makes its pattern from the
  selected objects' names; `-e` with `-pattern`, `-types` or `-fromSelection` changes one; `-q` lists its members, and
  `-q -pattern`, `-types`, `-gathered` (only what the pattern gathers) or `-count` the rest. `sets -q`, `select` and
  everything that takes a set see the same members.
- Links: `lightlink -make -light key -object lamps` links a light to what the collection gathers, and a collection of
  lights is a light end (`lightlink -make -light stallLamps -object stallGoods`, or `lightlink keys table` with no
  flags, since a set that holds only lights is taken for lights). Harold, the viewport's lights and `lightlink -q` all
  read the links through `LinkTable`, which works out each linked set's members once per question, not once per object.
- In `.ma`, `.aza` and `.azb` a collection is `createNode azCollection` with its `.pat` and `.typ`, and its members by
  hand as a set's (`dagSetMembers`); what it gathers is not written, it is gathered again when read. A link to it is the
  `lightLinker1` relationship line a link to a set is. The reference does not know the node type.

In the Lighting context:

- A collection is a node of its own, its line saying what it gathers: `gathers 3: lamp* -lampBroken, mesh`, or
  `gathers nothing yet`. It is wired to the objects it holds, which stand at the edge, and to the lights it holds,
  up to 12 (`LINKS_SHOWN`); past that only its line says how many.
- A light linked to a collection is wired to it, and not to each object the collection holds; its line still counts
  what it lights.
- A wire between a light and a collection offers `Light <collection>` or `Stop Lighting <collection>`. One from an
  object to a collection offers `Add <object> to <collection>` (`sets -add`), `Take <object> out of <collection>` for
  one added by hand (`sets -rm`), or `Leave <object> out of <collection>` for one its pattern gathers, which adds
  `-<object>` to the pattern. Two collections, or an object from a collection, offer nothing.
- Tab > Collections has Collection of the Selected, All Meshes, All Lights and Empty Collection.

`the_night_market` (Lighting) is the example: a lane of stalls under strings of lanterns at dusk, where the lantern glow
lights the `lanterns` collection (`lantern*`), the stall lamps (a collection of lights, `stall*Lamp`) light every stall's
goods but the closed stall's (`stall*Goods* -stallClosed*`), the moon lights the rooftops (`*Roof*`), and the street
lamps light the lane and the cart that rolls down it. The unit scenes `a_light_that_lights_a_collection`,
`a_collection_of_lights` and `a_collection_with_a_member_by_hand` hold one case each.

### A stage's own lights

Since 17/12/2026 the UsdLux lights a USD stage holds light Harold's render as the stage shows them, without importing
them (Lighting 6.1e1; `crates/aztek_usd/src/lights.rs`, read through `harold/external.rs`'s light sources):

- `SphereLight` (a spot when its `shaping:cone:angle` is under 90, softened by `shaping:cone:softness`),
  `DistantLight`, `RectLight`, `DiskLight`, `CylinderLight` and `DomeLight` with its `texture:file`, each placed by its
  transform under the proxy shape's, at the stage's time (`time`, else the scene's frame), so a keyed light moves.
- Their values as UsdLux means them: `intensity` times 2 to the `exposure` times `color` is what a surface light gives
  off, whatever its size unless `normalize` is on, which keeps its total whatever its size; a distant light's is
  what it gives a surface facing it. `enableColorTemperature` and `colorTemperature` tint it by the colour of a black
  body at that temperature (`aztek_render::lights::blackbody`, luminance kept). `diffuse`, `specular`,
  `shadow:enable` and `shadow:color` are honoured. A dome's image is linear when it is HDR or EXR and sRGB otherwise;
  an image USD does not find (an anonymous layer has no folder) is looked for as a file texture's image is, beside the
  scene and in the project's images, and one not found at all is a warning line and the dome lights in its colour.
- Light links: `collection:lightLink` (`includeRoot`, `includes`, `excludes`) decides which of its own stage's prims a
  light lights, the nearest include or exclude at or above a prim deciding, as USD's collections do. The scene's own
  objects, and other stages' prims, are lit by it when its links take in the root. The scene's lights light a stage's
  prims by the scene's links to the proxy shape, as before. Links are honoured for the first 64 lights of a render;
  past that a warning says so.
- A light is off when it or a prim above it is `invisible`, or when the proxy shape is hidden. A stage whose lights are
  all off, or that has none, leaves the default light to come on when the globals ask for it, as before.
- A stage's lights are read again only when the stage is edited, its time moves or its `primPath` or
  `excludePrimPaths` change. A stage whose file is missing has no lights and no failure.
- Not honoured, and said on the stage's line in the Lighting context: a rect light's `texture:file`, shadow links
  (`collection:shadowLink`), and a dome's `mirroredBall` and `angular` formats (read as lat-long). Light filters on a
  stage's lights, `PortalLight`, `GeometryLight` and the renderer's own light prims are not read. The viewport's own
  lighting does not take a stage's lights yet; it draws each as a small glyph of its colour, as before.

In the Lighting context the stage's node lists its lights as rows: the light's name, its kind and size, its intensity
(and exposure), and what of its stage it lights, by the last name of each path (`key  rect 4 x 2  3  all but ball`,
`statueSpot  spot 28  2200  only statue`). Its line counts them (`6 lights,
1 off`) and names what is set but not honoured. A row's square turns the light off and on (its `visibility`, one undo
step); right click has Turn Off or Turn On and Select, which selects the prim.

Since 17/12/2026 (Lighting 6.1e2) a stage light's links are made and broken from there. With prims of the same stage
selected (in the outliner or the view), a light's row menu has `Light <prim>` or `Stop Lighting <prim>` for each (up
to 12), `Light the N Selected` and `Stop Lighting the N Selected` for several, and `Light Everything` and `Light
Nothing`. The Tab menu's Light Linking has Make and Break Stage Light Links, between the stage lights and the other
prims selected, on each light's own stage. Each is one undo step, and the stage's file is not written until it is
saved. They run `usdPrim`:

- `usdPrim -lightLink /path light` lights the prim and what is under it, `-breakLightLink /path light` stops; the prim
  is a bare path or `proxy,/path` on the light's own stage, `/` meaning everything. Both may be given several times.
- `usdPrim -linkSelection` and `-breakSelection` do it for the selected lights and prims; with a light named, for that
  light and every other selected prim.
- `usdPrim -q -lightLinks light` gives `includeRoot`, `includes`, `excludes` and the row's words.

An edit writes the fewest entries that give the result (`Links::light`, `unlight` and `apply` in
`harold/external.rs`): lighting a prim takes away excludes at and under it and includes under it, and includes it only
when nothing above lights it; breaking is the same the other way round; entries that change nothing go (an exclude
under an exclude, a prim included and excluded at once). `includeRoot` and both lists are written on the stage's edit
target, an empty list written as one so a weaker layer's targets do not come back. A name that is not a light, a prim
not there, another stage's prim, a selection with no light or no prim, and a stage whose file has gone are errors that
change nothing; an edit that changes nothing leaves nothing to undo.

Wires are not drawn or dragged for a stage light's links: a stage's prims are not nodes of the context, so its links
are on the light's row and in its menu.

`a_gallery_after_hours` (Lighting) is the example: a gallery at night whose room (planked floor, brick wall, four
paintings, a bench, brass posts, a night guard) is the scene's own and whose sculptures, plinths, rope and lights are a
stage held in the scene (`examples/tools/stages/gallery.usda`, put in by `mantisStage` in
`examples/tools/mantis_scene_procs.mel`). A warm spot lights the marble statue alone and a cool one the glazed vase
alone, by their links; a wall wash lights the wall and paintings but not the sculptures; a cool moon and a dim sky dome
(an HDRI) light everything; the exit sign glows green; the cleaners' lights are off; and the guard's torch, keyed in
the stage, sweeps the room and back as he turns. The unit scenes `a_stage_light_kept_from_one_prim`,
`a_stage_light_turned_off`, `a_stage_light_turned_to_the_other_prim` (links made by `usdPrim -lightLink`) and
`a_stage_light_kept_from_two_picked_prims` (by `-breakSelection`) hold one case each. Tests: `crates/aztek_usd/tests/stage_lights.rs` and
`crates/aztek_host/tests/context_graph.rs`.

### A stage's variant sets

Since 17/12/2026 the Lighting context shows a USD stage's variant sets, so a lighting rig held as variants (day and
night, after hours and opening night) is chosen where the lights are seen (Lighting 6.1e4a;
`crates/aztek_usd/src/variants.rs`, rows in `aztek_host/src/context_graph.rs`):

- Under the stage's lights, a row for each variant set of each prim under its `primPath` and not under its
  `excludePrimPaths`, in the stage's order: the prim's last name, the set, the variant chosen and the others
  (`Lights  time: dusk  or day, night`). A set with nothing chosen says `none chosen`, and one whose choice is not among
  its variants says `(not one of its variants)`; both are drawn struck out, since neither composes any of them.
- The row's square steps to the next variant, round to the first. Right click has `Next: <variant>`, `Choose <variant>`
  for each of the others and Select, which selects the prim. Each choice is `usdPrim -setVariant`, one undo step, on the
  stage's edit target.
- The stage's line counts them after its lights (`6 lights, 1 off, 1 variant set`). Past 40 rows, lights first, a last
  row says how many more sets there are.
- What a variant holds is what the stage composes: lights a variant adds light Harold's render and show as rows, those
  it takes away go, and a rig with no lights leaves the default light to come on as before. Sets are read again only
  when the stage or its filter changes; a stage whose file is missing has none and no failure.

`a_gallery_after_hours` has an `evening` set on `/Gallery/Lights/Evening`: `afterHours` (chosen) adds nothing, and
`openingNight` adds a warm fill over the room and two warm track spots. The unit scenes
`a_stage_lighting_rig_by_variant` (a day and a night rig, night chosen) and `a_stage_variant_not_in_its_set` (the wrong
way: a choice the set does not hold) hold one case each. Tests: `stage_lights.rs` and `context_graph.rs` as above.

### A stage's shots over a shared sequence

Since 17/12/2026 a USD stage can hold the lighting of a sequence of shots as layers, and the shot is chosen where the
lights are seen (Lighting 6.1e4b; `crates/aztek_usd/src/shots.rs`, rows in `aztek_host/src/context_graph.rs`):

- The sequence's layer is a sublayer whose `customLayerData` has `sequence` (its name); a shot's layer is one whose
  `customLayerData` has `shot`, usually over the sequence's in the root's sublayers. Their `startTimeCode` and
  `endTimeCode` are the frames they cover. These keys are working names (see Questions for srlegrand in the plan).
- `usdShot -choose sh020 proxy` mutes every other shot's layer, unmutes sh020's and makes it the edit target, as one undo
  step: the stage composes the sequence with sh020's overrides alone and edits go to sh020. `-choose ""` leaves the
  sequence alone (every shot muted, edits to the sequence's layer); `-next` steps to the next shot, round to the first.
  A locked shot layer is chosen but edits stay where they were. `-query` gives the sequence, the shots (frames, how
  many values each overrides, muted, missing, edit target) and the one chosen as JSON; `-list` their names.
- `usdShot -add` makes a shot's layer as a file beside the sequence's (`sh030.usda`, the next free `shNNN` when no name
  is given, or `-file`), with the sequence's frames unless `-start` and `-end` say otherwise, puts it over the sequence
  and chooses it, one undo step. A file left by an undone add is taken again; a file that is another shot's, a name
  the stage has, a name that is not letters, digits, `_` and `-`, and a stage with no sequence layer are errors.
- In the Lighting context, after the stage's variant sets: a row for the sequence (its frames, how many shots share it,
  `edits go here` when it is the edit target) and a row for each shot (its frames, its overrides). A shot's square
  chooses it, and the chosen shot's square goes back to the sequence alone. Right click has `Choose`, `Sequence Alone`,
  `Next: <shot>`, `Set Frame Range` (`playbackOptions` to the shot's frames) and, on the sequence, `New Shot over the
  Sequence`. The Tab menu has the same under USD Shots for the selected stage. The stage's line says how many shots and
  which is chosen (`1 light, 3 shots (sh020 chosen)`, `(several compose)` when the file leaves more than one unmuted,
  `(sequence alone)`).
- A shot whose layer file is not there is a row that says so, struck out, with no square or menu, and cannot be chosen;
  `-next` passes over it. The stage still opens with the rest.
- Harold renders what the choice composes, in the application, `aztek -render` and Compute's render node alike. The
  choice is the stage's muted layers and edit target, which the proxy keeps with the scene; they are now kept relative
  to the root layer's folder, so a scene and its stage moved together or opened on another machine keep the shot.

Two things came with it. A proxy's `filePath` that is relative and not found from where Aztek runs is read from the
scene's folder, as the reference reads a path kept relative to the scene, so an example's stage is found wherever the
examples are (`stages::resolve_file`); the open scene's folder is now recorded when a scene is opened or saved. And
`mayaUsd_createStageFromFile` takes such a path.

`a_terrace_in_three_shots` (Lighting) is the example: a café terrace whose street (cobbles), front (brick), door
(wood), window, sign (a checker) and waiter (keyed from the door to the first table and back) are the scene's own,
and whose tables, chairs (wood and iron), cloths, candle, bottle and glasses, umbrella, planters, street lamp and every
light are a stage in `examples/mantis/usd/a_terrace_in_three_shots/`: `sequence.usda` (the props and the lights in
daylight, a sky HDRI) and `sh010` (late afternoon: a low warm sun, the lamps off), `sh020` (dusk: an orange glow, the
street lamp on, a cold fill from the sky) and `sh030` (night: no sun, the lamp, the café's window and the candle lit)
over it; it is saved with sh020 chosen. The unit scenes `a_stage_shot_chosen_over_the_sequence`,
`a_stage_sequence_alone` and `a_stage_shot_whose_layer_is_missing` (the wrong way) use the small stage in
`tests/unit_scenes/usd/two_shots/`. Tests: `crates/aztek_usd/tests/stage_shots.rs` and `context_graph.rs`.

Found on the way and fixed: `aztek -render` (and so Render Sequence and Compute's render node, which start it) began
with none of the built-in plug-ins loaded, so a scene's USD stages were left out of a batch render: no prims, no stage
lights, the default light on. It now loads them all, as the application does, whatever the Plug-in Manager's autoload
says (`aztek_host/src/harold_view.rs`, `builtin_plugins::load_all`). Test: `crates/aztek_host/tests/render_batch.rs`,
through the program (`AZTEK_BIN`). Seen, not fixed: a batch render of a Mantis example opened from its own folder looks
for `sourceimages/wood.jpg` under the default project, not under `examples/mantis/`, so the gallery's bench legs render
untextured there; the application and the gallery's pictures find it.

### A stage's render settings

Since 17/12/2026 the render settings a USD stage holds are read as a renderer reads them, and Harold renders a stage by
them (Lighting 6.1e3a; `crates/aztek_usd/src/render_settings.rs`):

- A `RenderSettings` prim gives the resolution (`resolution`, 2048 x 1080 when unset, as UsdRender has it), `pixelAspectRatio`,
  `aspectRatioConformPolicy`, the camera (`camera`, a Camera prim of the stage) and the products (`products`).
  `disableMotionBlur` (or the older `instantaneousShutter`) turns motion blur off and `disableDepthOfField` the camera's
  depth of field. The stage's `renderSettingsPrimPath` names the default one.
- A `RenderProduct` is a file: `productName` (the prim's name when unset), its own `resolution` and `camera` where it
  sets them, and its layers, `orderedVars`. Only `raster` products are written.
- A `RenderVar` is a layer of the product: its `sourceName` and `sourceType` say what it holds. Hydra's names (`color`,
  `depth`, `normal`, `primId`), the reference renderer's AOV names (`diffuse`, `specular_indirect`, `albedo`, `N`, `Z`)
  and the light path expressions for the beauty (`C.*`) and its diffuse (`C<RD>.*`), specular (`C<RS>.*`),
  transmission and subsurface parts are Harold's AOVs; a var Harold has nothing for (a primvar, another expression) is
  left out of the file and said so.
- The camera is the Camera prim where it stands at the stage's time, its lens in millimetres as UsdGeom has it (an
  orthographic one's aperture in tenths of a unit), its depth of field when it has an `fStop`.
  `aspectRatioConformPolicy` fits its aperture to the image: `expandAperture` as overscan, `cropAperture` as fill,
  `adjustApertureWidth` and `adjustApertureHeight` keeping the height or the width.
- `usdRenderSettings -list proxy` gives a stage's settings prims, the default first; `usdRenderSettings proxy,/path`
  (or the proxy alone, for the default or the only one) gives one as JSON, with its products, their vars, the AOV each
  is and what is not honoured; `-render` renders by it at the current frame, or `-startFrame`, `-endFrame`,
  `-byFrame`. Each product is written to its file: `$F4`, `$F` and `####` give the frame, a relative name goes in the
  images folder (the project's, else the scene's), a name without an extension is an EXR, and with several frames a
  name without a frame token is numbered. In an EXR the beauty is the main channels, depth is `Z` and every other var
  a layer named after its prim; in a PNG or JPEG each var is a file of its own beside the beauty. The command returns
  the files written.
- Settings without products render one beauty named after the settings prim, and a product that names no vars holds
  the beauty.
- The wrong ways are refused before anything renders, with the reason: no settings prim, several and none named the
  default, no camera, a camera that is not a Camera prim or not there, a side of 0 or past 16384 pixels, a product
  none of whose vars Harold makes, a stage whose file has gone. A render larger than the memory free is refused with
  both numbers (`needs about 732 MB and 512 MB is free`). A failure inside Harold is a line in the Script Editor and
  the command's error, and the scene's time is put back however it ends.
- Not honoured, and said on the stage's line and in `-query`'s `notHonoured`: `dataWindowNDC`, `includedPurposes`
  taking proxy or guide (the render purpose is drawn), `materialBindingPurposes` taking preview, and
  `adjustPixelAspectRatio` (read as `cropAperture`). `usdRenderSettings -render` runs in the process that calls it,
  as `hrender -batch` does; a Compute render node by the settings is done by a process of its own (below).
- `-numbered` numbers the files even for one frame, as a share of a longer range is, and `-imagesFolder` puts relative
  product names in another folder than the images folder.

In the Lighting context the stage's line counts its render settings (`8 lights, 1 off, 1 render settings`) and its node
lists each settings prim under its lights (`statueShot (default)  960 x 540  closeUp  2 products`) with a row for each
product (`gallery_statue.$F4.exr  color, albedo, normal, depth`); right click on either has Render, which renders by
those settings, and Select.

Since 17/12/2026 settings are made and edited from the context as well (Lighting 6.1e3b;
`crates/aztek_usd/src/render_settings_edit.rs`), each change on the stage's edit target and one step of undo:

- `usdRenderSettings -create` (the Tab menu's USD Render Settings > Render Settings from the Scene, with the stage
  selected, or the scene's only stage) makes a `RenderSettings` prim from the scene's own: `defaultResolution`'s size
  and pixel aspect, motion blur off unless Harold's is on, depth of field off unless the camera's is on, and the
  scene's render camera written into the stage as a Camera prim under `Cameras` (where it stands in the scene, under
  the stage's own transform; lens and apertures in millimetres; its film fit as the conform policy). `-sceneCamera`
  writes another scene camera (Render Settings through the Selected Camera), `-camera` takes a Camera prim of the stage
  instead, `-name` and `-parent` (`/Render`) say where it goes; a name taken gets a number. It has one product of the
  scene's AOVs (`Products/<name>`, the beauty and every AOV Harold has on, in the scene's image format), whose vars
  are the stage's own where one already gives that AOV, under whatever name or light path expression, and new ones in
  `Vars` otherwise. The stage's first settings become its default.
- `-addProduct` gives settings one more product of the scene's AOVs; `-removeProduct` takes one out of their list
  (the prim stays, for other settings that list it).
- `-edit -setting name value` changes a settings prim's `resolution` (`"1920 1080"`), `pixelAspectRatio`,
  `aspectRatioConformPolicy`, `camera` (a Camera prim; empty clears it), `disableMotionBlur`, `disableDepthOfField`
  and `default` (the stage's `renderSettingsPrimPath`), or a product's `productName`, its own `camera` and
  `resolution` (empty: the settings' again) and `orderedVars` (AOV names, `color` for the beauty). Every value is
  checked before any is written: a side of 0 or past 16384, a policy UsdRender does not have, a prim that is not a
  camera, a name that is no setting, an AOV Harold does not make are refused with the reason and nothing changes. A
  locked or muted edit target refuses, as every stage edit does.
- In the context, a double click on a settings or product row (or Settings... in its menu) opens those values to edit
  in place; the settings row's menu adds Add Product of the Scene's AOVs and, on settings that are not the default,
  Make Default; a product row's menu has Take Out.

Tests: `crates/aztek_usd/tests/stage_render_settings_edit.rs`; the unit scene `render_settings_made_from_the_scene`
(settings made from the scene's shot camera, then given a wider frame and the product a file and three vars); and
`tools/ui_checks/context_stage_render_settings_edit.py`, which makes, edits, renders by and undoes settings in
`a_gallery_after_hours` with the pointer and keys under Xvfb, the wrong ways included.

`a_gallery_after_hours` (Lighting) holds settings: `statueShot` renders the marble statue close up through the stage's
`closeUp` camera (shallow depth of field), an EXR with its colour, albedo, normals and depth and a smaller PNG preview
with its diffuse part beside it. The unit scene `a_stage_with_render_settings` has two settings prims, the default one
writing a beauty, albedo and depth through a front camera and a plan from above through an orthographic camera of its
own, at a size of its own. Tests: `crates/aztek_usd/tests/stage_render_settings.rs`.

### Rendering by a stage's settings from Compute and the command line

Since 17/12/2026 a render can be a stage's (Lighting 6.1e3c; `crates/aztek_host/src/stage_render_out.rs`):

- A Compute render node (`azRenderOut`) has `usdRenderSettings`: `proxy,/Render/settings`, or the proxy alone for the
  ones its `renderSettingsPrimPath` names. Set, Run renders by those settings over the node's frames (the stage's
  camera, resolution and products, each to its file), and the node's `camera` and `renderLayers` are not used (a
  warning says so when they are set). The line under the node says `by gallery's statueShot`, or `by gallery's default
  render settings`; the stage is drawn wired into it, and a stage dropped on a render node offers Render by this stage's
  settings.
- In the application the render is done by a process of its own: the scene as it is (unsaved changes and the stage's
  unsaved layers too) is written to a hidden folder in the images folder, and `aztek --batch --script` opens that copy,
  renders by the settings (named by their path, so the ones found here) and lists the files it wrote. A render that
  fails, panics, runs out of memory or is ended from outside ends that process: Run fails with what it said (`the
  render failed: ...`, `the scene's copy did not open`, `it was ended from outside (or ran out of memory)`), a line in
  the Script Editor, and the scene and its time are as they were. The hidden folder is removed whatever happened; one
  left by a run that was ended is removed by the next. `outputRun` waits for the process; Run in the context does not
  (A render in the background, below).
- A batch process (a task of a job, `aztek --batch`) is already apart from the application and renders by the settings
  itself. In a job the node is cut into tasks as any render is, and a task's share of a longer range is numbered by
  frame even when it is one frame, so no two tasks write the same file. `sceneInMetadata` names the run's copy in each
  EXR, as for other renders.
- What is wrong is said before anything is started: no proxy of that name, no settings of that path, several settings
  and none named the default.
- `aztek -render -usdRenderSettings name file.ma` renders a saved scene by a stage's settings: `-s`, `-e` and `-b` give
  the frames (the current frame without them) and `-rd` the folder relative product names go in; `-cam`, `-x`, `-y`,
  `-im`, `-of`, `-as` and `-rl` are not used and a line says so. It prints the files written and returns 1 when the
  settings are not there, the range is the wrong way round or the render fails.

`a_gallery_after_hours` (Lighting) has `statueSweep`, the statue's shot over frames 1 to 120 every 10 by the stage's
settings, as the torch sweeps over it. The unit scene `a_render_by_a_stages_settings_in_a_job` (Compute) renders a
stage's default settings and its draft settings in a job of two-frame tasks. Tests:
`crates/aztek_host/tests/stage_render_out.rs`.

Left: Run cannot be cancelled from the interface while the process renders, and there is no stall limit (a
playblast's `stallTimeout`); a hung render process is ended only from outside.

### Light filters

Since 16/12/2026 the reference renderer's light filters are nodes of their own: the light blocker (`aiLightBlocker`,
a shape under a transform), the light decay (`aiLightDecay`), the gobo (`aiGobo`) and the barn doors (`aiBarndoor`).
Each is put on a light by connecting its `message` to the light's `aiFilters` (`connectAttr -na flag.message keyShape.aiFilters`), as files from the reference hold them. Every light
has `aiFilters`. A filter may be on several lights, and a light may have several filters, which multiply.

- The blocker stops light whose way from a point to the light crosses its shape: a box or a sphere one unit across,
  a unit square in X and Y (`plane`), or a cylinder one unit across and high along Y (`geometryType`), placed, turned
  and sized by its transform. Where the way crosses it, light is taken towards the colour `shader` (black by
  default) by `density`; `widthEdge` and `heightEdge` soften it towards its sides across X and Y, `roundness` turns
  the box's and the plane's square section into a circle, and `ramp` fades it along `axis`. `density` is 0 when the
  node is made, as in the reference; Tab's Blocker sets it to 1.
- The decay filter fades the light in between `nearStart` and `nearEnd` when `useNearAtten` is on, and out between
  `farStart` and `farEnd` when `useFarAtten` is on, by distance from the light. A start and an end the same make a
  step. Distant lights and the dome have no distance, and are not faded.
- Harold applies them to everything the light gives: direct light on surfaces, light seen on area and mesh lights and
  the dome along a ray, and fog. A node on `aiFilters` that is neither is passed over with a line (`light filter
  checker is not honoured`), and a blocker scaled to nothing blocks nothing and says so. The viewport's own lighting
  takes them too (below).
- The gobo (`aiGobo`, since 16/12/2026) puts a slide in front of a spot light: the light takes the colours of
  `slidemap` across the spot's cone, the slide's left to right along the light's X and its bottom to top along its Y,
  so a spot that is not turned about its beam throws the picture upright. `slidemap` is a colour or any texture the
  materials take (a file, a checker, a noise); Harold bakes it on a grid 256 texels across
  (`SLIDE_SIZE` in `aztek_scene/src/harold/lights.rs`) through the same network the materials run, each time the
  scene is translated. `rotate` turns it about its middle in degrees, `scaleS` and `scaleT` fit it that many times
  across, `offset` moves it, and `wrapS` and `wrapT` say what lies past its edge: the slide again (`periodic`, and
  `file` and `missing`, which are taken as periodic), black, its edge stretched (`clamp`) or mirrored. `filterMode`
  is how the slide meets the light: `blend` (and `mix`) multiplies by it, `replace` gives the slide alone, `add` and
  `sub` add it and take it away. `density` takes the slide away: 0 shows it in full, 1 not at all.
- Barn doors (`aiBarndoor`, since 16/12/2026) are four flaps over a spot's opening. In the square the cone fits in,
  S from the left (0) to the right (1) and T from the top (0) to the bottom (1), the top flap's edge runs from T
  `barndoorTopLeft` at the left to `barndoorTopRight` at the right and cuts the light above it; the bottom flap
  (`barndoorBottomLeft`, `barndoorBottomRight`) cuts below its edge, the left flap (`barndoorLeftTop`,
  `barndoorLeftBottom`, as S) left of it and the right flap right of it. Each `...Edge` softens its flap over that
  width. A flap at its open end (0 for the top and left, 1 for the bottom and right, the values when made) cuts
  nothing, not even the penumbra past the cone.
- A gobo or barn doors on a light that is not a spot are passed over with a line (`bulb: a gobo (slide) act only on a
  spot light, and are passed over`).
- The viewport draws a blocker as its shape, in orange.
- In the Lighting context a filter stands over the lights it is on, wired to each, with a line under it:
  `fades out 4 to 9`, `box, density 1`, `slide windowSlide`, `flaps top 0.2, bottom 0.8`, `on no light` when it is
  on none, and for a gobo or barn doors `on no spot light` when the lights it is on are not spots. A wire dragged
  between a filter and a light, either way round, offers `Filter <light>` or, when it is on it already,
  `Stop Filtering <light>`. Tab has Light Filters > Blocker, Gobo, Barn Doors and Decay, made on the selected lights
  (the gobo and the barn doors on the selected spots alone; on none when none is selected) and selected after. Tab's
  gobo comes with a checker on its slide and its barn doors with the top and bottom flaps a fifth of the way in.

- In the Attribute Editor (since 16/12/2026) a light's Harold section ends with Light Filters (a section of its own
  on the ai lights): a list of the filters on it in the order of its `aiFilters`, each with its kind and the same line
  the Lighting context gives (`flag   Blocker: box, density 1`), a filter on it twice listed once. Add Filter makes a
  new Blocker or Decay on it, and on a spot light a new Gobo or Barn Doors too, made as Tab makes them, without
  selecting them, so the tab stays on the light; under In the Scene it lists the filters elsewhere in the scene that
  can go on it (gobos and barn doors only for a spot). Select, or a double click, selects a filter (a blocker by its
  transform) and so shows its own tab; Remove takes it off this light alone (every wire it has to it) and keeps the
  node. Each button runs one MEL line or block, echoed in the Script Editor and one undo. The core answers what to
  list and what to run (`context_graph::light_filters`, carried in the light's tab of the Attribute Editor's
  snapshot, so a filter put on or taken off from anywhere rebuilds the tab), and the context and the tab agree.

- In the viewport's own lighting (Use All Lights, Use Selected Lights; since 16/12/2026) a light's blockers, decays and
  barn doors act as in Harold, in the Vulkan view's Realtime renderer and its Viewport 2.0 path both, shadows and
  highlights included: a light's colour at a point is multiplied by what its filters let by along the way to it.
  `aztek_scene::lights::filter_factor` is the formula (Harold's own `Filter::at`, read by
  `harold::lights::view_filters` from `aiFilters` as a render reads them), `lights::viewport_diffuse` applies it, and
  the shaders hold the same in GLSL (`light_filters_glsl!` in `aztek_host/src/render.rs`), fed through the view's
  light block in view space (`lighting::encode_filters`: a decay takes 2 rows, a blocker 6, barn doors 8, out of 512
  for all the view's lights; past them a light's later filters are left out whole, never written past the block).
  Directional, point, spot and area lights take them, an area light from the nearest point of it, as the view lights
  it; ambient and volume lights are left unfiltered in the view. `crates/aztek_scene/tests/light_parity.rs`
  (`filtered_lights`) checks the view's formula against Harold for every blocker shape, a decay and barn doors, and
  `aztek_host` checks the block's layout and what happens when it is full. `docs/mantis-view-light-filters.png`: the
  unit scene `filters_in_the_lit_view` with the filters taken off, in the view as it is now, and Harold.
- The gobo too (since 16/12/2026), in both paths: its slide is baked as a render bakes it (256 texels across, through
  the same network, an image found from the scene file and the project as a render finds it) by
  `harold::lights::view_slide`, which keeps it while nothing feeding `slidemap` changes, so moving the light or the
  camera, or turning the gobo, bakes nothing. The slides go to the shader in a storage buffer beside the light block
  (`lighting::SlideTexels`, three floats a texel, set 2 binding 2), written only when they change; a gobo takes 7
  rows of the block. The view holds 4 slides of 256 by 256 (`MAX_SLIDE_TEXELS`) for all its lights; a plain colour
  takes one texel; past them a light's later filters are left out whole. The shader (`filter_gobo`) turns, scales,
  moves and wraps the slide, samples it bilinearly and meets it with the light by its mode as `Gobo::at` does;
  `lighting.rs`'s `the_views_gobo_is_harolds` reads the block and the slides as the shader does and checks them
  against `Gobo::at` for every mode and wrap, and `light_parity.rs` (`gobo_lights`, `the_views_slide_is_baked_once`)
  checks the view's formula against Harold and the baking. `docs/mantis-view-gobos.png`: the unit scene
  `gobos_in_the_lit_view` in the Realtime view, in Viewport 2.0, and in Harold.

Not yet: the filters in the OpenGL view, which has no light block.
The defaults of the
filters' attributes, which way the gobo's density and the barn doors' flaps run, and what each gobo mode does are as
the reference renderer's documentation describes them, as remembered; they were not checked against the reference
itself here (see the plan's Questions).

`the_last_act` has them all: a cloud's shadow, a soft sphere blocker on the moonlight, drifts across the painted
moon; the footlights fade out towards the back of the stage; a gobo throws a moonlit arched window on the backdrop
(the image `gobo_window.png`, drawn for the repository by `examples/tools/make_gobo_window.py`); and a warm spot
dapples the jester's corner through a noise slide that turns as leaves sway, cut to the corner by barn doors. The
unit scenes `a_blocker_over_the_floor`, `a_light_that_fades_by_distance`, `every_kind_of_blocker`,
`a_filter_on_two_lights_and_one_on_none`, `a_window_gobo_on_the_wall`, `a_gobo_of_a_texture_turned`,
`barn_doors_on_a_spot`, `a_gobo_on_a_point_light`, `four_filters_on_a_spot_one_shared` (the one the Attribute
Editor's list was built with), `filters_in_the_lit_view` and `more_filters_than_the_view_holds` (a hundred blockers on
one bulb: the view takes 85, Harold all), `gobos_in_the_lit_view` (an image slide black past its edge, a turned grid at
part density, a plain colour added) and `more_slides_than_the_view_holds` (five textured gobos: the view takes four,
Harold all) hold one case each.

### Render layers

Since 16/12/2026 the reference's render layers are there underneath (`crates/aztek_scene/src/render_layers.rs`), the
ground the render setup's layers and overrides will stand on (Lighting 6.1d3 and d4). Commands, with the reference's
flags:

- `createRenderLayer` makes a layer of the objects named, or the selection, and the transforms below them (not with
  `-noRecurse`), `-empty` for none; `-name` (`layer1` when not given), `-number`, `-global` for a layer that holds
  every object, `-makeCurrent`. It returns the layer's name.
- `editRenderLayerMembers layer objects` puts objects in, `-remove` takes them out, `-q` lists the members. The
  default layer (`defaultRenderLayer`), and a global layer, hold every object and take no edits.
- `editRenderLayerGlobals -currentRenderLayer layer` makes a layer current; `-q -crl` names it.
- `editRenderLayerAdjustment plugs` gives the current layer (or `-layer`) a value of its own for each plug, `-remove`
  takes it off. `-q -layer l` lists the plugs a layer adjusts (`-nodeLog` their nodes), `-q plugs` the layers that
  adjust them. Booleans, numbers, enums, colours and vectors, and strings can be adjusted. The default layer takes no
  adjustments, and a plug driven by a connection none ("only values can be adjusted").

How it works:

- An object is in a layer when its `message` is connected to the layer's `dagSetMembers`; what is under it is in the
  layer with it.
- The scene's plugs always hold the current layer's values. Switching layers keeps what the leaving layer's plugs hold
  now as its values, puts back the values they have outside any layer, and sets the new layer's. While a layer other
  than the default is current, the default layer's adjustments hold the values to go back to, as the reference's files
  show them. So a plug changed while its layer is current changes the layer's value, and one changed outside changes
  the value outside. Undo takes a switch back as one step.
- Harold renders only what the current layer holds, lights included, and the viewport draws only that. An object made
  while a layer other than the default is current joins it, so it is seen where it was made.
- A layer deleted while current leaves the default layer current; the values outside it come back at the next switch.
- In `.ma`, `.aza` and `.azb` a layer is `createNode renderLayer`, its number from `renderLayerManager.rlmi[n]` into
  its `.rlid`, a member as the layer's `.ri` into `object.rlio[k]` (as a file the reference saved shows; until
  16/12/2026 Aztek wrote `object.rlio[k]` into the layer's `.dsm`, which is still read), an adjustment as the plug into
  `.adjs[k].plg` with the value in `.adjs[k].val`, and the current layer as the manager's `.crl` (the adjustments and
  the current layer from what the reference's files are remembered to hold; not checked against the reference itself
  here). A file saved in a layer opens
  in it. An imported file's layers join the scene's, renamed and renumbered where theirs are taken, and the scene's
  current layer stays; the imported plugs take their values outside their layers.
- Inside Aztek an adjustment's value is kept as text with its type (`f 0.5`, `v 1 0 0`, `b 1`), so `getAttr
  layer.adjs[0].val` gives that text; files hold it as the reference does.

A render per layer (since 16/12/2026, Lighting 6.1d4a):

- A batch render renders once for each layer whose `renderable` is on, the default layer first and the others by
  number, making each current in turn so that only its members render and its values hold. The layer current before
  is current again at the end, with its values, also when a layer fails half way. A scene with no layer but the
  default one renders as before.
- `aztek -render -rl ballPass,boxPass file.ma` renders the layers named, in that order; `masterLayer` is the default
  layer, several `-rl` add up, `-rl on` is every renderable layer and `-rl off` the current one alone. A name that is no
  render layer stops the render before anything is written, with exit code 1.
- `hrender -batch` (Render > Batch Render) and `render -batch` go through the layers the same way; `hrender
  -renderLayer names` renders those. A sequence alone (`hrender -seq`) renders the current layer.
- The Render View (since 17/12/2026) has a Layer field in its toolbar once the scene has a layer besides the default:
  Current layer, each layer by the name its images go by (`masterLayer`, a render setup's layer by its own name), and
  Every renderable layer. A layer chosen there renders without being left current: the layer is made current for the
  moment the scene is read for Harold, and the one current before is current again, with its values, before the render
  starts, so the scene is not changed, nothing is left to undo and the viewport does not move to it. IPR follows the
  layer chosen and restarts on an edit as before, not on the switch there and back.
- Every renderable layer (also Render > Render All Layers) renders the layers one after the other, each image kept in
  the view's list of snapshots under its layer's name, with the layer in its tooltip; the status line says which
  layer renders and how many are to go. Stop, or another render started, ends the run, and a render stopped part way is
  not kept. A layer deleted while it waits for its turn ends the run with a line in the Script Editor; what was
  rendered stays kept.
- From a script: `hrender -async -renderLayer ballPass` (the view polls; several names are a run of layers as above),
  `hrender -renderLayer "ballPass,masterLayer"` waits and gives back the file written for each, `hrender -ipr start
  -renderLayer ballPass`; IPR takes one layer and refuses `on` or several. A kept image's layer is in
  `renderWindowEditor -query` (`snapshots[k].layer`), and the running render's in `layer` and `layersLeft`.
- Render Sequence (Rendering > Render Sequence) has Render layers once the scene has one besides the default: Every
  renderable layer, Current layer, or one layer by name. Its output folder is the images folder itself; before, it
  was the folder of the first image, so a prefix with folders in it (a layer's folder too) was taken twice.
- Compute's `azRenderOut` has `renderLayers`: empty renders every renderable layer, or the names given; a job's tasks
  each render their frames in every layer.
- In a scene with layers, each layer's images go into a folder named after the layer (`images/ballPass/shot.0001.exr`,
  `masterLayer` for the default layer), unless the prefix names the layer itself with `<RenderLayer>` or `<Layer>`,
  as the reference does (from memory; not checked against the reference here). A layer a render setup drives goes by
  the setup layer's name (`beauty/`, not `rs_beauty/`), and `-rl` takes either name. `renderSettings -firstImageName`
  gives the same names, for the current layer or `-layer`.
- No layer renderable is an error (`no render layer is renderable`) and nothing is written.
- Checked by `crates/aztek_scene/tests/render_layers.rs`, `crates/aztek_scene/tests/render_view_layers.rs`,
  `crates/aztek_host/tests/pipeline.rs` and, under Xvfb, `tools/ui_checks/render_sequence_layers.py` and
  `tools/ui_checks/render_view_layers.py` on the unit scene `layers_rendered_one_by_one`.

In the Lighting context (since 16/12/2026):

- Each render layer is a node of its own, once the scene has one besides the default layer; the default layer then
  stands too, so it can be made current again. Its line says whether it is current, what it holds and how many
  overrides it has: `current, holds 3, 2 overrides`, `holds all` for the default layer and a global one, `holds nothing
  yet`.
- A layer is wired to the objects it holds: a light in the network, anything else standing at the edge. A layer that
  holds everything has no such wires, nor has one that holds more than 12 (`LINKS_SHOWN`), whose line says how many.
- Each override (an adjustment of a plug) is a node of its own between its layer and what it overrides, named by the
  plug (`keyShape.intensity`), its line giving the value in the layer and then the value outside any layer (`320,
  outside 200`). Clicking it selects the overridden node; its menu has Remove Override (`editRenderLayerAdjustment -remove
  -layer`) and Select. An override of the render settings is wired to their node.
- A layer's button is Make Current (`editRenderLayerGlobals -currentRenderLayer`) on every layer but the current one;
  the current layer's is Add Selected Objects. Its menu also has Remove Selected Objects and Select Members, on a layer
  that does not hold everything.
- A wire dragged between an object (a light too) and a layer, either way round, offers `Add <object> to <layer>` or,
  for a member, `Take <object> out of <layer>` (`editRenderLayerMembers`, with `-remove`). A layer that holds
  everything, and two layers, offer nothing; an override is no node of the scene, and a wire to it offers nothing.
- Tab > Render Layers has Layer of the Selected, Empty Layer, Global Layer, Back to the Default Layer, and Override
  Intensity and Override Colour on the selected lights in the current layer; in the default layer, or with no light
  selected, an override fails with its error line and nothing changes.
- Each is one command, echoed in the Script Editor and one undo. A layer and its overrides are drawn in blue, apart
  from the lights.

Not yet: the Render Layer Editor, editing an override's value from its node (it is set by making its layer current and setting the plug, as in
the reference), and adjusting a connection or a material assignment.

`the_night_market` (Lighting) has two layers: `midnight`, a global layer whose own values dim the sky dome and
brighten the lantern glow and the moon, and `stallsOnly`, the stalls with their lamps and goods and the sky. The unit
scenes `a_layer_with_two_of_three_objects`, `a_layer_that_changes_a_light` and `saved_in_a_render_layer` hold one case
each, and `three_layers_and_their_overrides` (a statue on its plinth alone with its key light warmer and brighter and the
render settings' samples raised, a global layer with the fill off, and fourteen fence posts) the context's layers and
overrides.

### The render setup in files

Since 16/12/2026 a file holding the reference's render setup opens with it working (Lighting 6.1d3a,
`crates/aztek_scene/src/render_setup.rs`). The setup's nodes are kept as the file made them and saved back the same
way, under `requires "renderSetup.py"` (Aztek's built-in plug-in `aztekRenderSetup`, which that name finds):

- `renderSetup` lists the render setup layers. Each `renderSetupLayer` drives a render layer of its own (its `.lrl`,
  `rs_` and the layer's name in the reference's files) and lists collections.
- A `collection` picks objects with its `simpleSelector`: `staticSelection` (names or paths, one a line), `pattern`
  (names split by commas, `*` and `?`, `-` in front to leave out, `::` in front for any namespace, a pattern of
  leavings-out alone leaving them out of everything) and `typeFilter` (0 any node, 1 transforms, 2 shapes, 3 shaders,
  4 lights). Under a collection, an `absOverride` sets its attribute to its `attrValue` on every node picked that has
  it, and a collection of its own picks among what its parent picked and what is under it.
- A `renderSettingsCollection` holds `absUniqueOverride`s, each naming the node it sets (`targetNodeName`).
- A relative override (`relOverride`, or `relUniqueOverride` naming its node; since 17/12/2026, Lighting 6.1d3c1) sets
  a number or a colour to the value before it times its `multiply` plus its `offset`, part by part for a colour (a
  single number scales every part). The value before it is what an override earlier in the layer set to that plug,
  else the plug's value outside any layer, so making the layer current again, or saving and opening in it, does not
  scale twice. A whole number is rounded. A bool, an enum or a text, or a colour's multiply on a single number, is left
  as it is with a warning that names the override and the plug.
- The light and AOV collections (since 17/12/2026, Lighting 6.1d3c2). A layer's `lightsCollection` picks the
  scene's lights (as made from Python: pattern `*`, filtered to lights), so every light is in the layer; under it, a
  `lightsChildCollection` picks one light and holds the overrides on it. A light named by its transform stands for the
  light under it, as does any transform named in a selector filtered to shapes or lights. A layer's `aovCollection`
  holds an `aovChildCollection` for each AOV the layer changes: its selector, the reference renderer's
  `arnoldAOVChildSelector`, names the `aiAOV` node (`arnoldAOVNodeName`, `.ann`), and an override under it sets that
  node's attribute, `enabled` above all, so the layer renders without that AOV (Harold takes only the AOVs enabled).
  The lights and AOV collections do not narrow what the collections under them pick, and AOV nodes are no members of a
  layer. A selector naming a node not there, or a node that is no AOV, says so and picks nothing. A file with the AOV
  selector requires the reference renderer's plug-in for it (Harold, which `mtoa` finds).
- Lists are linked as the reference writes them (`listItems` into `parentList`, `next` into `previous`); a later
  override of the same plug wins. An item turned off (`selfEnabled` 0), or under one turned off, adds nothing.

What a setup layer picks becomes its render layer's members, and its overrides that layer's adjustments, when the file
is read, each time the layer is made current, and while it is current after any command that changes what it would
come to (see "A setup layer that follows the scene" below). So `editRenderLayerGlobals -currentRenderLayer rs_beauty` shows and
renders the layer as the setup says, and switching back puts every value back, as for any render layer. A file saved
in a setup layer opens in it. The driven layer's members are written as the reference writes them; its adjustments are
not written, since they are worked out again from the overrides.

Wrong files read with a warning and no hang: a name the selector does not find, a type filter not known (any node is
taken), an override with no value, a relative override with no `multiply` or `offset`, a setup layer that drives no
render layer, a list whose items point at each other. Tests in `crates/aztek_scene/tests/render_setup.rs`,
`render_setup_relative.rs` and `render_setup_lights_aovs.rs`.

Where this comes from: the layout and short names are those of a file the reference saved, read for its format (a
lighting setup published on GitHub, not kept here). Where a file gives only a short name (`frl`, `cl`, `ch`, `nic`,
`pic`) the long name is Aztek's; attributes no file showed (`selfEnabled`, `isolateSelected`) use their long name as
their short one; typeFilter 1 and 3 are by their order in the reference's menu. None of it was checked against the
reference itself here.

### A setup layer that follows the scene

Since 17/12/2026 a setup layer follows the scene while it is current (Lighting 6.1d3c3,
`render_setup::follow`), without being made current again:

- An object made, renamed, moved under another parent or deleted joins or leaves the layer as its collections now pick
  it, and takes or gives back the overrides: a light named like `lantern*` hung while `festival` is current is
  red-orange and doubled at once; one named otherwise does not join, as it would join a render layer no setup drives.
- An override, selector or collection changed by any command (`setAttr` on its value or on a part of a colour,
  its pattern or named objects, its type filter, `selfEnabled`, a connection, a script through the Python model, the
  Render Setup window) takes effect at once; one deleted gives the values back.
- It is done after each command, inside the command's undo step, so undo and redo take back and bring again what
  followed from it. It is worked out again only when the setup's nodes, the scene's names or its connections changed
  since last time, so a drag or a `setAttr` on an object costs only that check.
- A plug whose override did not change keeps a value set on it by hand while the layer is current (until the layer is
  made current again, which puts the setup's values back); one whose override changed takes the new value.
- A warning (a name not in the scene, a kind of collection not applied yet) is said once while it lasts, not after
  every command.

Measured on 17/12/2026 on a machine of two cores, in batch with the release build: 1000 point lights made one by one
from Python in `a_render_setup_of_two_layers` took 0.52 s outside the layers and 2.04 s with `beauty` current and its
`keys` collection picking every light (`*`). Each command that makes, renames or connects something works the setup out
again over the whole scene, so a script that makes thousands of objects in a setup layer is that much slower than
outside one. The debug build of the tests: 300 lights, 0.11 s outside and 2.1 s in the layer.

Also fixed on the way: a colour or vector attribute a file adds with children of its own names (an override's
`attrValueR`, a relative override's `multiplyG` with a default of 1) was read with made up children `attrValueX` to `Z`
and their defaults lost; they are now read and written with the file's names and defaults
(`ma_file::an_added_colour_keeps_its_childrens_names_and_defaults`). The Python model's overrides of a colour now
name their value's and factors' children after the plug's own (`attrValueR`, `multiplyG`), so the unit scenes
`a_render_setup_made_by_a_script` and `a_render_setup_that_dims_and_tints` were written again with those names.

Not followed: a value driving an override's `attrValue` through a connection, when that value changes without the
connection changing (an animated override value); the layer takes it when made current again.

Tests in `crates/aztek_scene/tests/render_setup_follow.rs` (made, renamed, deleted and undone; overrides, selectors and
collections changed; a value set by hand kept; a render layer no setup drives still taking new objects; the setup's
own nodes deleted while current; a new scene; 300 lights). The unit scene `a_render_setup_layer_that_follows_the_scene`
is a market stall at night saved in `festival`, its last two lanterns hung while the layer was current. Checked under
Xvfb by `tools/ui_checks/render_setup_follow.py`; picture `docs/mantis-lighting-render-setup-follow.png`.

### A render setup made by scripts

Since 17/12/2026 scripts make and edit a render setup through the reference's Python model (Lighting 6.1d3b1,
`crates/aztek_host/python/render_setup_api.py`), the modules scripts import: `maya.app.renderSetup.model.renderSetup`,
`renderLayer`, `collection`, `selector`, `override` and `typeIDs`. They make and link the nodes above as the reference's
files link them, so what a script makes is saved, opened and applied as a file's setup is.

- `renderSetup.instance()` is the scene's `renderSetup`, made when there is none; `hasInstance()` says whether there is
  one. On it: `createRenderLayer(name)` (a setup layer at the end of the list and its render layer `rs_` and the name),
  `getRenderLayers()`, `getRenderLayer(name)` (an error for a name not there), `getDefaultRenderLayer()`,
  `getVisibleRenderLayer()`, `switchToLayer(layer)` (None or the default layer for the scene outside the setup),
  `switchToLayerUsingLegacyName("rs_name")`, `detachRenderLayer(layer)` and `clearAll()`.
- A layer: `createCollection(name)`, `getCollections()`, `getCollectionByName(name, nested=False)`,
  `renderSettingsCollectionInstance()` (made the first time, picking `defaultRenderGlobals` and `defaultResolution`),
  `detachCollection`, `isVisible`, `isRenderable` and `setRenderable` (its render layer's), `setName` (the render layer
  follows), `setSelfEnabled`. `renderLayer.create(name)` and `renderLayer.delete(layer)` (with its collections, overrides
  and render layer; the visible one first goes back to the default layer).
- A collection: `getSelector()`, `createCollection(name)` (picking among what this one picks, its selector fed by this
  one's), `createOverride(name, typeIDs.absOverride or typeIDs.absUniqueOverride)`, `createAbsoluteOverride(node, attr)`
  (an `absOverride` of the attribute holding that node's value now; on the render settings collection an
  `absUniqueOverride` naming the node), `getCollections`, `getOverrides`, `getChildren`, `setSelfEnabled`,
  `isSelfEnabled`, `isEnabled` (off when a list above it is off). `collection.delete(c)` deletes it, what is under it and
  its selector.
- A selector (`SimpleSelector`): `setPattern`, `getPattern`, `setFilterType` and `getFilterType` with `Filters.kAll`,
  `kTransforms`, `kShapes`, `kShaders` and `kLights`, `setStaticSelection` and `getStaticSelection` (one name a line), and
  `staticSelection.set`, `.add`, `.remove` and `.asList`.
- An override: `finalize("node.attr")` takes the attribute's long name and gives the override an `attrValue` of the
  plug's type (bool, whole number, number, text, or three numbers such as a colour) holding the plug's value; then
  `setAttrValue`, `getAttrValue`, `attributeName`, `targetNodeName` (unique overrides), `setSelfEnabled`, `isEnabled`.
  `override.delete(o)`.
- Relative overrides (since 17/12/2026, Lighting 6.1d3c1): `createRelativeOverride(node, attr)` on a collection (a
  `relOverride`; on the render settings collection a `relUniqueOverride` naming the node), or
  `createOverride(name, typeIDs.relOverride)` and `finalize`, which gives it a `multiply` of 1 and an `offset` of 0 of
  the plug's kind (a number, or three for a colour) and refuses a bool, an enum or a text. Then `setMultiplyVal`,
  `setOffsetVal` (a number, or three for a colour; one number given to a colour is used for all three), `getMultiply`,
  `getOffset`, `multiplyPlugName`, `offsetPlugName`. The classes are `override.RelOverride` and
  `override.RelUniqueOverride`.
- The light and AOV collections (since 17/12/2026, Lighting 6.1d3c2): a layer's `lightsCollectionInstance()` and
  `aovCollectionInstance()` (made the first time; `hasLightsCollectionInstance()` and `hasAOVCollectionInstance()`).
  On the lights collection, `createCollection(name)` makes a `LightsChildCollection` filtered to lights, naming `name`
  when it is a node in the scene (a light or its transform). On the AOV collection, `createCollection(name)` makes an
  `AOVChildCollection` whose selector (`selector.AOVChildSelector`, `getAOVNodeName` and `setAOVNodeName`) names the
  AOV node `name` or `aiAOV_` and `name`, when there is one. Overrides on either are made as on any collection
  (`createAbsoluteOverride("aiAOV_diffuse", "enabled")`). The classes are in `collection`: `LightsCollection`,
  `LightsChildCollection`, `AOVCollection`, `AOVChildCollection`.
- The handles hold a node by its UUID, so a rename keeps them; a handle on a deleted node says so.

Each call that changes the setup is one undo step. When it changes the visible layer, its render layer takes what the
setup now says at once: values on, values back when an override is turned off, deleted or its collection picks
otherwise. Underneath, `editRenderLayerGlobals -currentRenderLayer` naming the layer already current brings a layer the
setup drives in line with the setup (any other layer is left as it is, as before).

Not done: the other kinds of override (connection, shader, material) are refused with an error saying they cannot be
made yet; an attribute of another type (a matrix, a mesh) cannot be finalized and says so; the model's JSON export and import
(`encode`, `decode`), the selector's `names()` and observers are not there. The names and
behaviour are from the reference's documented interface as remembered here, not checked against the reference itself.
The unit scene `a_render_setup_made_by_a_script` is a still life whose setup a script made: `warm` (everything, the key
orange and brighter, the apples casting no shadow) and `rimOnly` (all but the key, the picture 480 wide). The unit
scene `a_render_setup_that_dims_and_tints` is a café table whose `lateNight` layer a script made with relative overrides
only: the key at a third, the fill at a half plus 0.05, the candle flames redder by a colour multiply of
(1, 0.75, 0.5), the picture half as high. The unit scene `a_render_setup_with_light_and_aov_collections` is a writing
desk at night under a desk lamp and the moon: `lampOnly` puts the moon out through its light's collection, `moonOnly`
puts the lamp out, tints the moon bluer and turns the diffuse AOV off through the layer's AOV collection.

### The render setup in the Lighting context

Since 17/12/2026 the Lighting context shows a render setup as its own nodes (Lighting 6.1d3b4):

- Each `renderSetupLayer` is a node that stands for the render layer it drives, which is no longer shown itself. Its
  line says whether it is current, how many collections it lists, what its layer holds and how many values it
  overrides: `current, 2 collections, holds 3, 3 overrides`. Its button is Make Current
  (`editRenderLayerGlobals -currentRenderLayer rs_beauty`), and once current, Select Members. A setup layer that
  drives none says `drives no render layer` and offers nothing.
- The layer is wired to its collections in their order, a collection to the collections and overrides under it and to
  what it picks: objects at the edge, up to 12 (as a render layer's members), a picked shape standing as its object.
  A collection's line says what its selector picks by and how many objects that comes to (`"ball, box", picks 2`,
  `"*", shapes, picks 2`, `1 named, picks 1`), and its button selects them. Its selector is a part of it: a click
  selects both.
- An override's line says what it sets to what (`intensity = 400`, `defaultResolution.width = 320`), a relative one what
  it multiplies by and adds (`intensity × 0.5 + 0.05`, `color × 1 0.75 0.5 + 0 0 0`); an override of one named node is
  wired to it and selects it from its button.
- An item turned off says `off` first, one under a list turned off `off above`.
- The setup's lists (`listItems`, `next`) and selectors are not drawn as wires, and nothing of the setup is wired to the
  render settings as a light is. A setup layer and its collections and overrides are drawn in blue, as render layers
  and their overrides are.

Wrong setups read with a line that says what is wrong and no hang: no selector (`no selector, picks nothing`), an
override with no attribute or value, one naming a node not in the scene (no wire, no button), collections in a loop,
a type filter not known. Tests in `crates/aztek_host/tests/context_graph.rs`; checked under Xvfb by
`tools/ui_checks/context_render_setup.py`; picture `docs/mantis-lighting-render-setup.png`.

The light and AOV collections (since 17/12/2026) are collections like the others: a lights collection's line says
`"*", lights, picks 2`, a light's `1 named, lights, picks 1`; an AOV child collection's says `AOV aiAOV_diffuse, picks
1` and is wired to the AOV node; the AOV collection itself says `no selector` or `picks nothing` and is not wired to
anything. Checked under Xvfb by `tools/ui_checks/context_render_setup_lights_aovs.py`; picture
`docs/mantis-lighting-render-setup-lights-aovs.png`.

Not yet: a wire dragged to a collection to add an object to it. Since 17/12/2026 a setup layer follows the scene while
it is current (6.1d3c3), so the nodes and lines here change with it. The unit scene `a_render_setup_of_two_layers` holds
the case the tests are built on.

### The commands scripts call on a render setup

Since 17/12/2026 the commands the reference's scripts call on a render setup are there (Lighting 6.1d3b2,
`crates/aztek_scene/src/render_setup_cmds.rs`), registered by the built-in plug-in `aztekRenderSetup` (the reference's
`renderSetup.py` finds it), which loads at start:

- `renderSetup -query -renderLayers` names the setup's layers in the order of its list (`{"beauty", "shadow"}`); a
  layer taken out of the list is not one of them, and a scene with no setup gives none. Asked anything else, it says
  to use `-query -renderLayers`.
- `renderSetupLegacyLayer beauty` names the render layer the setup layer drives (`rs_beauty`).
- `renderSetupFind ballShape -inRenderLayers beauty -includeLayers` names the collections that pick the objects or a
  node above them (a shape is in what picks its transform), in the layers named (every layer when none is), each
  layer before its collections with `-includeLayers`. A collection turned off still picks. As the reference's
  Outliner menu builds the call, further layers after the flag's first are layers, and a last layer with
  `-includeLayers` glued on (`shadow-includeLayers`) is that layer and the flag, also when it is the flag's only
  layer (`-inRenderLayers beauty-includeLayers`, as the menu builds it for one layer).
- `renderSetupSelect beauty props` makes the setup's layers, collections and overrides the selection (`-additive`
  adds, `-deselect` takes out, nothing named clears it), one undo step; the Lighting context shows them selected.
  `-query -renderLayers`, `-collections` or `-overrides` lists the selected ones. The Render Setup window's
  selection is the scene's, so it shows them selected too.
- `renderLayerMembers ball floor -renderLayers beauty` gives back, as named, the objects in any of the layers (with
  `-notIn`, in none): a setup layer holds what its collections that are on pick now and what is under that, without
  being made current; a render layer (the default one, a driven one, one made by `createRenderLayer`) holds its
  members. The Outliner's render layer filters call it.

Wrong calls fail with a line that says why and change nothing: no objects, a name not in the scene, a node that is
not a setup layer (or not a layer, collection or override for `renderSetupSelect`), `-additive` with `-deselect`.
Tests in `crates/aztek_scene/tests/render_setup_cmds.rs` (the setup of `a_render_setup_of_two_layers`, and two hundred
objects in twenty layers); checked under Xvfb by `tools/ui_checks/render_setup_commands.py`; picture
`docs/mantis-lighting-render-setup-commands.png`.

`renderSetupHighlight` and `RenderSetupWindow` came with the window (6.1d3b3, below), so the Outliner's Find in Render
Layers runs to the end. Not yet: `renderSetupLocalOverride`, which Render Sequence calls when told to
ignore overrides, and `mayaHasRenderSetup` answering yes, wait on a question (see the plan). The commands and their
flags are from the reference's documentation and its scripts as remembered, not checked against the reference.

### The Render Setup window

Since 17/12/2026 the render setup has a window of its own (Lighting 6.1d3b3, `app/src/rendersetupwindow.cpp`): Windows >
Rendering Editors > Render Setup, or `RenderSetupWindow` from a script, a hotkey or the Outliner's Find in Render Layers.
Opened again, it is the same window.

- On the left, a tree: `Scene` first (the scene outside the setup's layers: every object, no overrides), then each setup
  layer in the order of the setup's list, with its collections and overrides under it in theirs. A layer has a Visible
  tick (one layer at a time; the visible one is in bold, and unticking it goes back to the scene) and an On tick that
  is its render layer's Renderable; a collection or override has an On tick (`selfEnabled`). An item off, or under one
  off, is grey and says which in its tip. The last column says what a collection picks (`picks 2`, `no selector`) and
  what an override sets to what (`intensity = 3.5`, `defaultResolution.width = 320`). A node the file holds but Aztek
  does not apply (a connection or shader override) is listed as kept. The light and AOV collections (6.1d3c2) are
  collections here: a lights collection, a collection of one light, an AOV collection and a collection of one AOV, whose
  property editor has an AOV field (the AOV node its selector names, `setAOVNodeName`) in place of the filters.
- On the right, what the selected item holds, to change in place. A layer: its name, render layer, Renderable,
  Enabled, how many collections, Make Visible and Create Collection. A collection: its name, Enabled, Collection
  Filters (All, Transforms, Shapes, Shaders, Lights), Include (the selector's pattern), the objects named in it with Add
  (the objects selected in the scene) and Remove, what it picks now, Select Members, Create Collection and Create
  Absolute Override. An override: its name, Enabled, the node (for one of a single node), the attribute and its value
  as a tick, a number, text or three numbers with a swatch; a relative override (6.1d3c1) its Multiply and Offset the
  same way, and the tree says `intensity × 0.5 + 0.05`. The render settings collection: its overrides only.
- Right-click: Create Render Layer on the scene or the empty space; Create Collection, Create Render Settings
  Collection and Set Visible Layer on a layer; Create Collection, Create Absolute Override and Select Members on a
  collection (and Create Relative Override, on it and on the render settings collection); Select Node on an override
  of one node; Rename and Delete on all of them. The toolbar has Create Render
  Layer, Render Settings and Render View. F2 or a double click renames, Delete deletes what is selected.
- Create Absolute Override (and Relative) asks for an attribute and takes it from the first object the collection
  picks that has it; on the render settings collection it asks for the node and the attribute
  (`defaultResolution.width`). An attribute none of them has is a warning and nothing is made.
- New layers and collections are named `layer1`, `collection1` and on, by the first name the scene does not hold.

Every change goes through the reference's render setup model in Python (`maya.app.renderSetup.model`), so it is the
same undo step a script's call is, and the visible layer takes it at once. A delete of several items is one undo step.
The window's selection is the scene's, through `renderSetupSelect`, so a click in the window selects in the Lighting
context and `renderSetupSelect` from a script selects in the window. It reads the core's `renderSetup` snapshot
(`render_setup_cmds::window_state`) and is rebuilt only when that changes, after the signal that changed it has
returned, so a tick or a button that changes the tree is never deleted while it runs.

`renderSetupHighlight ball` marks the collections that pick the objects named or a node above them (gold, and their
layers opened); with no objects it marks none, and a name not in the scene fails and leaves the marks. The Outliner's
Find in Render Layers calls it after selecting those collections. The marks are window state: not undone and not saved.
`maya.app.renderSetup.model.utils.nameToUserNode(name)` gives the model's object for a setup node by name (None for
another node or a name not there); the window works through it.

Wrong setups show without a hang: no setup (`Scene` alone, and a line saying Create Render Layer makes one), a
collection with no selector, lists that loop (each node shown once), a collection picking hundreds (the snapshot names
the first 200, the count is all of them). Tests in `crates/aztek_scene/tests/render_setup_cmds.rs` and
`crates/aztek_host/tests/render_setup_api.py`; checked under Xvfb with xdotool by `tools/ui_checks/render_setup_window.py`
(clicks, typing, the context menu, the toolbar, Delete, F2, undo, Find in Render Layers, and the wrong ways: the window
opened twice, an override of an attribute nothing has, Delete with nothing selected, a new scene with the window open,
closed and opened again); picture `docs/mantis-lighting-render-setup-window.png`.

Not yet: dragging items to reorder them or an attribute from the Attribute Editor onto a collection, the isolate
(solo) tick, the light and AOV collections (6.1d3c2), the selection kept in the window apart from
the scene's, and import and export of a setup as JSON. The layout, labels and menus are from the reference's window as
remembered, not checked against it.

### The live preview

Since 17/12/2026 the renderer's settings node in the Lighting context (`defaultHaroldRenderOptions`, which every light is
wired into) shows Harold's live picture of the scene under its name (Lighting 6.1f): through the render camera (the
first renderable camera that is not a startup one, else `persp`), at the render settings' shape, a coarse picture at
once and then one pass after another until the settings' samples are in. Under the picture a line says which camera and
how far it has got (`shotCam, pass 3 of 9`, `shotCam, done in 3.0 s`), or why there is no picture. Any change to the
scene, the frame or the render camera starts it again from the coarse picture, so a light turned, recoloured or linked
is seen at once; the old picture stands until the new one's first coarse picture is in. The node's buttons are Render (the full
render in the Render View) and Render Settings.

It renders only while the Context View is shown, the node is on screen and the preview is not paused: the node's
right-click menu has Pause Live Preview and Resume Live Preview, kept between sessions in the optionVar
`azContextPreviewPaused`, so a heavy scene need not render on every change. Each Context View keeps a render of its
own, stopped when it is hidden or closed, or when the context shows no settings node.

Nothing it meets ends Aztek or holds it: a scene with no camera to look through (every camera deleted) says so on the
line and once in the Script Editor (`// Warning: Harold preview: the scene has no camera to render through //`), and a
camera made afterwards is looked through; a picture larger than the memory that is free is refused with both figures; a
scene that cannot be translated, or a render whose thread fails, is the line and one warning, and the next change
renders again. The render runs on Harold's threads (all cores but one), as the view's and the Render View's do; the
interface asks for the picture every eighth of a second while it refines and only after a change once it is done.

`haroldPreview` is the command under it, for scripts too: `haroldPreview -w 240` renders (or goes on rendering) through
the render camera and returns `{status, pass, passes, seconds, camera, width, height}` with `file`, a `.ppm` of the
picture, when it has refined since the last call; `-camera` looks through another camera, `-height` sets the height
(from the render settings' shape without it), `-id` keeps renders apart, `-stop` and `-stopAll` end them. Sizes are held
between 8 and 4096 pixels. `crates/aztek_scene/src/harold/view_render.rs` (`update_through_camera`) is shared with
Harold in the view; `crates/aztek_scene/src/harold/commands.rs` (`preview_cmd`) holds the previews;
`app/src/contextview.cpp` (`tick_preview`) draws it.

Tests in `crates/aztek_scene/tests/harold_preview.rs` (through the render camera at the settings' shape, a change starts
it again, no camera, a wrong camera, a picture too large, sizes past the limits, ids apart, stop twice, a new scene) and
`crates/aztek_host/tests/context_graph.rs`. Unit scenes `a_live_preview_through_the_shot_camera` (a fruit bowl on a
table through `shotCam` at 320 by 160) and `a_live_preview_with_no_camera` (a file that holds no camera: the startup
cameras are made again as it opens, and the preview looks through `persp`). Checked under Xvfb by
`tools/ui_checks/context_live_preview.py`: the picture comes, the key light turned up and down eight times while it
renders, the render camera moved, deleted and the delete undone, every camera deleted and one made, the same scene
opened twice at once, another context and back, a new scene, the view closed while it renders; Aztek stays up with no
error line. On the two-core machine with no GPU it was checked on, a change held the interface up to 2.2 s with the
preview running against 0.7 s paused, the view's software drawing and the render sharing two cores; speed on a real
machine was not measured.

![The Lighting context's live preview: a fruit bowl through shotCam, beside the app](mantis-lighting-live-preview-two-screens.png)

![The renderer's settings node with Harold's picture of the scene under it](mantis-lighting-live-preview.png)

Not yet: a larger preview (the node's width today), picking the camera from the node, and the preview by render layer.

## Compute

One context for everything a scene writes and everything that runs it, on this machine or on many. It is there to do
a render farm manager's work from inside the scene: what is to be written, cut into tasks, sent where it runs, with a
log for each task. Cache & Render was a context of its own until 13/12/2026; its nodes and commands are unchanged
and are part of Compute. The network reads top down: objects and cameras at the edge, the outputs they feed, the jobs
the outputs are wired into, with each job's dispatcher in the row above it, beside its outputs.

![The Compute context: cameras and an object, three renders and a cache, two jobs and their dispatchers](mantis-compute.png)

Nine node types, made from the context's Tab menu (Outputs: Render, Cache, Script, Wait, Copy, USD Export, Playblast;
Jobs: Job, Dispatcher) or with `createNode`:

- `azRenderOut`: a Harold render through `camera` over a frame range (the time slider's, or `startFrame`, `endFrame`,
  `byFrame` with `useTimeSlider` off). The camera it names shows above it, wired in; dragging a camera onto a render
  sets it. `sceneInMetadata` writes the scene it was rendered from into its images (below).
- `azCacheOut`: the objects wired into `objects` (or named in `objectNames`, or every object) written over a frame
  range to `file` as Alembic or USD (`format`).
- `azScriptOut`: a script run as an output, MEL or Python (see A script as an output, below).
- `azWaitOut`: a wait-for. It writes nothing; it is done when the outputs wired into it are done and the files it
  names are there (see Outputs that wait, below).
- `azCopyOut`: a copy or publish of what the outputs wired into it wrote, and of files it names (see A copy or a
  publish, below).
- `azUsdOut`: a USD export of the scene, or of the objects wired in, with the USD exporter's options (see A USD export
  as an output, below).
- `azPlayblastOut`: a playblast through a camera, as an image sequence or a movie, drawn by Aztek started again in a
  window of its own (see A playblast as an output, below).
- `azJob`: the outputs wired into `outputs`, cut into tasks of `chunkSize` frames. A task's images are named as the
  whole range names them, with the frame's number, also when the task is one frame.
- `azDispatcher`, wired into a job's `dispatcher[0]`: where the tasks run (`mode`).

Every output has `after`: the outputs wired into it are done before it starts (Outputs that wait, below).

`outputRun node...` runs outputs here, with no job, and returns the files written; `-frames "first last step"` overrides
the range, `-imagesFolder` the folder render outputs write into. Run on an output's node does the same, except on a
render node, which renders in the background (below); Run on a job's node is `computeRun`.

### A render in the background

Since 17/12/2026 (Harold 7.1c1; `crates/aztek_host/src/render_bg.rs`) Run on a render node (`azRenderOut`) is
`outputRun -background node`: the render, by the scene through the node's camera and layers or by a stage's settings,
is done by a process of its own and the application goes on answering while it goes.

- The scene as it is, unsaved changes and all, is written to a hidden folder in the images folder under the scene's
  own name (so images named after the scene are named the same), and `aztek --batch --script` opens that copy and runs
  `outputRun` on it a frame at a time into the same images folder, at a lower priority than the application's so the
  window it shares the processors with goes on answering. The command returns the node's name at once and a
  line says what started.
- While it goes the node's button is Cancel (`outputRun -cancel node`), and the line under it says `rendering 96 frames
  in the background`, then `rendering in the background, 12 of 96 frames done`. `outputRun -running` lists the nodes
  rendering. Asked to run again, or to run without `-background`, the node says it is rendering.
- When it ends, a line in the Script Editor says how it went: `shots: rendered 3 frames in 41 s, 3 files in .../images`,
  and the files are noted as `outputRun` notes them, so a copy output after it copies them. A process that fails, dies,
  runs out of memory, is killed from outside or says nothing of what it wrote is an error line and nothing more; the
  frames finished before are kept and the line says where. The scene and its time are never touched by it, and the
  hidden folder is removed whatever happened.
- `stallLimit` on the node (seconds, 1800 by default, 0 for none): a process that finishes no frame in that time is
  taken as stopped and ended, with a line that says so.
- Cancel, another scene opened or the node deleted end the process. Aztek closing ends it too; Aztek ended without
  closing, the process stops at the end of its frame (at once on Linux, where the system ends it with Aztek).
- What is wrong is said before anything starts: a camera that is not one, render layers that are not there, a stage's
  settings that are not there, another kind of output, more than one node. One render node runs in the background at a
  time per node; several nodes can.
- In a batch process (`aztek --batch`, a task of a job) `-background` runs the render there, as without it.

Left: `outputRun` without `-background` (a script's call) still renders a node by the scene in Aztek's own process
and waits; the viewport's Harold picture is still made in Aztek's process (7.1c2). On two cores with no GPU, the
window's longest wait while `a_render_in_the_background` rendered was 7.8 s, against 6.8 s for the same edit with
nothing rendering (the software view redrawing a textured scene), while two frames took 23 s.
Tests: `crates/aztek_host/tests/render_bg.rs` (stand-ins that render, stall, fail, die, say nothing and name a missing
file; Cancel; a new scene; the node deleted; the real program against a batch render of the same frames, and killed
half way); `tools/ui_checks/stage_render_out.py` presses Run under Xvfb and checks the window kept answering.

### A script as an output

`azScriptOut` holds a script in `script`, in the `language` chosen (`mel` or `python`), or names a `file` that runs in
its place (`.py` is Python, any other MEL; a path that is not absolute is taken from the project's folder). It has a
frame range as the other outputs have, and `runs` says how often it runs over it:

| `runs` | In a job | Under `outputRun` |
| --- | --- | --- |
| `once` | One task over the whole range, whatever the job's `chunkSize` | One run |
| `eachTask` | The range is cut into tasks as a render's is; one run in each, over its share | One run |
| `eachFrame` | The same tasks; in each, one run at every frame of the share, the time set to it | One run at every frame |

The script is told what it runs for by variables set before each run. In Python they are in `__main__`; in MEL they
are globals, declared with `global` before use as any global is.

| Python | MEL | |
| --- | --- | --- |
| `azOutput` | `$azOutput` | The node's name |
| `azFirstFrame`, `azLastFrame`, `azByFrame` | `$azFirstFrame`, `$azLastFrame`, `$azByFrame` | The frames of this run: the range, or the task's share of it |
| `azFrame` | `$azFrame` | The frame of this run with `eachFrame`; otherwise the first frame, and the time is left alone |
| `azFiles` | `$azFiles[]` | Empty before each run. The script adds the paths of what it wrote |

What the script adds to `azFiles` is what the output wrote: `outputRun` and `computeTask` return it, as they return a
render's images. A path named there that does not exist is warned about. An error in the script (a MEL `error`, a
Python exception) fails the output with the node's name before the message; in a job it fails the task, whose log has
the error. With `eachFrame` the first frame that fails ends the run, and under `outputRun` the time is put back where
it was.

In a job a script runs in the task's own process, in the run's copy of the scene: it sees the scene as it was when
the run started, unsaved work included, and what it changes in the scene is gone when the task ends. What is to last
is written to files. The tasks of a job run in no fixed order unless something is wired to wait: a script that needs
the job's renders or caches written first has them wired into its `after` (next section).

The line under the node says the language or the file's name and how often it runs (`Python, each frame`).

### A USD export as an output

`azUsdOut` writes the scene to a USD file through the reference's USD exporter (`mayaUSDExport`), with the
exporter's options held on the node, so the export is set once and runs the same each time, here or in a job.

- What is written: the objects wired into `objects` (an object dragged onto the node in the Context View offers
  Export this object), else the ones named in `objectNames`, each with what is below it; neither, the whole scene.
- `file`: a full path is used as written; a name or a relative path goes under the folder the project's `scene` rule
  names (`scenes`), where the reference's export dialog starts; empty is `<node>.usd` there. It ends in `.usd`,
  `.usda`, `.usdc` or `.usdz`, or the run fails before anything is written. `defaultUSDFormat` says how a `.usd` is
  encoded: `usdc` (binary, the exporter's default) or `usda` (text).
- `animation` off (the default, as the export dialog's): one static sample at the current time. On: the node's frames
  (the time slider's, or `startFrame`, `endFrame`, `byFrame`), sampled into the one file.
- The exporter's options, as attributes of the exporter's own names and defaults: `exportUVs`, `exportColorSets`,
  `exportDisplayColor`, `exportVisibility`, `exportInstances`, `exportBlendShapes`, `exportMaterials` (off writes
  `shadingMode none`), `exportAssignedMaterials`, `exportSkels` and `exportSkin` (none, auto, explicit),
  `mergeTransformAndShape`, `stripNamespaces`, `eulerFilter`, `worldspace`, `defaultCameras`,
  `includeEmptyTransforms`, `preserveUVSetNames`, `exportStagesAsRefs`, `flatten`, `defaultMeshScheme`,
  `materialsScopeName`, `rootPrim`, `rootPrimType`, `defaultPrim`, `kind`, `exportRelativeTextures`, `upAxis`,
  `metersPerUnit`.
- `options`: anything else the exporter takes, written as the export dialog writes it, `name=value` separated by `;`
  (`filterTypes=[nurbsCurve];frameSample=[0,0.5]`). Long or short names; they win over the attributes. A name the
  exporter does not take is left out with a warning that names it. `file` and `selection` are the node's own and are
  an error there.

`outputRun` with `-frames` writes those frames when `animation` is on, and one sample at their first when it is off;
either way the time is put back after. In a job the node is one task, whatever `chunkSize` is: over its range when
animated, at the current time when not (the run's copy of the scene keeps the time it had). It can wait for other
outputs and be waited for, as any output.

The file is written beside its place under another name (`stage.writing-<process>.usd`) and moved over it once whole:
an export that fails, or a task ended half way, leaves the file that was there as it was and nothing beside it. A
failure is an error line with the node's name before the exporter's words, and the scene, its selection and the time
are as they were. The line under the node says what is written, where and how (`1 object to ball.usd, frames 1 to
24`, `the scene to set.usda, static`).

Tests in `crates/aztek_host/tests/usd_out.rs`; `tools/ui_checks/usd_export.py` presses the Run buttons of
`usd_exports_with_options` (twice each) and of `usd_exports_that_fail`, and makes one from the Tab menu, under Xvfb
with xdotool. Six unit scenes in `tests/unit_scenes/compute/`.

![Two screens: three USD exports of one scene, each with its own options, run from their buttons; underWorld selected, its options in the Attribute Editor](mantis-compute-usd.png)

![Two screens: three USD exports that fail; the error line of missing, which names an object that is not in the scene](mantis-compute-usd-fail.png)

### A playblast as an output

`azPlayblastOut` writes the frames of its range as a view draws them through a camera, with the options of the
reference's `playblast` held on the node, so a review movie or a sequence for an edit is set once and made the same
each time, here or in a job.

- `camera`: the camera looked through. Empty: the scene's first perspective camera that is not one every scene starts
  with, else `persp`. A camera dragged onto the node in the Context View offers Playblast through this camera; the
  camera named shows above the node, wired in, as a render's does.
- `file`: a full path is used as written; a name or a relative path goes under the folder the project's `movie` rule
  names (`movies`), where the reference's playblast writes; empty is `<node>` there. An image sequence is
  `<file>.####.<ext>`; an ending of a picture's kind written on the name is dropped. A movie is `<file>.mov` when the
  name has no ending.
- `format`: `image` (a sequence) or `movie` (through ffmpeg, which must be on the PATH or the run fails before
  anything starts). `compression`: `png`, `jpg`, `bmp` or `tif`; `quality` for a jpg.
- `width`, `height`: the view's size in pixels (1280 by 720; 1 to 8192 each), and `percent` of it written.
- `showOrnaments`: the heads-up display, the grid and the other ornaments in the pictures (on, as the reference's).
- `framePadding`: the digits of a frame's number (4).
- The frames: the time slider's, or `startFrame`, `endFrame`, `byFrame` with `useTimeSlider` off; `outputRun -frames`
  overrides them.
- `stallTimeout`: seconds the drawing may go without a new frame, its start included, before it is ended (300; 0
  never).

A playblast is drawn by a view, and a view needs a window. The process that runs the node does not draw: it writes a
copy of the scene as it is, unsaved work included, into a hidden folder beside where the frames go
(`.<file>.playblast-<process>`), and starts Aztek again as `aztek --view-only WIDTHxHEIGHT --script ...`: a window that
is one view of that size and nothing else, with no menus, splash, welcome or questions, which leaves the saved window
and the session's state alone. It opens the copy in the project, looks through the camera, writes the frames with the
reference's `playblast` and quits. The frames are moved into place only once every one is there. So:

- A drawing that fails, hangs, is ended from outside or runs out of memory ends that process, not the one that ran
  the node, and the run fails with one error line that says how (the playblast failed and why, it was ended from
  outside, it wrote 2 of 24 frames, it wrote no frame in 300 seconds). The frames that were there are as they were,
  and nothing else is left. The scene here, its time and its unsaved state are untouched whatever happens.
- With no display (`aztek --batch` on a farm, where `DISPLAY` is not set) the window is made under `xvfb-run` when it
  is on the PATH; with neither the run fails, saying so, before anything is written.
- What can be known before a window opens is said first, with nothing started: a camera that is not there or is not
  a camera, a size out of bounds, a movie with no ffmpeg.
- A hidden folder left by a process ended half way is removed by the next run, once its process is gone and nothing
  in it has been written for ten minutes.

In a job the node is one task over its range, whatever `chunkSize` is: the window starts once and a movie is one
file. It can wait for other outputs and be waited for, and a copy wired after it publishes its frames. The line under
the node says what is written, through which camera, the size and the frames (`dailies.#.png through shotCam, 640x360,
the time slider's frames`).

Run on the node, the interface waits for the drawing process, as it waits for a render or a cache; the process shows
its window meanwhile.

Tests in `crates/aztek_host/tests/playblast_out.rs` (most with a stand-in for the drawing process that writes,
fails, dies, hangs or writes some frames; one with the real program); `tools/ui_checks/playblast.py` presses the Run
buttons of `a_playblast_through_a_camera` (twice) and of `playblasts_that_fail`, and makes one from the Tab menu,
under Xvfb with xdotool. Four unit scenes in `tests/unit_scenes/compute/`.

![Two screens: a playblast through shotCam, the camera wired above it, after Run wrote its 24 frames](mantis-compute-playblast.png)

![Frames 1, 7, 13 and 19 of a_playblast_through_a_camera, drawn in aztek --batch through xvfb-run](mantis-compute-playblast-frames.png)

![Two screens: three playblasts that fail; notACamera selected](mantis-compute-playblast-fail.png)

### Outputs that wait

Any output can wait for others. Wire an output's `message` into another's `after` (`connectAttr -na cache1.message
script1.after`, or drag a wire from one output's node onto the other and pick Start ... after ...) and the second
starts only when the first is done. The wire shows in the network, and the output that waits stands below what it
waits for. A drag that would make a ring is not offered, and a ring made by script is an error that names an output
in it.

![A render and two caches wired into a wait-for, and two scripts wired after it](mantis-compute-wait.png)

`azWaitOut` is the point several outputs are waited for at. It has `after` as the others have and writes nothing:
wire three outputs into it and two after it, and the two start when the three are done, with five wires in place of
six. It can also wait for files nothing in the scene writes: `files` names them (separated by `;`, a path that is not
absolute taken from the project's folder), and `timeout` is how many seconds it looks for them, twice a second,
before it fails; at 0 they are there when it starts or it fails at once. The line under its node says what it waits
for (`waits for 2 outputs, 1 file`).

In a job:

- The tasks are numbered so that none comes before a task it waits for: outputs that wait for nothing first, in the
  order wired, then the ones that wait only for those, and so on. Each of these rows is a stage. `computePlan -tasks
  job` lists the tasks in that order and `computePlan -after job` gives, for each, the numbers of the tasks it waits
  for: every task of every output its output is after.
- A wait-for is one task. A task that fails is a failed task as before; the tasks that wait for it are not started,
  nor the ones that wait for those. `computeRun` names them (`3 (not started: what it waits for failed)`) and
  `run.json` has `null` for their exit codes. The tasks nothing ties to the failure still run.
- An output that waits for one not wired into the same job is an error: the job says which.
- `run.json` of a job with waiting has `after` and `stages` as well.

Each mode keeps the order with what it has:

| Mode | How a task waits |
| --- | --- |
| `local`, `hosts` | The runner starts a task when the tasks it waits for have ended with 0, task by task: an output held back holds nothing else back |
| `mpi` | An `mpirun` a stage, one after the other (`computeTask -rank -stage n`), since the ranks of one cannot wait for each other. The tasks of a stage are shared out counting from its first, so a stage of one task runs on rank 0 and a stage of two on ranks 0 and 1 |
| `slurm` | An `sbatch` array a stage (`job-0.sbatch`, `job-1.sbatch`, ...), numbered as the tasks are; `job.submit.sh` submits each with `--dependency=afterok:` the one before and `--kill-on-invalid-dep=yes`, prints each id as it comes back (`job-0: submitted as 12`), and cancels the stages already queued if a later one is refused |
| `deadline` | A job a stage; `job.submit.sh` gives each `-prop JobDependencies=` the id of the one before |
| `awsBatch` | A job a stage, an array where the stage has several tasks; `job.submit.sh` submits each with `--depends-on jobId=` the one before |
| `azureBatch` | One file as before; each task names the tasks it waits for in `dependsOn.taskIds`, task by task. The Batch job has to have been made with `usesTaskDependencies` |
| `gcpBatch` | A job a stage; Batch has no order between jobs, so `job.submit.sh` asks for each one's state until it has succeeded before it submits the next, and stays running until the last is submitted |
| `kubernetes` | An indexed Job a stage; `job.submit.sh` makes each (`kubectl create`), prints its name, and watches it until it is complete before the next. A Job that fails, a task's container that cannot start (the Job is deleted) or a cluster that does not answer three looks in a row ends it there |

A job with no waiting in it is one stage, and every mode submits it exactly as before: one file, one command. For the
modes that go by stage, a stage waits for the whole stage before it, so an output can be held back by one it is not
wired after when both stand in the same row; local, hosts and Azure Batch go task by task and do not have this.

Under `outputRun`, the outputs named run in the order given, except that one wired after another of them runs after
it. One that is not named is not run and not waited for: Run on a single node runs that node, whatever it is after.
A wait-for run this way looks for its files and nothing else.

Tested here: the order of tasks and what each waits for, the local runner with a stand-in program (order, tasks at
once, a failure and what it holds back), a real local run by the built program (a cache in three tasks, a script
after it, a wait-for after the script and for the file it writes, a script after that), `computeTask -rank -stage`,
and every `job.submit.sh` run by `sh` against stand-ins for `sbatch`, `deadlinecommand`, `aws`, `gcloud` and
`kubectl` that note how they are called. Slurm and Kubernetes were also run live (below); the others were not
submitted to a live queue. The options are the ones each tool's
manual gives, read on 14/12/2026, with one exception: that `deadlinecommand` prints the new job's id as a line
`JobID=...` is from memory, not from its manual, which only says the id is printed.

Every mode runs the same thing on the far side, `aztek --batch <scene> --command "computeTask -index i <job>"`, so what
a task does never depends on who ran it.

| Mode | What runs the tasks |
| --- | --- |
| `local` | Processes on this machine, `maxTasks` at once (0: one per core) |
| `hosts` | `ssh` to the machines in `hosts`, in turn |
| `mpi` | One `mpirun` (one a stage when outputs wait); each rank takes the tasks whose number falls to it (`computeTask -rank`), so Open MPI or any other launcher spreads the job with nothing linked in. With more ranks than `hosts`, each host is named with its share of slots (`render01:4`), since `mpirun` gives a host named alone one slot |
| `slurm` | An `sbatch` array script (`queue` is the partition); tried live on a cluster of one machine, see below |
| `deadline` | `deadlinecommand -SubmitCommandLineJob`, a frame per task (`queue` is the pool) |
| `awsBatch` | An AWS Batch array job (`queue` the job queue, `image` the job definition) |
| `azureBatch` | Azure Batch tasks added to the job named in `image` |
| `gcpBatch` | A Google Cloud Batch job (`image` the container, `queue` the location) |
| `kubernetes` | An indexed Job (`image` the container, `queue` the namespace, `mounts` what its container mounts); tried live on a kind cluster, see below |

`computePlan job` shows what would run (command lines, or the submission file and the command that submits it;
`-tasks` lists the tasks). `computeRun job` runs it and waits.

Nothing has to be saved before a run, and a run saves nothing. Each run has a folder of its own,
`compute/<job>/<time>/` in the project (the job's name in lower case; the time is UTC, `YYYYMMDD-HHMMSS`), and writes into it:

- a copy of the scene as it is at that moment, unsaved work included, named as the scene is (`untitled.ma` for a
  scene never saved). The tasks open this copy. The scene's own file, its name and its unsaved state are left alone;
- `run.json`: the job, the mode, when it started and finished, the copy's path and its SHA-256, the file the scene
  came from (`source`) and whether it had unsaved changes, the references loaded, the tasks, and each task's exit
  code;
- a log per task.

The folders are kept, so the exact scene behind a render or a cache is the copy in its run's folder; `computePlan
-runs job` lists a job's runs, oldest first. Nothing removes them: clearing old runs is by hand.

A task that opens a run's copy works as if it had opened the scene the copy was taken from (`aztek --batch` does this
for any file that has a `run.json` beside it naming it): the project is the run's, the scene carries the first
scene's name, and textures are looked for from the first scene's folder. A reference written by name alone, beside
the first scene, is not found from the copy's folder: the task's log has a warning for it, then it is loaded from the
first scene's folder with the scene's changes to it, and the task fails if it still can't be found. So a render is
named and files land exactly as they would from `outputRun` in the session. The copy is never written to. Opened by
hand in the interface it is a plain scene, and such a reference is then missing.

A render can name that copy in its images. With `sceneInMetadata` on (an `azRenderOut` attribute, off unless set),
every EXR a run's task writes for that node carries two text attributes in its header: `aztek:scene`, the path of the
run's copy of the scene as `run.json` has it (the path on the machine that started the run), and
`aztek:sceneSha256`, the SHA-256 of the file the task opened. Any program that lists an EXR's header shows them.
`imageScene file.exr` reads them back: the path, the hash, and how the file at that path stands now (`same` when its
hash is still the image's, `changed` when it is not, `missing` when there is no file there); it returns nothing for
an image that names no scene. The pixels are the same with the option on or off. It is a run's only: `outputRun` and
Run on an output's node render from the session, where there is no copy, so they write no attribute and log a
warning; so does a run whose dispatcher names a `scene` of its own. The 8 bit formats have no place for it and get a
warning too.

Three attributes of the dispatcher say where things are as the machines that run tasks see them: `program` (the
aztek program; empty, this one's path), `remoteProject` (the project's folder, when it is mounted under another
path there; the copy's path and the scene's name are translated) and `scene` (a file already there, to run in place
of a copy: no copy is written and what has changed in the session since is not in it).

`computePlan -write folder job` writes the copy, `run.json` and the submission files into a folder, ready to submit
by hand; it is not listed as a run.

Tested here: local, the plans of every mode, `computeTask`, the scene named in an image by a real local run, and a script and a cache in one job run by the built
program, each task a process. The queue and cloud modes write what their tools document.

Run live (15/12/2026):

- `mpi`, under Open MPI 4.1.6's own `mpirun` on this machine (`crates/aztek_host/tests/live_mpi.rs`, with
  `AZTEK_BIN` set and `mpirun` on the PATH): two ranks sharing a stage of two scripts and a cache in four tasks, a
  second `mpirun` for the stage after, the unsaved work in every task's copy; four ranks on one host given
  `localhost`; a rank whose script fails, which fails its `mpirun` and keeps the next stage from starting; no
  `mpirun` at all, which is a failed run (exit 127) and leaves the session as it was. Open MPI refuses to start as
  root unless `OMPI_ALLOW_RUN_AS_ROOT=1` and `OMPI_ALLOW_RUN_AS_ROOT_CONFIRM=1` are set; Aztek passes no flag of
  its own for it, so the variables are set where Aztek is started. When one rank fails, `mpirun` ends the others, so
  the tasks still to come in that stage are not run either. With no `hosts`, the ranks go where `mpirun` puts them
  (an allocation it is given, or this machine's cores); more ranks than this machine's cores need `hosts` set to
  `localhost`.
- `slurm`, against a Slurm cluster of this one machine: see "Slurm, live" below.
- `kubernetes`, against a kind cluster of one node on this machine: see "Kubernetes, live" below.
- `deadline`, `awsBatch`, `azureBatch` and `gcpBatch` have only been generated and run against stand-ins for their
  tools; none has been submitted to a live queue or cloud. None of them can be stood up here: they are paid services
  or, for Deadline, a program that needs its publisher's installer and licence.

`tools/ui_checks/mpi_run.py` does it from the interface under Xvfb on two screens, with xdotool: Run from the job's
menu in `open_mpi_on_this_machine`, twice, then Show Plan and Run in `more_ranks_than_hosts`, whose hosts do not exist
here, which fails with an error line and leaves Aztek and the scene as they were. A run started from the interface
holds it until the job ends, as `computeRun` does for every mode.

![Two screens: open_mpi_on_this_machine after Run on mpiJob under a real mpirun](mantis-compute-mpi.png)

### Slurm, live

`slurm` mode has been run against a real Slurm (23.11, as Ubuntu 24.04 ships it) on 15/12/2026:
`tools/slurm/local-cluster.sh start`, as root, makes this machine a cluster of one node (`slurmctld`, `slurmd`, and
`slurmdbd` with MariaDB, since that Slurm holds every job back as `InvalidAccount` without accounting) and adds an
account for the user; `stop` ends the daemons, `status` is `sinfo` and `squeue`. Settings already in `/etc/slurm` are
left alone.

With it, Run on a job in `slurm` mode:

- writes the sbatch files into the run's folder and submits them from there, and returns once the cluster has them.
  Nothing waits for the tasks: they run on the cluster's nodes, each opening the run's copy of the scene, and each
  writes its log beside it (`job-0.log`, `job-1.log`, ... numbered as the tasks are).
- names the jobs: `run.json` has `submitted`, the ids a stage, and the Script Editor has a line `job: submitted to
  Slurm as jobs 12, 13; it runs there, and squeue -j 12,13 follows it`. `exitCodes` is the submission's, `[0]`.
- keeps the order on the cluster: the second stage starts only when every task of the first has ended well. When one
  fails, the stages after it are cancelled by Slurm and never run (`sacct` shows `FAILED`, then `CANCELLED`).
- says why when the cluster refuses: `job: the submission failed (exit 1): sbatch: error: Batch job submission
  failed: Invalid partition name specified. Logs: ...`, from the submission's own words. A stage refused after
  others were queued cancels those again, so no half job is left running.

`crates/aztek_host/tests/slurm_live.rs` runs these against the cluster when `AZTEK_BIN` names the built program and
`sinfo` shows a node up; elsewhere it passes without doing anything. The scenes `a_job_for_a_local_slurm`,
`a_slurm_job_that_fails_half_way` and `a_slurm_partition_that_is_not_there` in the Compute examples are the same
three cases.

### Kubernetes, live

`kubernetes` mode has been run against a real Kubernetes (1.32.2 in kind 0.27.0, one node in Docker) on 15/12/2026.
`tools/kind/local-cluster.sh start [folder ...]`, as root, starts Docker if it is not running, fetches kind and
kubectl when they are missing, and makes the cluster `aztek`, its node mounting the folders given at the same paths
(by default this repository and `/var/tmp/aztek-k8s`); `image` builds `aztek-task:local`, Ubuntu 24.04 with the
libraries the program's bundle does not carry, and loads it into the node; `stop` deletes the cluster; `status` lists
the node and Aztek's Jobs. The program is not in the image: it is mounted.

The machine this was tried on refuses a negative `oom_score_adj` even to root (it has no `CAP_SYS_RESOURCE`), and
Kubernetes gives its own pods -998, so no pod started there, the control plane's included (`can't get final child's
PID from pipe: EOF` from runc). Where that is so, the script wraps the node's runc in `tools/kind/runc-clamp`, which
raises a negative `oomScoreAdj` to 0 before runc reads it. It changes how likely the system is to end those processes
when memory runs out, nothing else.

A container starts with none of this machine's surroundings, so the dispatcher says what each task's container
mounts: `mounts`, comma separated, each `source:path`, a source that starts with `/` a folder of the node (hostPath)
and any other a PersistentVolumeClaim's name; a folder alone is mounted at its own path. `<program>` is the program's
folder and `<project>` the project's, mounted where the tasks look for them (at `remoteProject` when it is set). With
`program` empty, a job in this mode names the bundle's `AppRun` rather than the program inside it, since that sets up
the bundle's Python and libraries.

With it, Run on a job in `kubernetes` mode:

- makes an indexed Job a stage from the run's folder, named by the job and the run (`job-20261215-082149-0`), so a
  second run is Jobs of its own; a Job's spec cannot change once made, so `kubectl apply` of a second run under the
  same name was refused. Each Job has the label `aztek-job` with the job's name and `backoffLimit: 0`: a task that
  fails is not tried again.
- waits for each stage but the last to be complete before it makes the next, and returns once the last is made.
  `run.json` has `submitted`, the Jobs' names, and the Script Editor has a line `job: submitted to Kubernetes as Jobs
  job-...-0, job-...-1; it runs there, and kubectl get jobs -l aztek-job=job follows it`.
- has each task write its log beside the run's copy of the scene (`job-0.log`, `job-1.log`, ... numbered as the tasks
  are) and print it again, so `kubectl logs` shows it too.
- stops at a stage that fails: the stages after it are never made, and the error says `a task failed, so the stages
  after it were not submitted`.
- stops at a task's container that cannot start (an image the node does not have and cannot fetch, which Kubernetes
  would wait for for ever): the Job is deleted and the error gives the reason (`ErrImagePull: ...`).
- stops when the cluster does not answer, or the Job is deleted from outside, three looks in a row (about two minutes
  with the server gone): `the cluster stopped answering, or the Job was deleted`.
- says why when the cluster refuses: `job: the submission failed (exit 1): Error from server (NotFound): namespaces
  "no-such-namespace" not found`.

Run holds the interface while the stages before the last run, as `gcpBatch` does; a job of one stage returns as soon
as its Job is made. Each of these leaves the session and the scene as they were.

`crates/aztek_host/tests/k8s_live.rs` runs these against the cluster when `AZTEK_BIN` names the built program and
`kubectl get nodes` shows a node Ready; elsewhere it passes without doing anything. The projects are made under
`/var/tmp/aztek-k8s` (`AZTEK_K8S_DIR`), which the node mounts. The silent cluster is tried by pausing the node's
container, only with `AZTEK_K8S_PAUSE=1`. The scenes `a_job_for_a_local_kubernetes`,
`a_kubernetes_job_that_fails_half_way` and `kubernetes_turns_a_job_away` in the Compute examples are the same cases,
and `tools/ui_checks/kubernetes.py` runs the first and the third from the interface.

![Two screens: a_job_for_a_local_kubernetes after Run on job; the cluster ran the cache's three tasks, then the script](mantis-compute-kubernetes.png)

![Two screens: kubernetes_turns_a_job_away after Run on onNoImage; the error line says the container cannot start](mantis-compute-kubernetes-refused.png)

## Compositing

The Compositing context (since 17/12/2026) is a network of images: read from files at the top, worked on down the
wires, written at the bottom. An image goes from node to node down a message wire, from the `message` of the node that
gives it into the `input` of the next (a Merge has a `background` and a `foreground`), so the network is plain nodes and
connections that `.ma`, `.aza` and `.azb` hold as they hold any other; the reference, which does not know these types,
keeps them as unknown nodes. Working type names, kept in `crates/aztek_host/src/comp.rs`:

| Node | What it does | The line under it |
| --- | --- | --- |
| Read (`azCompRead`) | An image from a file, or a frame of a sequence (`plate.####.exr`, `%04d`, `<f>`; `frameOffset` added). Every channel of an EXR, so a render's AOVs come in as layers (`diffuse.R`); the colour of a PNG, JPEG, TIFF or HDR, made linear from sRGB where it is 8 or 16 bits. A name that is not a full path is looked for beside the scene, in the project, in its images, then where a file texture's image would be found. | The file's name, or `no image yet` |
| Merge (`azCompMerge`) | The foreground (A) put on the background (B) by `operation`: over, under, plus, minus, multiply, screen, difference, max, min, in, out, atop, faded in by `mix`. The result is B's size; B's other channels go through. No foreground: B as it is. | The operation, and the mix when it is not 1 |
| Grade (`azCompGrade`) | The colour's blackpoint and whitepoint taken to lift and gain, then multiply, offset and gamma, each a colour; `clampBlack`, `mix`. Alpha and the other channels go through. | What is not neutral: `gain 2`, `gamma 1 2 3` |
| Transform (`azCompTransform`) | Moved (pixels, y up), turned (degrees) and scaled about the middle or a centre given, every channel, filtered. The image keeps its size; what comes in from past the edges is clear. | `move 10 0, turn 5, scale 0.5` |
| Blur (`azCompBlur`) | A soft blur `sizeX` by `sizeY` pixels across, every channel; past the edges the edge pixels go on. | `4 pixels` |
| Keyer (`azCompKeyer`) | A new alpha from the colour: a green or blue backing taken away (with despill), or the dark parts by brightness, smooth between `low` and `high`; the colour premultiplied. | `green taken away` |
| Shuffle (`azCompShuffle`) | One layer's channels copied into another: `diffuse` into `rgba` so the rest of the network works on an AOV, a channel alone (`Z`, `A`) as grey, or the picture kept aside as a layer of its own. An unknown layer is an error that lists the ones there are. | `diffuse into rgba` |
| Write (`azCompWrite`) | The image wired in written for each frame of its range (the time slider's, or `startFrame` to `endFrame` by `byFrame`): `.exr` (every channel or the main picture, half or full floats), `.png`, `.jpg` or `.tif` in sRGB. A name that is not a full path goes under the project's images; empty is `<node>.####.exr` there. | `writes out.####.exr`, then what its last run did |

Tab makes any of them; a new node takes the image of the compositing node selected (a Merge the first two selected,
as background and foreground). A wire dragged from one node onto another feeds it; onto a Merge, a menu asks whether
the image goes in as the background or the foreground. A wire that would bring an image round into a node it comes
from, or out of a Write, is not offered. The Write's button is Run; its menu also has Write This Frame.

`compRun` writes Write nodes: each frame of the node's range, or of `-frame` or `-frames`, and returns the files.
Each frame is worked out at its own time, so a keyed move, mix or grade takes the frame's values; the time is put
back after. `compInfo` says what the image at any node holds at a frame: its size, its layers (`-layers`), its
channels (`-channels`), or one pixel's RGBA (`-pixel "x y"` from the bottom left). Both are Aztek's own. The image
operations are in `crates/aztek_comp`, which knows nothing of the scene; they run on the processor, spread over its
cores.

Nothing a network asks for ends Aztek. A file that is not there or is not an image, a layer the image does not have,
a node with nothing wired in, a Read with no file, two nodes wired round into each other, a file type Aztek does not
write, a folder where the file should go, a frame that would need more memory than is free (refused before it is
made, with both numbers): each stops the run at that frame with a line in the Script Editor that names the node and
says why, and the Write's line in the Context View says it too (`frame 1 failed: card: .../card.exr is not there`). A
fault inside an operation is caught and said the same way. What was written before stays, and a frame is written
beside its name and moved into place only once it is whole, so a failed write leaves the file that was there as it
was. Running the same frame twice writes the same file.

For now the frames are worked out in Aztek's own process, one after the other, so a long range keeps the window
busy until it is done; a Write's Run in a worker process, with progress and Cancel, is the next slice (plan item 8.1b),
then a Read that takes Harold's images straight from a Compute render node, the picture at any node shown in the
Context View, and the operations on the graphics card.

The example, `a_boat_for_the_bay`, shoots a toy steamboat (a gridded hull, a deck of planks, a cabin of wood, a
rusty funnel, a canvas sail, a chequered flag and a life ring) on a green stage under a sky dome and a warm sun.
Its network keys the green away, warms the boat to an evening bay (the lighthouse example's own picture), sails it
across in 48 frames with a little rock, lays a soft shadow of it on the water (its alpha squashed onto the waterline,
blurred, shuffled into the colour, graded into a darkening and multiplied in) and writes a postcard a frame. The two
plates it reads, `boat_on_green.png` and `lighthouse_bay.png` in `examples/mantis/sourceimages/`, are rendered by
Harold from the repository's own scenes by `examples/tools/make_compositing_plates.mel`. Its gallery picture is the
network's own output at frame 24 (`picture: comp` in its `.txt`, made by `make_example_thumbnails.sh`). The unit scenes
in `tests/unit_scenes/compositing/` each test one node, and one, `a_network_that_cannot_be_written`, holds what
goes wrong.

## Machine Learning

A model is a model: one node type, `azModel`, stands for any of them. Its `source` is a name from the catalog, a
repository on Hugging Face (`owner/name`), or a file or folder on disk. `modelLoad node` reads the file's header and
fills in what it is (`kind`, `architecture`, `summary`: parameters, size, format) without loading it. safetensors and
GGUF files are read; any safetensors file can be inspected whatever it holds.

No model comes with Aztek. `modelCatalog` lists the ones offered, each a click in the context's menu or the Download
button on its node: `modelFetch name` (or `-node node`) downloads into the user folder's `models/` (or `AZTEK_MODELS`),
picks up where a broken download stopped, and reports progress on the node. The catalog as of 12/12/2026 is four small
chat models, all Apache-2.0 by their publishers' model cards read that day: SmolLM2 135M and 360M, Qwen2.5 0.5B and
TinyLlama 1.1B.

A download says how far it is. While it runs, whether a node's Download button or a script started it, the Script
Editor gets a comment line about every two seconds with the model's name, what is here out of the whole model (all
its files together) and the percentage, and the node shows the same under its name:

    // modelFetch: SmolLM2 135M Instruct (smollm2-135m): 96 MB of 271 MB, 35% //
    // modelFetch: SmolLM2 135M Instruct (smollm2-135m): downloaded, 271 MB in /home/me/aztek/models/HuggingFaceTB--SmolLM2-135M-Instruct //

The lines keep coming until the end. The last one says it is downloaded and where, that it was already here (nothing
is fetched twice), or, as an error line, that it failed and why; a download asked for again carries on from what is
on disk and counts it. A server that gives no sizes gets the amount alone. When a download is done a small window says
the model downloaded successfully; it stops nothing and goes with OK. A node that asked (`-node`, or its button) has
its `file` set to the model's folder as soon as the download is done, with no further click or command, and its
Download button gives way to Read: the host's idle step does it, so the Context View need not be open. `-wait` writes the same
lines when it returns. `modelFetch -status name` still answers in one line.

A download is done by a worker process, the same `aztek-ml-worker` that does the runs, never in Aztek's own: a server
that never answers, a disk that fills or an error inside the download cannot end Aztek or stop it being worked in.
Each download has a worker of its own from start to end; it keeps no model loaded and ends no worker that keeps one.
While a download goes, the node's button reads Cancel (`modelFetch -cancel -node node`, or `modelFetch -cancel name`):
the worker is ended at once, what came stays on disk in the file's `.part`, the node's summary reads
`fetch cancelled`, and the Script Editor says

    // modelFetch: tester/slow-model: cancelled; asked again, it carries on from where it stopped //

Asked again, the download carries on from the `.part` and counts what was there. A worker ended from outside (the
system ends one when memory runs out), an error inside it, or one that stops for any other reason is a failed download:
one error line with the reason, `fetch failed: ...` in the node's summary, and nothing else changed. With `-wait`
the command's error says it and no line says it twice. A worker program that is missing is an error from `modelFetch`
itself that says where it looked. A download still goes on when its node is deleted or another scene is opened, as
before; when Aztek closes its worker ends with it and the `.part` is kept for the next time.

![A download under way in a worker, its node's button reading Cancel](mantis-ml-download-cancel.png)

![The same download after Cancel: the button reads Download again, the node says cancelled and the Script Editor says it carries on when asked again](mantis-ml-download-cancelled.png)

`tools/ui_checks/model_download.py build/Aztek/AppRun` checks it under Xvfb with xdotool: Download, Cancel a few
seconds in (its worker gone, one line, no error), Download again asking the server for the rest only, and the model
in the node's file at the end.

`azInfer`, wired to a model (`model[0]`), asks something of it: `mlRun node` runs it and the node shows how far it
is; `-wait` blocks, for scripts. What runs today, on the processor:

- text models of the llama and qwen2 families from safetensors: `prompt`, `system`, `maxTokens`, `temperature`, `seed`
  in, the answer in `text`;
- Stable Diffusion 1.x in the diffusers folder layout: `prompt`, `negativePrompt`, `width`, `height`, `steps`,
  `guidance`, `seed` in, a PNG at `outputFile` (see Where a picture goes). No picture model is in the catalog: none small enough was found under
  a licence as open as the text models', so name a repository in `source` (its licence is then yours to read).

A text answer is printed in the Script Editor. When a run that gives text is done, whether Run beside the node or
`mlRun` started it, with `-wait` or without, the answer is written as comment lines that start with the node's name, a
line for each line of the answer, as well as going into `text`:

    // ask: A hinge joint bends on one axis, like an elbow or a knee. //

A blank line of the answer is a line with the name alone, and an answer of nothing reads `the model wrote nothing`.
Each run prints its answer once, before the line that says the run is done. A text run reads no `outputFile`, asks
for no file and no folder, and writes none: `outputFile` is for pictures. A node whose `text` cannot be written
(locked, say) still has its answer in the Script Editor.

![Run on a question: the answer as a comment line in the Script Editor, with the node's name](mantis-text-answer.png)

Other kinds load and describe themselves and say plainly that nothing runs them yet. GGUF files are read, not run.

### Where a picture goes

A picture never lands in the folder Aztek is installed in or was started from. What `outputFile` holds decides:

- a full path (`/shots/wall/bricks.png`, `D:/shots/bricks.png`) is used as written;
- a name or a relative path (`bricks.png`, `walls/bricks.png`) goes under the project's `images` folder, the one
  its `images` file rule names, as the reference places a picture given a bare name;
- nothing goes to `ml/<node>.png` in that folder.

`mlRun -outputPath node` returns the full path and runs nothing. The folders on the way are made when the run starts.
The other outputs follow the same rule: a cache (`azCacheOut`) given a name goes under the project's `cache` folder,
a Real-Time build (`rtBuild -output`) given a name is a folder of the project, and a render given no folder goes to
the project's `images`, from `aztek -render` too. A script output (`azScriptOut`) writes where its own code says.

The unit scene `a_texture_from_words` uses it, and so does the sign of the example `the_smith_and_the_apprentice`: `bricks` writes `bricks.png`, and the wall's standard surface takes its
base colour from a file node that reads `images/bricks.png` in the project, so Run on `bricks` puts the texture on
the wall with nothing set by hand. When a picture's run is done, file nodes look at the disk again at once.

![The wall of a_texture_from_words with the picture on it, read from the default project's images folder; the picture here is a stand-in drawn by the check, not a model's](mantis-picture-on-the-wall.png)

![The same wall rendered by Harold through wallCam with aztek -render, started in an empty folder with no project named: the texture is found under the default project and the image is written to its images folder](mantis-picture-harold.png)

`tools/ui_checks/picture_project.py` checks it under Xvfb: started in an empty folder with no project set, the
project is the default one, the bare name goes to its `images`, the default project deleted under the running
program is made again, a picture written there shows on the wall, and nothing is written where Aztek was started.

### A copy or a publish

![Two screens: a_publish_of_a_cache_and_notes after Run With What It Copies and Run on dailies, which published v001 and v002](mantis-compute-publish.png)

`azCopyOut` copies what other outputs wrote. Wire outputs into its `after` (or drag a wire from an output's node onto
it and pick Start ... after ...) and it starts when they are done and copies what each wrote the last time it ran:
a render's images, a cache's file, what a script added to `azFiles`. A wait-for wired in passes on what it waited
for: the files it names and what the outputs wired into it wrote. `files` names more files (separated by `;`, a path
that is not absolute taken from the project's folder); `*` and `?` in a file's name match any letters and any one
letter, so `plates/*.exr` is every EXR in `plates`.

Everything goes to `destination`, a folder: a full path as written, a relative path from the project's folder, and
empty is `publish/<node>` in the project. With `versioned` on (the default) it is a publish:

- Each run goes into a new folder in the destination, `v001`, `v002` and so on, after the highest there, made by hand
  or not. Nothing published before is written to again.
- Beside the files is `manifest.json`: the output, the version, when, the scene, and for each file its `source`, its
  place in the version (`file`), its size in bytes and its SHA-256.
- The version is put together under a hidden name (`.<node>.part-<process>`) and named `vNNN` only once every file
  is in and the manifest written. A run that fails, or a task that is ended half way, leaves no version; a failed run
  removes its hidden folder. One ended half way cannot, so the next run of the node removes it: a hidden folder whose
  process is not running on this machine and in which nothing has been written for ten minutes (a publish going on
  from another machine into the same folder is left alone). Two runs that reach the same number at once both end
  well, one a number further on.

With `versioned` off it is a plain copy into the destination itself: a file of the same name is replaced, nothing
else is written, and each file is copied beside its place under a hidden name and only put in place once all of them
are copied, so a run that fails while copying replaces none.

`keepFolders` keeps each file's folders under the project's folder (`plates/a.0001.exr` stays in `plates/`); off,
every file goes into the one folder by its name. A file from outside the project goes by its name either way.

It is an error, and nothing is copied, when:

- an output wired in has not run in this scene and its files are not known (a cache's file that is there from an
  earlier session is taken where it writes): the message says to run them together (`outputRun geo pub`), in a job,
  or to name its files.
- a file named is not there, or a pattern matches nothing, or there is nothing to copy at all.
- two files would land on the same name (two `a.exr` from two folders with `keepFolders` off): both are named.
- a file would be copied onto itself, or onto a folder of its name, or the destination cannot be made.

What an output wrote is kept in the session by the scene (`File > New` and opening a scene forget it) and, in a job's
run, in the run's folder: each task writes `written/<output>/<first>_<last>_<by>.json` with the files it wrote, whole
under another name first so it is never read half written. The copy, one task after every task of what it copies,
reads them there, whichever process or machine wrote them, in the order of their frames. A dispatcher that names a
`scene` of its own has no run folder the tasks know, so there a copy finds only the files it names.

`outputRun` and `computeTask` return the copies. The line under the node says what it copies and where to
(`publishes 2 outputs to publish/dailies`, `copies 1 output to delivery`). The destination's folder button asks for a
folder and starts in it, making it if it is not there. Five unit scenes in `tests/unit_scenes/compute/` (`a_publish_of_a_cache_and_notes`,
`a_copy_into_one_folder`, `a_publish_as_the_last_task_of_a_job`, `a_publish_after_a_wait_for`, `copies_of_named_files`).
`aztek_host/src/copy_out.rs` holds it; `crates/aztek_host/tests/copy_out.rs` the tests, and
`tools/ui_checks/copy_out.py` presses Run, the node's menu and the destination's folder button under Xvfb with xdotool.

Run on the node copies what was written; its menu (right-click) also has Run With What It Copies, which runs every
output it waits for, straight or through a wait-for, then copies.

![Two screens: a publish as the last task of a job, after computeRun published the cache's three parts and the stamp](mantis-compute-publish-job.png)

### Browsing for a file a node writes

The folder button beside a file attribute in the Attribute Editor asks one of four things, and the attribute's
definition says which:

- a folder (`flags::FOLDER`): a folder, there or made when browsed for.
- a file its node writes (`flags::FILE_WRITTEN`): a file to save. Any name is taken, there or not, the button reads
  Save, and a name typed with no ending gets the kind's own (`.png`, `.abc`, `.usd`). A file already there is taken
  with no question, since choosing writes nothing: the node writes when it runs.
- a file its node waits for (`flags::FILE_AWAITED`): any name is taken, there or not, and the button reads Open.
- a file its node reads: a file that is there, to open, as before.

Before, every one of them asked for a file that is there, so the name of a picture not yet made could not be
accepted. The dialog starts in the folder the file would go to: what the attribute holds is worked out as the run
works it out (above), and where that folder is not there yet, in the nearest one above it that is. The path the
dialog gives is set on the attribute, in full. The project's folder for the kind (`images`, `cache`) is made if it
is not there, as a run makes it; folders under it are not.

| Node | Attribute | Asks for | Starts in | Offers |
| --- | --- | --- | --- | --- |
| `azInfer` | `outputFile` | a file to save | the project's `images` (or the written path's folder) | the name written, or `<node>.png`; PNG and JPEG |
| `azCacheOut` | `file` | a file to save | the project's `cache` | the name written, or `<node>.abc` or `.usd` by `format` |
| `azUsdOut` | `file` | a file to save | the project's `scenes` (or the written path's folder) | the name written, or `<node>.usd`; USD files |
| `azPlayblastOut` | `file` | a file to save | the project's `movies` (or the written path's folder) | the name written, or `<node>`; a movie's kinds for a movie |
| `azWaitOut` | `files` | any name | the project, or the first file's folder | |
| `azModel` | `file` | a file to open | the project, or the written path's folder | safetensors and GGUF |
| `azScriptOut` | `file` | a file to open | the project, or the written path's folder | MEL and Python |
| `azCopyOut` | `destination` | a folder | the destination, made if it is not there | |
| `azCopyOut` | `files` | any name | the project, or the first file's folder | |

![Two screens: the folder button beside Output File of bricks in a_texture_from_words asks for a file to save, in the project's images folder, with bricks.png, which is not there yet, ready to accept](mantis-file-save-picture.png)

![A cache with no file named: the dialog starts in the project's cache folder and offers the node's name as an Alembic file](mantis-file-save-cache.png)

![Two screens: a wait-for's file is taken under any name, here one that is not there yet, and the button reads Open](mantis-file-waited-for.png)

The reference's own nodes keep the dialog they had (a file node's image, an Alembic node's file): they read their
files. A render writes where the render settings say and a Real-Time build asks for its folder when Build... is
pressed, so neither has a file attribute. `aztek_host/src/file_browse.rs` answers the editor (`fileBrowse`),
`crates/aztek_host/tests/file_browse.rs` holds the tests, and `tools/ui_checks/file_browse.py` presses the buttons
under Xvfb with xdotool, types names and reads what was set.

### There is always a project

With no project opened the project is the default one: `default` in the folder `internalVar -userWorkspaceDir`
answers (`projects` in the user folder, or `MAYA_PROJECTS_DIR`), as the reference keeps one. `workspace -q -rd` gives
it on a fresh start, in the application, in `--batch` and in `-render`; before, it gave the folder Aztek was started
in. It is made with the reference's primary folders (`scenes`,
`assets`, `images`, `sourceimages`, `renderData`, `clips`, `sound`, `scripts`, `data`, `movies`, `Time Editor`,
`autosave`, `sceneAssembly`) and a `workspace.mel` naming them whenever it is not there: at every start, and again
when something is about to be written under it and it, or part of it, was deleted meanwhile. What is there is left
alone, a `workspace.mel` you changed included. `MAYA_PROJECT` and `workspace -openWorkspace` come before it, as
before. If it cannot be made (the user folder cannot be written), a warning says so at start and Aztek goes on;
the next thing written there fails with the folder's name. `aztek_host/src/default_project.rs` holds it, and
`crates/aztek_host/tests/default_project.rs` the tests.

### A run never takes Aztek down

A run is done by a worker process, never in Aztek's own: the program `aztek-ml-worker`, beside `aztek`. Aztek starts
one for a run, writes it the job (a line of JSON on its input) and reads what it says (how far it is, then the result
or the reason it failed). Aztek stays free to work in while it goes. Batch mode and `mlRun -wait` use the same
workers; `-wait` only stays until the worker is through. Runs started together each have a worker of their own, so
two nodes can run at once. When a run ends well its worker stays with the model loaded for the next run (see below);
a run that failed or was cancelled takes its worker with it.

Whatever happens to a worker is the end of that run and nothing more. The node's `status` says how it ended (`done`,
`cancelled`, or `failed:` and why), the Context View shows it under the node, and the Script Editor gets a line:

    // mlRun: bricks: done in 312 s, 5.5 GB of memory at most //
    // mlRun: longAnswer: cancelled //
    // Error: mlRun: bricks: the run failed: the system ended the worker, which it does when the machine runs out of memory (5.3 GB is free now) //

| What happens | What Aztek does |
| --- | --- |
| The run needs more memory than is free | It is not started. The error and the node's `status` say how much it needs, how much is free, and for a picture what one of half the size needs. `mlRun -force` starts it all the same |
| The machine runs out of memory during a run | The system ends the worker (on Linux the worker asks to be the first one ended). The run reads `failed: the system ended the worker ...` |
| An error inside the run | The worker says so; the run reads `failed: an error inside the run (...)`. The worker is then let go, so the next run starts clean |
| The worker stops for any other reason | The run reads `failed:` with the signal or exit code and the last thing the worker wrote |
| The worker never answers | Nothing ends it by itself: a picture can take an hour. Cancel ends it |
| Cancel on the node (its button while the run goes), or `mlRun -cancel node` | The worker is ended; `status` is `cancelled` and nothing is written |
| The node is deleted, or another scene opened, while its run goes | The worker is ended and its result dropped; it never lands in a node of the same name in another scene |
| Aztek closes or is ended | The worker's input closes and it ends at once, at work or kept idle: none is left behind |
| The worker kept with a model loaded is gone when the next run comes (the system ended it, someone did) | No error: the run is done by a new worker, which loads the model again |
| The worker program is missing or does not start | `mlRun` fails and says where it looked. `AZTEK_ML_WORKER` names another |

After a run that failed or was cancelled the scene is as it was but for `status`: `text` keeps what it had, and a
picture's file is either the whole new picture or the old one, never half of one (it is written beside its place and
given its name once whole).

![A run going in the Machine Learning context: the node's button reads Cancel and Aztek has made a cube meanwhile](mantis-ml-run-going.png)

![A worker ended from outside: the node says why, the Script Editor has the error, and Aztek and the scene are still there](mantis-ml-run-worker-ended.png)

How much memory a run needs is worked out from the model's files and the run's settings (`aztek_ml::estimate`) and
set against the memory free, counting the limit of a container or farm job Aztek runs inside. What counts is the
memory a run holds that cannot be given back: the weights as 32 bit numbers and what the network works in. A
picture's share grows with the square of its area. Measured on 14/12/2026 with Stable Diffusion 1.5 on the processor
(two cores, a guidance of 7.5 unless said), with the model kept loaded between runs as the worker keeps it, beside
what the estimate gives:

| Run | Held at most | Estimate |
| --- | --- | --- |
| SmolLM2 135M, 24 pieces of text | 552 MB | 770 MB |
| 128 by 128 | 3.74 GB | 4.0 GB |
| 256 by 256 | 3.91 GB | 4.3 GB |
| 384 by 384 | 4.50 GB | 4.9 GB |
| 448 by 448 | 4.73 GB | 5.2 GB |
| 512 by 512 | 5.63 GB | 5.9 GB |
| 512 by 512, guidance 1 | 4.98 GB | 5.7 GB |

Before a model was kept loaded each part of a picture model had the memory to itself, and the same runs held 3.39,
3.46, 4.11, 4.72, 5.51 and 4.46 GB. Now the largest part stays from the first picture on and the two small parts
come on top of it, so a picture holds up to 0.5 GB more at its most; at 448 by 448 and over, with guidance, it holds
about what it did. Between runs the kept worker holds 3.3 GB.

![The picture model at work on a wall's texture at 384 by 384, after 512 by 512 was refused for want of memory: step 2 of 8, Cancel on the node, the refusal's numbers in the Script Editor](mantis-ml-picture-run.png)

In that picture, taken before a model was kept loaded, the machine had 5.4 GB free. Run on `bricks` at 512 by 512 was
refused (`it needs about 5.9 GB of memory and 5.4 GB is free. A smaller picture needs less: 256 by 256 about 3.6 GB`,
which reads about 4.3 GB today); at 384 by 384 and 8 steps it was done in 221 seconds and held 4.1 GB at most.

Sizes over 512 by 512 were not measured (the machine had 5.8 GB); the estimate for them follows the same curve. The
estimate is a guard, not a wall: where it is wrong on the high side, `-force` runs the run, and a run that does
run out of memory ends as the table above says.

`tools/ui_checks/model_run.py build/Aztek/AppRun` checks Run, Cancel, a worker ended from outside and a run left
alone, under Xvfb. It needs no model from outside: `aztek-ml-worker --small-model folder` writes a very small one.

### A model stays loaded between runs

The worker of the last run that ended well is kept, idle, with its model loaded. The next run of the same model
(the same folder, its files unchanged, from any node, in this scene or another opened since) goes to that worker and
starts at once, and the line that says the run is done says so:

    // mlRun: first: done in 4.0 s, 555 MB of memory at most //
    // mlRun: second: done in 3.3 s, 541 MB of memory at most, the model was loaded already //

The line under the model's node in the Context View starts with `loaded` while a worker holds it. `mlRun -loaded` names
what is kept (`folder|kind|megabytes held|process id of the worker`, nothing when nothing is), and `mlRun -unload`,
or Unload in the model node's right-click menu, ends the worker and gives its memory back.

![Two questions on one model, run one after the other: the second run's line says the model was loaded already, and the model's node reads loaded](mantis-ml-model-kept.png)

![The model node's right-click menu while a worker holds it: Read and Unload](mantis-ml-model-unload.png)

In those pictures SmolLM2 135M answered `first` in 4.0 seconds and `second`, on the worker that was kept, in 3.3
(two cores, 48 pieces of text each): a model that small loads in under a second, so little is won. With the 1.5
picture model the first picture of 128 by 128 and 2 steps took 10 seconds and the second 7.5.

One worker is kept. It is ended:

| When | What happens |
| --- | --- |
| A run of another model starts | The kept worker is ended first, so its memory is free for the new model. The new run's worker is the one kept afterwards |
| The machine's free memory falls under a mark (an eighth of its memory, no less than 512 MB and no more than 2 GB), looked at every two seconds | The kept worker is ended and a line in the Script Editor says so, with what it held and what was free |
| The system ends it (on Linux a worker asks to be the first process ended when memory runs out, idle or not) | Nothing is said: nobody was waiting for it. The next run loads the model again |
| `mlRun -unload`, or Unload on the model's node | It is ended. A run that is going is left alone |
| The run it is given is cancelled or fails | It is ended, as any run's worker is |
| Aztek closes | It ends with Aztek |

What is kept of a text model is the whole model. Of a picture model it is the largest part, the network that takes
the noise out (3.3 GB of the 1.5 model as it runs): the two small parts are read for each picture and let go again.
What a kept worker holds counts as free for the next run's memory check: it is that run's own model, or it is let go
for it. When a run is over the worker hands what it worked in back to the system (on Linux with the GNU C library it
asks the allocator to), so that idle it holds its model and little else.

A model whose files changed on disk (fetched again, replaced) is read again, never answered from what was loaded.

`tools/ui_checks/model_keep.py build/Aztek/AppRun` checks it under Xvfb: two runs on one worker, Unload from the
menu, a kept worker ended from outside, and no worker left when Aztek has closed.

### The learned deformer

`mlDeformerTrain fast slow rootJoint` learns what a slow deformation does that a fast one does not. `fast` is the mesh
as it deforms cheaply (skinned), `slow` the same mesh as it should look (muscles, a simulation, corrective shapes).
The command walks the animation (`-time "first:last"`, `-by`), takes each frame's joint rotations and the difference
between the two meshes, reduces the differences to `-shapes` shapes, and trains a small network (`-hidden`, `-epochs`,
`-seed`) from pose to shape weights. The result is an `azMLDeformer` on the fast mesh that holds the model in the
scene file: no file beside the scene, nothing to install (`-file` also writes it out as safetensors). It returns the
node, the error left on the poses it learned, and how many poses and shapes it used.
Everything in it is Aztek's own code; nothing is downloaded.

### The smith and the apprentice

`examples/mantis/machine_learning/the_smith_and_the_apprentice.ma` (since 16/12/2026) puts the context's parts in one
yard. Two smiths strike two anvils together, four blows in 96 frames. The master's hammer arm is the slow one: a capped
cylinder of 2,306 points skinned to shoulder, elbow, wrist and hand, with two clusters in front of the skin, a biceps
that swells as the elbow folds and a forearm that tightens on the blow. The apprentice's arm is the same mesh on plain
skin with `learnedSwing`, an `azMLDeformer` that `make_mantis_examples.mel` trains from the master's arm while the two
stand in one place (96 poses, 10 shapes, off by 0.0008 on the poses it learned; about a second on two cores). His
joints take the master's rotations and his chest joint then stands him at his own anvil, so the deformer plays the
swelling back from the joints alone. Set `learnedSwing.envelope` to 0 to see the plain skin. Each anvil is placed
where its smith's hammer comes down at the first blow.

Two questions stand ready on models that are not downloaded, as none comes with Aztek: `advice` asks SmolLM2 135M
what a master tells an apprentice about the swing (Download on `smol`, then Run on `advice`), and `signPainting` asks
a Stable Diffusion 1.5 repository (its licence is the publisher's) for the sign over the yard, writing
`images/smithy_sign.png` in the project, which the sign's file node reads: Run on it puts the picture on the sign.
Until then the sign is the colour of a missing texture and the Script Editor says the texture is not found. The yard
is brick, cobbles, rusty iron, bark, planks and wood from `sourceimages/`, a noise on the glowing coals (emission), a
fractal on the aprons and a checker on the caps, plain colours on the rest, under the orchard sky, a sun and the
coals' light.

`the_smith_and_the_apprentice_strikes` in `mantis_examples.rs` checks it: over twelve frames the apprentice's arm is on
average within a tenth of the distance from the master's that the plain skin is (0.0005 against 0.021 on
16/12/2026; the test asks for more than 0.01 from the plain skin), both hammers are over their anvils' faces and meet them at frames 12, 36, 60 and 84 and never go into them; the
wrong ways: a jump to the last frame and back first, played twice, `mlRun -wait signPainting` with no model (it fails
with the reason and the scene keeps its nodes), and saved half way after an envelope set and undone, then opened and
played again.

![Two screens: the smiths at the first blow, and the Machine Learning context with the two models, their questions and the learned deformer on the apprentice's arm](mantis-example-smith.png)

### A training never takes Aztek down

The training is done by a worker process, as a run is: the same program, `aztek-ml-worker`, with a worker of its own
for each training. Aztek reads the scene (it steps through the frames and writes each pose to a file as it goes, so
it never holds them all), hands the file to the worker, and reads the model the worker writes. The arithmetic is in
a crate of its own with no scene in it (`aztek_mldeform`), which the scene and the worker both use; the same poses,
settings and seed give the same model to the last bit wherever it is trained.

The command stays until the training is done and returns what it always did, so scripts and batch runs are as they
were. With `-background` it returns the deformer's name at once and Aztek stays free to work in:

- The deformer is on the fast mesh at once, with no model: the mesh goes through it as it came.
- The line under it in the Context View says how far the training is (`training: pass 212 of 600`), and its button
  reads Cancel. `mlDeformerTrain -cancel node` does the same.
- When the worker is through, the model lands in the deformer (one undo step), its `status` reads
  `trained: 29 poses, 1 shape, off by 0.002322`, the line under it `trained, off by 0.002322`, and the Script Editor
  gets a line.

Train Learned Deformer in the Machine Learning context's Tab menu trains in the background (select the fast mesh, the
slow mesh and the root joint first).

![The Tab menu of the Machine Learning context with Train Learned Deformer under the pointer, the fast mesh, the slow mesh and the root joint selected](mantis-ml-train-menu.png)

![A training going: the new deformer says pass 211 of 600, its button reads Cancel, and Aztek has made a cube meanwhile](mantis-ml-train-going.png)

    // mlDeformerTrain: mlDeformer1: trained in 18 s, 14 MB of memory at most: 120 poses, 2 shapes, off by 5.17369e-05 //
    // mlDeformerTrain: mlDeformer1: cancelled. The deformer holds no model and its mesh goes through as it came //
    // Error: mlDeformerTrain: mlDeformer1: the training failed: the system ended the worker, which it does when the machine runs out of memory (5.3 GB is free now). The deformer holds no model and its mesh goes through as it came //

| What happens | What Aztek does |
| --- | --- |
| The training needs more memory than is free | It is not started. The error says how many poses of how many points, how much they need, how much is free, and what every second pose would need. `-force` trains all the same |
| The machine runs out of memory, an error inside the training, the worker stops for any other reason | Waited for: the command fails with the reason and nothing in the scene has changed. In the background: the deformer's `status` reads `failed:` and why, and the Script Editor has an error line |
| The worker never answers | In the background, Cancel ends it. Waited for, the command stays (see what is left, below) |
| Cancel on the deformer, or `mlDeformerTrain -cancel node` | The worker is ended; `status` is `cancelled` and the deformer keeps no model |
| The deformer is deleted or undone, or another scene opened, while it trains | The worker is ended and its model dropped |
| Aztek closes or is ended | The worker's input closes and it ends at once |
| A model is kept loaded by another worker | It stays loaded: a training ends no kept worker, and is not kept itself |
| The worker program is missing or does not start | The command fails and says where it looked; nothing has changed |
| The file asked for with `-file` cannot be written | Said before anything is trained |
| A frame range and step that give fewer than 2 poses, or more than 100,000 | Said before any frame is read |
| A scene saved while it trained is opened again | The deformer says `not trained: its training did not finish` and passes its mesh through |

![A training's worker ended from outside: the deformer says why, the Script Editor has the error, and Aztek and the scene are still there](mantis-ml-train-worker-ended.png)

![A training left alone: the model has landed, the deformer says how far off it is, and the Script Editor has the line](mantis-ml-train-trained.png)

In those pictures (`a_training_to_cancel`, the worker slowed so that a training lasts) three trainings were started
one after the other from the Tab menu: the first cancelled by its button, the second's worker ended from outside, the
third left alone. Each made a deformer of its own on the fast mesh, after the one before.

A deformer left without a model by a training that failed or was cancelled changes nothing: delete it, or undo the
command that made it. The poses and the model pass through a folder of the training's own under `aztek-ml-train` in
the system's folder for such files (`AZTEK_ML_TRAIN_DIR` names another), removed when the training ends whichever way;
one left by an Aztek that was ended meanwhile is cleared a day later, by the next training.

The memory a training needs is worked out from the poses, the points and the settings
(`aztek_mldeform::memory_needed`): the poses are held twice, every pose is set against every other, and the shapes
and the model come on top. A thousand poses of a hundred thousand points come to about 4.6 GB. Measured on
14/12/2026 on two cores: 200 poses of 55,402 points held 515 MB at most against an estimate of 617 MB and took 5.4
seconds with 50 passes, after 0.7 seconds of reading the poses, during which Aztek waits; 120 poses of 1,970 points
with 20,000 passes held 14 MB and took 18 seconds. A file given to `-file` as a full path is used as written; a name
or a relative path goes under the project's `data` folder.

`tools/ui_checks/model_train.py build/Aztek/AppRun` checks it under Xvfb: the entry in the Tab menu, a cube made while
a training goes, Cancel, a worker ended from outside, and a training left alone whose model lands.

## Real-Time

A graph of small nodes that is worked out every step while it plays. Each node gives one number, `out`, wired into
another node or into any attribute of the scene with an ordinary connection: a translate, a light's intensity, a
deformer's offset, a material's colour channel. Nothing else changes: the scene is the scene.

| Group | Nodes |
| --- | --- |
| Inputs | `azRtTime`, `azRtKey`, `azRtAxis` (two keys as -1 to 1), `azRtMouse` |
| Generators | `azRtWave` (sine, triangle, saw, square, noise), `azRtPulse` (a beat at a tempo), `azRtRandom`, `azRtClone` (copies of an object in a line, grid or circle, moved as a wave) |
| Numbers | `azRtMath`, `azRtRemap`, `azRtSmooth`, `azRtSpring`, `azRtEnvelope`, `azRtIntegrate` (speed into position) |
| Logic | `azRtCompare`, `azRtSwitch`, `azRtCounter`, `azRtLatch`, `azRtTimer`, `azRtDistance` |

`rtPlay` starts it and `rtStop` (or Escape) ends it and puts the scene back as it was: values the graph wrote over,
copies it made. In the Context View, Play is a button at the top left of the Real-Time context, always in view; it
reads Stop while the graph plays, whatever started it (the button, the menu, a script, the `RealTimePlay` runtime
command). Build... stands beside it. While it plays the keys and the pointer are the graph's (`rtInput` says the same from a script) and
`rtStep -dt seconds -count n` moves it on by hand, which is how the tests run it. Undo records nothing during play. Opening a scene or
making a new one while the graph plays stops it first, on the scene it plays in, so nothing of the play carries over
and undo is on again. Saving or exporting while it plays stops it too, with a line in the Script Editor, so the file
holds the scene as it rests and not the copies and values of the play.

`rtBuild -output folder` (the Build... button, or Build... in the context's menu) writes a build: a folder with a launcher named for it, the
scene, and the program that plays it. The launcher runs `aztek --play scene.ma`: a bare window through the scene's
first camera that is not `persp`, textured, no menus or panels, the graph playing, titled with the build's name. `-noRuntime` leaves the program out for
machines that have Aztek. A build is that folder, not one compiled file. Every picture the scene reads (a `file`
node's or an `aiImage`'s, every tile of a `<UDIM>` or `<uvtile>` name) is copied into `textures/` in the build and the
build's scene names the copy, so the build looks the same on a machine that has none of the files; two different
pictures of one name go into a folder named for the node. A picture that cannot be found keeps its path and is a
warning in the Script Editor. The open scene keeps its own paths.

### A complete game

`examples/mantis/real_time/catch_the_falling_fruit.ma` is a whole game made of the graph alone, in an orchard. A and D
move a crate of planks; an apple, an orange and a pear fall from the trees, each from a place picked at random; one in
the crate counts and falls again from a new place, and the fruit falls faster with each one caught. Three on the
grass and the game is over: the fruit and the crate stop, the three hearts are gone, and a chequered flag springs up.
R starts it again. A bar grows with the score on a spring, the crowns sway on a noise, and a line of leaves drifts
over the grass. It is shaded throughout: grass, planks and bark from photographs, a ramp on the leaves and on the bar,
a noise in the orange's peel, a checker on the flag, plain colours on the rest, lit by a sky image of a citrus orchard
and a sun. The four images are CC0 from Poly Haven, in the examples' shared `sourceimages/` and credited in docs/MANTIS_ASSETS.md.
`rt_graph.rs` plays it: a player that follows the lowest fruit catches at least five, three left to fall end it, and R
starts it again.

![Two screens: the game playing through gameCam on the left, its graph on the right](mantis-fruit-game.png)

![The game as a build, in a window of its own, with the textures it carried](mantis-fruit-game-build.png)

`examples/mantis/real_time/knock_down_the_wall.ma` is a second game, a breakout in a castle courtyard, again made of
the graph alone (236 nodes). A and D move a cart of planks along the cobbles. An iron ball rolls between brick walls,
turns at the side walls, at the back wall, at the cart and at each brick it touches; a touched brick falls and scores,
and the ball rolls faster with the score. A ball the cart misses is served again from the cart and a life goes; three
and it is over (a dark banner rises behind the wall). All 21 bricks down and it is won (a chequered banner). R starts
again. The ball's direction on each axis is the count of its turns, odd or even (`azRtCounter`, a modulo and a
remap); its position is an `azRtIntegrate` held between the walls; each brick is a distance, a latch, a reach that is
nothing once it is down or while the ball is served, and a compare. Cobbles, brick, planks and rust are photographs,
the towers a noise, the back row of bricks a checker, the roofs and the score bar ramps, the middle row and the rest
plain colours, lit by a clear sky image and a sun.
`rt_graph.rs` plays it: a cart that follows the ball misses nothing and wins inside 70 seconds of play; left alone it is
lost; R puts the wall back; steps of 0 to 1000 seconds keep the ball in the court; Stop puts the scene back.

![Two screens: the breakout playing through gameCam on the left, its graph on the right](mantis-wall-game.png)

![The breakout as a build, in a window of its own](mantis-wall-game-build.png)

`examples/mantis/real_time/three_laps_round_the_lake.ma` is a third game, a race, again made of the graph alone (103 nodes). Three
lights on a gantry over the line come on one by one and go out: the race is on. W drives, S brakes and backs at a
third of the speed, A and D steer, more the faster the car goes, so it turns on a circle of the same size at any speed.
The car keeps its speed on the asphalt, keeps 45 % of it on the grass and 12 % in the lake, and stops at the fence. A
lap counts at the line once the far side has been passed. The rival keeps to the inside lane at a steady pace, a
lap in about 5.9 seconds: three laps first and it is won (a chequered flag springs up beside the line), the rival's
three first and it is lost (a dark one). A board lights a blue lamp for each lap of ours and an orange one for each of
the rival's, and a clock hand goes round once a minute while the race is on. The crowd on the grandstand bobs and
jumps at each lap, the trees sway, the wheels turn with the way gone, the front ones steer and the shell leans. The
camera follows the car from behind with a little lag. R stops both cars at once and starts again from the grid.
The car's heading is a running total of turns; its direction is two `azRtWave` sines stood still (`frequency` 0) at
the heading's phase and a quarter on, which are its sine and cosine; where it is on the track is an `azRtDistance` to
the middle. The rival's place is the same two sines of its own running total, at a radius of 11. Asphalt, grass,
planks, wood, bark, fabric and rust are photographs, the kerbs, the line, the car's stripe and the win flag checkers,
the hay and the rocks noise, the trees ramps, the cars, the crowd, the lamps (lit by emission) and the water plain
colours, lit by a clear sky image and a sun. `asphalt.jpg` is new in `sourceimages/` (CC0, Poly Haven).
`rt_graph.rs` plays it: the lights hold both cars, a car steered along the middle of the track wins three laps to
about two of the rival's, the grass and the lake slow it, the fence holds it, left on the grid it is lost, R puts both
cars on the grid, steps of 0 to 1000 seconds keep the car in the field and the rival in its lane, and Stop puts the
scene back. `tools/ui_checks/race_game.py` plays it in the interface and as a build.

![Two screens: the race playing through gameCam on the left, its graph on the right](mantis-race-game.png)

![The race as a build, in a window of its own](mantis-race-game-build.png)

`examples/mantis/real_time/out_of_the_hedge_maze.ma` is a fourth game, a maze, again made of the graph alone (245 nodes). W, A,
S and D walk a gardener along the paths of a hedge maze five cells by five, one way at a time (with two keys held, W
or S wins), four units a second. Three golden keys lie in dead ends: one in the south-east, one in a pocket off the
ghost's path, one in the west. Each found lights a lamp on the gate's beam; with all three the gate on the north side
swings open and through it, by the fountain, it is won (a chequered flag springs up). A ghost drifts down the long
path of the middle column and back, ten seconds there and back: touched, the gardener is back at the start and one of
the three lanterns at the maze's corners goes out. Three touches lose it, and so does the dark: over two minutes the
sun sinks and dims, the sky dims, the lanterns glow brighter and the candle by the gate burns down, and at two
minutes it is lost (a dark flag). The gardener turns to the way it walks and bobs as it goes, the keys spin, the
ghost sways, the trees move in the wind, and the camera looks down from the south and follows. R starts again.
The hedges hold the gardener by the limits of its two `azRtIntegrate`s alone. Each cell's path east and west, and
north and south, has two ends, worked out by `make_mantis_examples.mel` from the maze's two rows of strings; four
chains of 25 `azRtSwitch`es pick the ends of the cell it stands in (row times five plus column, from four
`azRtCompare`s on each axis). Off the middle line of its row the gardener is held to its column's middle line, and
the other way round, so it only turns where paths meet. Where it stands is read from the scene's `gardener.tx` and
`tz`, not from the integrators, so the limits are those of the cell it stood in when the step began and a step of any
length ends at the end of a path, not in a hedge. When it is sent back to the start the limits are let go for that
step. The gate is the north end of the west column's path: -8 until the keys are found, past the pillars after.
Forest ground, grass, brick, cobbles, planks, wood, bark and rust are photographs, the hedges and the shrubs in the
urns a fractal, the urns, the fountain and the flower beds a noise, the win flag and the gardener's trousers
checkers, the trees ramps, the gardener, the keys, the ghost (lit by emission, seen through), the lamps and the water
plain colours, lit by a clear sky image and a sun. `rt_graph.rs` plays it: the hedges hold at the start, with two keys
held and over steps of a second (the longest a step is); the gardener walks the way out, lets the ghost by and waits it out in the
pocket, finds the shut gate with two keys and goes through it with three, inside two minutes; three touches of the
ghost lose it, two minutes at the start lose it to the dark; R puts everything back; with every key down and steps
of 0 to 1000 seconds the gardener is always on a path; Stop puts the scene back. `tools/ui_checks/maze_game.py` plays
it in the interface and as a build.

![Two screens: the maze playing through gameCam on the left, its graph on the right](mantis-maze-game.png)

![The maze as a build, in a window of its own](mantis-maze-game-build.png)

`tools/ui_checks/fruit_game.py` (and `breakout_game.py` for the breakout, `race_game.py` for the race, `maze_game.py` for the maze) plays it in the interface under Xvfb, presses Play and Stop and checks the scene comes
back as it was, tries the wrong ways (Play twice, Stop with nothing playing, Build while playing, Build where a file
stands in the folder's place), then builds it and runs the launcher on its own. With no GPU the view draws in software
and a frame takes seconds, so a game plays in slow motion there: a step is at most a tenth of a second of play.

What is here is the base: inputs, signals, logic, copies and a way to ship. Not in yet: its own renderer settings and
post effects, sound and MIDI in, video in and out, particles and physics driven from the graph, and a scripting node.

## The node language

Designed, not built (17/12/2026). docs/NODE_LANGUAGE.md is the study of the languages of this kind and the design of
a small one for writing nodes that run over points, faces, particles, pixels or copies, or once per Real-Time step:
typed, compiled when first run, on every core or the GPU, and unable to crash, hang or reach outside its inputs. Its
name and the questions in its section 7 are srlegrand's; no code is written until he has read it.

## Motion capture

In the Rig & Animation context's menu, and as commands:

- `mocapTPose root`: every joint's rotation zeroed and the root over the origin (`-hipHeight`, `-key`).
- `mocapCollide root`: a ragdoll pass. Bones become capsules that the capture drives; where capsules would pass
  through each other or through the floor (`-floor`), they are held apart and the joints above give way, bone lengths
  and twist kept. Corrections ease in and out over `-ease` frames. A frame that cannot be resolved keeps the capture
  as it was; the command returns the frames corrected and the frames left. Not in yet: mesh colliders, and joint limits
  (an elbow can be pushed past straight).
- Smoothing, spike removal and key reduction are the reference's `filterCurve`; retargeting is Humanoid IK.

## Checking that scripts still work

    tools/compat/run.py            # needs a built Aztek (build/Aztek/AppRun, or --aztek)

`tools/compat/sources.tsv` pins each project to a commit and names its licence; they are fetched into `build/compat`
and never copied into this repository. `cases/` holds one script per thing checked and `expected.tsv` what passes
today: a run fails when a case that passed stops passing. Add a case when a script someone uses turns up a gap, and
fix the gap on the Aztek side.

As of 12/12/2026, 7 of 9 cases pass: Qt.py, cmt (skeleton data and shortcuts), Studio Library (poses and animation),
tweenMachine, maya-capture and DreamWall Picker (import). What they turned up and is fixed: `setKeyframe` on a curve
named itself set no key; `about -q -batch` was taken for a query on the selection; `undo` with nothing to undo was an
error where the reference warns; `nodeType` refused a plug; `maya.utils` had no log handlers; an animation curve
exported on its own was left out of the file, and one in a file on its own was dropped on loading. Still failing:

- cmdx: needs `MFnContainerNode` in Python API 2.0, which is frozen (CLAUDE.md).
- PyMEL: its own code calls `logging._acquireLock`, which Python 3.13 no longer has.
