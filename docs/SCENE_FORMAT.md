# Aztek's scene format

Aztek reads and writes the reference's two scene formats, `.ma` (text) and `.mb` (binary), and has a format of its own
for what they cannot hold. Its text form is `.aza` and its binary form `.azb` (docs/MANTIS_PLAN.md, section 4). This
page says what is in as of 16/12/2026.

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

### The modelling node's edits

`.ma` carries an `azPolyEdits` node's edits as one string of JSON (`setAttr ".edits" -type "string" "[...]"`). In
`.aza` the string is a list of statements under the node, one per edit:

    createNode azPolyEdits -n "boxEdits";
    	polyEdit "polyBevel3" -components "e[0]" -on true -symmetryAxis -1 -symmetryOffset 0.0
    		-setting "offset" 0.25
    		-setting "segments" 3;
    	polyEdit "polyTweak" -on true -points [[2,0.0,0.4,0.0]];
    	polyEdit "polyDelFacet" -components "f[3]" -on true -settings {};

- The word after `polyEdit` is the edit's kind (its `type`).
- `-name value` is one field of the edit (`components`, `on`, `points`, `symmetryAxis`, ...); `-setting "name" value`
  is one of its settings, each on a line of its own; `-settings {}` is an edit whose settings are empty. Values are
  JSON values: numbers, `true` and `false`, `null`, quoted strings, `[...]` lists and `{...}` objects.
- The statements of a node are read back into the string `.ma` holds before the scene is read, so the three forms
  hold the same scene. The list is written only when it reads back to the same string; otherwise the `.ma` line
  stays. An empty list stays `"[]"`.
- A statement that cannot be read is left out with a warning naming the node and the line; the node keeps the rest.
  A `polyEdit` line outside an `azPolyEdits` node is not read as one.

`polyEdit` is a working name, kept in `crates/aztek_scene/src/aza_edits.rs` (`STATEMENT`).

## `.azb`, the binary form

An `.azb` file holds the text of the same scene's `.aza` byte for byte, in fewer bytes: the text is cut into words,
numbers, statement ends and the space between them; each word is written once and named by its number after that,
whole numbers and decimals are held as numbers wherever that gives back exactly the text they came from, and the
whole is compressed (deflate). Reading gives back the `.aza` text, which the same reader then reads, so the two forms
cannot hold different scenes. Measured on 16/12/2026: twelve dense meshes with no history, 4.3 MB as `.ma`, are
1.0 MB as `.azb`; the binary unit scene, 22 KB as `.ma`, is 4.4 KB; the lighthouse example, 52 KB as `.aza`, is 8 KB.

The layout, little-endian (`crates/aztek_scene/src/azb_file.rs`):

| Bytes | What |
|---|---|
| 0 to 8 | `89 41 5A 42 0D 0A 1A 0A`: a byte that is not text, `AZB`, and the line ends a text transfer would change |
| 8 to 10 | major version, 1; a later major version is refused with both numbers |
| 10 to 12 | minor version, 0 |
| 12 to 16 | flags; bit 0: the body is deflated |
| 16 to 24 | the length of the text it holds |
| 24 to 32 | the length of the token stream |
| 32 to 36 | the token stream's CRC-32 |
| 36 on | the token stream, deflated when bit 0 is set |

The token stream is a run of one-byte operations: 0 the end; 1 a word not met before (its length as a varint, then
its bytes; a word longer than one byte joins the table); 2 a word of the table (its number as a varint); 3 a whole
number (zigzag varint); 4 a decimal as a 32-bit float; 5 a decimal as a 64-bit float; 6 a space; 7 a new line; 8 `;`;
9 `;` and a new line.

What can go wrong in reading is an error with a message, and the scene open before is untouched: a file cut off
anywhere, a byte changed anywhere (the check sum or a length catches it), a header that claims more than its body can
hold, a later version of the format, and a header asking for more memory than is free, which is refused before
anything is read with both figures. An `.azb` named `.ma` is read by its first bytes; the reference's text named
`.azb` opens as text.

## Where it is used

- `file -save`, `-open`, `-import`, `-reference`, `-exportAll`, `-exportSelected`, `-saveReference` and `-compress`
  take `.aza` and `.azb` as they take `.ma`. The types' names for `-type` are `aztekAscii` and `aztekBinary`; a bare
  name saved with one gets `.aza` or `.azb`. `file -q -type` gives the type of the file a scene was opened from, and
  a scene opened from one is saved in it again.
- `translator -list` names both; `translator -q -extension` gives `aza` and `azb`, and both read and write.
- A reference to an `.aza` file is written with `-typ "aztekAscii"`, to an `.azb` with `-typ "aztekBinary"`.
- File > Open Scene, Save Scene As, Import, Export All, Export Selection, Create Reference and the Import and Export
  options windows offer both, and a dropped `.aza` or `.azb` file is imported.
- Autosave, the render view's snapshots and the Compute and Real-Time copies of the scene stay `.ma`.

## Working names

`aztekAscii`, `.aza`, the header line, `aztekBinary`, `.azb` and the binary's first bytes are working names, kept in
`crates/aztek_scene/src/ma_file.rs` (`AZA_TYPE`, `AZA_EXTENSION`, `AZA_HEADER`, `AZA_FILTER`, `AZB_TYPE`,
`AZB_EXTENSION`, `AZB_FILTER`), `crates/aztek_scene/src/azb_file.rs` (`MAGIC`) and `app/src/fileoptions.h` (`kAza*`,
`kAzb*`). The plan's Questions for srlegrand asks for the names.

## Next

- What `.ma` cannot hold, held only in `.aza` and `.azb`: compositing networks, once there are any. The modelling
  node's edits are a list since 16/12/2026; materials and Real-Time graphs are plain nodes and connections, which
  `.ma` holds.
- Unit scenes kept in all three forms and compared (plan item 9b). Every unit scene and Mantis example is already
  saved as `.ma`, `.aza` and `.azb` and compared on each test run (`aztek_host/tests/scene_format.rs`); the folder
  itself holds one `.aza` and one `.azb` scene so far.
