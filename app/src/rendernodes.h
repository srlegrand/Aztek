// Render nodes for the interface: what can be created, sorted as the Hypershade's Create panel sorts them, the panel
// itself, and the Create Render Node window a map button opens.
#pragma once
#include <QList>
#include <QString>
#include <QWidget>

class QLineEdit;
class QListWidget;
class QTreeWidget;

namespace az {

struct RenderNodeKind {
    QString label, type;
    // shadingNode's flag: asShader, asTexture, asUtility or asLight.
    QString flag;
};

struct RenderNodeGroup {
    // "Aztek/Surface", "Harold/Shader": the group and the entry under it.
    QString path;
    QList<RenderNodeKind> kinds;
};

// Every creatable render node, by group, in the Create panel's order.
const QList<RenderNodeGroup>& render_node_catalog();
QString render_node_label(const QString& type);
// The scene's materials that can be assigned: all but the displacement shaders, which a shading group takes beside one.
QStringList assignable_materials();
// A small picture for a node type: a ball for shaders, a checker for textures, a bulb for lights, a block for the rest.
QIcon render_node_icon(const QString& type, int size);
// Makes the node, with what the reference makes beside it (a file texture's placement). Returns its name.
QString make_render_node(const RenderNodeKind& kind, QStringList* with = nullptr);
// A plug a displacement goes into: a shading group's, or a displacementShader's height.
bool displacement_plug(const QString& plug);
// Connects a node or plug to a plug. A texture into a displacement goes through a displacementShader, as a height or a
// vector by its image: that node is returned, or nothing.
QString connect_render_node(const QString& source, const QString& plug);
// After a texture's image or colour space is set: a vector map that feeds a displacement as a height moves to the vector
// input, and a height is centred again.
void update_displacement(const QString& texture);
// Create Render Node: choose a node, which is made and connected into the plug. Returns the node, or nothing.
QString create_render_node(QWidget* parent, const QString& plug);

// The Create panel: groups on the left, their nodes on the right, a filter above.
class CreateBar : public QWidget {
    Q_OBJECT
public:
    explicit CreateBar(QWidget* parent = nullptr);
signals:
    void picked(const az::RenderNodeKind& kind);
private:
    void fill();
    QLineEdit* filter_;
    QTreeWidget* groups_;
    QListWidget* nodes_;
};

} // namespace az
