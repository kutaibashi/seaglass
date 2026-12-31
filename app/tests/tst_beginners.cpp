#include <QClipboard>
#include <QStandardPaths>

#include "bash.h"
#include "interface.h"

/// Asks as Claude Code 2.1.358 does, for the command in ~/wish.
constexpr const char *Asks = R"sh(#!/bin/bash
[ "$1" = -p ] && exit
account=${CLAUDE_CONFIG_DIR:-$HOME/.claude}; mkdir -p "$account/sessions"
read -r stat < /proc/$$/stat; set -- $stat
tell() { printf '{"sessionId":"3f2b8c1e-0000-4000-8000-123456789abc","cwd":"%s","procStart":"%s","status":"%s"}' "$PWD" "${22}" "$1" > "$account/sessions/$$.json"; }
rule() { printf "$1%.0s" $(seq 60); echo; }
began=${22}
printf '{"sessionId":"3f2b8c1e-0000-4000-8000-123456789abc","cwd":"%s","procStart":"%s","status":"waiting"}' "$PWD" "$began" > "$account/sessions/$$.json"
rule ─; printf ' Bash command\n Does something\n'; rule ╌; sed 's/^/ │ /' ~/wish; rule ╌
printf ' Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n esc to cancel\n'
sleep 60
)sh";

/// What a person sees who has never used a terminal.
class BeginnersTest : public QObject
{
    Q_OBJECT

    static void with(const Home &home, const QByteArray &settings)
    {
        prepare(home);
        home.write("config/seaglass/settings.toml", "beginning = \"learn\"\n" + settings);
    }
    static QString words(const Desk &desk) { return desk.item("guideWords")->property("text").toString(); }
    static QStringList parts(const Desk &desk)
    {
        QStringList parts;
        for (const QVariant &part : desk.view->guideParts())
            parts += part.toMap().value(QStringLiteral("text")).toString();
        return parts;
    }

private Q_SLOTS:
    void init() { prepareInterface(*qGuiApp, QLocale(QLocale::English)); }

    void aNewPersonIsAskedOnce()
    {
        const Home home;
        prepare(home);
        QFile::remove(home.path("config/seaglass/settings.toml"));
        {
            const Desk desk;
            QTRY_VERIFY(desk.item("firstQuestion")->isVisible());
            QCOMPARE(desk.all("firstAnswer").size(), 3);
            // The keyboard is there already, and stays there.
            QTRY_VERIFY(desk.all("firstAnswer").constFirst()->hasActiveFocus());
            desk.press(108, {}, Qt::Key_Down);
            QTRY_VERIFY(desk.all("firstAnswer").at(1)->hasActiveFocus());
            desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
            QTRY_VERIFY(!desk.item("firstQuestion")->isVisible());
            QCOMPARE(desk.workspace->extras(), QStringList({"guide", "careful", "easy_copy", "tasks"}));
            QVERIFY(!desk.item("claudeStart")->isVisible());
            QVERIFY(ready(desk));
        }
        const Desk again;
        QVERIFY(ready(again));
        QVERIFY(!again.item("firstQuestion")->isVisible());
    }

    void whoeverKnowsTerminalsSeesNothingNew()
    {
        const Home home;
        prepare(home);
        QFile::remove(home.path("config/seaglass/settings.toml"));
        const Desk desk;
        QTRY_VERIFY(desk.item("firstQuestion")->isVisible());
        desk.press(1, {}, Qt::Key_Escape);
        QTRY_VERIFY(!desk.item("firstQuestion")->isVisible());
        QCOMPARE(desk.workspace->extras(), QStringList());
        QVERIFY(ready(desk));
        QVERIFY(!desk.item("guide")->isVisible());
        QCOMPARE(desk.item("guide")->height(), 0);
    }

    void theCommandIsExplainedWhileItIsTyped()
    {
        const Home home;
        with(home, "guide = true\n");
        const Desk desk;
        QVERIFY(ready(desk));
        QTRY_VERIFY(words(desk).startsWith(QStringLiteral("Type a command")));
        const double before = desk.view->height();
        write(desk, QStringLiteral("ls -la"));
        QTRY_COMPARE(parts(desk), QStringList({"ls", "-l", "-a"}));
        QTRY_COMPARE(desk.all("guidePart").size(), 3);
        // The text above never jumps.
        QCOMPARE(desk.view->height(), before);
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_COMPARE(parts(desk), QStringList());
    }

    void whatHappensIsSaid()
    {
        const Home home;
        with(home, "guide = true\n");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("mkdir new"));
        QTRY_VERIFY(words(desk).startsWith(QStringLiteral("Done")));
        type(desk, QStringLiteral("cat missing"));
        QTRY_COMPARE(desk.view->guide(), TerminalView::Guide::Failed);
        QVERIFY(words(desk).startsWith(QStringLiteral("Nothing here has this name")));
        type(desk, QStringLiteral("echo 'open"));
        QTRY_COMPARE(desk.view->guide(), TerminalView::Guide::More);
        type(desk, QStringLiteral("'"));
        type(desk, QStringLiteral("read -s word"));
        QTRY_COMPARE(desk.view->guide(), TerminalView::Guide::Password);
        type(desk, QStringLiteral("secret"));
        type(desk, QStringLiteral("cat"));
        QTRY_COMPARE(desk.view->guide(), TerminalView::Guide::Text);
    }

    void itSpeaksTheLanguageOfTheWindow()
    {
        const Home home;
        with(home, "guide = true\nlanguage = \"ar\"\n");
        const Desk desk;
        QVERIFY(ready(desk));
        QTRY_VERIFY(words(desk).startsWith(QStringLiteral("اكتب أمرًا")));
        write(desk, QStringLiteral("ls"));
        QTRY_COMPARE(desk.view->guideParts().size(), 1);
        QCOMPARE(desk.view->guideParts().constFirst().toMap().value(QStringLiteral("words")).toString(), QStringLiteral("يعرض ما في المجلد"));
    }

    void deletingWaitsForASecondWord()
    {
        const Home home;
        with(home, "careful = true\n");
        home.write("home/old/a.txt", "a");
        const Desk desk;
        QVERIFY(ready(desk));
        QQuickItem *notice = desk.item("notice");
        type(desk, QStringLiteral("rm -r old"));
        QTRY_VERIFY(notice->isVisible());
        QCOMPARE(desk.view->askTitle(), QStringLiteral("This deletes 1 file and 1 folder for good."));
        QVERIFY(QFile::exists(home.path("home/old/a.txt")));
        // Enter pressed twice loses nothing.
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY(!notice->isVisible());
        QTRY_VERIFY(textRows(desk.view).last().endsWith(QStringLiteral("rm -r old")));
        QVERIFY(QFile::exists(home.path("home/old/a.txt")));
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY(notice->isVisible());
        desk.click(desk.item("yes"));
        QTRY_VERIFY(!QFile::exists(home.path("home/old/a.txt")));
        // What is harmless runs at once.
        type(desk, QStringLiteral("echo fine"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\nfine")));
    }

    void theAnswersFitIntoANarrowWindow_data()
    {
        QTest::addColumn<QByteArray>("language");
        QTest::addColumn<int>("width");
        for (const char *language : {"ar", "en"}) {
            for (const int width : {360, 440, 490, 540, 900})
                QTest::addRow("%s %d", language, width) << QByteArray(language) << width;
        }
    }
    void theAnswersFitIntoANarrowWindow()
    {
        QFETCH(QByteArray, language);
        QFETCH(int, width);
        const Home home;
        with(home, "careful = true\nlanguage = \"" + language + "\"\n");
        home.write("home/old.txt", "a");
        const Desk desk;
        QVERIFY(ready(desk));
        desk.window->resize(width, 600);
        QTRY_COMPARE(desk.window->width(), width);
        type(desk, QStringLiteral("rm old.txt"));
        const QQuickItem *notice = desk.item("notice");
        QTRY_VERIFY(notice->isVisible());
        desk.settle(notice);
        for (const char *name : {"cancel", "yes", "safe"})
            desk.settle(desk.item(name));
        const QRectF box = notice->mapRectToScene({0, 0, notice->width(), notice->height()});
        QVERIFY(box.bottom() <= desk.window->height());
        QList<QRectF> taken;
        for (const char *name : {"cancel", "yes", "safe"}) {
            const QQuickItem *button = desk.item(name);
            if (!button->isVisible())
                continue;
            const QRectF place = button->mapRectToScene({0, 0, button->width(), button->height()});
            QVERIFY2(box.contains(place), name);
            QVERIFY2(button->width() >= button->implicitWidth(), name);
            for (const QRectF &other : std::as_const(taken))
                QVERIFY2(!other.intersects(place), name);
            taken += place;
        }
        QVERIFY(taken.size() >= 2);
    }

    void theCommandStaysInSight_data()
    {
        QTest::addColumn<int>("lines");
        // At the top, where there is nearly no room below, and at the lower edge.
        for (const int lines : {0, 6, 9, 11, 40})
            QTest::addRow("%d lines above", lines) << lines;
    }
    void theCommandStaysInSight()
    {
        QFETCH(int, lines);
        const Home home;
        with(home, "careful = true\nguide = true\n");
        home.write("home/old/a.txt", "a");
        const Desk desk;
        QVERIFY(ready(desk));
        if (lines > 0) {
            type(desk, QStringLiteral("seq %1").arg(lines));
            QTRY_VERIFY(textRows(desk.view).contains(QString::number(lines)));
        }
        type(desk, QStringLiteral("rm -r old"));
        const QQuickItem *notice = desk.item("notice");
        QTRY_VERIFY(notice->isVisible());
        desk.settle(notice);
        const QRectF box = notice->mapRectToScene({0, 0, notice->width(), notice->height()});
        const double from = desk.view->typedFrom();
        QVERIFY(from >= 0);
        const QRectF command = desk.view->mapRectToScene({0, from, desk.view->width(), desk.view->filled() - from});
        QVERIFY2(!box.intersects(command), qPrintable(QStringLiteral("%1 to %2, over %3 to %4").arg(box.top()).arg(box.bottom()).arg(command.top()).arg(command.bottom())));
        QVERIFY(box.top() >= 0 && box.bottom() <= desk.window->height());
    }

    void theBinIsPutInItsPlace()
    {
        if (QStandardPaths::findExecutable(QStringLiteral("gio")).isEmpty())
            QSKIP("there is no bin here");
        const Home home;
        with(home, "careful = true\n");
        home.write("home/old.txt", "a");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("rm old.txt"));
        QTRY_VERIFY(desk.item("notice")->isVisible());
        desk.click(desk.item("safe"));
        // It stands there, and nothing has run.
        QTRY_VERIFY(textRows(desk.view).last().endsWith(QStringLiteral("gio trash -- old.txt")));
        QVERIFY(QFile::exists(home.path("home/old.txt")));
    }

    void whatClaudeAsksIsPutInPlainWords()
    {
        const Home home;
        with(home, "guide = true\n");
        home.write("home/bin/claude", Asks);
        QFile::setPermissions(home.path("home/bin/claude"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        home.write("home/site/a.txt", "a");
        home.write("home/wish", "mkdir new && ls new\n");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("claude"));
        QTRY_COMPARE(desk.view->guide(), TerminalView::Guide::Asks);
        QVERIFY(words(desk).startsWith(QStringLiteral("Claude wants to run this command.")));
        QTRY_COMPARE(parts(desk), QStringList({"mkdir", "ls"}));
        desk.press(46, Qt::ControlModifier, Qt::Key_C, QStringLiteral("\x03"));
        home.write("home/wish", "rm -rf site\n");
        QTRY_VERIFY(textRows(desk.view).last() == QStringLiteral("me>"));
        type(desk, QStringLiteral("clear; claude"));
        QTRY_COMPARE(desk.view->guide(), TerminalView::Guide::AsksGrave);
        QCOMPARE(words(desk), QStringLiteral("Claude asks you: This deletes 1 file and 1 folder for good. They don't go into the bin and can't be brought back."));
        QVERIFY(QFile::exists(home.path("home/site/a.txt")));
    }

    void theWayToClaudeIsShown()
    {
        const Home home;
        prepare(home);
        home.write("home/.bashrc", "PS1='me> '\nPATH=~/bin:$PATH\nexport CLAUDE_CONFIG_DIR=~/.claude\n");
        QFile::remove(home.path("config/seaglass/settings.toml"));
        const Desk desk;
        QTRY_VERIFY(desk.item("firstQuestion")->isVisible());
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QQuickItem *start = desk.item("claudeStart");
        QTRY_VERIFY(start->isVisible());
        QVERIFY(!desk.workspace->extras().contains(QStringLiteral("tasks")));
        // It is installed here already, so the next step is a folder.
        QTRY_VERIFY(desk.item("makeFolder")->hasActiveFocus());
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY(QFileInfo(home.path("home/My first project")).isDir());
        QTRY_VERIFY(desk.item("startClaude")->hasActiveFocus());
        const int session = desk.workspace->focused();
        QTRY_VERIFY(desk.viewOf(session)->prompt() >= 0);
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY(!start->isVisible());
        QTRY_VERIFY(desk.panel(session)->property("claude").toBool());
        QTRY_COMPARE(desk.viewOf(session)->guide(), TerminalView::Guide::Claude);
    }

    void claudeIsInstalledByThePersonAlone()
    {
        const Home home;
        with(home, "guide = true\n");
        home.write("config/seaglass/settings.toml", "beginning = \"claude\"\nguide = true\n");
        QFile::remove(home.path("home/bin/claude"));
        const QByteArray programs = qgetenv("PATH");
        qputenv("PATH", "/usr/bin:/bin");
        {
            const Desk desk;
            QVERIFY(ready(desk));
            QQuickItem *way = desk.item("guideWay");
            QTRY_VERIFY(way->isVisible());
            desk.click(way);
            QTRY_VERIFY(desk.item("installClaude")->hasActiveFocus());
            desk.click(desk.item("installClaude"));
            // It stands at the prompt, and nothing has run.
            QTRY_VERIFY(textRows(desk.view).last().contains(QStringLiteral("claude.ai/install.sh | bash")));
            QCOMPARE(desk.view->prompt(), -1);
        }
        qputenv("PATH", programs);
    }

    void practiceAndFirstStepsAreInTheSettingsToo()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        desk.press(51, Both);
        QTRY_VERIFY(desk.item("settings")->isVisible());
        desk.toSetting("claudeSteps");
        desk.click(desk.item("claudeSteps"));
        QTRY_VERIFY(desk.item("claudeStart")->isVisible());
        desk.press(1, {}, Qt::Key_Escape);
        QTRY_VERIFY(!desk.item("claudeStart")->isVisible());
        desk.press(51, Both);
        QTRY_VERIFY(desk.item("settings")->isVisible());
        desk.toSetting("practise");
        desk.click(desk.item("practise"));
        QTRY_VERIFY(desk.workspace->focused() != first);
        // Without the guide there would be nobody to teach.
        QTRY_VERIFY(desk.workspace->extras().contains(QStringLiteral("guide")));
    }

    void tasksAreFoundInPlainWords()
    {
        const Home home;
        with(home, "guide = true\ntasks = true\n");
        const Desk desk;
        QVERIFY(ready(desk));
        desk.press(25, Both);
        QTRY_VERIFY(desk.item("palette")->isVisible());
        write(desk, QStringLiteral("make a folder"));
        const auto title = [&] {
            for (QQuickItem *row : desk.all("found")) {
                if (row->property("index").toInt() == 0 && row->isVisible())
                    return Desk::in(row, "foundTitle")->property("text").toString();
            }
            return QString();
        };
        QTRY_VERIFY(title().contains(QStringLiteral("Make a new folder")));
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        // It asks for the name, puts the command there, and runs nothing.
        QTRY_VERIFY(!desk.item("palette")->isVisible());
        QTest::qWait(100);
        write(desk, QStringLiteral("my photos"));
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY(textRows(desk.view).last().endsWith(QStringLiteral("mkdir -p 'my photos'")));
        QVERIFY(!QFileInfo::exists(home.path("home/my photos")));
        QTRY_COMPARE(parts(desk), QStringList({"mkdir", "-p"}));
    }

    void theLessonsLeadThroughThePracticeFolder()
    {
        const Home home;
        with(home, "guide = true\ntasks = true\n");
        const Desk desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        QTRY_VERIFY(desk.item("guideWay")->isVisible());
        desk.click(desk.item("guideWay"));
        QTRY_VERIFY(desk.workspace->focused() != first);
        QVERIFY(ready(desk));
        const auto lesson = [&] { return desk.viewOf(desk.workspace->focused())->guideWords(); };
        QTRY_VERIFY(lesson().startsWith(QStringLiteral("Lesson 1 of 10")));
        type(desk, QStringLiteral("ls"));
        QTRY_VERIFY(lesson().startsWith(QStringLiteral("Lesson 2 of 10")));
        QVERIFY(QFile::exists(home.path("home/seaglass-practice/story.txt")));
    }

    void ctrlCCopiesOrStops()
    {
        const Home home;
        with(home, "easy_copy = true\n");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo word"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\nword")));
        QGuiApplication::clipboard()->setText(QStringLiteral("before"));
        constexpr quint32 C = 46;
        constexpr quint32 V = 47;
        // With nothing selected it stops what runs.
        type(desk, QStringLiteral("sleep 60"));
        QTest::qWait(200);
        desk.press(C, Qt::ControlModifier);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("^C\nme>")));
        QCOMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("before"));
        QGuiApplication::clipboard()->setText(QStringLiteral("pasted"));
        desk.press(V, Qt::ControlModifier);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("me> pasted")));
    }
};

QTEST_MAIN(BeginnersTest)
#include "tst_beginners.moc"
