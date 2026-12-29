// A day in one window, from the first start to the next: every feature a person
// can reach, one after the other in the same window, with the real Bash and a
// made-up Claude Code. Single tests start from nothing; this finds features
// that disturb each other. tools/tour.sh runs it on a hidden KDE screen, and
// every station leaves a picture.

#include <QClipboard>
#include <QGuiApplication>
#include <QProcess>
#include <QQuickTextDocument>
#include <QTest>
#include <QWheelEvent>

#include <memory>

#include "bash.h"
#include "lasting.h"
#include "model.h"
#include "interface.h"

namespace {

constexpr quint32 KeyC = 46;
constexpr quint32 KeyE = 18;
constexpr quint32 KeyF = 33;
constexpr quint32 KeyG = 34;
constexpr quint32 KeyL = 38;
constexpr quint32 KeyO = 24;
constexpr quint32 KeyP = 25;
constexpr quint32 KeyV = 47;
constexpr quint32 KeyX = 45;
constexpr quint32 KeyZ = 44;
constexpr quint32 KeyUp = 103;
constexpr quint32 KeyLeft = 105;
constexpr quint32 KeyComma = 51;
constexpr quint32 KeyPlus = 13;
constexpr quint32 KeyZero = 11;
constexpr const char *Settings = "config/seaglass/settings.toml";
constexpr const char *Talk = "home/.claude-work/projects/x/3f2b8c1e-0000-4000-8000-123456789abc.jsonl";

/// Arabic letters as they stand on the screen from left to right.
QString seen(QString text)
{
    std::ranges::reverse(text);
    return text;
}

QByteArray line(const char *who, const char *text)
{
    return QByteArray("{\"type\":\"") + who + R"(","timestamp":"2026-12-20T10:00:00.000Z","message":{"content":[{"type":"text","text":")"
        + text + "\"}]}}\n";
}

} // namespace

class Tour : public QObject
{
    Q_OBJECT

private:
    // The person's hands.
    void enter() const { m_desk->press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r")); }
    void escape() const { m_desk->press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b")); }
    void keys(quint32 place) const { m_desk->press(place, Both); }
    void clear() const
    {
        QVERIFY(ready(*m_desk));
        type(*m_desk, QStringLiteral("clear"));
        QTRY_COMPARE(textRows(view()).size(), 1);
        QVERIFY(ready(*m_desk));
    }

    // What they see.
    Workspace &work() const { return *m_desk->workspace; }
    TerminalView *view() const { return m_desk->viewOf(work().focused()); }
    bool shows(const QString &words) const { return Desk::shows(view(), words); }
    int rowWith(const QString &words) const
    {
        for (int row = 0; const RowLayout *found = view()->rowAt(row); ++row) {
            if (found->shownOrder().contains(words))
                return row;
        }
        return -1;
    }
    bool onTheRight(const QString &words) const { return rowWith(words) >= 0 && view()->rowAt(rowWith(words))->startsRight(); }
    /// The middle of a letter, in the window.
    QPoint letter(int row, int cell) const
    {
        const QPointF inRow = view()->rowAt(row)->letterOf(cell).center();
        return view()->mapToScene(inRow + QPointF(0, row * view()->cellSize().height())).toPoint();
    }
    QQuickItem *part(const char *name) const
    {
        QQuickItem *found = m_desk->item(name);
        return found && found->isVisible() ? found : nullptr;
    }
    QQuickItem *partOf(int session, const char *name) const
    {
        QQuickItem *found = m_desk->panel(session) ? Desk::in(m_desk->panel(session), name) : nullptr;
        return found && found->isVisible() ? found : nullptr;
    }
    /// The same in the session with the keyboard. Others have such parts, too.
    QQuickItem *here(const char *name) const { return partOf(work().focused(), name); }
    /// A line of the menu that is open.
    QQuickItem *entry(const QString &words) const
    {
        for (QQuickItem *item : m_desk->all("menuItem")) {
            if (item->isVisible() && item->height() > 0 && textOf(item) == words)
                return item;
        }
        return nullptr;
    }
    static QString textOf(const QQuickItem *item) { return item ? item->property("text").toString() : QString(); }
    QString page() const
    {
        const QQuickItem *text = part("readingText");
        return text ? text->property("textDocument").value<QQuickTextDocument *>()->textDocument()->toPlainText().trimmed() : QString();
    }
    QStringList told() const
    {
        QStringList lines;
        for (const RowsModel::Row &row : work().rows()->rows())
            lines += (row.kind == RowsModel::Kind::Project ? QStringLiteral("# ") : QStringLiteral("- ")) + row.title;
        return lines;
    }
    core::StateKind stateOf(int session) const
    {
        for (const RowsModel::Row &row : work().panes()->rows()) {
            if (row.id == session)
                return static_cast<core::StateKind>(row.state);
        }
        return core::StateKind::Idle;
    }
    /// The first thing the palette found, without the marks in it.
    QString firstFound() const
    {
        static const QRegularExpression signs(QStringLiteral("<[^>]*>|[\u200e\u200f\u2068\u2069]"));
        for (QQuickItem *row : m_desk->all("found")) {
            if (row->property("index").toInt() == 0 && row->isVisible())
                return textOf(Desk::in(row, "foundTitle")).remove(signs).replace(QStringLiteral("&gt;"), QStringLiteral(">"));
        }
        return {};
    }
    QQuickItem *choice(const char *name, int index) const
    {
        for (QQuickItem *item : m_desk->all("choice")) {
            if (m_desk->item(name)->isAncestorOf(item) && item->property("index").toInt() == index)
                return item;
        }
        return nullptr;
    }
    /// What the made-up Claude Code does next.
    void claude(const QByteArray &turn) const
    {
        m_home->write("home/turn.new", turn);
        QVERIFY(QFile::rename(m_home->path("home/turn.new"), m_home->path("home/turn")));
    }

    std::unique_ptr<Home> m_home;
    std::unique_ptr<Desk> m_desk;
    Notifications m_desktop;
    int m_number = 0;
    int m_first = 0;
    int m_claude = 0;
    int m_site = 0;
    QStringList m_told;
    QList<int> m_shown;

private Q_SLOTS:
    void initTestCase()
    {
        QVERIFY(qEnvironmentVariableIsSet("SEAGLASS_TEST_BUS"));
        QVERIFY(m_desktop.begin());
        prepareInterface(*qGuiApp, QLocale(QLocale::English));
        m_home = std::make_unique<Home>();
        prepare(*m_home);
        m_home->write("home/words.txt", "افتح الملف server.ts الآن من فضلك\nQt مكتبة رسومية جيدة\nplain English words\n");
        m_home->write("home/names/تقرير.pdf", "x");
        m_home->write("home/names/notes.txt", "x");
        m_home->folder("home/.claude-work/projects");
        saveTalk(*m_home, ".claude", "00000000-0000-4000-8000-000000000001", m_home->path("home").toUtf8(), "أصلح ملف أحمد",
                 "تم الإصلاح");
        m_desk = std::make_unique<Desk>();
        QVERIFY(m_desk->view);
        m_first = work().focused();
        QVERIFY(ready(*m_desk));
    }
    /// What a failed station left open must not fail the next one.
    void init()
    {
        QVERIFY(m_desk && m_desk->view);
        for (const char *panel : {"question", "palette", "settings", "findBar"}) {
            if (part(panel))
                escape();
        }
    }
    void cleanup() { picture(); }

private:
    void picture()
    {
        if (!m_desk || !m_desk->window->isVisible())
            return;
        QTest::qWait(150);
        const QString name = QStringLiteral("%1-%2.png").arg(++m_number, 2, 10, QLatin1Char('0')).arg(QLatin1StringView(QTest::currentTestFunction()));
        const QImage picture = m_desk->window->grabWindow();
        picture.scaledToWidth(1600, Qt::SmoothTransformation).save(qEnvironmentVariable("TOUR_PICTURES") + u'/' + name);
    }

    /// Turns on advanced features in the settings file.
    void turnOn(const QByteArrayList &settings)
    {
        QByteArray text = m_home->read(Settings);
        for (const QByteArray &setting : settings) {
            if (text.contains(setting + " = false"))
                text.replace(setting + " = false", setting + " = true");
            else
                text.prepend(setting + " = true\n");
        }
        m_home->write(Settings, text);
    }
    /// The whole screen, for what is not in the first window.
    void screen(const char *name)
    {
        QTest::qWait(400);
        const QString file = qEnvironmentVariable("TOUR_PICTURES") + u'/' + QLatin1StringView(name) + QStringLiteral(".png");
        QProcess::execute(QStringLiteral("spectacle"), {QStringLiteral("-bnfo"), file});
    }
    /// The window of a session that has its own, while it shows.
    static QQuickWindow *other()
    {
        for (QWindow *window : QGuiApplication::topLevelWindows()) {
            if (window->isVisible() && window->objectName() == QLatin1StringView("ownWindow"))
                return qobject_cast<QQuickWindow *>(window);
        }
        return nullptr;
    }

private Q_SLOTS:
    // Morning: a terminal like any other, and Arabic in it.

    void glass()
    {
        QTRY_VERIFY(m_desk->glass->blurred());
        const QRegion region = m_desk->glass->region();
        for (const char *panel : {"topBar", "sidebar"})
            QVERIFY2(region.contains(Desk::centre(m_desk->item(panel))), panel);
        QVERIFY(region.contains(Desk::centre(m_desk->panel(m_first))));
        QVERIFY(region.contains(QPoint(4, m_desk->window->height() / 2)));
    }

    void typing()
    {
        type(*m_desk, QStringLiteral("echo one two"));
        QVERIFY(shows(QStringLiteral("\none two\n")));
        QVERIFY(ready(*m_desk));
        type(*m_desk, QStringLiteral("echo مرحبا > typed; echo لا >> typed"));
        QTRY_COMPARE(m_home->read("home/typed"), QByteArray("مرحبا\nلا\n"));
    }

    void arabicOnTheRight()
    {
        clear();
        type(*m_desk, QStringLiteral("cat words.txt"));
        QVERIFY(shows(QStringLiteral("plain English words")));
        QVERIFY(onTheRight(QStringLiteral("server.ts")));
        // One that begins with an English word, too.
        QVERIFY(onTheRight(seen(QStringLiteral("رسومية"))));
        QVERIFY(!onTheRight(QStringLiteral("plain English")));
        // The name of the file stands whole between the Arabic words.
        const QString shown = view()->rowAt(rowWith(QStringLiteral("server.ts")))->shownOrder();
        QVERIFY(shown.indexOf(seen(QStringLiteral("الآن"))) < shown.indexOf(QStringLiteral("server.ts")));
        QVERIFY(shown.indexOf(QStringLiteral("server.ts")) < shown.indexOf(seen(QStringLiteral("افتح"))));
    }

    void commandsOnTheLeft()
    {
        QVERIFY(ready(*m_desk));
        type(*m_desk, QStringLiteral("ls -1 names; echo 'المشروع جاهز الآن' > note"));
        QVERIFY(shows(QStringLiteral("notes.txt")));
        QVERIFY(ready(*m_desk));
        QVERIFY(rowWith(QStringLiteral("me> ls")) >= 0 && !onTheRight(QStringLiteral("me> ls")));
        QVERIFY(rowWith(seen(QStringLiteral("تقرير"))) >= 0 && !onTheRight(seen(QStringLiteral("تقرير"))));
        const QString command = view()->rowAt(rowWith(QStringLiteral("me> ls")))->shownOrder();
        QVERIFY(command.contains(u'\'' + seen(QStringLiteral("المشروع جاهز الآن")) + QStringLiteral("' > note")));
    }

    void flip()
    {
        const QString words = QStringLiteral("server.ts");
        QTest::mouseMove(m_desk->window, letter(rowWith(words), 2));
        QTest::mouseMove(m_desk->window, letter(rowWith(words), 3));
        keys(KeyX);
        QTRY_VERIFY(!onTheRight(words));
        picture();
        QTest::mouseMove(m_desk->window, letter(rowWith(words), 4));
        keys(KeyX);
        QTRY_VERIFY(onTheRight(words));
    }

    void selectAndCopy()
    {
        const int row = rowWith(QStringLiteral("server.ts"));
        // From the first word, at the right, to the last one.
        m_desk->drag(letter(row, 0) + QPoint(3, 0), letter(row, 32) - QPoint(3, 0));
        QTRY_VERIFY(!view()->selectedAreas().isEmpty());
        keys(KeyC);
        QTRY_COMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("افتح الملف server.ts الآن من فضلك"));
    }

    void paste()
    {
        QGuiApplication::clipboard()->setText(QStringLiteral("echo ملصق > pasted"));
        keys(KeyV);
        QVERIFY(shows(QStringLiteral("> pasted")));
        QCOMPARE(view()->ask(), TerminalView::Ask::Nothing);
        enter();
        QTRY_COMPARE(m_home->read("home/pasted"), QByteArray("ملصق\n"));
        QVERIFY(ready(*m_desk));
    }

    void clickIntoCommand()
    {
        clear();
        write(*m_desk, QStringLiteral("echo كتاب جديد > clicked"));
        QVERIFY(shows(QStringLiteral("> clicked")));
        // Before the second word, which stands left of the first.
        const QRectF word = view()->rowAt(0)->letterOf(14);
        const QPointF at(word.right() - 2, view()->cellSize().height() / 2);
        QTest::mouseClick(m_desk->window, Qt::LeftButton, {}, view()->mapToScene(at).toPoint());
        write(*m_desk, QStringLiteral("كبير "));
        QVERIFY(shows(seen(QStringLiteral("كبير"))));
        picture();
        enter();
        QTRY_COMPARE(m_home->read("home/clicked"), QByteArray("كتاب كبير جديد\n"));
        QVERIFY(ready(*m_desk));
    }

    void pasteThatAsks()
    {
        QGuiApplication::clipboard()->setText(QStringLiteral("echo a\u202Eb"));
        keys(KeyV);
        QTRY_COMPARE(view()->ask(), TerminalView::Ask::HiddenInPaste);
        picture();
        m_desk->click(partOf(work().focused(), "cancel"));
        QTRY_COMPARE(view()->ask(), TerminalView::Ask::Nothing);
        QVERIFY(ready(*m_desk));
    }

    void link()
    {
        clear();
        type(*m_desk, QStringLiteral("echo https://example.com/سلام"));
        QVERIFY(shows(QStringLiteral("\nhttps://example.com/")));
        QTest::mouseClick(m_desk->window, Qt::LeftButton, Qt::ControlModifier, letter(1, 12));
        QTRY_COMPARE(Desktop::instance().opened, QList<QUrl>{QUrl(QStringLiteral("https://example.com/سلام"))});
    }

    void linkTip()
    {
        QTest::mouseMove(m_desk->window, letter(1, 60));
        QTest::mouseMove(m_desk->window, letter(1, 12));
        QTRY_VERIFY(textOf(partOf(work().focused(), "linkAddress")).startsWith(QStringLiteral("https://example.com/")));
    }

    void menu()
    {
        QTest::mouseClick(m_desk->window, Qt::RightButton, {}, letter(1, 12));
        QTRY_VERIFY(entry(QStringLiteral("Copy the address")));
        picture();
        m_desk->click(entry(QStringLiteral("Copy the address")));
        QTRY_COMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("https://example.com/سلام"));
        QTRY_VERIFY(!entry(QStringLiteral("Paste")));
        QTRY_VERIFY(view()->hasActiveFocus());
    }

    void middleButton()
    {
        QTest::mouseDClick(m_desk->window, Qt::LeftButton, {}, letter(0, 5));
        QTRY_VERIFY(!view()->selectedAreas().isEmpty());
        QTest::mouseClick(m_desk->window, Qt::MiddleButton, {}, letter(1, 60));
        QTRY_COMPARE(textRows(view()).last(), QStringLiteral("me> echo"));
        m_desk->press(KeyC, Qt::ControlModifier, Qt::Key_C, QStringLiteral("\x03"));
        QVERIFY(ready(*m_desk));
    }

    void file()
    {
        type(*m_desk, QStringLiteral("clear; echo ~/words.txt:2"));
        QVERIFY(shows(QStringLiteral("words.txt:2\n")));
        QVERIFY(ready(*m_desk));
        QTest::mouseClick(m_desk->window, Qt::LeftButton, Qt::ControlModifier, letter(rowWith(QStringLiteral("words.txt:2")), 5));
        QTRY_COMPARE(m_home->read("edited"), "--goto " + m_home->path("home/words.txt").toUtf8() + ":2");
    }

    /// Only here, because without a graphics card none of these is drawn.
    void shapes()
    {
        const QByteArray cells = "\x1b[48;2;0;0;255m \x1b[0;38;2;0;0;255m█\x1b[0m\n";
        const auto red = [](const QByteArray &layer) {
            return "\x1b_Ga=T,q=2,f=24,s=1,v=1,c=3,r=1,C=1,z=" + layer + ";/wAA\x1b\\";
        };
        m_home->write("home/shapes", "shapes\n\x1b[38;2;255;0;0m\uE0B0\x1b[0m\n\x1b[4:3;58:2::255:0:0m      \x1b[0m\n" + red("-1") + cells
                                         + red("-2000000000") + cells);
        clear();
        type(*m_desk, QStringLiteral("cat shapes"));
        QTRY_COMPARE(view()->pictures().size(), 2);
        QVERIFY(ready(*m_desk));
        const int first = rowWith(QStringLiteral("shapes")) + 1;
        const int top = textRows(view()).at(first).trimmed() == QStringLiteral("shapes") ? first + 1 : first;
        const QImage seen = m_desk->window->grabWindow();
        // In parts of a cell and of a row.
        const auto colour = [&](double row, double cell) {
            const QPointF at(cell * view()->cellSize().width(), (top + row) * view()->cellSize().height());
            return seen.pixelColor((view()->mapToScene(at) * seen.devicePixelRatio()).toPoint());
        };
        const QColor blue(Qt::blue);
        // An arrow is whole at its left and ends in a point.
        QCOMPARE(colour(0.5, 0.2), QColor(Qt::red));
        QCOMPARE(colour(0.5, 0.8), QColor(Qt::red));
        QVERIFY(colour(0.1, 0.8) != QColor(Qt::red) && colour(0.9, 0.8) != QColor(Qt::red));
        // A wave is not at the same height everywhere.
        double highest = 2;
        double lowest = 1;
        for (double across = 1; across < 3; across += 0.05) {
            for (double down = 1.6; down < 2; down += 0.01) {
                if (colour(down, across).red() < 200)
                    continue;
                highest = std::min(highest, down);
                lowest = std::max(lowest, down);
            }
        }
        QVERIFY2(lowest - highest > 0.1, qPrintable(QStringLiteral("from %1 to %2").arg(highest).arg(lowest)));
        // Over the grounds and under the letters.
        QCOMPARE(colour(2.5, 0.5), QColor(Qt::red));
        QCOMPARE(colour(2.5, 1.5), blue);
        QCOMPARE(colour(2.5, 2.5), QColor(Qt::red));
        // Under both.
        QCOMPARE(colour(3.5, 0.5), blue);
        QCOMPARE(colour(3.5, 1.5), blue);
        QCOMPARE(colour(3.5, 2.5), QColor(Qt::red));
    }

    void wheel()
    {
        type(*m_desk, QStringLiteral("clear; echo أول السطور; seq 300"));
        QVERIFY(shows(QStringLiteral("\n300\n")));
        const QPointF at = Desk::centre(view());
        for (int turn = 0; turn < 150; ++turn) {
            QWheelEvent event(at, m_desk->window->mapToGlobal(at), {}, {0, 120}, Qt::NoButton, {}, Qt::NoScrollPhase, false);
            QCoreApplication::sendEvent(m_desk->window, &event);
        }
        QVERIFY(shows(QStringLiteral("\n1\n2\n")));
        QVERIFY(partOf(work().focused(), "scrollBar"));
        picture();
        // Typing goes back to the end.
        write(*m_desk, QStringLiteral("x"));
        QVERIFY(shows(QStringLiteral("me> x")));
        m_desk->press(14, {}, Qt::Key_Backspace, QStringLiteral("\b"));
        QVERIFY(ready(*m_desk));
    }

    void commandAndOutput()
    {
        type(*m_desk, QStringLiteral("seq 200"));
        QVERIFY(shows(QStringLiteral("\n200\nme>")));
        keys(KeyUp);
        QTRY_COMPARE(textRows(view()).first(), QStringLiteral("me> seq 200"));
        keys(KeyO);
        QTRY_VERIFY(QGuiApplication::clipboard()->text().endsWith(QStringLiteral("\n199\n200")));
        QTRY_VERIFY(partOf(work().focused(), "toastText"));
        picture();
        write(*m_desk, QStringLiteral("x"));
        m_desk->press(14, {}, Qt::Key_Backspace, QStringLiteral("\b"));
        QVERIFY(ready(*m_desk));
    }

    void find()
    {
        keys(KeyF);
        QVERIFY(part("findText"));
        // Written without the marks it has there.
        write(*m_desk, QStringLiteral("اول"));
        QTRY_COMPARE(textOf(part("findCount")), QStringLiteral("1 of 1"));
        QTRY_VERIFY(view()->currentArea().isValid());
        picture();
        escape();
        QVERIFY(!part("findBar"));
        QVERIFY(view()->hasActiveFocus());
        // It stays there until the next key.
        enter();
        QVERIFY(ready(*m_desk));
    }

    void size()
    {
        const double usual = view()->textSize();
        m_desk->press(KeyPlus, Qt::ControlModifier, Qt::Key_Plus, QStringLiteral("+"));
        m_desk->press(KeyPlus, Qt::ControlModifier, Qt::Key_Plus, QStringLiteral("+"));
        QCOMPARE(view()->textSize(), usual + 2);
        QTest::qWait(150);
        m_desk->press(KeyZero, Qt::ControlModifier, Qt::Key_0, QStringLiteral("0"));
        QCOMPARE(view()->textSize(), usual);
    }

    // Later: more work, in projects.

    void newSession()
    {
        keys(KeyT);
        QVERIFY(work().focused() != m_first);
        QVERIFY(ready(*m_desk));
        QCOMPARE(work().shown().size(), 1);
        keys(KeyW);
        QTRY_COMPARE(work().focused(), m_first);
    }

    void project()
    {
        work().addProject(QUrl::fromLocalFile(m_home->folder("home/موقعي")));
        m_site = work().focused();
        QVERIFY(ready(*m_desk));
        QVERIFY(told().contains(QStringLiteral("# موقعي")));
        type(*m_desk, QStringLiteral("pwd > ../where"));
        QTRY_COMPARE(m_home->read("home/where"), m_home->path("home/موقعي").toUtf8() + '\n');
    }

    void split()
    {
        QVERIFY(ready(*m_desk));
        keys(KeyD);
        const QList<int> two = work().shown();
        QCOMPARE(two.size(), 2);
        QVERIFY(ready(*m_desk));
        QTRY_VERIFY(m_desk->panel(two[0])->x() + m_desk->panel(two[0])->width() < m_desk->panel(two[1])->x());
        keys(KeyD);
        QVERIFY(ready(*m_desk));
        keys(KeyD);
        QVERIFY(ready(*m_desk));
        QCOMPARE(work().shown().size(), 4);
        picture();
        keys(KeyW);
        QTRY_COMPARE(work().shown().size(), 3);
        keys(KeyW);
        QTRY_COMPARE(work().shown().size(), 2);
        QTRY_VERIFY(view() && view()->hasActiveFocus());
    }

    void lineBetween()
    {
        const QQuickItem *line = part("acrossLine");
        QVERIFY(line);
        const int left = work().shown().first();
        const double before = m_desk->panel(left)->width();
        m_desk->settle(line);
        m_desk->drag(Desk::centre(line), Desk::centre(line) + QPoint(120, 0));
        QTRY_VERIFY(m_desk->panel(left)->width() > before + 100);
    }

    void wholePlace()
    {
        const QList<int> both = work().shown();
        keys(KeyEnter);
        QTRY_COMPARE(work().shown().size(), 1);
        QTRY_COMPARE(m_desk->panel(both[1])->width(), m_desk->item("stage")->width());
        picture();
        keys(KeyEnter);
        QTRY_COMPARE(work().shown(), both);
    }

    void theOneBeside()
    {
        const QList<int> both = work().shown();
        m_desk->press(KeyLeft, Qt::ControlModifier | Qt::AltModifier);
        QCOMPARE(work().focused(), both[0]);
        QTRY_VERIFY(view()->hasActiveFocus());
        m_desk->press(KeyLeft + 1, Qt::ControlModifier | Qt::AltModifier);
        QCOMPARE(work().focused(), both[1]);
        QTRY_VERIFY(view()->hasActiveFocus());
    }

    void reopen()
    {
        const QList<int> both = work().shown();
        type(*m_desk, QStringLiteral("clear; echo لا أضيع"));
        QVERIFY(shows(seen(QStringLiteral("أضيع"))));
        QVERIFY(ready(*m_desk));
        keys(KeyW);
        QTRY_COMPARE(work().shown().size(), 1);
        keys(KeyZ);
        QTRY_COMPARE(work().shown(), both);
        QTRY_VERIFY(view() && view()->hasActiveFocus());
        QVERIFY(shows(seen(QStringLiteral("أضيع"))));
        QVERIFY(ready(*m_desk));
    }

    void nextAndPrevious()
    {
        const int here = work().focused();
        m_desk->press(KeyTab, Qt::ControlModifier);
        QVERIFY(work().focused() != here);
        QTRY_VERIFY(view()->hasActiveFocus());
        m_desk->press(KeyTab, Both);
        QCOMPARE(work().focused(), here);
        QTRY_VERIFY(view()->hasActiveFocus());
    }

    void rename()
    {
        const int here = work().focused();
        QMetaObject::invokeMethod(m_desk->item("sidebar"), "takeFocus");
        m_desk->press(60, {}, Qt::Key_F2);
        write(*m_desk, QStringLiteral("الخادم"));
        enter();
        QTRY_VERIFY(told().contains(QStringLiteral("- الخادم")));
        QCOMPARE(work().focused(), here);
        QTRY_VERIFY(view()->hasActiveFocus());
    }

    void drag()
    {
        const auto order = [&] {
            QList<int> ids;
            for (const RowsModel::Row &row : work().rows()->rows()) {
                if (row.kind == RowsModel::Kind::Session)
                    ids += row.id;
            }
            return ids;
        };
        const int here = work().focused();
        const QList<int> before = order();
        const qsizetype place = before.indexOf(here);
        QVERIFY(place > 0 && before[place - 1] == m_site);
        m_desk->settle(m_desk->row(here));
        m_desk->drag(Desk::centre(m_desk->row(here)), Desk::centre(m_desk->row(m_site)) - QPoint(0, 15));
        QTRY_COMPARE(order().indexOf(here), place - 1);
        // One out of sight, onto the stage.
        QVERIFY(!work().shown().contains(m_first));
        m_desk->settle(m_desk->row(m_first));
        m_desk->drag(Desk::centre(m_desk->row(m_first)), Desk::centre(m_desk->panel(here)));
        QTRY_VERIFY(work().shown().contains(m_first));
        work().showAlone(m_first);
        QTRY_COMPARE(work().shown(), QList<int>{m_first});
    }

    void sidebar()
    {
        const double narrow = m_desk->item("stage")->width();
        keys(KeyB);
        QTRY_VERIFY(!part("sidebar"));
        QTRY_VERIFY(m_desk->item("stage")->width() > narrow + 200);
        keys(KeyB);
        QTRY_VERIFY(part("sidebar"));
        QTRY_VERIFY(view()->hasActiveFocus());
    }

    void switchTo()
    {
        keys(KeyK);
        QVERIFY(part("palette"));
        write(*m_desk, QStringLiteral("الخادم"));
        QTRY_COMPARE(firstFound(), QStringLiteral("الخادم"));
        picture();
        enter();
        QTRY_VERIFY(!part("palette"));
        QVERIFY(work().focused() != m_first && work().focused() != m_site);
        work().show(m_first);
        QTRY_VERIFY(view()->hasActiveFocus());
    }

    void states()
    {
        QVERIFY(ready(*m_desk));
        const QQuickItem *word = Desk::in(m_desk->row(m_first), "rowWord");
        type(*m_desk, QStringLiteral("sleep 2"));
        QTRY_COMPARE(textOf(word), QStringLiteral("working"));
        QTRY_COMPARE_WITH_TIMEOUT(stateOf(m_first), core::StateKind::Idle, 6000);
        QVERIFY(ready(*m_desk));
        type(*m_desk, QStringLiteral("ls /no/such/place"));
        QTRY_COMPARE(textOf(word), QStringLiteral("failed"));
        QVERIFY(ready(*m_desk));
    }

    // Noon: Claude Code.

    void projectAccount()
    {
        work().showAlone(m_site);
        QVERIFY(ready(*m_desk));
        QQuickItem *project = nullptr;
        for (QQuickItem *row : m_desk->all("projectRow")) {
            if (row->property("title") == QStringLiteral("موقعي"))
                project = row;
        }
        QVERIFY(project);
        m_desk->click(project, Qt::RightButton);
        const auto choice = [&]() -> QQuickItem * {
            for (QQuickItem *item : m_desk->all("accountItem")) {
                if (item->isVisible() && textOf(item) == QStringLiteral("work"))
                    return item;
            }
            return nullptr;
        };
        QTRY_VERIFY(choice());
        picture();
        m_desk->click(choice());
        QTRY_VERIFY(!choice());
        QTRY_VERIFY(view()->hasActiveFocus());
        type(*m_desk, QStringLiteral("echo ${CLAUDE_CONFIG_DIR##*/}"));
        QVERIFY(shows(QStringLiteral(".claude-work")));
        QVERIFY(ready(*m_desk));
    }

    void neverIntoAQuestion()
    {
        work().showAlone(m_site);
        work().show(m_site);
        m_claude = m_site;
        QVERIFY(ready(*m_desk));
        type(*m_desk, QStringLiteral("claude"));
        QVERIFY(shows(QStringLiteral("a line below")));
        QTRY_VERIFY(m_desk->panel(m_claude)->property("claude").toBool());
        QTRY_COMPARE(textOf(partOf(m_claude, "panelAccount")), QStringLiteral("work"));
        claude("0 waiting");
        QTRY_COMPARE(stateOf(m_claude), core::StateKind::NeedsYou);
        keys(KeyE);
        QVERIFY(partOf(m_claude, "writingText"));
        write(*m_desk, QStringLiteral("نعم"));
        m_desk->press(KeyEnter, Qt::ControlModifier, Qt::Key_Return, QStringLiteral("\r"));
        QTest::qWait(800);
        QVERIFY(partOf(m_claude, "writingBox"));
        QVERIFY(!partOf(m_claude, "writingNote")->property("text").toString().isEmpty());
        QCOMPARE(m_home->read("home/entered"), QByteArray());
        QCOMPARE(stateOf(m_claude), core::StateKind::NeedsYou);
        for (int letters = 0; letters < 3; ++letters)
            m_desk->press(14, {}, Qt::Key_Backspace, QStringLiteral("\b"));
        escape();
        claude("0 idle");
        QTRY_COMPARE(stateOf(m_claude), core::StateKind::Idle);
    }

    void alert()
    {
        m_desktop.told.clear();
        work().show(m_first);
        claude("0 waiting");
        QTRY_COMPARE(m_desktop.told.size(), 1);
        QVERIFY(m_desktop.told.constFirst().head.startsWith(QStringLiteral("Claude needs you")));
    }

    void bar()
    {
        QCOMPARE(work().waitingCount(), 1);
        QTRY_VERIFY(textOf(m_desk->item("barText")).contains(QStringLiteral("موقعي")));
        picture();
        keys(KeyJ);
        QTRY_COMPARE(work().focused(), m_claude);
        QTRY_VERIFY(view()->hasActiveFocus());
        QTRY_COMPARE(m_desktop.takenBack.size(), 1);
        claude("0 idle");
        QTRY_COMPARE(work().waitingCount(), 0);
    }

    void longMessage()
    {
        QTRY_COMPARE(stateOf(m_claude), core::StateKind::Idle);
        keys(KeyE);
        QVERIFY(partOf(m_claude, "writingText"));
        const QString text = QStringLiteral("راجع الملف src/app.ts من فضلك.\n\nplain English\nثم أخبرني بما وجدت، ولا تغيّر شيئًا. ")
            + QStringLiteral("هذه جملة طويلة ").repeated(12).trimmed();
        for (const QChar one : text) {
            if (one == u'\n')
                enter();
            else
                m_desk->press(0, {}, Qt::Key_unknown, one);
        }
        picture();
        QTRY_VERIFY(partOf(m_claude, "send") && partOf(m_claude, "send")->isEnabled());
        m_desk->press(KeyEnter, Qt::ControlModifier, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY_WITH_TIMEOUT(!partOf(m_claude, "writingBox"), 10000);
        QTRY_COMPARE(QString::fromUtf8(m_home->read("home/entered")), QStringLiteral("idle:") + text + QChar(0));
        QVERIFY(view()->hasActiveFocus());
    }

    void pictureForClaude()
    {
        const qsizetype before = m_home->read("home/entered").size();
        keys(KeyE);
        QImage screen(320, 200, QImage::Format_RGB32);
        for (int y = 0; y < screen.height(); ++y)
            for (int x = 0; x < screen.width(); ++x)
                screen.setPixelColor(x, y, QColor::fromHsv(x, 150, 255 - y / 2));
        for (int number = 1; number <= 2; ++number) {
            QGuiApplication::clipboard()->setImage(screen);
            keys(KeyV);
            QTRY_COMPARE(m_desk->all("writingPicture").size(), number);
        }
        for (const QChar one : QStringLiteral("ما الخطأ في هذه الشاشة؟"))
            m_desk->press(0, {}, Qt::Key_unknown, one);
        QTest::qWait(200);
        picture();
        QTRY_VERIFY(partOf(m_claude, "send")->isEnabled());
        m_desk->press(KeyEnter, Qt::ControlModifier, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY_WITH_TIMEOUT(!partOf(m_claude, "writingBox"), 10000);
        QTRY_COMPARE(QString::fromUtf8(m_home->read("home/entered").mid(before)),
                     QStringLiteral("idle:[Image #1] [Image #2] ما الخطأ في هذه الشاشة؟") + QChar(0));
    }

    void claudeLimits()
    {
        m_home->write(Talk, "{\"type\":\"assistant\",\"message\":{\"model\":\"opus\",\"content\":[],"
                            "\"usage\":{\"input_tokens\":330000}}}\n");
        QTRY_VERIFY(partOf(m_claude, "full"));
        QCOMPARE(textOf(partOf(m_claude, "full")), QStringLiteral("89% full"));
        // A wide page of Claude has them in its head, and nobody says it twice.
        QTRY_VERIFY(partOf(m_claude, "pageLimits") && partOf(m_claude, "pageLimits")->isVisible());
        QVERIFY(!part("limits"));
        m_desk->settle(partOf(m_claude, "pageLimits"));
        QTest::mouseMove(m_desk->window, Desk::centre(partOf(m_claude, "pageLimits")));
        QTRY_VERIFY(partOf(m_claude, "pageLimitsTip"));
        picture();
        // While another session is in sight, they stand below the projects.
        work().show(m_first);
        QTRY_VERIFY(part("limits"));
        QCOMPARE(textOf(part("limitsAccount")), QStringLiteral("work"));
        m_desk->settle(part("limits"));
        QTest::mouseMove(m_desk->window, Desk::centre(part("limits")));
        QTRY_VERIFY(part("limitsTip"));
        picture();
        work().show(m_claude);
        QTRY_VERIFY(partOf(m_claude, "full"));
        QTest::mouseMove(m_desk->window, Desk::centre(partOf(m_claude, "full")));
        QTRY_VERIFY(partOf(m_claude, "fullTip"));
        QTest::mouseMove(m_desk->window, letter(5, 60));
        QTRY_VERIFY(!partOf(m_claude, "fullTip"));
    }

    void replyAsAPage()
    {
        m_home->write(Talk, line("user", "first?") + line("assistant", "الرد الأول") + line("user", "second?")
                          + line("assistant", "## النتيجة\\n\\nأصلحت الملف `app.ts` ونجحت الاختبارات.\\n\\n| الملف | الحال |\\n|---|---|\\n"
                                              "| app.ts | تم |\\n\\n```sh\\nnpm run build\\n```\\n\\nplain English end"));
        keys(KeyL);
        QVERIFY(part("reading"));
        QTRY_VERIFY(page().contains(QStringLiteral("plain English end")));
        QVERIFY(!page().contains(u'|') && !page().contains(QStringLiteral("```")));
        QTRY_VERIFY(m_desk->item("reading")->x() > 0);
    }

    void copyCode()
    {
        QTRY_COMPARE(m_desk->all("copyCode").size(), 1);
        m_desk->click(m_desk->all("copyCode").constFirst());
        QTRY_COMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("npm run build"));
    }

    void earlierReply()
    {
        QTRY_VERIFY(part("olderReply") && part("olderReply")->isEnabled());
        m_desk->click(part("olderReply"));
        QTRY_COMPARE(page(), QStringLiteral("الرد الأول"));
        m_desk->press(106, Qt::AltModifier, Qt::Key_Right);
        QTRY_VERIFY(page().contains(QStringLiteral("plain English end")));
        escape();
        QTRY_VERIFY(!part("reading"));
        QTRY_VERIFY(view()->hasActiveFocus());
    }

    void markdownFile()
    {
        m_home->write("home/الخطة.md", "---\nstatus: draft\n---\n\n# خطة الموقع\n\nالخادم أولًا ثم الواجهة، والتفاصيل في [ملف آخر](more.md).\n\n"
                                           "- [x] نقل قاعدة البيانات\n- [ ] تجربة `npm run build`\n\n> ملاحظة: لا نشر يوم الجمعة.\n\n"
                                           "## Next steps\n\n1. Measure the old server\n2. Move the images\n");
        m_home->write("home/more.md", "التفاصيل");
        work().show(m_first);
        clear();
        type(*m_desk, QStringLiteral("echo ~/الخطة.md"));
        QTRY_COMPARE(textRows(view()).size(), 3);
        QVERIFY(ready(*m_desk));
        QTest::mouseClick(m_desk->window, Qt::LeftButton, Qt::ControlModifier, letter(1, 4));
        QTRY_VERIFY(page().contains(QStringLiteral("خطة الموقع")));
        QVERIFY(textOf(part("readingQuestion")).endsWith(QStringLiteral("الخطة.md")));
        picture();
        m_desk->click(part("editFile"));
        QTRY_VERIFY(m_home->read("edited").endsWith("الخطة.md"));
        escape();
        QTRY_VERIFY(!part("reading"));
    }

    void changedFiles()
    {
        work().show(m_claude);
        const auto &panes = work().panes()->rows();
        const QString folder = std::ranges::find(panes, m_claude, &RowsModel::Row::id)->folder;
        const auto write = [&](const QString &name, const QByteArray &text) {
            QDir(folder).mkpath(QStringLiteral("src"));
            QFile file(folder + u'/' + name);
            QVERIFY(file.open(QFile::WriteOnly));
            file.write(text);
        };
        const auto git = [&](const QStringList &words) {
            QProcess asked;
            asked.setWorkingDirectory(folder);
            asked.start(QStringLiteral("git"), QStringList{QStringLiteral("-c"), QStringLiteral("user.name=me"), QStringLiteral("-c"),
                                                         QStringLiteral("user.email=me@example.org")} + words);
            QVERIFY(asked.waitForFinished() && asked.exitCode() == 0);
        };
        write(QStringLiteral("src/app.ts"), "import { serve } from './server';\n\nconst port = 3000;\nconst name = 'site';\n\n"
                                            "serve(port, name);\n");
        write(QStringLiteral(".gitignore"), "/*\n!/src\n");
        git({QStringLiteral("init"), QStringLiteral("-q")});
        git({QStringLiteral("add"), QStringLiteral("-Af")});
        git({QStringLiteral("commit"), QStringLiteral("-qm"), QStringLiteral("x")});
        write(QStringLiteral("src/app.ts"), "import { serve } from './server';\n\nconst port = Number(process.env.PORT ?? 3000);\n"
                                            "const name = 'موقعي';\n// يبدأ الخادم بعد قراءة الإعدادات\n\nserve(port, name);\n");
        write(QStringLiteral("src/ملاحظات.md"), "# ملاحظات\n\nنقل الخادم يوم الأحد.\n");
        keys(KeyG);
        QTRY_VERIFY(part("changes"));
        QTRY_VERIFY_WITH_TIMEOUT(textOf(part("changedFiles")).endsWith(u'2'), 10000);
        QTRY_COMPARE(m_desk->all("changedFile").size(), 2);
        QTRY_VERIFY(part("changesSince"));
        QTest::qWait(300);
    }

    void notesOnChanges()
    {
        const auto lineWith = [&](const QString &words) -> QQuickItem * {
            for (QQuickItem *line : m_desk->all("changedLine")) {
                if (line->property("line").toString().contains(words))
                    return line;
            }
            return nullptr;
        };
        const auto note = [&](const QString &words) {
            QTRY_VERIFY(part("noteText"));
            for (const QChar one : words)
                m_desk->press(0, {}, Qt::Key_unknown, one);
        };
        m_desk->drag(Desk::centre(lineWith(QStringLiteral("process.env"))), Desk::centre(lineWith(QStringLiteral("موقعي"))));
        note(QStringLiteral("ماذا لو كانت القيمة فارغة؟"));
        enter();
        QTRY_VERIFY(part("useNotes"));
        m_desk->click(lineWith(QStringLiteral("يبدأ الخادم")));
        note(QStringLiteral("server.ts لا تقرأ الإعدادات هنا"));
        QTest::qWait(200);
        picture();
        enter();
        QTRY_VERIFY(part("useNotes"));
        m_desk->click(part("useNotes"));
        QTRY_VERIFY(partOf(m_claude, "writingText"));
        QVERIFY(partOf(m_claude, "writingText")->property("text").toString().startsWith(QStringLiteral("src/app.ts:3-4\n+ const port")));
        picture();
        // As if it were sent.
        m_desk->press(30, Qt::ControlModifier, Qt::Key_A);
        m_desk->press(14, {}, Qt::Key_Backspace);
        escape();
        QTRY_VERIFY(!partOf(m_claude, "writingBox"));
        keys(KeyG);
        if (part("changes"))
            keys(KeyG);
        QTRY_VERIFY(!part("changes"));
    }

    // Afternoon: finding things again.

    void palette()
    {
        m_desk->click(m_desk->item("bar"));
        QVERIFY(part("palette"));
        write(*m_desk, QStringLiteral("أصلح ملف"));
        QTRY_COMPARE_WITH_TIMEOUT(firstFound(), QStringLiteral("أصلح ملف أحمد"), 10000);
        picture();
        // To read it only.
        m_desk->press(KeyEnter, Qt::ControlModifier, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY(!part("palette") && part("reading"));
        QTRY_VERIFY(page().contains(QStringLiteral("تم الإصلاح")));
        escape();
        QTRY_VERIFY(!part("reading"));
    }

    void spelling()
    {
        keys(KeyP);
        write(*m_desk, QStringLiteral("اصلح ملف احمد"));
        QTRY_COMPARE(firstFound(), QStringLiteral("أصلح ملف أحمد"));
        escape();
        QVERIFY(!part("palette"));
    }

    void action()
    {
        keys(KeyP);
        write(*m_desk, QStringLiteral("جلسة جديدة"));
        // The window speaks English; the Arabic name finds it all the same.
        QTRY_COMPARE(firstFound(), QStringLiteral("New session"));
        picture();
        const int before = work().panes()->rowCount();
        enter();
        QTRY_COMPARE(work().panes()->rowCount(), before + 1);
        QVERIFY(ready(*m_desk));
        keys(KeyW);
        QTRY_COMPARE(work().panes()->rowCount(), before);
    }

    void commandNotRun()
    {
        work().show(m_first);
        QVERIFY(ready(*m_desk));
        type(*m_desk, QStringLiteral("echo x >> ran"));
        QTRY_COMPARE(m_home->read("home/ran"), QByteArray("x\n"));
        QVERIFY(ready(*m_desk));
        keys(KeyP);
        write(*m_desk, QStringLiteral(">> ran"));
        QTRY_COMPARE(firstFound(), QStringLiteral("echo x >> ran"));
        enter();
        QTRY_COMPARE(textRows(view()).last(), QStringLiteral("me> echo x >> ran"));
        QTest::qWait(500);
        QCOMPARE(m_home->read("home/ran"), QByteArray("x\n"));
        m_desk->press(KeyC, Qt::ControlModifier, Qt::Key_C, QStringLiteral("\x03"));
        QVERIFY(ready(*m_desk));
    }

    // Evening: the way they like it.

    void settings()
    {
        keys(KeyComma);
        QVERIFY(part("settings"));
        for (const char *name : {"language", "theme", "colours", "size", "letters", "latin", "space", "solid", "alerts", "awake", "limitsSwitch", "keepRunning", "arrows", "output"}) {
            m_desk->toSetting(name);
            QVERIFY2(part(name), name);
        }
        m_desk->toSetting("solid");
        m_desk->click(m_desk->item("solid"));
        QTRY_VERIFY(work().solidPanels());
        QVERIFY(m_home->read(Settings).contains("solid_panels = true"));
        m_desk->click(m_desk->item("solid"));
        QTRY_VERIFY(!work().solidPanels());
    }

    void day()
    {
        if (!part("settings"))
            keys(KeyComma);
        m_desk->toSetting("theme");
        m_desk->click(choice("theme", 1));
        QTRY_VERIFY(!view()->night());
        QVERIFY(m_home->read(Settings).contains("theme = \"day\""));
        picture();
        m_desk->click(choice("theme", 2));
        QTRY_VERIFY(view()->night());
    }

    void font()
    {
        if (!part("settings"))
            keys(KeyComma);
        m_desk->toSetting("letters");
        m_desk->click(choice("letters", 1));
        QTRY_VERIFY(view()->naskh());
        QCOMPARE(view()->arabicFont().families().constFirst(), QStringLiteral("Noto Naskh Arabic"));
        m_desk->click(choice("letters", 0));
        QTRY_VERIFY(!view()->naskh());
    }

    void language()
    {
        if (!part("settings"))
            keys(KeyComma);
        const double left = Desk::centre(m_desk->item("sidebar")).x();
        QVERIFY(left < m_desk->window->width() / 2);
        m_desk->toSetting("language");
        m_desk->click(choice("language", 1));
        QTRY_VERIFY(Desk::centre(m_desk->item("sidebar")).x() > m_desk->window->width() / 2);
        picture();
        escape();
        QVERIFY(ready(*m_desk));
        type(*m_desk, QStringLiteral("echo still here"));
        QVERIFY(shows(QStringLiteral("\nstill here\n")));
        // By day, with everything of a session that has words.
        m_home->write(Settings, m_home->read(Settings).replace("theme = \"night\"", "theme = \"day\""));
        QTRY_VERIFY(!view()->night());
        keys(KeyD);
        QVERIFY(ready(*m_desk));
        type(*m_desk, QStringLiteral("seq 60; echo https://example.com/سلام"));
        QVERIFY(shows(QStringLiteral("\n60\n")));
        QVERIFY(ready(*m_desk));
        keys(KeyO);
        QTRY_VERIFY(partOf(work().focused(), "toastText"));
        QTest::mouseMove(m_desk->window, letter(rowWith(QStringLiteral("https")), 3));
        QTest::mouseMove(m_desk->window, letter(rowWith(QStringLiteral("https")), 12));
        QTRY_VERIFY(partOf(work().focused(), "linkAddress"));
        picture();
        QTest::mouseClick(m_desk->window, Qt::RightButton, {}, letter(rowWith(QStringLiteral("https")), 12));
        QTRY_VERIFY(entry(QStringLiteral("لصق")));
        picture();
        escape();
        QTRY_VERIFY(!entry(QStringLiteral("لصق")));
        keys(KeyW);
        QTRY_COMPARE(work().shown().size(), 1);
        m_home->write(Settings, m_home->read(Settings).replace("theme = \"day\"", "theme = \"night\""));
        QTRY_VERIFY(view()->night());
        m_home->write(Settings, m_home->read(Settings).replace("language = \"ar\"", "language = \"en\""));
        QTRY_COMPARE(Desk::centre(m_desk->item("sidebar")).x(), left);
    }

    void settingsFile()
    {
        const QByteArray before = m_home->read(Settings);
        m_home->write(Settings, QByteArray(before).replace("text_size = 17", "text_size = 20"));
        QTRY_COMPARE(view()->textSize(), 20.0);
        // A mistake costs only its line, and is named.
        m_home->write(Settings, QByteArray(before).replace("text_size = 17", "text_size = 900"));
        QTRY_VERIFY(!work().notices().isEmpty());
        QTRY_COMPARE(view()->textSize(), 17.0);
        QTRY_VERIFY(part("adviceSeen"));
        picture();
        m_desk->click(part("adviceSeen"));
        m_home->write(Settings, before);
        QTRY_VERIFY(!part("advice"));
    }

    // The advanced ones, which somebody turned on.

    void windowsOfTheirOwn()
    {
        const QByteArray before = m_home->read(Settings);
        turnOn({"more_windows", "drop_down"});
        QTRY_VERIFY(work().offers(Workspace::Act::OwnWindow));
        const int here = work().focused();
        m_desk->click(m_desk->row(here), Qt::RightButton);
        QTRY_VERIFY(entry(QStringLiteral("Open in its own window")));
        m_desk->click(entry(QStringLiteral("Open in its own window")));
        QTRY_VERIFY(other());
        QVERIFY(QTest::qWaitForWindowActive(other()));
        QTRY_COMPARE(work().apart(), QList<int>{here});
        screen("own-window");
        other()->close();
        QTRY_VERIFY(!other());
        QTRY_COMPARE(work().focused(), here);

        // As if its key was pressed.
        const auto key = [this] { QMetaObject::invokeMethod(m_desk->window, "dropDown", Q_ARG(QString, QString())); };
        key();
        QTRY_VERIFY(other());
        QVERIFY(QTest::qWaitForWindowActive(other()));
        QTest::qWait(1500);
        screen("drop-down");
        key();
        QTRY_VERIFY(!other());
        const int dropped = work().dropped();
        QVERIFY(dropped != 0);
        m_home->write(Settings, before);
        QTRY_VERIFY(work().apart().isEmpty());
        work().close(dropped);
        work().show(here);
        QTRY_COMPARE(work().focused(), here);
        m_desk->window->requestActivate();
        QVERIFY(ready(*m_desk));
    }

    void savedCommands()
    {
        work().show(m_first);
        clear();
        const auto box = [this](const char *does, const QString &line) {
            QMetaObject::invokeMethod(m_desk->item("savedCommand"), does, Q_ARG(QString, line));
        };
        box("keep", QStringLiteral("tar -czf {{name}}.tar.gz {{folder}}"));
        QTRY_VERIFY(part("savedCommandCard"));
        picture();
        escape();
        box("fill", QStringLiteral("tar -czf {{name}}.tar.gz {{folder}}"));
        QTRY_VERIFY(part("savedCommandCard"));
        write(*m_desk, QStringLiteral("notes"));
        screen("saved-command-blanks");
        escape();
        QTRY_VERIFY(view()->hasActiveFocus());
    }

    void fixes()
    {
        const QByteArray before = m_home->read(Settings);
        turnOn({"fixes"});
        QTRY_VERIFY(work().has(QLatin1StringView("fixes")));
        clear();
        type(*m_desk, QStringLiteral("git stauts"));
        QTRY_VERIFY(here("fix"));
        picture();
        m_home->write(Settings, before);
        QTRY_VERIFY(!work().has(QLatin1StringView("fixes")));
        clear();
    }

    void commandBox()
    {
        const QByteArray before = m_home->read(Settings);
        turnOn({"command_box"});
        QTRY_VERIFY(here("commandText"));
        QTRY_VERIFY(here("commandText")->hasActiveFocus());
        write(*m_desk, QStringLiteral("cat w"));
        QTRY_VERIFY(here("commandGuess"));
        picture();
        m_home->write(Settings, before);
        QTRY_VERIFY(!here("commandText"));
        QTRY_VERIFY(view()->hasActiveFocus());
        m_desk->press(46, Qt::ControlModifier, Qt::Key_C, QStringLiteral("\x03"));
        clear();
    }

    void helper()
    {
        Model model;
        model.pieces = {"المجلد `/srv/site` ليس موجودًا، فلم يجد الأمر ما يعرضه.\n\n",
                        "- لترى ما في `/srv`، استعمل هذا:\n\n```\nls -la /srv\n```\n\n",
                        "- وإن أردت أن تنشئه، فهذا يحتاج إلى صلاحيات المدير:\n\n```\nsudo mkdir -p /srv/site\n```\n"};
        const QByteArray before = m_home->read(Settings);
        turnOn({"ai"});
        QVERIFY(work().changeSetting(QStringLiteral("ai_address"), QString::fromUtf8("\"" + model.address() + "\"")));
        QTRY_VERIFY(work().offers(Workspace::Act::Ask));
        clear();
        type(*m_desk, QStringLiteral("ls /srv/site"));
        QTRY_VERIFY(shows(QStringLiteral("No such file")));
        QVERIFY(ready(*m_desk));
        QMetaObject::invokeMethod(m_desk->item("helper"), "begin", Q_ARG(TerminalView *, view()), Q_ARG(bool, false));
        QTRY_VERIFY(part("helperAttached"));
        screen("helper-before");
        write(*m_desk, QStringLiteral("لماذا لا يعمل هذا؟"));
        enter();
        QTRY_VERIFY(part("putCode"));
        QTRY_VERIFY(part("helperSend"));
        picture();
        m_desk->click(part("helperChange"));
        QTRY_VERIFY(part("helperKey"));
        screen("helper-address");
        escape();
        escape();
        m_home->write(Settings, before);
        QTRY_VERIFY(!work().offers(Workspace::Act::Ask));
        clear();
    }

    // Night: closing, and the next morning.

    void closingAsks()
    {
        // A draft that is not finished, and a program that runs.
        work().show(m_claude);
        QTRY_VERIFY(view()->hasActiveFocus());
        keys(KeyE);
        QVERIFY(partOf(m_claude, "writingText"));
        write(*m_desk, QStringLiteral("مسودة لم تكتمل"));
        keys(KeyE);
        work().show(m_first);
        QVERIFY(ready(*m_desk));
        type(*m_desk, QStringLiteral("clear; echo بقي هذا السطر; sleep 600"));
        QTRY_VERIFY(!work().stops(0).isEmpty());
        m_desk->window->close();
        QVERIFY(part("question"));
        QVERIFY(m_desk->item("question")->property("names").toStringList().join(u' ').contains(QStringLiteral("sleep")));
        QVERIFY(m_desk->item("keepOpen")->hasActiveFocus());
        picture();
        escape();
        QVERIFY(m_desk->window->isVisible() && !part("question"));
        QTRY_VERIFY(view()->hasActiveFocus());
    }

    void restart()
    {
        work().showBeside(m_claude, m_first);
        work().show(m_first);
        QTRY_COMPARE(work().shown().size(), 2);
        m_shown = work().shown();
        m_told = told();
        // What ran does not run any more, so it names nothing.
        m_told.replaceInStrings(QRegularExpression(QStringLiteral("^- (clear;|Claude).*")), QStringLiteral("- *"));
        m_desk->window->close();
        QTRY_VERIFY(part("sure"));
        m_desk->click(m_desk->item("sure"));
        QTRY_VERIFY(!m_desk->window->isVisible());
        m_desk.reset();
        m_desk = std::make_unique<Desk>();
        QVERIFY(m_desk->view);
        QCOMPARE(work().shown(), m_shown);
        QCOMPARE(work().focused(), m_first);
        const QStringList now = told();
        QCOMPARE(now.size(), m_told.size());
        for (qsizetype row = 0; row < now.size(); ++row)
            QVERIFY2(m_told[row] == QStringLiteral("- *") || m_told[row] == now[row], qPrintable(m_told[row] + u'|' + now[row]));
        QVERIFY(now.contains(QStringLiteral("- الخادم")) && now.contains(QStringLiteral("# موقعي")));
    }

    void restartOutput()
    {
        QVERIFY(shows(seen(QStringLiteral("بقي هذا السطر"))));
        QVERIFY(onTheRight(seen(QStringLiteral("السطر"))));
        // The command is offered, and not run.
        QTRY_COMPARE(view()->offer(), TerminalView::Offer::Command);
        QVERIFY(work().stops(m_first).isEmpty());
    }

    void restartClaude()
    {
        work().show(m_claude);
        QTRY_COMPARE(view()->offer(), TerminalView::Offer::Conversation);
        QFile::remove(m_home->path("home/arguments"));
        enter();
        QTRY_VERIFY(m_home->read("home/arguments").contains(QByteArray("--resume ") + Id));
        QVERIFY(shows(QStringLiteral("a line below")));
        QTRY_VERIFY(m_desk->panel(m_claude)->property("claude").toBool());
    }

    void restartDraft()
    {
        keys(KeyE);
        QTRY_COMPARE(textOf(partOf(m_claude, "writingText")), QStringLiteral("مسودة لم تكتمل"));
        picture();
        escape();
    }

    void damagedData()
    {
        work().quit();
        m_desk.reset();
        const QString data = m_home->path("data/seaglass");
        QVERIFY(QFile::exists(data + QStringLiteral("/layout.json")));
        m_home->write("data/seaglass/layout.json", "{ half of it");
        m_desk = std::make_unique<Desk>();
        QVERIFY(m_desk->view);
        QVERIFY(ready(*m_desk));
        QCOMPARE(work().notices().size(), 1);
        // It is put aside, not thrown away.
        QVERIFY(QDir(data).entryList(QDir::AllEntries | QDir::NoDotAndDotDot).join(u' ').contains(QStringLiteral("damaged")));
    }

    void sessionsGoOn()
    {
        work().quit();
        m_desk.reset();
        const Lasting lasting;
        m_desk = std::make_unique<Desk>();
        const int first = work().focused();
        clear();
        type(*m_desk, QStringLiteral("x=41; ls --color=always -d /usr/*; echo هذه الجلسة لا تتوقف"));
        QTRY_VERIFY(shows(seen(QStringLiteral("تتوقف"))));
        QVERIFY(ready(*m_desk));
        work().act(Workspace::Act::Split);
        const int second = work().focused();
        QVERIFY(ready(*m_desk));
        // It counts on while there is no window.
        type(*m_desk, QStringLiteral("clear; for i in {1..600}; do echo $i > ../counted; sleep 0.1; done & echo يعد وحده"));
        QTRY_VERIFY(shows(seen(QStringLiteral("وحده"))));
        QVERIFY(ready(*m_desk));
        const QStringList before = textRows(m_desk->viewOf(first));
        // Nothing asks, because nothing stops.
        QVERIFY(m_desk->window->close());
        QVERIFY(!m_desk->window->isVisible());
        m_desk.reset();
        const int counted = m_home->read("counted").toInt();
        QTRY_VERIFY(m_home->read("counted").toInt() > counted + 5);

        m_desk = std::make_unique<Desk>();
        QCOMPARE(work().shown(), QList<int>({first, second}));
        QTRY_COMPARE(textRows(m_desk->viewOf(first)), before);
        QVERIFY(shows(seen(QStringLiteral("وحده"))));
        work().show(first);
        QVERIFY(ready(*m_desk));
        type(*m_desk, QStringLiteral("echo $((x+1))"));
        QVERIFY(shows(QStringLiteral("\n42\n")));
        QTest::qWait(300);
        picture();
        // The way to end them all names what runs.
        keys(KeyP);
        write(*m_desk, QStringLiteral("stop everything"));
        QTRY_COMPARE(m_desk->all("found").size(), 1);
        enter();
        QVERIFY(part("question"));
        picture();
        m_desk->click(m_desk->item("sure"));
        QTRY_VERIFY(!m_desk->window->isVisible());
        QCOMPARE(lasting.sockets().size(), 0);
        m_desk.reset();
    }

    void cleanupTestCase()
    {
        m_desk.reset();
        m_home.reset();
    }
};

QTEST_MAIN(Tour)
#include "tour.moc"
