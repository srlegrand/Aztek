#pragma once

#include <QList>
#include <QString>

namespace az {

// The example scenes and scripts: the folder that came with this copy of Aztek (beside the program, in the source tree
// when running from a build, where the Linux packages put it, inside Aztek.app on macOS) or, when there is none, the
// copy built into the program, written out once per version to the user's data folder. Empty only when that can't be
// written.
QString examples_folder();

// One example scene as the gallery shows it. Beside `name.ma` the folder keeps `name.thumb.png`, the picture made from
// the scene by examples/tools/make_example_thumbnails.sh, and `name.txt`, lines of `key: value`:
//   title: the name shown (else the file's name in words)
//   text: a line or two on what it shows (several text lines are joined)
//   order: a number; examples that have one come first in the gallery, lowest first
//   frame: the frame the picture is made at, the scene played up to it (else the frame it was saved at)
//   camera: the camera the picture is made through (else persp)
struct Example {
    QString path;      // the .ma
    QString section;   // the folder's name under the examples folder: "mantis/simulation", "rigging", "" at the top
    QString title;
    QString text;
    QString thumbnail; // empty when there is none
    int order = -1;
};

// Every example scene under `root`, in the gallery's order: those with an order first, then by section and title.
// Scenes whose names start with ref_ are what another example references and are left out.
QList<Example> list_examples(const QString& root);

// "simulation" -> "Simulation", "rig_and_animation" -> "Rig & Animation", "uvs" -> "UVs".
QString example_words(const QString& name);

// A section as a heading: "mantis/rig_and_animation" -> "Mantis / Rig & Animation", "" -> "More".
QString example_section_title(const QString& section);

// The Context View's context a scene of this section opens into: "mantis/simulation" -> "simulation", empty for the
// sections that are not a context's (Aztek's own examples). The folders are named as mantis_examples.rs names them.
QString example_context(const QString& section);

} // namespace az
