#include <QAccessible>
#include <QClipboard>
#include <QGuiApplication>
#include <QTest>

#include "bash.h"
#include "contrast.h"
#include "interface.h"

namespace {

constexpr const char *Settings = "config/seaglass/settings.toml";
constexpr quint32 KeyComma = 51;
constexpr quint32 KeyF = 33;

bool isOpen(const Desk &desk) { return desk.item("settings")->isVisible(); }
QQuickItem *part(const Desk &desk, const char *name) { return Desk::in(desk.item("settings"), name); }

void open(const Desk &desk)
{
    desk.press(KeyComma, Both);
    QVERIFY(isOpen(desk));
}

/// The choices of a picker, in their order.
QList<QQuickItem *> choices(const Desk &desk, const char *name)
{
    QList<QQuickItem *> found;
    for (QQuickItem *item : desk.all("choice")) {
        if (part(desk, name)->isAncestorOf(item))
            found += item;
    }
    std::ranges::sort(found, {}, [](const QQuickItem *item) { return item->property("index").toInt(); });
    return found;
}

int picked(const Desk &desk, const char *name) { return part(desk, name)->property("at").toInt(); }
bool on(const Desk &desk, const char *name) { return part(desk, name)->property("on").toBool(); }
void key(const Desk &desk, Qt::Key key) { QTest::keyClick(desk.window, key); }

/// Takes one of many from the menu of a setting, by keyboard.
void choose(const Desk &desk, const char *name, int index)
{
    key(desk, Qt::Key_Space);
    auto *menu = part(desk, name)->findChild<QObject *>(QStringLiteral("chooserMenu"));
    QTRY_VERIFY(menu && menu->property("opened").toBool());
    QTRY_VERIFY(menu->property("currentIndex").toInt() >= 0);
    while (menu->property("currentIndex").toInt() != index)
        key(desk, menu->property("currentIndex").toInt() < index ? Qt::Key_Down : Qt::Key_Up);
    key(desk, Qt::Key_Return);
    QTRY_VERIFY(!menu->property("visible").toBool());
    QTRY_VERIFY(part(desk, name)->hasActiveFocus());
}

/// Goes with Tab to one of the settings.
void goTo(const Desk &desk, const char *name)
{
    desk.toSetting(name);
    for (int step = 0; step < 80 && !part(desk, name)->hasActiveFocus(); ++step)
        key(desk, Qt::Key_Tab);
    QVERIFY2(part(desk, name)->hasActiveFocus(), qPrintable(desk.window->activeFocusItem()->objectName()));
    // Nobody presses what can't be seen.
    const QQuickItem *card = part(desk, "settingsCard");
    QTRY_VERIFY2(QRectF(0, 0, card->width(), card->height()).contains(part(desk, name)->mapRectToItem(card, part(desk, name)->boundingRect())), name);
}

} // namespace

class SettingsTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void init()
    {
        prepareInterface(*qGuiApp, QLocale(QLocale::English));
    }

    void itShowsWhatTheFileSays()
    {
        const Home home;
        home.write(Settings, "theme = \"day\"\ntext_size = 21\nalerts = false\nsolid_panels = true\n");
        const Desk desk;
        desk.click(desk.item("openSettings"));
        QVERIFY(isOpen(desk));
        QCOMPARE(picked(desk, "language"), 0);
        QCOMPARE(picked(desk, "theme"), 1);
        QCOMPARE(part(desk, "number")->property("text").toString(), QStringLiteral("21"));
        QCOMPARE(picked(desk, "letters"), 0);
        QVERIFY(on(desk, "solid") && !on(desk, "alerts") && on(desk, "arrows") && on(desk, "output"));
        // Changed in an editor meanwhile.
        home.write(Settings, "theme = \"night\"\n");
        QTRY_COMPARE(picked(desk, "theme"), 2);
        QCOMPARE(part(desk, "number")->property("text").toString(), QStringLiteral("17"));
        QVERIFY(!on(desk, "solid") && on(desk, "alerts"));
        // A press beside it closes it.
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, {20, desk.window->height() - 20});
        QVERIFY(!isOpen(desk));
        QVERIFY(desk.view->hasActiveFocus());
    }

    void everyChangeCountsAtOnce()
    {
        const Home home;
        QFile::remove(home.path(Settings));
        const Desk desk;
        // The first question, without which all of them stand in the file.
        QTRY_VERIFY(desk.item("firstQuestion")->isVisible());
        desk.press(1, {}, Qt::Key_Escape);
        const QByteArray usual = home.read(Settings);
        QVERIFY(usual.contains("# In points"));
        QByteArray wanted = usual;
        const auto changes = [&](const QByteArray &from, const QByteArray &to) {
            QVERIFY(wanted.contains(from));
            wanted.replace(from, to);
            QCOMPARE(home.read(Settings), wanted);
        };
        open(desk);
        desk.click(choices(desk, "theme")[1]);
        changes("theme = \"system\"", "theme = \"day\"");
        QVERIFY(!desk.view->night());
        desk.click(choices(desk, "theme")[2]);
        changes("theme = \"day\"", "theme = \"night\"");
        QVERIFY(desk.view->night());
        QCOMPARE(picked(desk, "tint"), 0);
        const QColor smoke = part(desk, "settingsCard")->property("color").value<QColor>();
        desk.click(choices(desk, "tint")[1]);
        changes("glass = \"smoke\"", "glass = \"blue\"");
        QCOMPARE(picked(desk, "tint"), 1);
        QVERIFY(part(desk, "settingsCard")->property("color").value<QColor>() != smoke);
        desk.toSetting("size");
        desk.click(part(desk, "more"));
        changes("text_size = 17", "text_size = 18");
        QCOMPARE(desk.view->textSize(), 18.0);
        desk.click(part(desk, "less"));
        desk.click(part(desk, "less"));
        changes("text_size = 18", "text_size = 16");
        desk.click(choices(desk, "letters")[1]);
        changes("arabic_font = \"plex\"", "arabic_font = \"naskh\"");
        QVERIFY(desk.view->naskh());
        goTo(desk, "solid");
        desk.click(part(desk, "solid"));
        changes("solid_panels = false", "solid_panels = true");
        QVERIFY(desk.workspace->solidPanels());
        goTo(desk, "alerts");
        desk.click(part(desk, "alerts"));
        changes("alerts = true", "alerts = false");
        goTo(desk, "arrows");
        desk.click(part(desk, "arrows"));
        changes("arrows_follow_text = true", "arrows_follow_text = false");
        QVERIFY(!desk.view->property("arrowsFollowText").toBool());
        goTo(desk, "language");
        desk.click(choices(desk, "language")[1]);
        changes("language = \"system\"", "language = \"ar\"");
        QCOMPARE(QGuiApplication::layoutDirection(), Qt::RightToLeft);
        QVERIFY(isOpen(desk));
        QVERIFY(part(desk, "language")->hasActiveFocus());
        QVERIFY(choices(desk, "language")[0]->mapToScene({}).x() > choices(desk, "language")[1]->mapToScene({}).x());
        desk.click(choices(desk, "language")[0]);
        changes("language = \"ar\"", "language = \"system\"");
    }

    void theKeyboardReachesEverything()
    {
        const Home home;
        const Desk desk;
        open(desk);
        QVERIFY(part(desk, "settingWanted")->hasActiveFocus());
        key(desk, Qt::Key_Down);
        QVERIFY(part(desk, "theme")->hasActiveFocus());
        key(desk, Qt::Key_Right);
        QCOMPARE(picked(desk, "theme"), 1);
        key(desk, Qt::Key_Right);
        key(desk, Qt::Key_Right);
        QCOMPARE(picked(desk, "theme"), 2);
        key(desk, Qt::Key_Left);
        QCOMPARE(picked(desk, "theme"), 1);
        goTo(desk, "size");
        key(desk, Qt::Key_Left);
        QCOMPARE(desk.workspace->textSize(), 16.0);
        goTo(desk, "solid");
        key(desk, Qt::Key_Space);
        QVERIFY(on(desk, "solid"));
        key(desk, Qt::Key_Return);
        QVERIFY(!on(desk, "solid"));
        // In Arabic, the next choice stands to the left.
        goTo(desk, "language");
        key(desk, Qt::Key_Right);
        QCOMPARE(picked(desk, "language"), 1);
        goTo(desk, "theme");
        key(desk, Qt::Key_Left);
        QCOMPARE(picked(desk, "theme"), 2);
        // Around from the first to the last.
        goTo(desk, "language");
        key(desk, Qt::Key_Up);
        QVERIFY(part(desk, "settingWanted")->hasActiveFocus());
        key(desk, Qt::Key_Up);
        QVERIFY(part(desk, "closeSettings")->hasActiveFocus());
        key(desk, Qt::Key_Escape);
        QVERIFY(!isOpen(desk));
    }

    void theGroupsStandAtTheSide()
    {
        const Home home;
        const Desk desk;
        open(desk);
        QVERIFY(part(desk, "theme")->isVisible() && !part(desk, "size")->isVisible());
        key(desk, Qt::Key_Tab);
        QVERIFY(part(desk, "groupNames")->hasActiveFocus());
        key(desk, Qt::Key_Down);
        QVERIFY(!part(desk, "theme")->isVisible() && part(desk, "size")->isVisible());
        key(desk, Qt::Key_Tab);
        QVERIFY(part(desk, "language")->hasActiveFocus());
        // The panel stays where it is, whatever stands in it.
        const QRectF card = part(desk, "settingsCard")->mapRectToScene(part(desk, "settingsCard")->boundingRect());
        for (QQuickItem *name : desk.all("groupName")) {
            desk.click(name);
            QCOMPARE(part(desk, "settingsCard")->mapRectToScene(part(desk, "settingsCard")->boundingRect()), card);
        }
        QVERIFY(part(desk, "checkVersion")->isVisible() && !part(desk, "shortcutsPage")->isVisible());
        desk.click(desk.withId("groupName", 6));
        QVERIFY(part(desk, "shortcutsPage")->isVisible());
        desk.click(part(desk, "closeSettings"));
        QVERIFY(!isOpen(desk));
        // Too narrow for a side, all of them stand below each other.
        desk.window->resize(500, 600);
        QTRY_VERIFY(part(desk, "settingsCard")->width() <= 500);
        open(desk);
        QVERIFY(!part(desk, "groupNames")->isVisible());
        QTRY_VERIFY(part(desk, "theme")->isVisible() && part(desk, "size")->isVisible() && part(desk, "copy_on_select")->isVisible());
    }

    void aSettingIsFoundByItsWords()
    {
        const Home home;
        const Desk desk;
        open(desk);
        write(desk, QStringLiteral("SPACE lines"));
        QTRY_VERIFY(part(desk, "space")->isVisible());
        QVERIFY(!part(desk, "theme")->isVisible() && !part(desk, "size")->isVisible());
        key(desk, Qt::Key_Return);
        QVERIFY(part(desk, "space")->hasActiveFocus());
        key(desk, Qt::Key_Right);
        QCOMPARE(picked(desk, "space"), 2);
        // Who types looks for something else.
        write(desk, QStringLiteral("zzz"));
        QVERIFY(part(desk, "settingWanted")->hasActiveFocus());
        QCOMPARE(part(desk, "settingWanted")->property("text").toString(), QStringLiteral("SPACE lineszzz"));
        QVERIFY(part(desk, "noSetting")->isVisible());
        key(desk, Qt::Key_Escape);
        QVERIFY(isOpen(desk));
        QVERIFY(part(desk, "theme")->isVisible() && !part(desk, "space")->isVisible());
        // Also what is off and out of sight.
        write(desk, QStringLiteral("copy as"));
        QVERIFY(part(desk, "copy_on_select")->isVisible());
        desk.click(desk.withId("groupName", 0));
        QCOMPARE(part(desk, "settingWanted")->property("text").toString(), QString());
        QVERIFY(part(desk, "theme")->isVisible());
        key(desk, Qt::Key_Escape);
        QVERIFY(!isOpen(desk));
    }

    void advancedFeaturesAreOffUntilTheyAreWanted()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const auto copied = [] { return QGuiApplication::clipboard()->text(); };
        const auto select = [&](const QString &words) {
            type(desk, QStringLiteral("clear; echo ") + words);
            QTRY_VERIFY(textRows(desk.view).contains(words));
            QVERIFY(ready(desk));
            const auto row = static_cast<double>(textRows(desk.view).indexOf(words));
            const QPoint place = desk.view->mapToScene(QPointF(desk.view->cellSize().width() * 2, (row + 0.5) * desk.view->cellSize().height())).toPoint();
            QTest::mouseDClick(desk.window, Qt::LeftButton, {}, place);
        };
        QGuiApplication::clipboard()->setText(QStringLiteral("before"));
        select(QStringLiteral("first"));
        QTRY_COMPARE(QGuiApplication::clipboard()->supportsSelection() ? QGuiApplication::clipboard()->text(QClipboard::Selection)
                                                                      : QStringLiteral("first"), QStringLiteral("first"));
        QTest::qWait(50);
        QCOMPARE(copied(), QStringLiteral("before"));

        open(desk);
        QVERIFY(!desk.item("copy_on_select") || !desk.item("copy_on_select")->isVisible());
        goTo(desk, "copy_on_select");
        QVERIFY(!on(desk, "copy_on_select"));
        key(desk, Qt::Key_Space);
        QVERIFY(on(desk, "copy_on_select"));
        QVERIFY(home.read(Settings).contains("copy_on_select = true"));
        key(desk, Qt::Key_Escape);
        select(QStringLiteral("second"));
        QTRY_COMPARE(copied(), QStringLiteral("second"));
        // The next time the usual ones are in sight, and nothing else.
        open(desk);
        QVERIFY(!desk.item("copy_on_select")->isVisible());
    }

    void otherLettersAndMoreRoom()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const QSizeF before = desk.view->cellSize();
        open(desk);
        goTo(desk, "space");
        key(desk, Qt::Key_Right);
        QVERIFY(home.read(Settings).contains("line_space = 1.7"));
        QVERIFY(desk.view->cellSize().height() > before.height());

        const QStringList fonts = Workspace::latinFonts();
        QVERIFY(fonts.contains(QStringLiteral("IBM Plex Mono")) && !fonts.contains(QStringLiteral("IBM Plex Sans Arabic")));
        goTo(desk, "latin");
        const qsizetype other = fonts.indexOf(QStringLiteral("IBM Plex Mono")) == 0 ? 1 : 0;
        if (fonts.size() < 2)
            QSKIP("there is only one such font here");
        choose(desk, "latin", static_cast<int>(other));
        QCOMPARE(desk.workspace->latinFont(), fonts[other]);
        QVERIFY(home.read(Settings).contains("latin_font = \"" + fonts[other].toUtf8()));
        // One whose letters differ in width would leave the grid.
        home.write(Settings, "latin_font = \"IBM Plex Sans Arabic\"\n");
        QTRY_COMPARE(desk.workspace->latinFont(), QStringLiteral("IBM Plex Mono"));
        QTRY_COMPARE(desk.view->cellSize(), before);
    }

    void otherColoursAlsoFromKonsole()
    {
        const Home home;
        prepare(home);
        QByteArray file = "[Background]\nColor=40,20,60\n[Foreground]\nColor=45,25,65\n[General]\nDescription=My Colours\n";
        for (int index = 0; index < 8; ++index) {
            for (const char *kind : {"", "Intense"})
                file += "[Color" + QByteArray::number(index) + kind + "]\nColor=200," + QByteArray::number(20 * index) + ",90\n";
        }
        home.write("data/konsole/Mine.colorscheme", file);
        home.write("data/konsole/Grey.colorscheme", QByteArray(file).replace("40,20,60", "120,120,120"));
        home.write("data/konsole/Broken.colorscheme", "[Background]\nColor=1,2\n");
        home.write(Settings, "theme = \"night\"\n");
        const Desk desk;
        QVERIFY(ready(desk));
        open(desk);
        goTo(desk, "colours");
        QCOMPARE(part(desk, "colours")->property("text").toString(), QStringLiteral("Glass"));
        QStringList names;
        for (const QVariant &choice : desk.workspace->colourChoices(true))
            names += choice.toMap().value(QStringLiteral("text")).toString();
        QVERIFY(names.contains(QStringLiteral("Gruvbox")) && names.contains(QStringLiteral("My Colours")));
        QVERIFY(!names.contains(QStringLiteral("Grey")) && !names.contains(QStringLiteral("Broken")));
        choose(desk, "colours", static_cast<int>(names.indexOf(QStringLiteral("My Colours"))));
        QVERIFY(home.read(Settings).contains("night_colours = \"Mine.colorscheme\""));
        const QColor ground(40, 20, 60);
        QCOMPARE(desk.colourOf("panel"), ground);
        // The letters of the file could not be read on its ground.
        const auto row = desk.view->rowAt(0);
        const QColor letters = row->pieces().front().text->formats().constFirst().format.foreground().color();
        QVERIFY(contrast(letters, ground) >= 4.5);
        QVERIFY(contrast(desk.workspace->colours(true).focus, ground) >= 3);
        // The day keeps its own.
        QCOMPARE(desk.workspace->dayGround(), Colours::of(Tint::Smoke, false).ground);
    }

    void otherKeysForWhatTheWindowDoes()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        open(desk);
        desk.toSetting("openShortcuts");
        const QQuickItem *page = part(desk, "shortcutsPage");
        QVERIFY(page->isVisible());
        goTo(desk, "shortcuts");
        const auto keysOf = [&](const char *text) {
            for (const QVariant &shortcut : page->property("shortcuts").toList()) {
                if (shortcut.toMap().value(QStringLiteral("text")).toString() == QLatin1StringView(text))
                    return shortcut.toMap().value(QStringLiteral("keys")).toString();
            }
            return QStringLiteral("not there");
        };
        QCOMPARE(keysOf("New session"), QStringLiteral("Ctrl+Shift+T"));
        // The first one. A key alone is for writing.
        key(desk, Qt::Key_Return);
        QVERIFY(part(desk, "keyCatcher")->hasActiveFocus());
        desk.press(KeyF);
        QVERIFY(part(desk, "shortcutsHint")->property("text").toString().contains(QStringLiteral("needed for writing")));
        // Those of another one are not taken by a slip.
        desk.press(KeyD, Both);
        QCOMPARE(keysOf("New session"), QStringLiteral("Ctrl+Shift+T"));
        QCOMPARE(desk.all("panel").size(), 1);
        QVERIFY(part(desk, "shortcutsHint")->property("text").toString().contains(QStringLiteral("New session beside this one")));
        desk.press(KeyD, Both);
        QCOMPARE(keysOf("New session"), QStringLiteral("Ctrl+Shift+D"));
        QCOMPARE(keysOf("New session beside this one"), QString());
        QVERIFY(home.read(Settings).contains("new_session = \"Ctrl+Shift+D\""));
        QVERIFY(part(desk, "shortcuts")->hasActiveFocus());
        // The usual ones come back.
        key(desk, Qt::Key_Return);
        key(desk, Qt::Key_Backspace);
        QCOMPARE(keysOf("New session"), QStringLiteral("Ctrl+Shift+T"));
        key(desk, Qt::Key_Down);
        key(desk, Qt::Key_Return);
        key(desk, Qt::Key_Escape);
        QCOMPARE(keysOf("New session beside this one"), QString());
        QVERIFY(isOpen(desk));
        key(desk, Qt::Key_Escape);
        QVERIFY(!isOpen(desk));
        QVERIFY(ready(desk));
        // In a narrow window it is a page of its own, with a way back.
        desk.window->resize(500, 500);
        QTRY_VERIFY(part(desk, "settingsCard")->width() <= 500);
        open(desk);
        goTo(desk, "openShortcuts");
        key(desk, Qt::Key_Return);
        QVERIFY(page->isVisible() && part(desk, "shortcuts")->hasActiveFocus());
        key(desk, Qt::Key_Escape);
        QVERIFY(!page->isVisible() && isOpen(desk));
        QVERIFY(part(desk, "openShortcuts")->hasActiveFocus());
        key(desk, Qt::Key_Escape);
        QVERIFY(ready(desk));
        desk.press(KeyD, Both);
        QTest::qWait(50);
        QCOMPARE(desk.all("panel").size(), 1);
    }

    void asManyLinesAreKeptAsWanted()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        open(desk);
        goTo(desk, "lines");
        QCOMPARE(picked(desk, "lines"), 1);
        key(desk, Qt::Key_Left);
        QVERIFY(home.read(Settings).contains("scrollback = 2000"));
        QCOMPARE(desk.workspace->scrollback(), 2000);
    }

    void whatHasTheKeyboardIsInSight()
    {
        const Home home;
        const Desk desk;
        for (const QSize size : {QSize(360, 200), QSize(500, 400)}) {
            desk.window->resize(size);
            QTRY_VERIFY(part(desk, "settingsCard")->width() <= size.width());
            open(desk);
            for (const char *name : {"settingWanted", "theme", "tint", "colours", "solid", "rowLines", "language", "size", "space", "latin", "letters", "arrows", "voice", "alerts", "remind", "alert_sound", "keepRunning",
                                     "output", "lines", "clearSearch", "awaySwitch", "limitsSwitch", "callsSwitch", "press_answers", "clean_copy", "awake", "guide", "shorter_ways", "careful", "easy_copy", "tasks", "practise", "claudeSteps", "forgetLearned",
                                     "easy_width", "command_on_top", "fold_output", "copy_on_select", "hints", "command_box", "fixes", "servers", "more_windows", "drop_down", "tray", "sessions_from_inside", "ai",
                                     "openSettingsFile", "saveSettings", "bringSettingsBack", "resetSettings", "openShortcuts",
                                     "checkVersion", "check_updates", "showChanges", "showGuide", "reportProblem", "openSource", "openLicense", "closeSettings", "settingWanted"}) {
                QVERIFY2(part(desk, name)->hasActiveFocus(), name);
                const bool above = QLatin1StringView(name) == QLatin1StringView("settingWanted") || QLatin1StringView(name) == QLatin1StringView("closeSettings");
                const QQuickItem *page = part(desk, above ? "settingsCard" : "settingsPage");
                QTRY_VERIFY2(QRectF(0, 0, page->width(), page->height())
                                 .contains(part(desk, name)->mapRectToItem(page, part(desk, name)->boundingRect())), name);
                key(desk, Qt::Key_Tab);
            }
            key(desk, Qt::Key_Escape);
        }
    }

    void thingsMoveWhereTheDesktopWantsIt()
    {
        const Home home;
        home.write("config/kdeglobals", "[KDE]\nAnimationDurationFactor=1\n");
        Desk desk;
        QTRY_VERIFY(desk.look()->property("moves").toBool());
        QQuickItem *panel = desk.item("settings");
        QQuickItem *card = part(desk, "settingsCard");
        open(desk);
        QTRY_COMPARE(card->opacity(), 1.0);
        QTRY_COMPARE(card->scale(), 1.0);
        // The knob is on its way, and arrives.
        QQuickItem *lever = part(desk, "solid");
        desk.click(lever);
        QVERIFY(on(desk, "solid"));
        const auto knob = [&] { return Desk::in(lever, "knob")->x(); };
        const double before = knob();
        QVERIFY(before < lever->width() / 2);
        QTRY_COMPARE(knob(), lever->width() - 23);
        // All colours go over together, and end where they should.
        desk.click(choices(desk, "tint")[1]);
        const auto side = [&] { return desk.look()->property("side").value<QColor>(); };
        QTRY_COMPARE(desk.look()->property("arrived").toDouble(), 1.0);
        QCOMPARE(side(), desk.look()->property("now").value<QObject *>()->property("side").value<QColor>());
        // Another page is whole after a moment, and one can go on at once.
        desk.click(desk.withId("groupName", 5));
        desk.click(desk.withId("groupName", 2));
        QVERIFY(part(desk, "alerts")->isVisible());
        QTRY_COMPARE(part(desk, "settingsPage")->opacity(), 1.0);
        // Closing gives the keyboard back before the panel is gone, and it can come
        // again in the middle of that.
        key(desk, Qt::Key_Escape);
        QVERIFY(desk.view->hasActiveFocus() && !panel->isEnabled());
        desk.press(KeyComma, Both);
        QTRY_COMPARE(card->opacity(), 1.0);
        QTest::qWait(250);
        QVERIFY(panel->isVisible() && panel->isEnabled());
        key(desk, Qt::Key_Escape);
        QTRY_VERIFY(!panel->isVisible());
    }

    void aPressAnywhereOnASettingTurnsIt()
    {
        const Home home;
        const Desk desk;
        open(desk);
        desk.toSetting("alerts");
        QVERIFY(on(desk, "alerts"));
        const QQuickItem *lever = part(desk, "alerts");
        desk.settle(lever);
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, lever->mapToScene({-250, lever->height() / 2}).toPoint());
        QVERIFY(!on(desk, "alerts"));
        QVERIFY(home.read(Settings).contains("alerts = false"));
        QVERIFY(lever->hasActiveFocus());
        // How many of the advanced ones are on stands beside their name.
        const auto many = [&] { return QAccessible::queryAccessibleInterface(desk.withId("groupName", 5))->text(QAccessible::Name); };
        QCOMPARE(many(), QStringLiteral("Advanced"));
        desk.toSetting("hints");
        desk.click(part(desk, "hints"));
        QCOMPARE(many(), QStringLiteral("Advanced, On: 1"));
    }

    void everySettingHasItsPicture()
    {
        const Home home;
        const Desk desk;
        open(desk);
        int count = 0;
        for (QQuickItem *picture : desk.all("settingPicture")) {
            QVERIFY2(!picture->property("drawing").isNull(), qPrintable(picture->property("of").toString()));
            ++count;
        }
        QCOMPARE(count, 33);
        // In a narrow window the words need the room.
        desk.window->resize(420, 600);
        QTRY_VERIFY(desk.all("settingPicture").isEmpty());
    }

    void nothingIsDeletedByASlip()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo remember-me"));
        QVERIFY(desk.shows(desk.view, QStringLiteral("remember-me")));
        const auto kept = [&] {
            QTest::qWait(20);
            return !QDir(home.path("data/seaglass/output")).isEmpty();
        };
        QTRY_VERIFY_WITH_TIMEOUT(kept(), 10000);
        open(desk);
        goTo(desk, "output");
        key(desk, Qt::Key_Space);
        QVERIFY(desk.item("question")->isVisible());
        QVERIFY(desk.item("keepOpen")->hasActiveFocus());
        key(desk, Qt::Key_Return);
        QVERIFY(on(desk, "output") && kept());
        QVERIFY(part(desk, "output")->hasActiveFocus());
        key(desk, Qt::Key_Space);
        key(desk, Qt::Key_Tab);
        key(desk, Qt::Key_Return);
        QVERIFY(!on(desk, "output"));
        QTRY_VERIFY(!kept());
        // On again needs no question.
        key(desk, Qt::Key_Space);
        QVERIFY(on(desk, "output"));

        const auto known = [&] { return home.read("data/seaglass/library").contains("remember-me"); };
        QTRY_VERIFY(known());
        goTo(desk, "clearSearch");
        key(desk, Qt::Key_Return);
        QVERIFY(desk.item("question")->isVisible());
        key(desk, Qt::Key_Escape);
        QVERIFY(known());
        key(desk, Qt::Key_Return);
        key(desk, Qt::Key_Tab);
        key(desk, Qt::Key_Return);
        QTRY_VERIFY(!known());
        QVERIFY(isOpen(desk));
    }

    void whatCanNotBeSavedIsTold()
    {
        const Home home;
        const Desk desk;
        QFile::setPermissions(home.path(Settings), QFile::ReadOwner);
        open(desk);
        desk.click(part(desk, "solid"));
        QVERIFY(!on(desk, "solid"));
        QVERIFY(part(desk, "settingsNote")->isVisible());
        QVERIFY(part(desk, "settingsNote")->property("text").toString().contains(QStringLiteral("could not be saved")));
        QVERIFY(!desk.item("advice")->isVisible());
        QFile::setPermissions(home.path(Settings), QFile::ReadOwner | QFile::WriteOwner);
        desk.click(part(desk, "solid"));
        QVERIFY(on(desk, "solid"));
        QVERIFY(!part(desk, "settingsNote")->isVisible());
        // It can be read in every window, wherever the person is in the panel.
        QFile::setPermissions(home.path(Settings), QFile::ReadOwner);
        for (const QSize size : {QSize(1200, 780), QSize(1000, 600), QSize(360, 200)}) {
            desk.window->resize(size);
            desk.settle(part(desk, "settingsCard"));
            for (const char *name : {"theme", "output"}) {
                goTo(desk, name);
                desk.workspace->changeSetting(QStringLiteral("theme"), QStringLiteral("\"day\""));
                const QQuickItem *note = part(desk, "settingsNote");
                QTRY_VERIFY(note->isVisible());
                desk.settle(note);
                const auto place = [](const QQuickItem *item) { return item->mapRectToScene(item->boundingRect()); };
                const QRectF card = place(part(desk, "settingsCard"));
                QVERIFY2(card.contains(place(note)), qPrintable(QString::number(size.height())));
                // And what has the keyboard is still in sight above it.
                QTRY_VERIFY(place(part(desk, name)).top() < place(note).top());
                QVERIFY(place(note).height() <= card.height() / 2 + 1);
            }
        }
    }

    void theBarClosesIt()
    {
        const Home home;
        const Desk desk;
        open(desk);
        desk.click(desk.item("barText"));
        QVERIFY(!isOpen(desk));
        QVERIFY(desk.item("palette")->isVisible());
        QTRY_VERIFY(desk.item("wanted")->hasActiveFocus());
    }

    void aQuestionFitsInASmallWindow()
    {
        const Home home;
        const Desk desk;
        desk.window->resize(360, 500);
        open(desk);
        desk.settle(part(desk, "settingsCard"));
        goTo(desk, "output");
        key(desk, Qt::Key_Space);
        QVERIFY(desk.item("question")->isVisible());
        desk.settle(desk.item("sure"));
        const auto place = [](const QQuickItem *item) { return item->mapRectToScene(item->boundingRect()); };
        const QRectF text = place(desk.item("questionText"));
        for (const char *name : {"sure", "keepOpen"}) {
            QVERIFY2(place(desk.item(name)).left() >= text.left() - 1, name);
            QVERIFY2(place(desk.item(name)).right() <= text.right() + 1, name);
        }
    }

    void noKeyReachesTheSession()
    {
        const Home home("stty raw -echo; printf 'here:'; exec cat");
        const Desk desk;
        QVERIFY(desk.shows(desk.view, QStringLiteral("here:")));
        open(desk);
        write(desk, QStringLiteral("abc "));
        goTo(desk, "closeSettings");
        QTest::keyPress(desk.window, Qt::Key_Return);
        QVERIFY(!isOpen(desk));
        // Enter is still held.
        for (int again = 0; again < 3; ++again) {
            QKeyEvent held(QEvent::KeyPress, Qt::Key_Return, {}, 28 + 8, 0, 0, QStringLiteral("\r"), true);
            QCoreApplication::sendEvent(desk.window, &held);
        }
        QTest::keyRelease(desk.window, Qt::Key_Return);
        QVERIFY(desk.view->hasActiveFocus());
        write(desk, QStringLiteral("z"));
        QVERIFY(desk.shows(desk.view, QStringLiteral("z")));
        QCOMPARE(textRows(desk.view), QStringList{QStringLiteral("here:z")});
    }

    void theKeysOfTheWindowStillCount()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        open(desk);
        // The size can be tried with its own keys.
        desk.press(13, Qt::ControlModifier);
        QVERIFY(isOpen(desk));
        QCOMPARE(part(desk, "number")->property("text").toString(), QStringLiteral("18"));
        // From there, one step down is the size in the file again.
        desk.toSetting("size");
        desk.click(part(desk, "less"));
        QCOMPARE(desk.workspace->textSize(), 17.0);
        desk.press(25, Both);
        QVERIFY(!isOpen(desk));
        QVERIFY(desk.item("palette")->isVisible());
        write(desk, QStringLiteral("settings"));
        // The page itself, its file, and what is done with all of them.
        QTRY_COMPARE(desk.all("found").size(), 5);
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QVERIFY(isOpen(desk));
        QVERIFY(part(desk, "settingWanted")->hasActiveFocus());
        desk.press(KeyT, Both);
        QVERIFY(!isOpen(desk));
        QCOMPARE(desk.workspace->panes()->rowCount(), 2);
        QVERIFY(ready(desk));
        open(desk);
        desk.press(KeyComma, Both);
        QVERIFY(!isOpen(desk));
        open(desk);
        desk.press(KeyF, Both);
        QVERIFY(!isOpen(desk));
        QVERIFY(Desk::in(desk.panel(desk.workspace->focused()), "findText")->hasActiveFocus());
    }

    void theSettingsFileOpensInTheEditor()
    {
        const Home home;
        const Desk desk;
        open(desk);
        goTo(desk, "openSettingsFile");
        desk.click(part(desk, "openSettingsFile"));
        QTRY_COMPARE(home.read("edited"), "--goto " + home.path(Settings).toUtf8());
        QVERIFY(!isOpen(desk));
        // Without one, the desktop's program opens the file, not its folder.
        QVERIFY(desk.workspace->changeSetting(QStringLiteral("editor"), QStringLiteral("\"\"")));
        open(desk);
        goTo(desk, "openSettingsFile");
        desk.click(part(desk, "openSettingsFile"));
        QTRY_COMPARE(Desktop::instance().opened, QList<QUrl>{QUrl::fromLocalFile(home.path(Settings))});
    }

    void everythingIsReadable()
    {
        const Home home;
        Desk desk;
        for (const char *theme : {"night", "day"}) {
            QVERIFY(desk.workspace->changeSetting(QStringLiteral("theme"), QStringLiteral("\"%1\"").arg(QLatin1String(theme))));
            const auto colour = [&](const char *name) { return desk.look()->property(name).value<QColor>(); };
            const auto check = [&](const char *over, const char *ground, double least) {
                QVERIFY2(contrast(colour(over), colour(ground)) >= least, qPrintable(QStringLiteral("%1 %2 on %3").arg(
                    QLatin1String(theme), QLatin1String(over), QLatin1String(ground))));
            };
            check("text", "notice", 4.5);
            check("dim", "notice", 4.5);
            check("waits", "notice", 4.5);
            check("text", "button", 4.5);
            check("text", "buttonHovered", 4.5);
            check("inkOnFocus", "focus", 4.5);
            // Edges and signs.
            check("focus", "notice", 3);
            check("dim", "button", 3);
        }
    }

    void whoCanNotSeeHearsIt()
    {
        const Home home;
        const Desk desk;
        open(desk);
        const auto about = [&](const char *name) { return QAccessible::queryAccessibleInterface(part(desk, name)); };
        QCOMPARE(about("solid")->role(), QAccessible::CheckBox);
        QCOMPARE(about("solid")->text(QAccessible::Name), QStringLiteral("Solid panels"));
        QVERIFY(!about("solid")->state().checked);
        QCOMPARE(about("theme")->text(QAccessible::Name), QStringLiteral("Day and night: As the system"));
        QCOMPARE(about("size")->text(QAccessible::Name), QStringLiteral("Text size: 17"));
        for (const char *name : {"less", "more", "openSettingsFile", "clearSearch", "closeSettings"})
            QVERIFY2(!about(name)->text(QAccessible::Name).isEmpty(), name);
    }
};

QTEST_MAIN(SettingsTest)
#include "tst_settings.moc"
