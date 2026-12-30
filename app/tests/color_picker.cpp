// The colour picker's 0 to 1 row against Qt's own 0 to 255 fields. Linux:
// g++ -std=c++20 -fPIC -Iapp/src app/tests/color_picker.cpp app/src/colorchooser.cpp $(pkg-config --cflags --libs Qt6Widgets) -o color_picker
// QT_QPA_PLATFORM=offscreen ./color_picker [picture.png]
#include "colorchooser.h"
#include "host.h"
#include <QApplication>
#include <QDoubleSpinBox>
#include <QLabel>
#include <cmath>
#include <source_location>

static void require(bool ok, std::source_location at = std::source_location::current()) {
    if (!ok) qFatal("Colour picker check failed at line %u", unsigned(at.line()));
}

// The picker asks the core for nothing; the palette windows beside it do.
namespace az {
QJsonValue ask(const QString&, const QJsonObject&) { return {}; }
QJsonValue exec(const QString&, const QJsonObject&) { return {}; }
QJsonObject state() { return {}; }
}

static bool near(double a, double b) { return std::abs(a - b) < 1e-6; }

int main(int argc, char** argv) {
    QApplication app(argc, argv);
    az::ColorDialog d(QColor(255, 128, 0), nullptr, "Color", true);
    auto field = [&](const char* n) {
        auto* f = d.findChild<QDoubleSpinBox*>(QString("colorFloat") + n);
        require(f);
        return f;
    };
    // Opening on a colour shows it on both scales.
    require(near(field("Red")->value(), 1.0) && near(field("Green")->value(), 0.502) && near(field("Blue")->value(), 0.0));
    require(near(d.alpha(), 1.0));
    // Typed from 0 to 1: Qt's fields follow, and the value is the one typed, not the nearest of 256.
    field("Red")->setValue(0.5);
    field("Blue")->setValue(0.002);
    require(d.currentColor().red() == 128 && d.currentColor().green() == 128);
    require(d.rgb().at(0).toDouble() == 0.5 && d.rgb().at(2).toDouble() == 0.002);
    // Moved from 0 to 255: the row follows, and the channels left alone keep what was typed.
    QColor c = d.currentColor();
    c.setGreen(51);
    d.setCurrentColor(c);
    require(near(field("Green")->value(), 0.2) && near(d.rgb().at(1).toDouble(), 0.2));
    require(d.rgb().at(0).toDouble() == 0.5 && d.rgb().at(2).toDouble() == 0.002);
    field("Alpha")->setValue(0.25);
    require(d.alpha() == 0.25 && d.rgb().at(0).toDouble() == 0.5);
    // Without alpha there is no field for it, and the colour is opaque.
    az::ColorDialog plain(QColor(0, 0, 0, 10), nullptr, "Color");
    require(!plain.findChild<QDoubleSpinBox*>("colorFloatAlpha") && plain.color().alpha() == 255);
    if (argc > 1) {
        d.show();
        app.processEvents();
        require(d.grab().save(argv[1]));
    }
    return 0;
}
