# Mantis

The `mantis` branch is where Aztek goes past the reference. `main` stays what it is: the reference's commands, API and
files, matched. Mantis adds to that and takes nothing away. Three rules hold for everything here:

1. A script, plug-in or scene that works on `main` works the same on `mantis`. `tools/compat/run.py` checks this with
   open source scripts people use with the reference.
2. Everything the reference does is still done the reference's way: the menus, shelves, editors, hotkeys and the General
   workspace are unchanged. What Mantis adds is extra, and nobody has to open it.
3. What Mantis adds stores nothing of its own where a scene's own nodes can say it. A scene built in the Context View
   and one built from the menus are the same scene.

![The Mantis workspace, with an object's history in the Context View](mantis-workspace.png)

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
| Object | `object` | What makes one object's geometry: its history, top down, ending in its shape. |
| Cache & Render | `output` | Output nodes: renders and geometry caches, with what feeds them. |
| Simulation | `simulation` | The dynamics: solver, cloth, particles, rigid bodies, fields, and what they act on. |
| Rig & Animation | `rig` | Skeletons (one node each), skin and other deformers, constraints, IK, Humanoid IK, and each animated node's curves as one node. |
| Lighting | `lighting` | Lights, USD stages and the renderer's settings. |
| Compute | `compute` | Jobs and the dispatchers that run them. |

The networks are read off the scene's dependency graph and hierarchy by `crates/aztek_host/src/context_graph.rs`
(queries `contextNetwork` and `contextConnect`); the panel is `app/src/contextview.cpp`. A node that belongs to another
context stands at the edge of a network, dashed: double click it to go to its own context.

| Do | How |
| --- | --- |
| Add a node | Tab or right click: a menu of what the context makes; type to narrow it, Enter takes the first |
| Go into a node / up | Double click, Enter or I / U, the arrow, or the path above the network |
| Select | Click, Shift click, drag a box. The scene's selection follows, so the Attribute Editor shows the node |
| Hide or show an object | The blue flag on a node's right (its `visibility`) |
| Bypass a node | The yellow flag on a node's left (its `nodeState`: has no effect) |
| Connect | Drag from the dot under a node to another node; where it can mean several things, a menu asks |
| Move nodes, pan, zoom | Drag; middle drag or Alt drag; wheel. F frames, L lays the network out again |
| Delete | Delete |

Everything it does runs the command a menu or script would, so the Script Editor's history reads the same.
`contextView -context rig` shows a context from a script; `contextView -nodes -context object -root pCube1` lists a
network's nodes and `-wires` its wires.

## The Mantis workspace

The first workspace in the Workspace box, and the one a first start shows: the view, the Outliner on its left, and on
the right the Attribute Editor (tabbed with the Channel Box) over the Context View. General and the reference's other
workspaces are as they were; a user who had one keeps it.

## Cache & Render

Two node types, made from the Context View or with `createNode`:

- `azRenderOut`: a Harold render through `camera` over a frame range (the time slider's, or `startFrame`, `endFrame`,
  `byFrame` with `useTimeSlider` off).
- `azCacheOut`: the objects wired into `objects` (or named in `objectNames`, or every object) written over a frame
  range to `file` as Alembic or USD (`format`).

`outputRun node...` runs them here and returns the files written; `-frames "first last step"` overrides the range.

## Compute

- `azJob`: the outputs wired into `outputs`, cut into tasks of `chunkSize` frames.
- `azDispatcher`, wired into a job's `dispatcher[0]`: where the tasks run (`mode`).

Every mode runs the same thing on the far side, `aztek --batch <scene> --command "computeTask -index i <job>"`, so what
a task does never depends on who ran it.

| Mode | What runs the tasks |
| --- | --- |
| `local` | Processes on this machine, `maxTasks` at once (0: one per core) |
| `hosts` | `ssh` to the machines in `hosts`, in turn |
| `mpi` | One `mpirun`; each rank takes the tasks whose number falls to it (`computeTask -rank`), so Open MPI or any other launcher spreads the job with nothing linked in |
| `slurm` | An `sbatch` array script (`queue` is the partition) |
| `deadline` | `deadlinecommand -SubmitCommandLineJob`, a frame per task (`queue` is the pool) |
| `awsBatch` | An AWS Batch array job (`queue` the job queue, `image` the job definition) |
| `azureBatch` | Azure Batch tasks added to the job named in `image` |
| `gcpBatch` | A Google Cloud Batch job (`image` the container, `queue` the location) |
| `kubernetes` | An indexed Job (`image` the container, `queue` the namespace) |

`program` and `scene` say where the aztek program and the scene file are as the machines that run tasks see them.
`computePlan job` shows what would run (command lines, or the submission file and the command that submits it;
`-write folder` writes the files; `-tasks` lists the tasks). `computeRun job` runs it and waits, with a log per task in
the project's `compute/<job>/`. The scene has to be saved: the far side opens the file.

Tested here: local, the plans of every mode, and `computeTask`. The queue and cloud modes write what their tools
document; nobody has submitted one to a live queue yet.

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

As of 12/12/2026, 6 of 9 cases pass: Qt.py, cmt (skeleton data and shortcuts), Studio Library (poses), tweenMachine,
maya-capture and DreamWall Picker (import). What they turned up and is fixed: `setKeyframe` on a curve named itself
set no key; `about -q -batch` was taken for a query on the selection; `undo` with nothing to undo was an error where
the reference warns; `nodeType` refused a plug; `maya.utils` had no log handlers. Still failing:

- cmdx: needs `MFnContainerNode` in Python API 2.0, which is frozen (CLAUDE.md).
- Studio Library animation: saves; loading fails on the curve names its import into a namespace expects.
- PyMEL: its own code calls `logging._acquireLock`, which Python 3.13 no longer has.
