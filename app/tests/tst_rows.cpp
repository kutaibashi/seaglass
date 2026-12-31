#include <QQmlProperty>

#include "bash.h"
#include "words.h"

/// How a session stands in the sidebar: its AI, the profile, and what it needs.
class RowsTest : public QObject
{
    Q_OBJECT

    /// An AI that takes each line it reads as its title.
    static constexpr const char *Titled = "#!/bin/bash\nwhile read -r line; do\n[ \"$line\" = quit ] && exit\n"
                                          "printf '\\033]0;%s\\007' \"$line\"; done\n";

    static void program(const Home &home, const char *name)
    {
        home.write(name, Titled);
        QFile::setPermissions(home.path(name), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
    }
    /// What the part of a row says, if it can be seen.
    static QString says(QQuickItem *row, const char *name)
    {
        const QQuickItem *part = Desk::in(row, name);
        return part && part->isVisible() ? part->property("text").toString() : QString();
    }
    static bool shows(QQuickItem *row, const char *name)
    {
        const QQuickItem *part = Desk::in(row, name);
        return part && part->isVisible();
    }
    static QString assistantOf(QQuickItem *row, const char *name)
    {
        const QQuickItem *icon = Desk::in(row, name);
        return icon && icon->isVisible() ? icon->property("assistant").toString() : QStringLiteral("no icon");
    }
    static bool isDrawn(QQuickItem *row, const char *name)
    {
        const QQuickItem *picture = Desk::in(Desk::in(row, name), "assistantPicture");
        constexpr int Ready = 1;
        return picture && picture->isVisible() && picture->property("status").toInt() == Ready;
    }
    /// Its second line says something, or it has none.
    static bool hasNoEmptyLine(QQuickItem *row)
    {
        const bool second = !says(row, "rowFacts").trimmed().isEmpty() || !says(row, "rowBranch").trimmed().isEmpty();
        return (second || !says(row, "rowWords").trimmed().isEmpty()) == (row->height() > 36);
    }

private Q_SLOTS:
    void everyAssistantHasItsPicture()
    {
        const auto isThere = [](const QString &name) {
            const QImage picture(QStringLiteral(":/assistants/%1.png").arg(name));
            return picture.width() == 96 && picture.height() == 96;
        };
        const rust::Vec<rust::String> assistants = core::assistants();
        QVERIFY(assistants.size() >= 8);
        for (const rust::String &assistant : assistants) {
            const QString name = toQt(assistant);
            QVERIFY2(isThere(name + QStringLiteral("-night")) && isThere(name + QStringLiteral("-day")), qPrintable(name));
            QVERIFY2(isThere(name + QStringLiteral("-night-rests")) && isThere(name + QStringLiteral("-day-rests")), qPrintable(name));
        }
    }

    void theAiAndItsProfileStandInTheRow()
    {
        const Home home;
        prepare(home);
        program(home, "home/bin/codex");
        program(home, "home/bin/copilot");
        const Desk desk;
        QVERIFY(ready(desk));
        const int id = desk.workspace->focused();
        QQuickItem *row = desk.row(id);
        // Without an AI, a prompt.
        QCOMPARE(assistantOf(row, "rowIcon"), QString());
        QVERIFY(!isDrawn(row, "rowIcon"));
        QVERIFY(!shows(desk.panel(id), "panelIcon"));

        type(desk, QStringLiteral("codex -p review"));
        QTRY_COMPARE(assistantOf(row, "rowIcon"), QStringLiteral("codex"));
        QTRY_VERIFY(isDrawn(row, "rowIcon"));
        QCOMPARE(says(row, "rowTitle"), QStringLiteral("Codex"));
        QCOMPARE(says(row, "rowFacts"), QStringLiteral("review"));
        QCOMPARE(assistantOf(desk.panel(id), "panelIcon"), QStringLiteral("codex"));
        QCOMPARE(says(desk.panel(id), "panelAccount"), QStringLiteral("review"));
        // Whoever can't see the picture hears its name.
        const auto spoken = [&] { return QQmlProperty(row, QStringLiteral("Accessible.name"), qmlContext(row)).read().toString(); };
        QCOMPARE(spoken(), QStringLiteral("Codex, review"));
        desk.workspace->rename(id, QStringLiteral("Icons"));
        QTRY_COMPARE(spoken(), QStringLiteral("Icons, Codex, review"));
        type(desk, QStringLiteral("quit"));
        QTRY_COMPARE(assistantOf(row, "rowIcon"), QString());

        // The usual profile has a word, too.
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("codex"));
        QTRY_COMPARE(says(row, "rowFacts"), QStringLiteral("default"));
        type(desk, QStringLiteral("quit"));
        QVERIFY(ready(desk));
        // A mark of one colour has a picture for the night and one for the day.
        type(desk, QStringLiteral("copilot"));
        QTRY_COMPARE(assistantOf(row, "rowIcon"), QStringLiteral("copilot"));
        QTRY_VERIFY(isDrawn(row, "rowIcon"));
    }

    void aChatThatIsDoneSaysSoUntilItWorksAgain()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const int id = desk.workspace->focused();
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QTRY_VERIFY(desk.workspace->runsClaude(id));
        QQuickItem *row = desk.row(id);
        const auto sign = [&] { return shows(row, "rowSign") ? Desk::in(row, "rowSign")->property("state_").toInt() : -1; };
        const auto colour = [&] { return Desk::in(row, "rowSign")->property("colour").value<QColor>(); };
        const auto is = [](Workspace::State state) { return static_cast<int>(state); };
        // Nothing was asked yet.
        QCOMPARE(sign(), -1);
        type(desk, QStringLiteral("busy"));
        QTRY_COMPARE(sign(), is(Workspace::State::Working));
        // It ends before the eyes of the person.
        type(desk, QStringLiteral("idle"));
        QTRY_COMPARE(sign(), is(Workspace::State::Finished));
        QCOMPARE(says(row, "rowSince"), QStringLiteral("now"));
        QVERIFY(!row->property("unread").toBool());
        const QColor green = colour();
        // Elsewhere it stays, but quietly.
        desk.workspace->act(Workspace::Act::NewSession);
        QTRY_VERIFY(desk.workspace->focused() != id);
        QCOMPARE(sign(), is(Workspace::State::Finished));
        QTRY_VERIFY(colour() != green);
        desk.workspace->show(id);
        QTRY_COMPARE(colour(), green);
        type(desk, QStringLiteral("busy"));
        QTRY_COMPARE(sign(), is(Workspace::State::Working));
        type(desk, QStringLiteral("quit"));
        QTRY_COMPARE(sign(), -1);
    }

    void whatNeedsYouIsSaidInWords()
    {
        const Home home;
        prepare(home);
        program(home, "home/bin/codex");
        const Desk desk;
        QVERIFY(ready(desk));
        const int id = desk.workspace->focused();
        QQuickItem *row = desk.row(id);
        const auto isQuiet = [&] { return !shows(row, "rowWord") && !shows(row, "rowSign"); };
        QVERIFY(isQuiet());
        QVERIFY(!shows(desk.panel(id), "panelSign"));
        type(desk, QStringLiteral("codex"));
        QTRY_COMPARE(assistantOf(row, "rowIcon"), QStringLiteral("codex"));
        QVERIFY(isQuiet());

        type(desk, QStringLiteral("⠹ موقعي"));
        QTRY_VERIFY(shows(row, "rowSign"));
        QVERIFY(!shows(row, "rowWord"));
        QVERIFY(shows(desk.panel(id), "panelSign"));
        // Its mark is in colour only while something happens there.
        QVERIFY(!Desk::in(row, "rowIcon")->property("rests").toBool());

        type(desk, QStringLiteral("[ ! ] Action Required"));
        QTRY_COMPARE(says(row, "rowWord"), QStringLiteral("needs you"));
        QVERIFY(!shows(row, "rowSign"));
        QVERIFY(!shows(desk.panel(id), "panelSign"));
        QCOMPARE(says(desk.panel(id), "panelWord"), QStringLiteral("needs you"));
        type(desk, QStringLiteral("موقعي"));
        QTRY_VERIFY(!shows(row, "rowWord"));
        // It is done.
        QTRY_COMPARE(Desk::in(row, "rowSign")->property("state_").toInt(), static_cast<int>(Workspace::State::Finished));
        QTRY_VERIFY(Desk::in(row, "rowIcon")->property("rests").toBool());
        QVERIFY(isDrawn(row, "rowIcon"));
    }

    void noRowHasAnEmptyLine()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        QQuickItem *row = desk.row(desk.workspace->focused());
        QCOMPARE(row->height(), 36.0);
        QVERIFY(hasNoEmptyLine(row));
        type(desk, QStringLiteral("sleep 1"));
        QTRY_VERIFY(shows(row, "rowSign"));
        QVERIFY(hasNoEmptyLine(row));
        QVERIFY(ready(desk));
        QTRY_VERIFY(!shows(row, "rowSign"));
        QVERIFY(hasNoEmptyLine(row));
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QTRY_COMPARE(assistantOf(row, "rowIcon"), QStringLiteral("claude"));
        QVERIFY(hasNoEmptyLine(row));
        type(desk, QStringLiteral("waiting"));
        QTRY_COMPARE(says(row, "rowWord"), QStringLiteral("needs you"));
        QVERIFY(hasNoEmptyLine(row));
    }

    void theNumbersShowWhileTheirKeysAreHeld()
    {
        const Home home;
        const Desk desk;
        QQuickItem *row = desk.row(desk.workspace->focused());
        QVERIFY(!shows(row, "rowNumber"));
        QTest::keyPress(desk.window, Qt::Key_Control);
        QTest::qWait(400);
        QVERIFY(!shows(row, "rowNumber"));
        QTest::keyPress(desk.window, Qt::Key_Shift, Qt::ControlModifier);
        // Not at once: the same keys copy and paste.
        QVERIFY(!shows(row, "rowNumber"));
        QTRY_COMPARE(says(row, "rowNumber"), QStringLiteral("1"));
        QTest::keyRelease(desk.window, Qt::Key_Shift, Qt::ControlModifier | Qt::ShiftModifier);
        QTRY_VERIFY(!shows(row, "rowNumber"));
        QTest::keyRelease(desk.window, Qt::Key_Control, Qt::ControlModifier);
    }

    void sessionsInTheHomeFolderStandUnderHome()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const auto group = [&] { return Desk::in(desk.all("projectRow").constFirst(), "rowTitle")->property("text").toString(); };
        QCOMPARE(group(), QStringLiteral("Home"));
        type(desk, QStringLiteral("cd /usr"));
        QTRY_COMPARE(group(), QStringLiteral("Other"));
    }

    void thePaletteShowsTheAi()
    {
        const Home home;
        prepare(home);
        program(home, "home/bin/codex");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("codex"));
        QTRY_COMPARE(assistantOf(desk.row(desk.workspace->focused()), "rowIcon"), QStringLiteral("codex"));
        desk.workspace->act(Workspace::Act::NewSession);
        QVERIFY(ready(desk));
        constexpr quint32 KeyP = 25;
        desk.press(KeyP, Both);
        QTRY_VERIFY(desk.item("palette") && desk.item("palette")->isVisible());
        const auto found = [&](const QString &title) -> QQuickItem * {
            for (QQuickItem *row : desk.all("found")) {
                if (row->isVisible() && Desk::in(row, "foundTitle")->property("text").toString().contains(title))
                    return row;
            }
            return nullptr;
        };
        QTRY_VERIFY(found(QStringLiteral("Codex")));
        QCOMPARE(assistantOf(found(QStringLiteral("Codex")), "foundIcon"), QStringLiteral("codex"));
    }
};

QTEST_MAIN(RowsTest)
#include "tst_rows.moc"
