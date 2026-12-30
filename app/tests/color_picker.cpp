// The colour picker's fields on both scales, 0 to 1.0 and 0 to 255. Linux:
// g++ -std=c++20 -fPIC -Iapp/src app/tests/color_picker.cpp app/src/colorchooser.cpp $(pkg-config --cflags --libs Qt6Widgets) -o color_picker
// QT_QPA_PLATFORM=offscreen ./color_picker [0-to-1.png [0-to-255.png]]
#include "colorchooser.h"
#include "host.h"
#include <QApplication>
#include <QComboBox>
#include <QDoubleSpinBox>
#include <QLabel>
#include <QSettings>
#include <QSpinBox>
#include <QTemporaryDir>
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
    QTemporaryDir prefs;
    require(prefs.isValid());
    QSettings::setDefaultFormat(QSettings::IniFormat);
    QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, prefs.path());
    app.setOrganizationName("ColorPickerTest");

    az::ColorDialog d(QColor(255, 128, 0), nullptr, "Color", true);
    auto field = [&](const char* n) {
        auto* f = d.findChild<QDoubleSpinBox*>(QString("color") + n);
        require(f);
        return f;
    };
    auto* scale = d.findChild<QComboBox*>("colorScale");
    require(scale && scale->currentIndex() == 0);
    // One set of fields: of Qt's own, only hue is left.
    int shown = 0;
    for (auto* s : d.findChildren<QSpinBox*>()) shown += !s->isHidden();
    require(shown == 1);
    require(near(field("Red")->value(), 1.0) && near(field("Green")->value(), 0.502) && near(field("Blue")->value(), 0.0));
    require(near(field("Sat")->value(), 1.0) && near(field("Val")->value(), 1.0) && near(d.alpha(), 1.0));

    // Typed from 0 to 1: the colour follows, and the value is the one typed, not the nearest of 256.
    field("Red")->setValue(0.5);
    field("Blue")->setValue(0.002);
    require(d.currentColor().red() == 128 && d.currentColor().green() == 128);
    require(d.rgb().at(0).toDouble() == 0.5 && d.rgb().at(2).toDouble() == 0.002);

    // The other scale shows the same colour and changes nothing.
    scale->setCurrentIndex(1);
    require(field("Red")->value() == 128 && field("Green")->value() == 128 && field("Blue")->value() == 1 && field("Alpha")->value() == 255);
    require(d.rgb().at(0).toDouble() == 0.5 && d.rgb().at(2).toDouble() == 0.002);
    field("Green")->setValue(51);
    require(near(d.rgb().at(1).toDouble(), 0.2) && d.rgb().at(0).toDouble() == 0.5);
    require(d.currentColor().green() == 51);
    if (argc > 2) {
        d.show();
        app.processEvents();
        require(d.grab().save(argv[2]));
    }
    scale->setCurrentIndex(0);
    require(near(field("Green")->value(), 0.2) && near(field("Red")->value(), 0.5));

    // Picked in Qt's part: the channels left alone keep what was typed.
    QColor c = d.currentColor();
    c.setGreen(102);
    d.setCurrentColor(c);
    require(near(field("Green")->value(), 0.4) && d.rgb().at(0).toDouble() == 0.5 && d.rgb().at(2).toDouble() == 0.002);
    field("Alpha")->setValue(0.25);
    require(d.alpha() == 0.25 && d.rgb().at(0).toDouble() == 0.5);

    // Saturation and value: down to grey and black and back, the hue and saturation are still there.
    field("Red")->setValue(0.0);
    field("Green")->setValue(0.5);
    field("Blue")->setValue(0.25);
    field("Sat")->setValue(0.0);
    require(near(d.rgb().at(0).toDouble(), 0.5) && near(d.rgb().at(2).toDouble(), 0.5));
    field("Sat")->setValue(1.0);
    field("Val")->setValue(0.0);
    require(near(d.rgb().at(1).toDouble(), 0.0));
    field("Val")->setValue(1.0);
    require(near(d.rgb().at(0).toDouble(), 0.0) && near(d.rgb().at(1).toDouble(), 1.0) && near(d.rgb().at(2).toDouble(), 0.5));
    if (argc > 1) {
        d.show();
        app.processEvents();
        require(d.grab().save(argv[1]));
    }

    // The scale is remembered. Without alpha there is no field for it, and the colour is opaque.
    scale->setCurrentIndex(1);
    az::ColorDialog plain(QColor(10, 20, 30, 40), nullptr, "Color");
    require(plain.findChild<QComboBox*>("colorScale")->currentIndex() == 1);
    require(plain.findChild<QDoubleSpinBox*>("colorBlue")->value() == 30);
    require(!plain.findChild<QDoubleSpinBox*>("colorAlpha") && plain.color().alpha() == 255);
    return 0;
}
