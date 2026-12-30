#include <QClipboard>
#include <QStandardPaths>

#include "bash.h"
#include "interface.h"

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
