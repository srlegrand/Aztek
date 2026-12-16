// File > Examples > Browse: every example scene with its picture, its title and a line or two on it, and three ways to
// take it: open it, import it into the scene, or reference it. The window reads the examples folder each time it is
// shown, so an example added there needs no code (examples.h says what lies beside a scene).
#include "examples.h"
#include "mainwindow.h"
#include "host.h"
#include "panels.h"

#include <QDialog>
#include <QDir>
#include <QFileInfo>
#include <QFrame>
#include <QGridLayout>
#include <QHBoxLayout>
#include <QJsonArray>
#include <QJsonObject>
#include <QLabel>
#include <QLineEdit>
#include <QPainter>
#include <QPixmap>
#include <QPointer>
#include <QPushButton>
#include <QScrollArea>
#include <QVBoxLayout>

namespace az {

namespace {

constexpr int kThumbW = 320, kThumbH = 180;

// The Context View's context for a scene under examples/mantis/<folder>.
QString context_of(const QString& section) {
    static const QHash<QString, QString> keys = {{"mantis/scene", "scene"}, {"mantis/geometry", "geometry"}, {"mantis/simulation", "simulation"},
                                                 {"mantis/rig_and_animation", "rig"}, {"mantis/lighting", "lighting"}, {"mantis/compute", "compute"},
                                                 {"mantis/machine_learning", "ml"}, {"mantis/real_time", "realtime"}};
    return keys.value(section);
}

QString section_title(const QString& section) {
    if (section.isEmpty()) return "More";
    QStringList parts;
    for (const QString& p : section.split('/', Qt::SkipEmptyParts)) parts << example_words(p);
    return parts.join(" / ");
}

// What a scene with no picture shows, so the gap is plain to see.
QPixmap no_picture() {
    QPixmap p(kThumbW, kThumbH);
    p.fill(QColor(48, 48, 48));
    QPainter g(&p);
    g.setPen(QColor(150, 150, 150));
    g.drawText(p.rect(), Qt::AlignCenter, "No picture yet");
    return p;
}

QPixmap thumbnail_of(const QString& file) {
    QPixmap p;
    if (file.isEmpty() || !p.load(file) || p.isNull()) return no_picture();
    return p.scaled(kThumbW, kThumbH, Qt::KeepAspectRatio, Qt::SmoothTransformation);
}

class ExamplesGallery : public QDialog {
public:
    explicit ExamplesGallery(MainWindow* w) : QDialog(w), main_(w) {
        setWindowTitle("Examples");
        setObjectName("examplesGallery");
        resize(1120, 760);
        auto* lay = new QVBoxLayout(this);
        auto* top = new QHBoxLayout();
        filter_ = new QLineEdit(this);
        filter_->setObjectName("examplesFilter");
        filter_->setPlaceholderText("Find an example by its title or text");
        filter_->setClearButtonEnabled(true);
        top->addWidget(filter_, 1);
        folder_ = new QLabel(this);
        folder_->setTextInteractionFlags(Qt::TextSelectableByMouse);
        top->addWidget(folder_);
        lay->addLayout(top);
        scroll_ = new QScrollArea(this);
        scroll_->setWidgetResizable(true);
        lay->addWidget(scroll_, 1);
        connect(filter_, &QLineEdit::textChanged, this, [this] { apply_filter(); });
    }

    // The folder read again: what was added or removed since it was last shown is shown so.
    void refresh() {
        cards_.clear();
        holder_ = nullptr;
        const QString root = examples_folder();
        folder_->setText(root.isEmpty() ? "The examples couldn't be written to your data folder" : QDir::toNativeSeparators(root));
        auto* page = new QWidget();
        auto* col = new QVBoxLayout(page);
        col->setSpacing(10);
        const QList<Example> all = list_examples(root);
        QString shown_section = "\x01";
        QGridLayout* grid = nullptr;
        QLabel* heading = nullptr;
        int at = 0;
        for (const Example& e : all) {
            // Those with an order are the README's: they come first, under one heading of their own.
            const QString section = e.order >= 0 ? QStringLiteral("\x02") : e.section;
            if (section != shown_section) {
                shown_section = section;
                heading = new QLabel(e.order >= 0 ? QStringLiteral("Start here") : section_title(e.section), page);
                QFont f = heading->font();
                f.setPointSizeF(f.pointSizeF() * 1.3);
                f.setBold(true);
                heading->setFont(f);
                col->addWidget(heading);
                auto* holder = new QWidget(page);
                holder_ = holder;
                grid = new QGridLayout(holder);
                grid->setContentsMargins(0, 0, 0, 0);
                grid->setHorizontalSpacing(10);
                grid->setVerticalSpacing(10);
                grid->setAlignment(Qt::AlignLeft | Qt::AlignTop);
                col->addWidget(holder);
                at = 0;
            }
            QWidget* card = make_card(e, page);
            grid->addWidget(card, at / 3, at % 3);
            ++at;
            cards_.append({card, heading, holder_, (e.title + " " + e.text + " " + QFileInfo(e.path).fileName()).toLower()});
        }
        if (all.isEmpty()) col->addWidget(new QLabel("No examples were found.", page));
        add_scripts(root, page, col);
        col->addStretch(1);
        scroll_->setWidget(page);
        apply_filter();
    }

private:
    struct Card {
        QWidget* card;
        QLabel* heading;
        QWidget* holder; // the section's grid, hidden with its heading so a filter leaves no gaps
        QString words;
    };

    QWidget* make_card(const Example& e, QWidget* parent) {
        auto* card = new QFrame(parent);
        card->setObjectName("exampleCard");
        card->setProperty("examplePath", e.path);
        card->setFrameShape(QFrame::StyledPanel);
        card->setFixedWidth(kThumbW + 20);
        card->setToolTip(QDir::toNativeSeparators(e.path));
        auto* v = new QVBoxLayout(card);
        auto* pic = new QLabel(card);
        pic->setFixedSize(kThumbW, kThumbH);
        pic->setAlignment(Qt::AlignCenter);
        pic->setPixmap(thumbnail_of(e.thumbnail));
        v->addWidget(pic);
        auto* title = new QLabel(e.title, card);
        QFont f = title->font();
        f.setBold(true);
        title->setFont(f);
        v->addWidget(title);
        auto* text = new QLabel(e.text.isEmpty() ? QFileInfo(e.path).fileName() : e.text, card);
        text->setWordWrap(true);
        text->setAlignment(Qt::AlignLeft | Qt::AlignTop);
        // Room for four lines, so cards side by side stand level.
        text->setFixedHeight(text->fontMetrics().lineSpacing() * 4 + 2);
        v->addWidget(text);
        auto* row = new QHBoxLayout();
        auto* open = new QPushButton("Open", card);
        open->setToolTip("Open this example in place of the scene");
        auto* import = new QPushButton("Import", card);
        import->setToolTip("Bring this example's nodes into the scene");
        auto* reference = new QPushButton("Reference", card);
        reference->setToolTip("Reference this example into the scene, under a namespace of its name");
        row->addWidget(open);
        row->addWidget(import);
        row->addWidget(reference);
        v->addLayout(row);
        const QString path = e.path, section = e.section;
        connect(open, &QPushButton::clicked, this, [this, path, section] {
            if (!main_->confirm_unsaved()) return;
            main_->open_example(path, context_of(section));
        });
        connect(import, &QPushButton::clicked, this, [path] {
            az::exec("file", QJsonObject{{"args", QJsonArray{path}}, {"import", true}});
            Host::get()->poke();
        });
        connect(reference, &QPushButton::clicked, this, [path] {
            az::exec("file", QJsonObject{{"args", QJsonArray{path}}, {"reference", true}, {"namespace", QFileInfo(path).completeBaseName()}});
            Host::get()->poke();
        });
        return card;
    }

    // The example scripts, which go to the Script Editor.
    void add_scripts(const QString& root, QWidget* page, QVBoxLayout* col) {
        if (root.isEmpty()) return;
        const QDir scripts(QDir(root).absoluteFilePath("scripts"));
        const QStringList files = scripts.entryList({"*.py", "*.mel"}, QDir::Files, QDir::Name);
        if (files.isEmpty()) return;
        auto* heading = new QLabel("Scripts", page);
        QFont f = heading->font();
        f.setPointSizeF(f.pointSizeF() * 1.3);
        f.setBold(true);
        heading->setFont(f);
        col->addWidget(heading);
        for (const QString& name : files) {
            const QString path = scripts.absoluteFilePath(name);
            auto* b = new QPushButton(name + " in the Script Editor", page);
            b->setObjectName("exampleScript");
            b->setStyleSheet("text-align: left; padding: 4px 8px;");
            connect(b, &QPushButton::clicked, this, [this, path] { main_->load_example_script(path); });
            col->addWidget(b);
            cards_.append({b, heading, nullptr, name.toLower()});
        }
    }

    void apply_filter() {
        const QStringList words = filter_->text().toLower().split(' ', Qt::SkipEmptyParts);
        QHash<QLabel*, bool> any;
        QHash<QLabel*, QWidget*> holders;
        for (const Card& c : cards_) {
            bool show = true;
            for (const QString& w : words) show = show && c.words.contains(w);
            c.card->setVisible(show);
            any[c.heading] = any.value(c.heading) || show;
            if (c.holder) holders[c.heading] = c.holder;
        }
        for (auto it = any.begin(); it != any.end(); ++it) {
            if (it.key()) it.key()->setVisible(it.value());
            if (QWidget* h = holders.value(it.key())) h->setVisible(it.value());
        }
    }

    MainWindow* main_;
    QLineEdit* filter_;
    QLabel* folder_;
    QScrollArea* scroll_;
    QList<Card> cards_;
    QWidget* holder_ = nullptr;
};

} // namespace

void MainWindow::show_examples_gallery() {
    static QPointer<ExamplesGallery> gallery;
    if (!gallery) gallery = new ExamplesGallery(this);
    gallery->refresh();
    gallery->show();
    gallery->raise();
    gallery->activateWindow();
}

void MainWindow::open_example(const QString& path, const QString& context) {
    open_file(path);
    if (context.isEmpty()) return;
    // The Geometry context is of one object: the mesh with the most history.
    if (context == "geometry")
        mel("{ string $best = \"\"; int $most = 0; for ($m in `ls -type mesh -noIntermediate`) { string $h[] = `listHistory $m`; if (size($h) > $most) { $most = size($h); string $p[] = `listRelatives -parent $m`; $best = $p[0]; } } "
            "if ($best != \"\") contextView -context geometry -root $best; else contextView -context geometry; }");
    else
        mel("contextView -context " + context + ";");
}

void MainWindow::load_example_script(const QString& path) {
    show_script_editor();
    if (script_editor_) script_editor_->load_file(path);
}

} // namespace az
