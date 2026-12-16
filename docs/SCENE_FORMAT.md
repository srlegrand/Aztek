# Aztek's scene format

Aztek reads and writes the reference's two scene formats, `.ma` (text) and `.mb` (binary), and has a format of its own
for what they cannot hold. Its text form is `.aza`; a binary form, `.azb`, comes next (docs/MANTIS_PLAN.md, section 4).
This page says what is in as of 16/12/2026.

## `.aza`, the text form

An `.aza` file is scene text with the statements of `.ma` (`requires`, `currentUnit`, `fileInfo`, `createNode`,
`setAttr`, `addAttr`, `connectAttr`, `relationship`, `file` for references, and the rest), read by the same reader.
Only its header is Aztek's:

    //Aztek ASCII 1.0 scene
    //Name: shot.aza
    //Codeset: UTF-8
    requires aztek "1.0.0";
    requires "mtoa" "1.0";
    currentUnit -l centimeter -a degree -t film;
    fileInfo "application" "aztek";
    ...

- The first line names the format and its version (`1.0`). An `.aza` file has neither the first line of `.ma` nor its
  `requires maya` line, and its extension is not one of the reference's, so it is not taken for the reference's file.
- `requires aztek` gives the version of Aztek that wrote it. The plug-in `requires` lines stay as in `.ma`, so a
  file's plug-ins are loaded before its nodes.
- Everything after the header is what the same scene saved as `.ma` would hold. Nothing is lost going from `.ma` to
  `.aza` and back: `aztek_host/tests/scene_format.rs` saves every unit scene and every Mantis example both ways, reads
  each back and checks the two give the same `.ma` text.

Reading goes by content, not by name: an `.aza` named `.ma`, and a `.ma` named `.aza`, both open. A file opened as
`.aza` (by its name or its first line) is saved as `.aza` again when `file -save` is given a name with no extension.

## Where it is used

- `file -save`, `-open`, `-import`, `-reference`, `-exportAll`, `-exportSelected`, `-saveReference` and `-compress`
  take `.aza` as they take `.ma`. The type's name for `-type` is `aztekAscii`; a bare name saved with that type gets
  `.aza`. `file -q -type` gives `aztekAscii` for a scene opened from one.
- `translator -list` names it; `translator -q -extension aztekAscii` is `aza`, and it reads and writes.
- A reference to an `.aza` file is written with `-typ "aztekAscii"`.
- File > Open Scene, Save Scene As, Import, Export All, Export Selection, Create Reference and the Import and Export
  options windows offer it, and a dropped `.aza` file is imported.
- Autosave, the render view's snapshots and the Compute and Real-Time copies of the scene stay `.ma`.

## Working names

`aztekAscii`, `.aza` and the header line are working names, kept in `crates/aztek_scene/src/ma_file.rs` (`AZA_TYPE`,
`AZA_EXTENSION`, `AZA_HEADER`, `AZA_FILTER`) and `app/src/fileoptions.h` (`kAzaType`, `kAzaExtension`,
`kAzaFilter`). The plan's Questions for srlegrand asks for the names.

## Next

- `.azb`, the binary form, holding what `.aza` holds.
- What `.ma` cannot hold, held only in `.aza` and `.azb`: the modelling node's edits as a list rather than a node of
  Aztek's own, materials and compositing networks, Real-Time graphs.
- Unit scenes kept in all three forms and compared (plan item 9b).
