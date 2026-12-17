# The node language: study and design

Plan item 9.1 (docs/MANTIS_PLAN.md): a small compiled language for writing nodes. Compiled at run time, typed,
parallel over elements (points, pixels, particles, copies), no general scripting. New Context View nodes are written in
it where they can be, and it runs in the Real-Time graph every step. This file is the study of what the languages of
this kind do well and the design that follows from it. Nothing is built yet: srlegrand reads this first.

Written 17/12/2026. The name is srlegrand's to give (see Questions at the end). Until then the working names are:

| What | Working name |
| --- | --- |
| The language | the kernel language |
| A program in it | a kernel |
| Its file | `name.azk` |
| The node that runs one | `azKernel` |
| The command | `azKernel` (make, edit, query), `kernelCheck` (compile and report, change nothing) |
| The crate | `crates/aztek_kernel` |

They are to be kept in one place in the code (`crates/aztek_kernel/src/names.rs`) so a rename is one edit.

## 1. What it is for

Four places in Mantis want small programs that run over many elements, fast, and cannot be allowed to take Aztek down:

| Where | Elements | Today |
| --- | --- | --- |
| Geometry | a mesh's points, faces, corners, edges | built-in deformers and per-edit nodes, written in Rust |
| Simulation | particles, cloth points, rigid bodies | fields and emitters built into `aztek_dyn` |
| Compositing (section 8) | pixels | the `azComp*` nodes, written in Rust |
| Real-Time (section 11) | once per step, or over copies | 20 `azRt*` nodes, each one number, wired together |

In each, what users want and the built-in nodes do not give is a node of their own that is a few lines long. Today that
means MEL or Python, which run once per call on the main thread, one element at a time, and can do anything (open files,
delete the scene, never return). The kernel language is the other end: it can do one thing, transform elements, and it
does that on every core or on the GPU, with a guarantee that it ends and touches nothing it was not given.

It is not a scripting language. MEL and Python stay what scripts are written in. A kernel cannot call a command, read a
file, make a node, print to a file or loop for ever.

## 2. Study

What languages of this kind do well, what is taken from each, and what is left. These are public languages and their
published documentation; nothing is copied from any implementation.

### Per-element languages inside 3D applications

- **VEX (Houdini).** Small programs ("wrangles") run over points, primitives, vertices or once per geometry, with
  attributes bound by name and type at the top of the code. The same code runs on all cores without the author doing
  anything. Reads see the input geometry, not values half written by other elements, so the order elements run in never
  shows. Taken: the run-over class as the first thing a kernel says; attributes bound by name; reads of the input only.
  Left: the many implicit globals whose type depends on a prefix letter; functions that reach outside the geometry
  (file reads, pipe calls); string-heavy work.
- **Blender's geometry node fields.** A field is a function of an element, evaluated on whatever domain the node it
  reaches asks for, with values moved between domains (point to face and back) by a stated rule. Taken: a kernel's
  domain is a choice on the node, not baked into the code, where the code allows it; the rule for moving a value
  between domains is named (average, any, sum) rather than guessed.
- **Unreal's Niagara.** One description of a particle system runs on the processor or on the GPU, with "simulation
  stages" that run a kernel over particles or over a grid. Spawning and killing particles are explicit. Taken: the same
  kernel runs on either, and the choice is the host's; spawning and removing are deferred and explicit.
- **The reference's node graph plug-in** (Bicrust in Aztek) keeps its work apart from the application and compiles
  graphs ahead of running them. Taken, as section 1 of the plan already says for heavy work: compilation and long runs
  can fail without ending Aztek.

### Shading languages

- **OSL (Open Shading Language).** A small typed language compiled at run time with LLVM. Its best idea is
  specialisation: when a shader is used in a network, every parameter that is not connected is a constant for that use,
  and the compiler folds it away, so a general shader costs what a hand-written one would. Errors carry file, line and
  column. Taken: specialisation of unconnected parameters per node; errors with a position. Left: closures and
  lighting, which Harold and its standard surface own.
- **GLSL, HLSL, WGSL.** The vector types (`vec3`, swizzles like `.xz`), the maths library and a fixed set of built-ins
  are known to everyone who has written a shader. Taken: the vector types, swizzles and function names, so nothing
  has to be learnt there. Left: pointers, bindings, layouts and every other detail of how a GPU is driven, which the
  host does.
- **Slang.** Modules, generics and interfaces over a shading language, compiled to many back ends, with automatic
  derivatives. Taken for later, not the first version: automatic derivatives, which would let a kernel be part of a
  learned deformer's training (section 10).

### Data-parallel languages

- **ISPC.** C with "uniform" (one value for all lanes) and "varying" (one per lane) as part of the type, compiled to
  the processor's vector lanes. The distinction lets the compiler and the reader know what costs a lane each. Taken:
  every value is uniform or per element, worked out by the compiler and shown in errors; the author never writes it.
- **Halide.** The algorithm (what each pixel is) is written apart from the schedule (tiles, threads, vectors, GPU).
  Taken: a kernel says only what each element is; how it is cut into batches, which device and how many threads is the
  host's.
- **Taichi.** Kernels compiled at run time to CPU and GPU from one source, with fields as the data. Taken: one source,
  many back ends, compiled when first run and cached. Left: being embedded in Python; a kernel is text of its own, so a
  scene can carry it and a host with no Python can run it.
- **Futhark.** A pure, data-parallel language whose only parallelism is map, reduce and scan, which keeps every
  program deterministic. Taken: reductions are declared (sum, min, max, count) and combined in a fixed order, so the
  same input gives the same result on any number of threads.

### What follows

1. The run-over domain first, attributes by name, reads see the input: order of elements never matters.
2. Shader vocabulary for the maths, nothing new to learn there.
3. Uniform or per element worked out by the compiler.
4. One source, three back ends (a safe batch interpreter, the GPU, later a native compiler), chosen by the host.
5. Unconnected parameters folded as constants per node.
6. Reductions declared and deterministic; spawning and removing deferred and explicit.
7. Every way a program can fail is a status and a line, never a crash or a hang.

## 3. The language

### A first look

A kernel that ripples a mesh, run over its points:

```
over points;

param float amplitude = 0.2   range(0, 10);
param float wavelength = 1.0  range(0.001, 100);
param float speed = 1.0;

attr vec3 P;

fn main() {
    float r = length(P.xz);
    P.y += amplitude * sin(TAU * (r / wavelength - speed * time));
}
```

`over points` says what it runs over. Each `param` is an input attribute on the node, keyable and connectable, with a
default and a slider range. `attr vec3 P` binds the element's position; because `main` writes it, it is also an output.
`time` is a built-in. The node made from this has `amplitude`, `wavelength` and `speed` in the Channel Box and the
Attribute Editor, an `inMesh` and an `outMesh`, and goes in a mesh's history like any deformer.

A smoothing step that reads neighbours:

```
over points;

param float strength = 0.5 range(0, 1);
attr vec3 P;

fn main() {
    vec3 sum = vec3(0);
    int n = 0;
    for j in neighbours(id) {
        sum += P[j];
        n += 1;
    }
    if (n > 0) {
        P = mix(P, sum / float(n), strength);
    }
}
```

`P[j]` reads another point's position as it was before the run. Every element sees the input, never another element's
new value, so the result does not depend on the order points run in, the number of threads, or the device.

A Real-Time node, run once per step, that keeps a value between steps:

```
over once;

param float target;
param float rate = 8 range(0, 100);
state float value = 0;
out float result;

fn main() {
    value += (target - value) * (1 - exp(-rate * dt));
    result = value;
}
```

`state` is kept from one step to the next while the graph plays and goes back to its start value on Stop, as the scene
does. `out` is an output attribute wired like any `azRt*` node's `out`.

A grade over pixels, for the Compositing context:

```
over pixels;

image in source;
image out result;
param color lift = color(0);
param color gain = color(1);
param float gamma = 1 range(0.01, 10);

fn main() {
    color c = source[pixel].rgb;
    c = pow(max(c * gain + lift, color(0)), color(1 / gamma));
    result = vec4(c, source[pixel].a);
}
```

Copies, for an instancer or `azRtClone`'s kind of work:

```
over copies;

param int count = 20 range(0, 100000);
param float radius = 3;
out mat4 transform;

fn main() {
    float a = TAU * float(id) / float(count);
    transform = translate(vec3(radius * cos(a), 0, radius * sin(a))) * rotate_y(-a);
}
```

### The domain

The first line is `over` and one of:

| Domain | Elements | Built-ins it adds |
| --- | --- | --- |
| `points` | a mesh's or curve's points | `id`, `count`, `neighbours(id)`, `faces_of(id)` |
| `faces` | a mesh's faces | `id`, `count`, `corners_of(id)`, `points_of(id)` |
| `corners` | a mesh's face corners | `id`, `count`, `point_of(id)`, `face_of(id)` |
| `edges` | a mesh's edges | `id`, `count`, `points_of(id)` |
| `particles` | a particle object's particles | `id`, `count`, `emit(...)`, `remove()` |
| `pixels` | an image's pixels | `pixel` (an `ivec2`), `size`, `uv` |
| `copies` | as many as the kernel's `param int count` says | `id`, `count` |
| `once` | one | none |

A kernel written over `points` that does not use a point-only built-in may also be run over faces or corners: the node
has a Run Over attribute whose choices are the domains the code allows, as the code's attributes allow (a `uv` bound on
corners cannot run over points).

Every domain also has `time` (seconds), `frame`, `dt` (the step, in Real-Time; the frame's length elsewhere) and `seed`
(the node's, an attribute).

### Types

| Type | What |
| --- | --- |
| `bool`, `int`, `float` | 32 bits each, as on the GPU |
| `vec2`, `vec3`, `vec4`, `ivec2`, `ivec3`, `ivec4` | swizzles (`.xz`, `.rgb`), component-wise operators |
| `color` | a `vec3` that the Attribute Editor shows as a colour |
| `quat`, `mat3`, `mat4` | rotations and transforms, `*` composes |
| `T[n]` | a fixed-size local array, `n` a constant |

No strings, no pointers, no structures with references, no growable arrays. A `float` is 32 bits on every back end so a
result on the processor and on the GPU agree; transforms that need doubles (the scene's matrices) are turned into
`float` relative to the kernel's object before the run, and `time` is sent relative to the start of play, so 32 bits
hold a millisecond after a day of play.

Each value is either uniform (the same for every element: params, `time`, `count`) or per element, worked out by the
compiler. A uniform value may be used anywhere; a `for` bound and an array size must be uniform; an error that comes of
this says which value made it per element.

### Declarations

| Declaration | On the node | Read | Written |
| --- | --- | --- | --- |
| `param T name = default range(lo, hi);` | an input attribute, keyable, connectable | yes | no |
| `attr T name;` | the element's attribute of that name (`P`, `N`, `uv`, `Cd`, any named layer) | yes | yes, which makes it an output |
| `attr T name on corners;` | the same, on another domain, moved by `average`, `sum`, `any`, `first` | yes | no |
| `state T name = start;` | none; kept per element between steps while playing | yes | yes |
| `out T name;` | an output attribute (in `once`) | no | yes |
| `out T name reduce(sum);` | an output attribute combining every element (`sum`, `min`, `max`, `count`, `any`, `all`) | no | yes, `+=` and the rest |
| `image in name;` / `image out name;` | an image input or output | yes / no | no / yes |
| `mesh in name;` | a second mesh read by `closest(name, p)`, `raycast(name, o, d)` | yes | no |

The node's ports come from these in the order they are written, so the same text always makes the same attributes. As
with the `expression` node, a scene file saves the source and the connections; nothing else.

### Statements and expressions

`if`/`else`, `for i in a..b` and `for j in neighbours(id)` (and the other built-in ranges), `break`, `continue`,
`return`; `let` is not needed, a declaration is `T name = value;`. Functions are declared with `fn name(T a, T b) -> T`;
they may call each other but not themselves (no recursion), and are inlined. There is no `while`: a loop runs over a
range whose length is known when it starts.

The maths library is the shader one: `sin` to `atan2`, `pow`, `exp`, `log`, `sqrt`, `abs`, `min`, `max`, `clamp`,
`mix`, `step`, `smoothstep`, `floor`, `fract`, `mod`, `dot`, `cross`, `length`, `normalize`, `reflect`, plus `noise`,
`fbm`, `cellular` (the same noises Harold's procedural textures use, so a kernel and a texture match), `random(seed,
id)` (a hash, not a generator with state, so a run gives the same numbers on any device), `remap`, and the quaternion
and matrix builders.

### What a kernel cannot do

Call a command, read or write a file, make or delete a node, reach another node's attributes except through its own
params and inputs, recurse, loop without a bound, allocate memory that grows. These are not refused at run time; there
is no way to write them.

### Errors

A kernel that does not compile does nothing: the node keeps passing its input through (a mesh is as it was, an image as
it was, an `out` keeps its default), its line in the Context View says `error at 7:14`, and the Script Editor gets one
line per error in the form the rest of Aztek uses:

```
// Error: azKernel1: ripple.azk line 7, column 14: `ampltude` is not declared; did you mean `amplitude`?
```

The parser recovers at the next `;` or `}` and reports every error in one pass, not the first only. The Attribute
Editor's source field underlines each one.

## 4. How it runs

### The compiler

Source to tokens, tokens to a syntax tree, the tree checked for types and uniformity into a typed tree, that lowered to
a small instruction form of our own (values in registers, no memory but the bound attributes, the arrays and the
state). The instruction form is what every back end takes. The compiler is in `crates/aztek_kernel`, with no scene
dependency, so it can be tested alone and used by a worker process.

Per node, before a run, every `param` that is not connected and not keyed is a constant, and the instruction form is
folded with it (OSL's specialisation). A node whose params change is recompiled; compiling a kernel of a hundred lines
is expected to take well under a millisecond, and the result is cached by the source, the domain and the constants.

### Three back ends

1. **The batch interpreter, on the processor.** The first and the reference for the others. It runs each instruction
   over a batch of elements at once (256 in a batch), so the cost of reading an instruction is shared by the batch and
   the inner loops are plain loops over arrays that the Rust compiler turns into vector instructions. Batches go to
   every core through `rayon`. It is safe Rust with no `unsafe`: every read of another element is checked against the
   count, so no kernel, however written, can read or write outside what it was given.
2. **The GPU, through Vulkan compute.** The instruction form is lowered to a `naga` module (Aztek already builds with
   `naga` for its viewport shaders), validated, written as SPIR-V and run with the Vulkan device Aztek already has.
   The same module can be written for Metal through `naga` later. The host picks the GPU when there is one and the
   element count is worth it (tens of thousands of points, any image); otherwise the processor. A GPU result that fails
   (a lost device, an out-of-memory) is run again on the processor and the failure is a line in the Script Editor.
3. **A native compiler, later.** The same instruction form lowered to machine code (Cranelift is the candidate), for
   kernels in Real-Time that run many times a second over few elements, where the interpreter's per-instruction cost
   shows. Only once the first two are done and measured, and only if the measurements ask for it.

Results on the processor and the GPU agree to a stated tolerance; the tests run every test kernel on both where there
is a GPU and compare.

### Determinism

Reads see the input; writes land after the run. Reductions are combined in a fixed tree over batches, so a sum is the
same on any number of threads. `emit` and `remove` are gathered per element and applied after the run in element
order, so the new particles are numbered the same every time. `random` is a hash of the seed and the element.

### Never down, never stuck

The plan's stability rule, applied:

- **No crash.** The interpreter has no `unsafe`; indices are checked; division by zero gives what IEEE floats give;
  integer division by zero gives 0 and counts it. The compiler never panics on any input: a test feeds it random and
  cut-off sources and checks it returns errors.
- **No hang.** Every loop has a known bound. On top of that a run has a budget of instructions per element (ten
  million by default, an attribute on the node); a run over it stops, the node's status says which line looped, and the
  output is the input. The host checks a cancel flag between batches, so Escape, Stop and Cancel end a long run within a
  batch's time.
- **No running out of memory.** Before a run the host works out what it needs (elements times bound attributes, state
  and outputs) and compares it with what is free, as model runs do (`aztek_ml`'s estimate); a run that would not fit is
  refused with both numbers.
- **The scene as it was.** A run that fails or is cancelled writes nothing: outputs are written only when the whole run
  is done.
- **Heavy runs apart.** A kernel run as part of a Compute job, a compositing render over a frame range, or a cache is
  done by the worker process that job already uses. A kernel in a mesh's history or the Real-Time graph runs in Aztek's
  process, where the guarantees above hold because the interpreter is safe code; the GPU back end there is the one
  thing that depends on a driver, so it is used in Aztek's process only for Real-Time play and the viewport, and a
  device lost falls back to the processor.

## 5. In the scene and the interface

### The node

`azKernel` (working name) holds the source in a string attribute `source`, or a file in `file` (resolved as other
paths are, relative to the project). Its ports are dynamic attributes made from the declarations, named as declared.
It is a plain node with plain connections, so `.ma`, `.aza` and `.azb` hold it already; a file holding one does not open
in the reference, as with the other Mantis nodes. Undo covers editing the source and every attribute, as for any node;
a run itself is evaluation, not an edit, and records nothing.

How it plugs in depends on its domain:

| Domain | Plugs in as | Context |
| --- | --- | --- |
| `points`, `faces`, `corners`, `edges` | a deformer-like history node, `inMesh` to `outMesh` | Geometry |
| `particles` | a step of the solver, after fields and before constraints | Simulation |
| `pixels` | an `azComp*` node, images in and out | Compositing |
| `once`, `copies` | a Real-Time node, run every step while playing | Real-Time |

`copies` outside Real-Time drives an instancer.

### Writing one

Tab in each of those contexts offers New Kernel, which makes the node with a starting source for that domain, and a
list of the kernels in the library (below). The Attribute Editor shows the source in a text field with line numbers,
the errors underlined, and a Check button (`kernelCheck`). A kernel in a file is reloaded when the file changes on
disk, so it can be written in any editor. `azKernel -edit -source` sets it from a script.

### The library

New Context View nodes are written in it where they can be: shipped as `.azk` files built into the program, each made
into a node type of its own name (a type whose factory is an `azKernel` with that source fixed), so a scene names the
type and not the code. The existing `azRt*` nodes stay as they are, since scenes name them and they are tested; once the
Real-Time back end is in, new ones (a spring on a vector, a follow, a look-at) are kernels. Most of a Compositing
context's simple operations (grade, a channel shuffle, a keyer) are kernels from the start.

## 6. How it would be built

Each a slice that works on its own, in this order:

- b. The compiler: tokens, syntax tree, types and uniformity, every error with its position and recovery, the
  instruction form, constant folding. Tests: every construct, every error, and the compiler fed random and cut-off
  text never panics.
- c. The batch interpreter and `azKernel` over `points` in a mesh's history, in the Geometry context: the ripple and
  the smoothing above as unit scenes, an example with several kernels shaping a shaded, textured model, the budget, the
  memory check and cancelling tried.
- d. `once` and `copies` in Real-Time, with `state`: a game example that uses one.
- e. `particles`, with `emit` and `remove`, in the Simulation context.
- f. `pixels`, once section 8's Compositing context is in.
- g. The GPU back end, with the processor-and-GPU comparison in the tests.
- h. The library: new nodes written as kernels.
- Later: a native back end if measured to be needed; automatic derivatives for learned deformers.

## 7. Questions for srlegrand

1. The name of the language, its file extension, the node type and the commands (working names in the table at the
   top).
2. Is the scope right: a kernel transforms elements and nothing else, with MEL and Python for everything a script does?
3. `float` is 32 bits on every back end so the processor and the GPU agree. Real-Time's own nodes use 64 bits. Keep 32?
4. The native back end would add Cranelift (Apache-2.0 with the LLVM exception, a permissive licence) as a dependency.
   Is a new dependency of that size welcome when the time comes, or should it stay the interpreter and the GPU?
5. The syntax: declarations at the top, C-style statements, shader vocabulary. Anything to change before code is
   written?
