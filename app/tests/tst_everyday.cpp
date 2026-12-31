#include <QClipboard>
#include <QGuiApplication>
#include <QMimeData>
#include <QTest>

#include "bash.h"
#include "interface.h"

namespace {

constexpr quint32 KeyO = 24;
constexpr quint32 KeyZ = 44;
constexpr quint32 KeyUp = 103;
constexpr quint32 KeyDown = 108;
constexpr quint32 KeyLeft = 105;
constexpr quint32 KeyRight = 106;
constexpr Qt::KeyboardModifiers Arrow = Qt::ControlModifier | Qt::AltModifier;

/// A part of the session with the keyboard, or of another one, if it shows.
QQuickItem *part(const Desk &desk, const char *name, int session = 0)
{
    QQuickItem *panel = desk.panel(session > 0 ? session : desk.workspace->focused());
    QQuickItem *found = panel ? Desk::in(panel, name) : nullptr;
    return found && found->isVisible() ? found : nullptr;
}

QString textOf(const Desk &desk, const char *name)
{
    const QQuickItem *found = part(desk, name);
    return found ? found->property("text").toString() : QString();
}

TerminalView *front(const Desk &desk) { return desk.viewOf(desk.workspace->focused()); }

/// The middle of a letter that is on the screen, in the window.
QPoint letterAt(const TerminalView *view, int row, int cell)
{
    const QPointF in = view->rowAt(row)->letterOf(cell).center() + QPointF(0, row * view->cellSize().height());
    return view->mapToScene(in).toPoint();
}

QString clipboard() { return QGuiApplication::clipboard()->text(); }

/// A line of the menu that is open, by its words.
QQuickItem *menuItem(const Desk &desk, const QString &words)
{
    for (QQuickItem *item : desk.all("menuItem")) {
        if (item->isVisible() && item->height() > 0 && item->property("text").toString() == words)
            return item;
    }
    return nullptr;
}

/// Where a panel is on the stage.
QRectF areaOf(const Desk &desk, int session)
{
    const QQuickItem *panel = desk.panel(session);
    return {panel->x(), panel->y(), panel->width(), panel->height()};
}

/// Drops something on the session with the keyboard. The desktop only does so
/// where the last move was taken, too.
void drop(const Desk &desk, const QMimeData &data)
{
    const QPoint at = Desk::centre(front(desk));
    QDragEnterEvent enter(at, Qt::CopyAction, &data, Qt::LeftButton, {});
    QCoreApplication::sendEvent(desk.window, &enter);
    QDragMoveEvent move(at + QPoint(3, 3), Qt::CopyAction, &data, Qt::LeftButton, {});
    QCoreApplication::sendEvent(desk.window, &move);
    QVERIFY(move.isAccepted());
    QDropEvent event(at, Qt::CopyAction, &data, Qt::LeftButton, {});
    QCoreApplication::sendEvent(desk.window, &event);
}

} // namespace

/// The small things that are used every day.
class EverydayTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void init()
    {
        prepareInterface(*qGuiApp, QLocale(QLocale::English));
        QGuiApplication::clipboard()->setText(QStringLiteral("before"));
    }

    void keysGoFromCommandToCommand()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("seq 100"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("100\nme>")));
        desk.press(KeyUp, Both);
        QTRY_COMPARE(textRows(desk.view).first(), QStringLiteral("me> seq 100"));
        desk.press(KeyDown, Both);
        QTRY_COMPARE(textRows(desk.view).last(), QStringLiteral("me>"));
    }

    void aShorterWayIsToldOnce()
    {
        const Home home;
        prepare(home);
        QGuiApplication::clipboard()->setText(QStringLiteral("a"));
        const Desk desk;
        QVERIFY(ready(desk));
        const auto paste = [&](const QString &all) {
            QTest::mouseClick(desk.window, Qt::RightButton, {}, Desk::centre(desk.view));
            QTRY_VERIFY(menuItem(desk, QStringLiteral("Paste")));
            desk.click(menuItem(desk, QStringLiteral("Paste")));
            QTRY_COMPARE(textRows(desk.view).last(), QStringLiteral("me> ") + all);
            QTRY_VERIFY(!menuItem(desk, QStringLiteral("Paste")));
        };
        paste(QStringLiteral("a"));
        paste(QStringLiteral("aa"));
        QVERIFY(!part(desk, "toastText"));
        paste(QStringLiteral("aaa"));
        QTRY_COMPARE(textOf(desk, "toastText"), QStringLiteral("\u2068Ctrl+Shift+V\u2069 pastes, too."));
        QTRY_VERIFY_WITH_TIMEOUT(!part(desk, "toastText"), 9000);
        paste(QStringLiteral("aaaa"));
        QTest::qWait(200);
        QVERIFY(!part(desk, "toastText"));
    }

    void oneKeyCopiesTheLastOutput()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        desk.press(KeyO, Both);
        QTRY_COMPARE(textOf(desk, "toastText"), QStringLiteral("There is no output to copy here yet."));
        QCOMPARE(clipboard(), QStringLiteral("before"));
        type(desk, QStringLiteral("printf 'one\\nسطر ثانٍ\\n'"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\none\n")));
        QVERIFY(ready(desk));
        desk.press(KeyO, Both);
        QTRY_COMPARE(clipboard(), QStringLiteral("one\nسطر ثانٍ"));
        QTRY_COMPARE(textOf(desk, "toastText"), QStringLiteral("The last output is copied."));
        // It is marked, and the words go away by themselves.
        QTRY_VERIFY(!desk.view->selectedAreas().isEmpty());
        QTRY_VERIFY(!part(desk, "toastText"));
    }

    void besideClaudeTheKeyCopiesItsReply()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("status idle")));
        const auto id = static_cast<quint32>(desk.workspace->focused());
        QTRY_VERIFY(desk.workspace->desk().conversation(id).known);
        desk.press(KeyO, Both);
        QTRY_COMPARE(textOf(desk, "toastText"), QStringLiteral("Claude has not replied here yet."));
        saveTalk(home, ".claude", Id, home.path("home").toUtf8(), "a question", "**نعم**, it is done");
        desk.press(KeyO, Both);
        QTRY_COMPARE(clipboard(), QStringLiteral("**نعم**, it is done"));
        QTRY_COMPARE(textOf(desk, "toastText"), QStringLiteral("Claude's last reply is copied."));
    }

    void oneSessionCanHaveTheWholePlace()
    {
        const Home home;
        const Desk desk;
        const QQuickItem *stage = desk.item("stage");
        QVERIFY(!part(desk, "wholePanel"));
        desk.press(KeyD, Both);
        desk.press(KeyD, Both);
        const int session = desk.workspace->focused();
        QCOMPARE(desk.workspace->shown().size(), 3);
        desk.press(KeyEnter, Both);
        QCOMPARE(desk.workspace->shown(), QList<int>{session});
        QTRY_COMPARE(areaOf(desk, session).size(), stage->size());
        QVERIFY(front(desk)->hasActiveFocus());
        // The button brings the others back.
        QVERIFY(part(desk, "wholePanel"));
        desk.click(part(desk, "wholePanel"));
        QTRY_COMPARE(desk.workspace->shown().size(), 3);
        desk.click(part(desk, "wholePanel"));
        QTRY_COMPARE(desk.workspace->shown().size(), 1);
    }

    void theArrowsGoToTheSessionBeside()
    {
        for (const QLocale::Language language : {QLocale::English, QLocale::Arabic}) {
            prepareInterface(*qGuiApp, QLocale(language));
            const Home home;
            const Desk desk;
            // The way on, which is to the left in Arabic, and the way back.
            const quint32 on = language == QLocale::Arabic ? KeyLeft : KeyRight;
            const quint32 back = language == QLocale::Arabic ? KeyRight : KeyLeft;
            for (int more = 0; more < 3; ++more)
                desk.press(KeyD, Both);
            const QList<int> all = desk.workspace->shown();
            QCOMPARE(all.size(), 4);
            QCOMPARE(desk.workspace->focused(), all[3]);
            for (const auto &[key, there] : {std::pair{back, 2}, {KeyUp, 0}, {on, 1}, {KeyDown, 3}, {on, 3}, {KeyDown, 3}}) {
                desk.press(key, Arrow);
                QCOMPARE(desk.workspace->focused(), all[there]);
                QVERIFY(front(desk)->hasActiveFocus());
            }
            // A big one gives its place up for its neighbour.
            desk.press(KeyEnter, Both);
            desk.press(back, Arrow);
            QCOMPARE(desk.workspace->focused(), all[2]);
            QCOMPARE(desk.workspace->shown(), all);
        }
    }

    void theLineBetweenSessionsMoves()
    {
        for (const QLocale::Language language : {QLocale::English, QLocale::Arabic}) {
            prepareInterface(*qGuiApp, QLocale(language));
            const Home home;
            const Desk desk;
            const QQuickItem *stage = desk.item("stage");
            QVERIFY(!desk.item("acrossLine")->isVisible());
            desk.press(KeyD, Both);
            const QList<int> two = desk.workspace->shown();
            const QQuickItem *across = desk.item("acrossLine");
            QTRY_VERIFY(across->isVisible());
            QVERIFY(!desk.item("downLine")->isVisible());
            desk.settle(across);
            const QPoint from = Desk::centre(across);
            desk.drag(from, from + QPoint(100, 0));
            const double half = (stage->width() - 10) / 2;
            const int wider = language == QLocale::Arabic ? two[1] : two[0];
            const int smaller = language == QLocale::Arabic ? two[0] : two[1];
            // Half a point more or less, as the middle of the gap falls.
            QTRY_VERIFY(qAbs(areaOf(desk, wider).width() - half - 100) <= 1);
            QVERIFY(qAbs(areaOf(desk, smaller).width() - half + 100) <= 1);
            QVERIFY(!areaOf(desk, wider).intersects(areaOf(desk, smaller)));
            // Nobody can be pushed out of sight.
            desk.settle(across);
            desk.drag(Desk::centre(across), QPoint(0, from.y()));
            QTRY_VERIFY(areaOf(desk, smaller).width() > half);
            QVERIFY(areaOf(desk, wider).width() >= 150);
            // Two clicks make them equal.
            desk.settle(across);
            QTest::mouseDClick(desk.window, Qt::LeftButton, {}, Desk::centre(across));
            QTRY_COMPARE(areaOf(desk, two[0]).width(), half);

            desk.press(KeyD, Both);
            const QList<int> three = desk.workspace->shown();
            const QQuickItem *down = desk.item("downLine");
            QTRY_VERIFY(down->isVisible());
            desk.settle(down);
            const QPoint middle = Desk::centre(down);
            desk.drag(middle, middle + QPoint(0, 80));
            const double halfHigh = (stage->height() - 10) / 2;
            QTRY_VERIFY(qAbs(areaOf(desk, three[1]).height() - halfHigh - 80) <= 1);
            QCOMPARE(areaOf(desk, three[0]).height(), stage->height());
        }
    }

    void aSessionClosedByMistakeComesBack()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        desk.press(KeyZ, Both);
        QTRY_VERIFY(desk.item("advice")->isVisible());
        desk.workspace->dismissNotices();
        const int first = desk.workspace->focused();
        type(desk, QStringLiteral("echo so''mething"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("something")));
        desk.press(KeyD, Both);
        QVERIFY(ready(desk));
        desk.workspace->show(first);
        desk.press(KeyW, Both);
        QTRY_VERIFY(!desk.panel(first));
        desk.press(KeyZ, Both);
        QTRY_VERIFY(desk.viewOf(first));
        QCOMPARE(desk.workspace->focused(), first);
        QCOMPARE(desk.workspace->shown().size(), 2);
        QCOMPARE(desk.workspace->shown().first(), first);
        QVERIFY(Desk::shows(desk.viewOf(first), QStringLiteral("something")));
        QVERIFY(ready(desk));
    }

    void theRightButtonOpensAMenu()
    {
        const Home home("printf 'https://a.example/x word'; stty raw -echo; exec cat");
        const Desk desk;
        QVERIFY(Desk::shows(desk.view, QStringLiteral("word")));
        const QPoint word = letterAt(desk.view, 0, 21);
        QTest::mouseClick(desk.window, Qt::RightButton, {}, word);
        QTRY_VERIFY(menuItem(desk, QStringLiteral("Paste")));
        QVERIFY(menuItem(desk, QStringLiteral("Find")));
        QVERIFY(menuItem(desk, QStringLiteral("Copy the last output")));
        // Only what is possible here.
        QVERIFY(!menuItem(desk, QStringLiteral("Copy")));
        QVERIFY(!menuItem(desk, QStringLiteral("Open the link")));
        desk.click(menuItem(desk, QStringLiteral("Paste")));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("wordbefore")));
        QTRY_VERIFY(!menuItem(desk, QStringLiteral("Paste")));
        QTRY_VERIFY(desk.view->hasActiveFocus());

        QTest::mouseClick(desk.window, Qt::RightButton, {}, letterAt(desk.view, 0, 4));
        QTRY_VERIFY(menuItem(desk, QStringLiteral("Copy the address")));
        desk.click(menuItem(desk, QStringLiteral("Copy the address")));
        QTRY_COMPARE(clipboard(), QStringLiteral("https://a.example/x"));
        QTRY_VERIFY(!menuItem(desk, QStringLiteral("Paste")));
        QTest::mouseClick(desk.window, Qt::RightButton, {}, letterAt(desk.view, 0, 4));
        QTRY_VERIFY(menuItem(desk, QStringLiteral("Open the link")));
        desk.click(menuItem(desk, QStringLiteral("Open the link")));
        QTRY_COMPARE(Desktop::instance().opened, QList<QUrl>{QUrl(QStringLiteral("https://a.example/x"))});
        QTRY_VERIFY(!menuItem(desk, QStringLiteral("Paste")));

        QTest::mouseDClick(desk.window, Qt::LeftButton, {}, word);
        QTRY_VERIFY(!desk.view->selectedAreas().isEmpty());
        QTest::mouseClick(desk.window, Qt::RightButton, {}, word);
        QTRY_VERIFY(menuItem(desk, QStringLiteral("Copy")));
        desk.click(menuItem(desk, QStringLiteral("Copy")));
        QTRY_COMPARE(clipboard(), QStringLiteral("wordbefore"));
    }

    void theMiddleButtonPastesWhatWasSelected()
    {
        const Home home("printf 'one two '; stty raw -echo; exec cat");
        const Desk desk;
        QVERIFY(Desk::shows(desk.view, QStringLiteral("two")));
        const QPoint one = letterAt(desk.view, 0, 1);
        QTest::mouseDClick(desk.window, Qt::LeftButton, {}, one);
        QTRY_VERIFY(!desk.view->selectedAreas().isEmpty());
        QTest::mouseClick(desk.window, Qt::MiddleButton, {}, letterAt(desk.view, 0, 5));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("one two one")));
        // What was copied stays what it was.
        QCOMPARE(clipboard(), QStringLiteral("before"));
    }

    void aBackslashNeverStandsInQuotes()
    {
        const Home home;
        const Desk desk;
        QTRY_VERIFY(desk.view->rowAt(0));
        QMimeData files;
        // Fish would take it for the sign that protects the quote after it.
        files.setUrls({QUrl::fromLocalFile(QStringLiteral("/tmp/a\\'b"))});
        drop(desk, files);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("'/tmp/a'\\\\''\\''b'")));
    }

    void aDroppedFileGivesItsPath()
    {
        const Home home;
        const Desk desk;
        QTRY_VERIFY(desk.view->rowAt(0));
        QMimeData files;
        files.setUrls({QUrl::fromLocalFile(QStringLiteral("/tmp/a.png")), QUrl::fromLocalFile(QStringLiteral("/tmp/it's here.png")),
                       QUrl(QStringLiteral("https://a.example/?a&b"))});
        drop(desk, files);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("/tmp/a.png '/tmp/it'\\''s here.png' 'https://a.example/?a&b'")));
        // An Arabic name needs no quotes. On the screen its first letter is at the right.
        files.setUrls({QUrl::fromLocalFile(QStringLiteral("/tmp/صورتي.png"))});
        drop(desk, files);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("يتروص")));
        QCOMPARE(Desk::textOf(desk.view).count(u'\''), 7);
        QMimeData text;
        text.setText(QStringLiteral("only words"));
        drop(desk, text);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("only words")));
    }

    void aLinkSaysWhereItLeads()
    {
        const Home home("printf '\\033]8;;https://real.example/\\033\\\\bank.com\\033]8;;\\033\\\\ and words'; stty raw -echo; exec cat");
        const Desk desk;
        QVERIFY(Desk::shows(desk.view, QStringLiteral("words")));
        QVERIFY(!part(desk, "linkTip"));
        QTest::mouseMove(desk.window, letterAt(desk.view, 0, 14));
        QTest::mouseMove(desk.window, letterAt(desk.view, 0, 3));
        QTRY_COMPARE(textOf(desk, "linkAddress"), QStringLiteral("https://real.example/"));
        // Only with Ctrl a click opens it, so only then the hand shows.
        QCOMPARE(desk.view->cursor().shape(), Qt::IBeamCursor);
        QTest::mouseMove(desk.window, letterAt(desk.view, 0, 14));
        QTRY_VERIFY(!part(desk, "linkTip"));
    }

    void aClickPutsTheCursorIntoTheCommand()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        write(desk, QStringLiteral("echo one three"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("one three")));
        const auto click = [&](int cell, double share) {
            const QRectF letter = desk.view->rowAt(0)->letterOf(cell);
            const QPointF at(letter.left() + letter.width() * share, desk.view->cellSize().height() / 2);
            QTest::mouseClick(desk.window, Qt::LeftButton, {}, desk.view->mapToScene(at).toPoint());
        };
        click(13, 0.2);
        write(desk, QStringLiteral("two "));
        QTRY_COMPARE(textRows(desk.view).first(), QStringLiteral("me> echo one two three"));
        click(11, 0.8);
        write(desk, QStringLiteral("s"));
        QTRY_COMPARE(textRows(desk.view).first(), QStringLiteral("me> echo ones two three"));
        // Another place on the screen changes nothing.
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, Desk::centre(desk.view));
        write(desk, QStringLiteral("!"));
        QTRY_COMPARE(textRows(desk.view).first(), QStringLiteral("me> echo ones! two three"));
    }

    void inArabicAClickFollowsTheReading()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        write(desk, QStringLiteral("echo كتاب جديد > note"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("> note")));
        const auto click = [&](int cell, double share) {
            const QRectF letter = desk.view->rowAt(0)->letterOf(cell);
            const QPointF at(letter.left() + letter.width() * share, desk.view->cellSize().height() / 2);
            QTest::mouseClick(desk.window, Qt::LeftButton, {}, desk.view->mapToScene(at).toPoint());
        };
        // The second word stands left of the first. The right half of its first
        // letter is read before the letter.
        QVERIFY(desk.view->rowAt(0)->letterOf(14).left() < desk.view->rowAt(0)->letterOf(9).left());
        click(14, 0.8);
        write(desk, QStringLiteral("كبير "));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("> note")));
        QTRY_COMPARE(desk.view->rowAt(0)->shownOrder().trimmed(), QStringLiteral("me> echo ديدج ريبك باتك > note"));
        // The left half of the last letter is the place behind it.
        click(12, 0.2);
        write(desk, QStringLiteral("ي"));
        QTRY_COMPARE(desk.view->rowAt(0)->shownOrder().trimmed(), QStringLiteral("me> echo ديدج ريبك يباتك > note"));
    }

    /// By day the panel under them is as pale as they are.
    void whatLiesOverASessionHasAnEdge()
    {
        const Home home("printf 'https://a.example/x word'; stty raw -echo; exec cat");
        home.write("config/seaglass/settings.toml", "theme = \"day\"\n");
        const Desk desk;
        QTRY_VERIFY(!desk.view->night());
        QVERIFY(Desk::shows(desk.view, QStringLiteral("word")));
        const auto stands = [](const QQuickItem *item) {
            const QObject *border = item->property("border").value<QObject *>();
            const auto edge = border->property("color").value<QColor>();
            return edge.lightnessF() < item->property("color").value<QColor>().lightnessF() - 0.15F;
        };
        QTest::mouseMove(desk.window, letterAt(desk.view, 0, 21));
        QTest::mouseMove(desk.window, letterAt(desk.view, 0, 3));
        QTRY_VERIFY(part(desk, "linkTip"));
        QVERIFY(stands(part(desk, "linkTip")));
        desk.press(KeyO, Both);
        QTRY_VERIFY(part(desk, "toast"));
        QVERIFY(stands(part(desk, "toast")));
        QTest::mouseClick(desk.window, Qt::RightButton, {}, letterAt(desk.view, 0, 21));
        QTRY_VERIFY(menuItem(desk, QStringLiteral("Paste")));
        QVERIFY(stands(desk.item("menuGround")));
    }

    void failedCommandsAreMarked()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo one"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\none\n")));
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("(exit 7)"));
        QTRY_COMPARE(desk.all("failedMark").size(), 1);
        QQuickItem *mark = desk.all("failedMark").constFirst();
        // Beside the third row, where it was typed, and outside of the text.
        const double row = desk.view->cellSize().height();
        const QRectF there = mark->mapRectToItem(desk.view, mark->boundingRect());
        QCOMPARE(there.top(), 2 * row);
        QVERIFY(there.right() <= 0);
        const QQuickItem *tip = Desk::in(mark, "failedTip");
        QVERIFY(tip && !tip->isVisible());
        QTest::mouseMove(desk.window, Desk::centre(mark));
        QTRY_VERIFY(tip->isVisible());
        const QString words = tip->property("text").toString();
        QVERIFY(words.startsWith(QStringLiteral("Failed with 7 (")));
        QVERIFY(words.endsWith(QStringLiteral("took less than a second.")));
        // It goes with its text, and the bar shows where it went.
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("seq 200"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\n200\n")));
        QTRY_VERIFY(!desk.all("failedMark").constFirst()->isVisible());
        QTRY_VERIFY(desk.all("failedPlace").constFirst()->isVisible());
        QVERIFY(desk.all("failedPlace").constFirst()->y() < 20);
    }

    void theBarAtTheSideShowsThePlace()
    {
        const Home home("stty raw -echo; printf 'short'; head -c1 > /dev/null; seq 500 | sed 's/$/\\r/'; exec cat");
        const Desk desk;
        QVERIFY(Desk::shows(desk.view, QStringLiteral("short")));
        QVERIFY(!part(desk, "scrollBar"));
        desk.press(0, {}, Qt::Key_unknown, QStringLiteral("x"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("500")));
        QTRY_VERIFY(part(desk, "scrollBar"));
        const QQuickItem *bar = part(desk, "scrollBar");
        const QQuickItem *thumb = part(desk, "scrollThumb");
        QVERIFY(thumb);
        const auto top = [&] { return thumb->mapToItem(bar, QPointF()).y(); };
        QTRY_COMPARE(qRound(top() + thumb->height()), qRound(bar->height()));
        desk.drag(Desk::centre(thumb), bar->mapToScene(QPointF(bar->width() / 2, 0)).toPoint());
        QTRY_COMPARE(textRows(desk.view).first(), QStringLiteral("short1"));
        QTRY_COMPARE(qRound(top()), 0);
        // A click goes to the place itself.
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, bar->mapToScene(QPointF(bar->width() / 2, bar->height() / 2)).toPoint());
        QTRY_VERIFY(std::abs(textRows(desk.view).first().toInt() - 235) < 30);
        // Typing goes back to the end.
        desk.press(0, {}, Qt::Key_unknown, QStringLiteral("y"));
        QTRY_COMPARE(qRound(top() + thumb->height()), qRound(bar->height()));
    }
};

QTEST_MAIN(EverydayTest)
#include "tst_everyday.moc"
