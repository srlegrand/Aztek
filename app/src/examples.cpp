#include "examples.h"

#include <QCoreApplication>
#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QFileInfo>
#include <QHash>
#include <QRegularExpression>
#include <QStandardPaths>
#include <QTextStream>

#include <algorithm>

#ifndef AZTEK_VERSION
#define AZTEK_VERSION "dev"
#endif

namespace az {

namespace {

bool has_scenes(const QString& where) {
    const QDir dir(where);
    return dir.exists() && !dir.entryList({"*.ma"}, QDir::Files).isEmpty();
}

// The copy in the program's resources (:/examples), written to the user's data folder. Written again when the version
// changes, file by file, so anything the user saved there stays.
QString unpacked() {
    const QString dir = QStandardPaths::writableLocation(QStandardPaths::AppLocalDataLocation) + "/examples";
    const QByteArray version = AZTEK_VERSION;
    QFile stamp(dir + "/.version");
    if (has_scenes(dir) && stamp.open(QIODevice::ReadOnly) && stamp.readAll() == version) return dir;
    stamp.close();

    const QString root = QStringLiteral(":/examples");
    bool wrote = false;
    QDirIterator it(root, QDir::Files, QDirIterator::Subdirectories);
    while (it.hasNext()) {
        const QString from = it.next();
        const QString to = dir + from.mid(root.size());
        if (!QDir().mkpath(QFileInfo(to).absolutePath())) return QString();
        QFile::remove(to);
        if (!QFile::copy(from, to)) return QString();
        // Files copied out of the resources are read-only.
        QFile::setPermissions(to, QFile::ReadOwner | QFile::WriteOwner | QFile::ReadGroup | QFile::ReadOther);
        wrote = true;
    }
    if (!wrote) return QString();
    if (stamp.open(QIODevice::WriteOnly | QIODevice::Truncate)) stamp.write(version);
    return has_scenes(dir) ? dir : QString();
}

} // namespace

QString examples_folder() {
    const QString base = QCoreApplication::applicationDirPath();
    for (const QString& where : {base + "/examples", base + "/../examples", base + "/../share/aztek/examples",
                                 base + "/../Resources/examples"})
        if (has_scenes(where)) return QDir(where).absolutePath();
    return unpacked();
}

QString example_words(const QString& name) {
    static const QHash<QString, QString> named = {{"rig_and_animation", "Rig & Animation"}, {"machine_learning", "Machine Learning"},
                                                  {"real_time", "Real-Time"}};
    if (named.contains(name)) return named.value(name);
    static const QHash<QString, QString> kept = {{"ik", "IK"}, {"fk", "FK"}, {"uv", "UV"}, {"uvs", "UVs"}, {"usd", "USD"}, {"nurbs", "NURBS"},
                                                 {"hdri", "HDRI"}, {"aov", "AOV"}, {"aovs", "AOVs"}};
    QStringList words = name.split(QRegularExpression("[_-]"), Qt::SkipEmptyParts);
    for (QString& w : words) w = kept.value(w.toLower(), w);
    QString out = words.join(' ');
    if (!out.isEmpty()) out[0] = out[0].toUpper();
    return out;
}

namespace {

// Mantis's contexts in the order the Context View lists them, then the other folders by name, then the top.
int section_rank(const QString& section) {
    static const QStringList mantis = {"mantis/scene", "mantis/geometry", "mantis/simulation", "mantis/rig_and_animation",
                                       "mantis/materials", "mantis/lighting", "mantis/compute", "mantis/compositing", "mantis/machine_learning", "mantis/real_time"};
    const int at = mantis.indexOf(section);
    if (at >= 0) return at;
    if (section.startsWith("mantis/")) return mantis.size();
    return section.isEmpty() ? 1000 : mantis.size() + 1;
}

void read_about(const QString& file, Example& e) {
    QFile f(file);
    if (!f.open(QIODevice::ReadOnly | QIODevice::Text)) return;
    QTextStream in(&f);
    QStringList text;
    // A sidecar is a few lines; anything far larger is not one and is not read whole.
    for (int n = 0; !in.atEnd() && n < 200; ++n) {
        const QString line = in.readLine();
        const int colon = line.indexOf(':');
        if (colon <= 0) continue;
        const QString key = line.left(colon).trimmed().toLower();
        const QString value = line.mid(colon + 1).trimmed();
        if (key == "title" && !value.isEmpty()) e.title = value;
        else if (key == "text" && !value.isEmpty()) text << value;
        else if (key == "order") {
            bool ok = false;
            const int o = value.toInt(&ok);
            if (ok && o >= 0) e.order = o;
        }
    }
    e.text = text.join(' ');
}

} // namespace

QString example_section_title(const QString& section) {
    if (section.isEmpty()) return "More";
    QStringList parts;
    for (const QString& p : section.split('/', Qt::SkipEmptyParts)) parts << example_words(p);
    return parts.join(" / ");
}

QString example_context(const QString& section) {
    static const QHash<QString, QString> keys = {{"mantis/scene", "scene"}, {"mantis/geometry", "geometry"}, {"mantis/simulation", "simulation"},
                                                 {"mantis/rig_and_animation", "rig"}, {"mantis/materials", "materials"}, {"mantis/lighting", "lighting"}, {"mantis/compute", "compute"}, {"mantis/compositing", "compositing"},
                                                 {"mantis/machine_learning", "ml"}, {"mantis/real_time", "realtime"}};
    return keys.value(section);
}

QList<Example> list_examples(const QString& root) {
    QList<Example> out;
    if (root.isEmpty()) return out;
    const QDir top(root);
    QDirIterator it(root, {"*.ma"}, QDir::Files, QDirIterator::Subdirectories);
    while (it.hasNext()) {
        const QFileInfo fi(it.next());
        if (fi.fileName().startsWith("ref_")) continue;
        QString section = top.relativeFilePath(fi.absolutePath());
        if (section == ".") section.clear();
        // The folders of tools and scripts hold no examples, whatever is left in them.
        const QString first = section.section('/', 0, 0);
        if (first == "tools" || first == "scripts" || first == "textures") continue;
        Example e;
        e.path = fi.absoluteFilePath();
        e.section = section;
        e.title = example_words(fi.completeBaseName());
        const QString stem = fi.absolutePath() + "/" + fi.completeBaseName();
        read_about(stem + ".txt", e);
        if (QFileInfo::exists(stem + ".thumb.png")) e.thumbnail = stem + ".thumb.png";
        out << e;
    }
    std::sort(out.begin(), out.end(), [](const Example& a, const Example& b) {
        if ((a.order >= 0) != (b.order >= 0)) return a.order >= 0;
        if (a.order >= 0 && a.order != b.order) return a.order < b.order;
        const int ra = section_rank(a.section), rb = section_rank(b.section);
        if (ra != rb) return ra < rb;
        if (a.section != b.section) return a.section < b.section;
        return a.title.compare(b.title, Qt::CaseInsensitive) < 0;
    });
    return out;
}

} // namespace az
