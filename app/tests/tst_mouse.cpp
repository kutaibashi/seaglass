#include <QClipboard>
#include <QGuiApplication>
#include <QQuickWindow>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QTest>
#include <QWheelEvent>

#include "terminal_view.h"

namespace {

const QString Mixed = QStringLiteral("افتح server.ts الآن");
constexpr int MixedLetters = 17;

/// A window with a session that prints something and then waits.
class Pointer
{
public:
    explicit Pointer(const QString &output, const QString &then = QStringLiteral("sleep 20"))
    {
        QFile file(path(QStringLiteral("output")));
        if (file.open(QFile::WriteOnly))
            file.write(output.toUtf8());
        file.close();
        const QString script = QStringLiteral("stty raw -echo; cat '%1'; %2");
        view.setProperty("program", QStringList{QStringLiteral("/bin/sh"), QStringLiteral("-c"),
                                                script.arg(file.fileName(), then)});
        view.setSize({800, 300});
        static_cast<QQmlParserStatus &>(view).componentComplete();
        view.setParentItem(window.contentItem());
        window.resize(800, 300);
        window.show();
    }
    QString path(const QString &name) const { return m_folder.filePath(name); }

    /// Whether the first row shows so many letters, not counting blanks.
    bool shows(qsizetype letters) const
    {
        return QTest::qWaitFor([&] { return firstRow().size() >= letters; }, 3000);
    }
    QString firstRow() const
    {
        const RowLayout *row = view.rowAt(0);
        return row ? row->shownOrder().remove(QLatin1Char(' ')) : QString();
    }
    QPoint on(int cell) const { return view.rowAt(0)->letterOf(cell).center().toPoint(); }

    void drag(QPoint from, QPoint to, Qt::KeyboardModifiers modifiers = {})
    {
        // Far enough apart in time not to count as a double click.
        QTest::mousePress(&window, Qt::LeftButton, modifiers, from, 1000);
        QTest::mouseMove(&window, (from + to) / 2);
        QMouseEvent move(QEvent::MouseMove, to, to, to, Qt::NoButton, Qt::LeftButton, modifiers);
        QCoreApplication::sendEvent(&window, &move);
        QTest::mouseRelease(&window, Qt::LeftButton, modifiers, to);
    }
    /// A click at a time, in milliseconds.
    void click(QPointF at, quint64 time)
    {
        for (const QEvent::Type type : {QEvent::MouseButtonPress, QEvent::MouseButtonRelease}) {
            const Qt::MouseButtons held = type == QEvent::MouseButtonPress ? Qt::LeftButton : Qt::NoButton;
            QMouseEvent event(type, at, at, at, Qt::LeftButton, held, Qt::NoModifier);
            event.setTimestamp(time);
            QCoreApplication::sendEvent(&window, &event);
        }
    }
    /// Copies and gives what is on the clipboard then.
    QString copy()
    {
        QClipboard *clipboard = QGuiApplication::clipboard();
        clipboard->setText(QStringLiteral("nothing"));
        QKeyEvent key(QEvent::KeyPress, Qt::Key_C, Qt::ControlModifier | Qt::ShiftModifier, 46 + 8, 0, 0);
        QCoreApplication::sendEvent(&view, &key);
        const bool copied =
            QTest::qWaitFor([&] { return clipboard->text() != QStringLiteral("nothing"); }, 1000);
        return copied ? clipboard->text() : QString();
    }

    QQuickWindow window;
    TerminalView view;

private:
    QTemporaryDir m_folder;
};

} // namespace

class MouseTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void draggingOverMixedTextFollowsTheReading()
    {
        Pointer pointer(Mixed);
        const int last = static_cast<int>(Mixed.size()) - 1;
        QVERIFY(pointer.shows(MixedLetters));
        // An Arabic sentence begins at the right.
        QVERIFY(pointer.on(0).x() > pointer.on(last).x());
        pointer.drag(pointer.on(0), pointer.on(last));
        QCOMPARE(pointer.copy(), Mixed);
        pointer.drag(pointer.on(last), pointer.on(0));
        QCOMPARE(pointer.copy(), Mixed);
    }

    void aFinishedWordIsSelectedWhereItIsDrawn()
    {
        // One of them is cut inside its last word, whatever the width.
        for (int more = 0; more < 6; ++more) {
            QString text(more, u'س');
            while (text.size() < 90)
                text += QStringLiteral(" مرحبا");
            text = text.trimmed();
            Pointer pointer(text + QStringLiteral("\r\n\r\n"));
            QVERIFY(pointer.shows(30));
            const RowLayout *first = pointer.view.rowAt(0);
            if (first->taken() < 2)
                continue;
            const int columns = first->columns();
            const int taken = first->taken();
            QVERIFY(text[columns - 1] != u' ' && text[columns] != u' ');
            // Only what the row below gave.
            pointer.drag(pointer.on(columns), pointer.on(columns + taken - 1));
            QCOMPARE(pointer.copy(), text.sliced(columns, taken));
            const QList<QRectF> areas = pointer.view.selectedAreas();
            QCOMPARE(areas.size(), 1);
            QVERIFY(areas[0].contains(pointer.on(columns)));
            // From the row it is drawn in to the one below.
            const QRectF last = pointer.view.rowAt(1)->letterOf(static_cast<int>(text.size()) - columns - 1);
            pointer.drag(pointer.on(0), last.translated(0, last.height()).center().toPoint());
            QCOMPARE(pointer.copy(), text);
            return;
        }
        QFAIL("no word was cut");
    }

    void aWordCutInACommandIsSelectedWhereItIsDrawn()
    {
        const QString prompt = QStringLiteral("\x1b]133;A\x1b\\$ \x1b]133;B\x1b\\");
        for (int more = 0; more < 12; ++more) {
            const QString text = QStringLiteral("$ echo '") + QString(more, u'س') + QStringLiteral(" مرحبا يا عالم مرحبا يا عالم مرحبا يا عالم مرحبا على Seaglass وعلى Windows كذلك'");
            Pointer pointer(QString(text).replace(0, 2, prompt));
            QVERIFY(pointer.shows(30));
            const RowLayout *first = pointer.view.rowAt(0);
            const int columns = first->columns();
            const int lent = first->lent();
            if (lent < 2)
                continue;
            const auto below = [&](int cell) {
                return pointer.view.rowAt(1)->letterOf(cell).translated(0, pointer.view.rowAt(1)->letterOf(0).height()).center().toPoint();
            };
            // The beginning of the word is in the row below, and belongs to the one above.
            pointer.drag(below(0), below(lent));
            QCOMPARE(pointer.copy(), text.sliced(columns - lent, lent + 1));
            const QList<QRectF> areas = pointer.view.selectedAreas();
            QVERIFY(!areas.isEmpty());
            for (const QRectF &area : areas)
                QVERIFY(area.top() > 0);
            pointer.drag(pointer.on(0), below(static_cast<int>(text.size()) - columns + lent - 1));
            QCOMPARE(pointer.copy(), text);
            return;
        }
        QFAIL("no word was cut");
    }

    void theSelectedLettersAreMarked()
    {
        Pointer pointer(Mixed);
        QVERIFY(pointer.shows(MixedLetters));
        const QPoint from = pointer.on(0);
        const QPoint to = pointer.on(3);
        pointer.drag(from, to);
        const auto marked = [&] {
            const QList<QRectF> areas = pointer.view.selectedAreas();
            return areas.size() == 1 && areas.first().contains(to);
        };
        QVERIFY(QTest::qWaitFor(marked, 1000));
        const QList<QRectF> areas = pointer.view.selectedAreas();
        QVERIFY(areas.first().contains(from));
        QVERIFY(!areas.first().contains(pointer.on(5)));
    }

    void twoClicksSelectAWord()
    {
        Pointer pointer(Mixed);
        QVERIFY(pointer.shows(MixedLetters));
        const QPoint at = pointer.on(7);
        pointer.click(at, 1000);
        pointer.click(at, 1100);
        QCOMPARE(pointer.copy(), QStringLiteral("server.ts"));
        pointer.click(at, 1200);
        QCOMPARE(pointer.copy(), Mixed);
        // Much later, it is a new click.
        pointer.click(at, 9000);
        QCOMPARE(pointer.copy(), QString());
    }

    void fixedShapesAreCopiedAsLetters()
    {
        // The way vim writes مرحبا.
        Pointer pointer(QStringLiteral("\uFEE3\uFEAE\uFEA3\uFE92\uFE8E"));
        QVERIFY(pointer.shows(5));
        pointer.drag(pointer.on(0), pointer.on(4));
        QCOMPARE(pointer.copy(), QStringLiteral("مرحبا"));
    }

    void aProgramHearsWhichLetterWasClicked()
    {
        Pointer pointer(QStringLiteral("\033[?1000h\033[?1006h") + Mixed, QStringLiteral("exec cat -v"));
        QVERIFY(pointer.shows(MixedLetters));
        const QPoint second = pointer.on(1);
        // The answer of `cat -v` comes after the text, in cell 20 and on.
        QTest::mousePress(&pointer.window, Qt::LeftButton, {}, second, 1000);
        const QString answer = QStringLiteral("^[[<0;2;1M");
        QVERIFY(pointer.shows(MixedLetters + answer.size()));
        QTest::mouseRelease(&pointer.window, Qt::LeftButton, {}, second);
        QVERIFY(pointer.shows(MixedLetters + 2 * answer.size()));
        // With Shift the mouse is ours. The answers stand beside the text now.
        pointer.drag(pointer.on(0), pointer.on(18), Qt::ShiftModifier);
        QCOMPARE(pointer.copy(), Mixed);
        pointer.drag(pointer.on(19), pointer.on(18 + static_cast<int>(answer.size())), Qt::ShiftModifier);
        QCOMPARE(pointer.copy(), answer);
    }

    void theWheelShowsWhatWentBy()
    {
        Pointer pointer(QStringLiteral("first\r\n") + QStringLiteral("line\r\n").repeated(40));
        QVERIFY(pointer.shows(4));
        const auto wheel = [&](int turned) {
            const QPointF at(50, 50);
            QWheelEvent event(at, at, {}, {0, turned}, Qt::NoButton, {}, Qt::NoScrollPhase, false);
            QCoreApplication::sendEvent(&pointer.view, &event);
        };
        // Many small turns, as a touchpad gives them, add up.
        for (int turn = 0; turn < 200; ++turn)
            wheel(30);
        QVERIFY(QTest::qWaitFor([&] { return pointer.firstRow() == QStringLiteral("first"); }, 1000));
        pointer.drag(pointer.on(0), pointer.on(4));
        QCOMPARE(pointer.copy(), QStringLiteral("first"));
    }

    void aProgramMayWriteTheClipboard()
    {
        QGuiApplication::clipboard()->setText(QStringLiteral("before"));
        Pointer pointer(QStringLiteral("\033]52;c;")
                        + QString::fromLatin1(QStringLiteral("report\u202Efdp.exe").toUtf8().toBase64())
                        + QStringLiteral("\007done"));
        QVERIFY(QTest::qWaitFor([&] { return pointer.view.ask() == TerminalView::Ask::HiddenInCopy; }, 3000));
        QCOMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("report\u202Efdp.exe"));
        pointer.view.answer(TerminalView::Answer::Safe);
        QCOMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("report<U+202E>fdp.exe"));
        QCOMPARE(pointer.view.ask(), TerminalView::Ask::Nothing);
    }
};

QTEST_MAIN(MouseTest)
#include "tst_mouse.moc"
