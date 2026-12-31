#include <QElapsedTimer>
#include <QFontMetricsF>
#include <QTemporaryFile>
#include <QTest>

#include <poll.h>

#include <algorithm>
#include <array>
#include <cstdint>
#include <map>

#include "borders.h"
#include "bridge/src/lib.rs.h"
#include "row_layout.h"
#include "rust/cxx.h"
#include "underlines.h"

namespace {

/// What a program printed, as the core hands it to the window.
rust::Vec<core::RowData> rowsOf(const QString &text, quint16 columns, quint16 rows)
{
    QTemporaryFile file;
    if (!file.open() || file.write(text.toUtf8()) < 0 || !file.flush())
        return {};
    rust::Vec<rust::String> program;
    program.push_back("/usr/bin/cat");
    program.push_back(rust::String(file.fileName().toStdString()));
    core::TroubleData why{};
    auto session = core::start_session(std::move(program), "/tmp", columns, rows, why);
    // A row crosses only once, so keep those of earlier screens.
    std::map<std::uint64_t, core::RowData> known;
    rust::Vec<core::RowData> last;
    pollfd wake{session->wake_fd(), POLLIN, 0};
    while (poll(&wake, 1, session->end().ended ? 50 : 5000) > 0) {
        session->hush();
        core::Frame frame = session->take_frame();
        if (!frame.fresh)
            continue;
        last.clear();
        for (core::RowData &row : frame.rows) {
            if (row.fresh)
                known[row.serial] = row;
            last.push_back(known[row.serial]);
        }
    }
    return last;
}

/// A prompt as Bash and PowerShell mark it. What follows was typed.
const QString Prompt = QStringLiteral("\x1b]133;A\x1b\\$ \x1b]133;B\x1b\\");

QString reversed(const char16_t *text)
{
    QString out = QString::fromUtf16(text);
    std::reverse(out.begin(), out.end());
    return out;
}

} // namespace

/// Where letters end up, measured without looking at pixels.
class RowLayoutTest : public QObject
{
    Q_OBJECT

private:
    const Style m_style = Style::make(17);

    RowLayout layoutOf(const char16_t *text, quint16 columns = 80)
    {
        const auto rows = rowsOf(QString::fromUtf16(text), columns, 4);
        return RowLayout(rows.empty() ? core::RowData{} : rows[0], m_style);
    }
    QString shown(const char16_t *text) { return layoutOf(text).shownOrder().trimmed(); }

private Q_SLOTS:
    void quotedArabicReadsFromTheRight()
    {
        // The fault of the first test window: `بلا` stood right of `Qt`.
        QCOMPARE(shown(u"echo 'المشروع على Qt بلا مشكلة'"),
                 QStringLiteral("echo '") + reversed(u"بلا مشكلة") + QStringLiteral(" Qt ")
                     + reversed(u"المشروع على") + QLatin1Char('\''));
    }

    void codeStaysWholeInAnArabicLine()
    {
        const QString order = shown(u"شغل ./src/a-b.ts ثم --force الآن");
        QCOMPARE(order,
                 reversed(u"الآن") + QStringLiteral(" --force ") + reversed(u"ثم")
                     + QStringLiteral(" ./src/a-b.ts ") + reversed(u"شغل"));
    }

    void bracketsFaceInward()
    {
        QCOMPARE(shown(u"وقعت (3 أخطاء) اليوم"),
                 reversed(u"اليوم") + QStringLiteral(" (") + reversed(u"أخطاء") + QStringLiteral(" 3) ")
                     + reversed(u"وقعت"));
    }

    void theWordsOfThePersonAreToldFromWhatClaudeDid()
    {
        // As Claude Code sends them: grey behind the whole line, however short
        // the words are. What it changed has a colour, and is left as it is.
        const auto rows = rowsOf(QStringLiteral("\x1b[48;2;50;50;50;38;2;168;168;168m❯ \x1b[38;2;255;255;255mfix it\x1b[K\x1b[m\r\n"
                                                "\x1b[100m❯ \x1b[97mfix\x1b[7mit\x1b[27m now\x1b[K\x1b[m\r\n"
                                                "\x1b[48;2;34;92;43m  42 + line\x1b[K\x1b[m\r\n"
                                                "\x1b[48;2;50;50;50m ctrl \x1b[m and more\r\n"
                                                "● Done."),
                                 40, 5);
        QCOMPARE(rows.size(), 5);
        Style told = m_style;
        told.tellsOwn = true;
        QVERIFY(RowLayout(rows[0], told).isOwn());
        QCOMPARE(RowLayout(rows[0], told).grounds().size(), 0);
        QVERIFY(RowLayout(rows[1], told).isOwn());
        QCOMPARE(RowLayout(rows[1], told).grounds().size(), 1);
        for (std::size_t row = 2; row < 5; ++row)
            QVERIFY2(!RowLayout(rows[row], told).isOwn(), qPrintable(QString::number(row)));
        QCOMPARE(RowLayout(rows[2], told).grounds().size(), 1);
        // In a narrower page the blanks at the end go on in a row of their own.
        const auto rest = rowsOf(QStringLiteral("\x1b[48;2;50;50;50m   \x1b[m"), 40, 1);
        QVERIFY(!RowLayout(rest[0], told).isOwn());
        QCOMPARE(RowLayout(rest[0], told).grounds().size(), 0);
        // Its words go on as well, and what is left of the last row is plain.
        const auto longer = rowsOf(QStringLiteral("\x1b[48;2;50;50;50m❯ fix it now   \x1b[m\r\nand press \x1b[48;2;50;50;50m ctrl \x1b[m"), 10, 5);
        QCOMPARE(longer.size(), 5);
        for (std::size_t row = 0; row < 2; ++row) {
            QVERIFY2(RowLayout(longer[row], told).isOwn(), qPrintable(QString::number(row)));
            QCOMPARE(RowLayout(longer[row], told).grounds().size(), 0);
        }
        // A key that stands at the beginning of a row is none.
        QVERIFY(!RowLayout(longer[3], told).isOwn());
        QCOMPARE(RowLayout(longer[3], told).grounds().size(), 1);
        // Any other program keeps what it chose.
        QCOMPARE(RowLayout(rest[0], m_style).grounds().size(), 1);
        QVERIFY(!RowLayout(rows[0], m_style).isOwn());
        QCOMPARE(RowLayout(rows[0], m_style).grounds().size(), 1);
    }

    void bordersStayOnTheGrid()
    {
        const RowLayout row = layoutOf(u"│ مُحمَّد │");
        QCOMPARE(row.xOf(0), 0.0);
        QCOMPARE(row.xOf(7), 7 * m_style.cell);
        // The name starts at the right, one blank from its border.
        QVERIFY(qAbs(row.rectsOf(2, 3).constFirst().right() - 6 * m_style.cell) < 0.01);
    }

    void lamAlefIsOneShapeOverTwoCells()
    {
        const RowLayout row = layoutOf(u"one two three لا");
        const QList<QRectF> pair = row.rectsOf(14, 16);
        QCOMPARE(pair.size(), 1);
        QVERIFY(row.xOf(15) < row.xOf(14));
        const double joined = QFontMetricsF(m_style.arabic).horizontalAdvance(QStringLiteral("لا"));
        const double drawn = row.letterOf(14).right() - row.letterOf(15).left();
        QVERIFY2(qAbs(drawn - joined) < 1, qPrintable(QStringLiteral("%1, not %2").arg(drawn).arg(joined)));
    }

    void theLinesOfAMessageStartBelowEachOther()
    {
        const auto rows = rowsOf(QStringLiteral("● مرحبا بالعالم\r\n  مرحبا بالعالم"), 80, 4);
        QCOMPARE(rows.size(), 4);
        const RowLayout first(rows[0], m_style);
        const RowLayout second(rows[1], m_style);
        QCOMPARE(first.xOf(2), second.xOf(2));
        QVERIFY(qAbs(first.letterOf(2).right() - 78 * m_style.cell) < 0.01);
        QVERIFY(first.xOf(0) >= 78 * m_style.cell);
    }

    void arabicInACommandHasTheBlanksOfItsFont()
    {
        const QString command = QStringLiteral("echo 'مرحبا يا npm هنا' | wc");
        const auto typed = rowsOf(Prompt + command, 80, 2);
        const RowLayout row(typed[0], m_style);
        const double blank = QFontMetricsF(m_style.arabic).horizontalAdvance(u' ');
        for (const int cell : {13, 16, 20})
            QVERIFY2(qAbs(row.letterOf(cell).width() - blank) < 0.1, qPrintable(QString::number(cell)));
        // What stands before it stays, and what stands behind it follows.
        QCOMPARE(row.xOf(7), 7 * m_style.cell);
        QVERIFY(qAbs(row.xOf(24) - row.letterOf(8).right()) < 0.01);
        QVERIFY(row.xOf(24) < 24 * m_style.cell - blank);
        for (int cell = 25; cell < 30; ++cell)
            QVERIFY(qAbs(row.xOf(cell) - row.xOf(24) - (cell - 24) * m_style.cell) < 0.01);
        // So does the cursor.
        QVERIFY(qAbs(row.cursorX(29) - row.letterOf(28).right()) < 0.01);
        for (int cell = 0; cell < 80; ++cell)
            QCOMPARE(row.cellAt(row.letterOf(cell).center().x()), cell);
        const QList<QRectF> all = row.rectsOf(0, 80);
        QCOMPARE(all.size(), 1);
        QVERIFY(qAbs(all[0].width() - 80 * m_style.cell) < 0.01);
        // So it is in what a program printed.
        const auto printed = rowsOf(QStringLiteral("$ ") + command, 80, 2);
        QVERIFY(qAbs(RowLayout(printed[0], m_style).xOf(24) - row.xOf(24)) < 0.01);
    }

    void columnsStayInTheirPlaces()
    {
        // Two blanks, a bar or a border may part columns.
        const RowLayout list = layoutOf(u"one مرحبا يا عالم  two مرحبا بكم  three");
        QVERIFY(list.letterOf(4).right() < 17 * m_style.cell - 5);
        QCOMPARE(list.xOf(19), 19 * m_style.cell);
        QCOMPARE(list.xOf(34), 34 * m_style.cell);
        const RowLayout table = layoutOf(u" id | name one two | مرحبا بكم | yes here");
        QCOMPARE(table.xOf(31), 31 * m_style.cell);
        QCOMPARE(table.xOf(33), 33 * m_style.cell);
        for (int cell = 0; cell < 80; ++cell)
            QCOMPARE(list.cellAt(list.letterOf(cell).center().x()), cell);
        QCOMPARE(list.rectsOf(0, 80).size(), 1);
        // A compiler points at a letter of the row above.
        const auto rows = rowsOf(QStringLiteral("let a = \"مرحبا يا عالم\" + 1;\r\n                         ^ no"), 80, 3);
        QCOMPARE(RowLayout(rows[0], m_style).xOf(25), 25 * m_style.cell);
    }

    void whatAShellPutsAtTheEdgeStaysThere()
    {
        const auto rows = rowsOf(Prompt + QStringLiteral("echo مرحبا يا عالم     12:30"), 34, 2);
        const RowLayout row(rows[0], m_style);
        QVERIFY(row.letterOf(20).left() < 19 * m_style.cell);
        QCOMPARE(row.xOf(25), 25 * m_style.cell);
        QCOMPARE(row.rectsOf(0, 34).size(), 1);
    }

    void aWordCutInACommandIsDrawnWholeBelow()
    {
        const QString command = QStringLiteral("echo 'السلام عليكم، هذه Qt على Windows.'");
        const auto rows = rowsOf(Prompt + command, 35, 3);
        const RowLayout first(rows[0], m_style);
        const RowLayout second(rows[1], m_style);
        QCOMPARE(first.lent(), 2);
        QCOMPARE(second.led(), 2);
        QCOMPARE(second.shownOrder().trimmed(), QStringLiteral("Windows.'"));
        QCOMPARE(second.xOf(0), 0.0);
        QCOMPARE(second.reading().text, QStringLiteral("Windows.'"));
        QVERIFY(first.reading().text.endsWith(QStringLiteral("على")));
        // No place in the first row means a letter that is not there.
        for (double x = 0; x < 35 * m_style.cell; x += 3)
            QVERIFY(first.cellAt(x) < 33);
        for (const QRectF &part : second.rectsOf(0, 37))
            QVERIFY(part.right() <= 35 * m_style.cell + 0.01);
        // Arabic letters keep their size, whatever blanks follow them.
        const auto arabic = rowsOf(Prompt + QStringLiteral("git commit -m \"إصلاح الفراغات في الأوامر\" --amend"), 42, 3);
        const RowLayout below(arabic[1], m_style);
        QCOMPARE(below.led(), 7);
        // Drawn alone, because what a font says of its own width can be a pixel off.
        const RowLayout alone = layoutOf(u"الأوامر");
        const double word = alone.letterOf(0).right() - alone.letterOf(6).left();
        const double drawn = below.letterOf(0).right() - below.letterOf(6).left();
        QVERIFY2(qAbs(drawn - word) < 1, qPrintable(QStringLiteral("%1, not %2").arg(drawn).arg(word)));
    }

    void aRowThatGetsAWordStaysInsideItsEdge_data()
    {
        QTest::addColumn<int>("columns");
        for (int columns = 18; columns < 40; ++columns)
            QTest::addRow("%d", columns) << columns;
    }
    void aRowThatGetsAWordStaysInsideItsEdge()
    {
        QFETCH(int, columns);
        const QString command = QStringLiteral("echo 'السلام عليكم ورحمة الله وبركاته، هذه تجربة طويلة على Windows بلا مشكلة، والسلام ختام' | wc -l");
        for (const bool naskh : {false, true}) {
            const Style style = Style::make(17, Colours::of(Tint::Smoke, true), naskh);
            const auto rows = rowsOf(Prompt + command, static_cast<quint16>(columns), 9);
            int moved = 0;
            for (const core::RowData &data : rows) {
                const RowLayout row(data, style);
                moved += row.led();
                const int end = columns + row.led() - row.lent();
                for (int cell = 0; cell < end; ++cell) {
                    if (!row.reading().text.isEmpty() && cell <= row.reading().cellOf.back())
                        QVERIFY2(row.letterOf(cell).right() <= columns * style.cell + 0.02, qPrintable(QString::number(cell)));
                }
            }
            QVERIFY(moved > 0);
        }
    }

    void aWordCutAtTheEdgeIsDrawnWhole()
    {
        const auto rows = rowsOf(QStringLiteral("مرحبا يا عالم مرحبا يا موضعهما. هنا\r\n\r\n"), 25, 5);
        const RowLayout first(rows[0], m_style);
        const RowLayout second(rows[1], m_style);
        QCOMPARE(first.taken(), 6);
        QCOMPARE(second.given(), 6);
        QCOMPARE(first.shownOrder().trimmed(), reversed(u"مرحبا يا عالم مرحبا يا موضعهما."));
        QCOMPARE(second.shownOrder().trimmed(), reversed(u"هنا"));
        // The second half goes on where the first one ends, inside the row.
        QVERIFY(qAbs(first.letterOf(24).left() - first.letterOf(25).right()) < 0.5);
        QVERIFY(first.xOf(30) >= 0);
        QVERIFY(qAbs(second.letterOf(7).right() - 25 * m_style.cell) < 0.01);
        // Every letter is found where it is drawn, and nowhere else.
        for (int cell = 0; cell < 31; ++cell)
            QCOMPARE(first.cellAt(first.letterOf(cell).center().x()), cell);
        for (double x = 0; x < 25 * m_style.cell; x += 3)
            QVERIFY(second.cellAt(x) >= 6);
        const QList<QRectF> all = first.rectsOf(0, 31);
        QCOMPARE(all.size(), 1);
        QVERIFY(all[0].left() < 0.01 && all[0].right() > 25 * m_style.cell - 0.01);
        // It is read aloud as one word.
        QCOMPARE(first.reading().text, QStringLiteral("مرحبا يا عالم مرحبا يا موضعهما."));
        QCOMPARE(second.reading().text.trimmed(), QStringLiteral("هنا"));
    }

    void aFinishedWordKeepsItsColours()
    {
        const auto rows = rowsOf(QStringLiteral("مرحبا يا عالم مرحبا يا مو\x1b[31;41mضعهما.\x1b[m هنا\r\n\r\n"), 25, 5);
        const RowLayout first(rows[0], m_style);
        const RowLayout second(rows[1], m_style);
        QCOMPARE(first.grounds().size(), 1);
        QVERIFY(qAbs(first.grounds()[0].area.right() - first.letterOf(25).right()) < 0.01);
        QCOMPARE(first.overlays().size(), 1);
        QCOMPARE(second.grounds().size(), 0);
    }

    void aLineThatGoesOnStartsBelowItsText()
    {
        const auto rows = rowsOf(QStringLiteral("● مرحبا يا عالم مرحبا يا عالم مرحبا يا عالم\r\n\r\n"), 25, 5);
        const RowLayout first(rows[0], m_style);
        const RowLayout second(rows[1], m_style);
        QCOMPARE(second.given(), 0);
        QVERIFY(qAbs(first.letterOf(2).right() - 23 * m_style.cell) < 0.01);
        QCOMPARE(second.letterOf(0).right(), first.letterOf(2).right());
        QVERIFY(second.rectsOf(0, 25).constFirst().right() > 25 * m_style.cell - 0.01);
    }

    void aSignStandsInTheMiddleOfItsLetters()
    {
        // Another font draws it, and too large, so it shrinks.
        const RowLayout row = layoutOf(u"● hello");
        const RowLayout::Piece &sign = row.pieces()[0];
        const QRectF drawn = sign.text->glyphRuns().constFirst().boundingRect();
        const double middle = sign.y + drawn.center().y();
        const double letters = m_style.ascent - QFontMetricsF(m_style.latin).capHeight() / 2;
        QVERIFY2(qAbs(middle - letters) < 0.04 * m_style.line, qPrintable(QStringLiteral("%1, not %2").arg(middle).arg(letters)));
    }

    void wideLettersStayInsideTheirBox()
    {
        const RowLayout row = layoutOf(u"│سسسسسسسسس ششششششششش صصصصصصصص│");
        QVERIFY(row.xOf(28) >= m_style.cell - 0.01);
        QVERIFY(row.letterOf(1).right() <= 29 * m_style.cell + 0.01);
    }

    void blanksInAnArabicSentenceAreThoseOfItsFont()
    {
        const RowLayout row = layoutOf(u"مرحبا يا npm test هنا");
        const double blank = QFontMetricsF(m_style.arabic).horizontalAdvance(u' ');
        QVERIFY(blank < 0.5 * m_style.cell);
        for (const int cell : {5, 8, 17})
            QVERIFY2(qAbs(row.letterOf(cell).width() - blank) < 0.1, qPrintable(QString::number(cell)));
        // Between two words of a command it is a cell, as everywhere.
        QVERIFY(qAbs(row.letterOf(12).width() - m_style.cell) < 0.1);
    }

    void aFullStopStandsAtItsWord()
    {
        const QFontMetricsF arabic(m_style.arabic);
        const RowLayout row = layoutOf(u"قال: (نعم)، ثم مضى. npm run.");
        for (const auto &[cell, sign] : {std::pair(3, u':'), std::pair(5, u'('), std::pair(9, u')'), std::pair(18, u'.')}) {
            const double own = arabic.horizontalAdvance(QChar(sign));
            QVERIFY(own < 0.9 * m_style.cell);
            QVERIFY2(qAbs(row.letterOf(cell).width() - own) < 0.1,
                     qPrintable(QStringLiteral("%1: %2, not %3").arg(cell).arg(row.letterOf(cell).width()).arg(own)));
        }
        // It ends the sentence, whatever its last word is.
        QVERIFY(qAbs(row.letterOf(27).width() - arabic.horizontalAdvance(u'.')) < 0.1);
        // A pair stays a pair, and an option keeps its dashes.
        const RowLayout pair = layoutOf(u"خطأ (رمز 7) أو (npm هنا) مع --help");
        QVERIFY(qAbs(pair.letterOf(4).width() - pair.letterOf(10).width()) < 0.1);
        QVERIFY(qAbs(pair.letterOf(15).width() - pair.letterOf(23).width()) < 0.1);
        QVERIFY(qAbs(pair.letterOf(28).width() - m_style.cell) < 0.1);
    }

    void aSentenceThatEndsWithAFileNameEndsRightThere()
    {
        const double stop = QFontMetricsF(m_style.arabic).horizontalAdvance(u'.');
        const RowLayout row = layoutOf(u"الملف search.ts. ثم (a.md): نعم");
        for (const int cell : {15, 26})
            QVERIFY2(row.letterOf(cell).width() < 0.9 * m_style.cell, qPrintable(QString::number(cell)));
        QVERIFY(qAbs(row.letterOf(15).width() - stop) < 0.1);
        // It stands left of the name, and touches it.
        QVERIFY(qAbs(row.letterOf(15).right() - row.letterOf(6).left()) < 0.1);
        // The one inside the name is a letter of it.
        QVERIFY(qAbs(row.letterOf(12).width() - m_style.cell) < 0.1);
        // Between two English sentences it is theirs.
        const RowLayout two = layoutOf(u"كتب لي It works. Now stop هنا في الملف");
        QVERIFY(qAbs(two.letterOf(15).width() - m_style.cell) < 0.1);
        // In a line that runs from the left, every letter has its cell.
        const RowLayout left = layoutOf(u"cat a.md. b.md");
        QVERIFY(qAbs(left.letterOf(8).width() - m_style.cell) < 0.1);
    }

    void aFullStopKeepsItsColour()
    {
        const RowLayout row = layoutOf(u"كلمة\u001b[31m.\u001b[0m نعم");
        QCOMPARE(row.pieces().size(), 1U);
        const auto colourAt = [&](int at) {
            for (const QTextLayout::FormatRange &range : row.pieces()[0].text->formats()) {
                if (at >= range.start && at < range.start + range.length)
                    return range.format.foreground().color();
            }
            return QColor();
        };
        QVERIFY(colourAt(4) != colourAt(3));
        QCOMPARE(colourAt(6), colourAt(3));
    }

    void aBulletIsAsLargeAsInALatinLine()
    {
        const auto sizeOf = [](const RowLayout &row) { return row.pieces()[0].text->formats().constFirst().format.font().pointSizeF(); };
        for (const QString &sign : {QStringLiteral("●"), QStringLiteral("❯"), QStringLiteral("-"), QStringLiteral("12.")}) {
            const auto rows = rowsOf(sign + QStringLiteral(" hello\r\n") + sign + QStringLiteral(" مرحبا بالعالم"), 80, 4);
            const RowLayout latin(rows[0], m_style);
            const RowLayout arabic(rows[1], m_style);
            QVERIFY2(arabic.startsRight(), qPrintable(sign));
            QCOMPARE(sizeOf(arabic), sizeOf(latin));
            // It stands in the cells at the edge.
            QVERIFY2(arabic.xOf(0) >= (80 - static_cast<int>(sign.size())) * m_style.cell - 0.1, qPrintable(sign));
        }
    }

    void aQuotedPhraseStandsRightInItsQuotes()
    {
        const RowLayout row = layoutOf(u"echo 'المشروع مبني على Qt بلا مشكلة'");
        QVERIFY(qAbs(row.letterOf(34).left() - 6 * m_style.cell) < 1);
        QVERIFY(qAbs(row.xOf(35) - row.letterOf(6).right()) < 1);
    }

    void aColourInsideAWordDoesNotMoveIt()
    {
        const RowLayout plain = layoutOf(u"كلمة مرحبا بكم");
        const RowLayout coloured = layoutOf(u"كلمة مر\u001b[31mحبا\u001b[0m بكم");
        for (int cell = 0; cell < 14; ++cell)
            QCOMPARE(coloured.xOf(cell), plain.xOf(cell));
        QCOMPARE(plain.overlays().size(), 0);
        QCOMPARE(coloured.overlays().size(), 1);
    }

    void theCursorStandsWhereTheNextLetterGoes()
    {
        const RowLayout flow = layoutOf(u"مرحبا سلام");
        QCOMPARE(flow.cursorX(0), 80 * m_style.cell);
        QCOMPARE(flow.cursorX(10), flow.letterOf(9).left());
        // A blank was typed.
        QVERIFY(flow.cursorX(11) < flow.cursorX(10));
        QVERIFY(flow.cursorX(11) > flow.cursorX(10) - 1.01 * m_style.cell);
        // Digits run to the right, also in an Arabic line.
        const RowLayout digits = layoutOf(u"سلام 12");
        QCOMPARE(digits.cursorX(7), digits.letterOf(6).right());
        QVERIFY(digits.cursorX(7) > digits.xOf(5));

        const RowLayout empty = layoutOf(u"");
        QCOMPARE(empty.cursorX(0), 0.0);
        const RowLayout english = layoutOf(u"ls -l");
        QCOMPARE(english.cursorX(5), 5 * m_style.cell);
        QCOMPARE(english.cursorX(80), 80 * m_style.cell);
    }

    void everyPlaceOfTheCursorIsItsOwn()
    {
        for (const char16_t *text : {u"اكتب Qt الآن", u"سلام 12 سلام", u"echo سلام now"}) {
            const RowLayout row = layoutOf(text);
            QList<double> places;
            for (int cell = 0; cell <= QStringView(text).size(); ++cell) {
                QVERIFY2(!places.contains(row.cursorX(cell)), qPrintable(QString::number(cell)));
                places.append(row.cursorX(cell));
            }
        }
        const RowLayout row = layoutOf(u"اكتب Qt الآن");
        QCOMPARE(row.cursorX(5), row.letterOf(5).left());
        QCOMPARE(row.cursorX(7), row.letterOf(6).right());
    }

    void theCursorStaysLeftOfArabicInACommand()
    {
        const RowLayout row = layoutOf(u"echo hello سلام");
        const double end = row.letterOf(14).left();
        QCOMPARE(row.cursorX(11), row.letterOf(11).right());
        QCOMPARE(row.cursorX(15), end);
        QCOMPARE(row.cursorX(16), end);
        // Further away, as many blanks behind the word as there are.
        QVERIFY(qAbs(row.cursorX(18) - row.letterOf(11).right() - 3 * m_style.cell) < 0.01);
        // More of the command follows, so the blank belongs to that.
        const RowLayout more = layoutOf(u"echo سلام | wc");
        QCOMPARE(more.cursorX(10), 10 * m_style.cell);
    }

    void everyCellIsFoundAgain_data()
    {
        QTest::addColumn<QString>("text");
        QTest::newRow("english") << QStringLiteral("cargo build --release  # ok");
        QTest::newRow("arabic") << QStringLiteral("● أنشأت المشروع في ./src/a-b.ts وشغّلت 12 اختبارا (كلها ناجحة).");
        QTest::newRow("island") << QStringLiteral("echo 'المشروع مبني على Qt بلا مشكلة' | wc -l");
        QTest::newRow("table") << QStringLiteral("│ 42 │ رسالة خطأ │ لا │ 7% │");
        QTest::newRow("wide") << QStringLiteral("a 界面 📦 مرحبا");
        QTest::newRow("empty") << QString();
    }
    void everyCellIsFoundAgain()
    {
        QFETCH(QString, text);
        const auto rows = rowsOf(text, 80, 2);
        QCOMPARE(rows.size(), 2);
        const RowLayout row(rows[0], m_style);
        for (int cell = 0; cell < 80; ++cell) {
            // The second half of a wide letter answers with the letter.
            const QRectF letter = row.letterOf(cell);
            const int found = row.cellAt(row.xOf(cell) + 1);
            const bool half = cell > 0 && letter == row.letterOf(cell - 1);
            QVERIFY2(found == cell || (half && found == cell - 1),
                     qPrintable(QStringLiteral("cell %1 was found as %2").arg(cell).arg(found)));
        }
    }

    void aSelectionCoversEverythingItHolds()
    {
        const RowLayout row = layoutOf(u"مرحبا يا عالم");
        const QList<QRectF> all = row.rectsOf(0, 80);
        QCOMPARE(all.size(), 1);
        QCOMPARE(all[0].left(), 0.0);
        QVERIFY(qAbs(all[0].right() - 80 * m_style.cell) < 0.01);
    }

    void tenThousandArabicLettersAreLaidOutInTime()
    {
        const auto rows = rowsOf(QString(10'000, QChar(0x0628)), 100, 101);
        QVERIFY(rows.size() == 101);
        double best = 1e9;
        for (int round = 0; round < 5; ++round) {
            QElapsedTimer timer;
            timer.start();
            for (const core::RowData &row : rows)
                RowLayout layout(row, m_style);
            best = std::min(best, static_cast<double>(timer.nsecsElapsed()) / 1e6);
        }
        qInfo("100 rows in %.2f ms", best);
        QVERIFY(best < 8);
    }

    void everyBorderIsDrawn()
    {
        const QRectF cell(20, 40, 13, 33);
        for (char32_t border = 0x2500; border <= 0x259F; ++border) {
            const BorderShape shape = borderShape(border, cell, 1);
            const QByteArray name = QByteArray::number(border, 16);
            QVERIFY2(!shape.rects.isEmpty() || !shape.lines.isEmpty(), name);
            for (const BorderRect &rect : shape.rects)
                QVERIFY2(cell.contains(rect.area), name);
        }
        // Lines reach the edges of their cell, so they meet.
        const QRectF across = borderShape(U'─', cell, 1).rects.constFirst().area;
        QCOMPARE(across.left(), cell.left());
        QCOMPARE(across.right(), cell.right());
        const QRectF down = borderShape(U'│', cell, 1).rects.constFirst().area;
        QCOMPARE(down.top(), cell.top());
        QCOMPARE(down.bottom(), cell.bottom());
        QCOMPARE(borderShape(U'█', cell, 1).rects.constFirst().area, cell);
        // A round corner joins the lines beside and below it.
        const QPolygonF curve = borderShape(U'╭', cell, 1).lines.constFirst();
        QCOMPARE(curve.constFirst(), QPointF(across.right(), across.center().y()));
        QCOMPARE(curve.constLast(), QPointF(down.center().x(), down.bottom()));
    }

    void signsBetweenThePartsOfAPromptAreDrawn()
    {
        // No font is asked: some have other letters there.
        const RowLayout row = layoutOf(u"\x1b[31m\uE0B0\uE0B2");
        QCOMPARE(row.borders().size(), 2);
        QVERIFY(row.pieces().empty());
        const QRectF cell(20, 40, 13, 33);
        for (char32_t sign = 0xE0B0; sign <= 0xE0BF; ++sign) {
            const BorderShape shape = borderShape(sign, cell, 1);
            const QByteArray name = QByteArray::number(sign, 16);
            const bool filled = sign % 2 == 0;
            QVERIFY2(shape.rects.isEmpty() && shape.fills.size() == filled && shape.lines.size() == !filled, name);
            // From the top of the row to its end, so that it meets the grounds.
            const QRectF bounds = (filled ? shape.fills : shape.lines).constFirst().boundingRect();
            QVERIFY2(qAbs(bounds.top() - cell.top()) < 0.01 && qAbs(bounds.bottom() - cell.bottom()) < 0.01, name);
            QVERIFY2(qAbs(bounds.left() - cell.left()) < 0.01 && qAbs(bounds.right() - cell.right()) < 0.01, name);
        }
        const auto fill = [&](char32_t sign) { return borderShape(sign, cell, 1).fills.constFirst(); };
        const QPointF atLeft(cell.left() + 1, cell.center().y());
        const QPointF atRight(cell.right() - 1, cell.center().y());
        const QPointF above(cell.right() - 1, cell.top() + 1);
        // An arrow to the right is whole at the left and ends in a point.
        QVERIFY(fill(0xE0B0).containsPoint(QPointF(cell.left() + 0.5, cell.bottom() - 3), Qt::OddEvenFill));
        QVERIFY(fill(0xE0B0).containsPoint(atRight, Qt::OddEvenFill) && !fill(0xE0B0).containsPoint(above, Qt::OddEvenFill));
        QVERIFY(fill(0xE0B2).containsPoint(atLeft, Qt::OddEvenFill) && fill(0xE0B2).containsPoint(atRight, Qt::OddEvenFill));
        QVERIFY(!fill(0xE0B2).containsPoint(QPointF(cell.left() + 1, cell.top() + 1), Qt::OddEvenFill));
        // The four corners of the slants.
        QVERIFY(fill(0xE0B8).containsPoint(QPointF(cell.left() + 1, cell.bottom() - 4), Qt::OddEvenFill));
        QVERIFY(fill(0xE0BA).containsPoint(QPointF(cell.right() - 1, cell.bottom() - 4), Qt::OddEvenFill));
        QVERIFY(fill(0xE0BC).containsPoint(QPointF(cell.left() + 1, cell.top() + 4), Qt::OddEvenFill));
        QVERIFY(fill(0xE0BE).containsPoint(QPointF(cell.right() - 1, cell.top() + 4), Qt::OddEvenFill));
    }

    void anUnderlineKeepsItsKindAndItsColour()
    {
        using enum core::Underline;
        const RowLayout row = layoutOf(u"\x1b[4mab\x1b[4:2mc\x1b[4:3;58:2::255:0:0mde\x1b[4:4mf\x1b[4:5;59mg\x1b[24mh");
        const QList<RowLayout::Band> lines = row.underlines();
        QCOMPARE(lines.size(), 5);
        const std::array kinds{Single, Double, Curly, Dotted, Dashed};
        const std::array cells{2, 1, 2, 1, 1};
        double left = 0;
        for (int index = 0; index < 5; ++index) {
            const RowLayout::Band &line = lines[index];
            QCOMPARE(line.line, kinds[static_cast<std::size_t>(index)]);
            QCOMPARE(line.colour, index == 2 || index == 3 ? QColor(Qt::red) : m_style.colours.text);
            QVERIFY(qAbs(line.area.left() - left) < 0.01);
            left += cells[static_cast<std::size_t>(index)] * m_style.cell;
            QVERIFY(qAbs(line.area.right() - left) < 0.01);
        }
    }

    void everyKindOfUnderlineHasItsOwnShape()
    {
        using enum core::Underline;
        constexpr double Cell = 13.6;
        constexpr int Light = 2;
        const auto shape = [&](core::Underline kind, double from, double to) {
            return underlineShape(kind, {from, 50, to - from, 16}, Light, Cell);
        };
        const auto covered = [](const BorderShape &line) {
            double sum = 0;
            for (const BorderRect &rect : line.rects)
                sum += rect.area.width();
            return sum;
        };
        QCOMPARE(shape(Single, 0, 5 * Cell).rects.size(), 1);
        QCOMPARE(shape(Single, 0, 5 * Cell).rects[0].area, QRectF(0, 50, 5 * Cell, Light));
        const BorderShape two = shape(Double, 0, 5 * Cell);
        QCOMPARE(two.rects.size(), 2);
        QVERIFY(two.rects[1].area.top() - two.rects[0].area.bottom() >= Light);
        QCOMPARE(shape(Dashed, 0, 5 * Cell).rects.size(), 5);
        QVERIFY(shape(Dotted, 0, 5 * Cell).rects.size() > 10);
        // A wave goes up and down once in every cell.
        const QPolygonF wave = shape(Curly, 0, 5 * Cell).lines.constFirst();
        int turns = 0;
        for (qsizetype index = 1; index + 1 < wave.size(); ++index)
            turns += (wave[index].y() > wave[index - 1].y()) != (wave[index + 1].y() > wave[index].y());
        QCOMPARE(turns, 10);
        QVERIFY(wave.boundingRect().height() > 2 * Light);
        // Cut anywhere, the two pieces are the same line.
        for (const double cut : {7.0, 13.6, 20.3}) {
            for (const core::Underline kind : {Single, Double, Dotted, Dashed}) {
                const double whole = covered(shape(kind, 0, 5 * Cell));
                QVERIFY(qAbs(covered(shape(kind, 0, cut)) + covered(shape(kind, cut, 5 * Cell)) - whole) < 0.01);
            }
            const QPointF end = shape(Curly, 0, cut).lines.constFirst().constLast();
            const QPointF start = shape(Curly, cut, 5 * Cell).lines.constFirst().constFirst();
            QVERIFY((end - start).manhattanLength() < 0.01);
        }
        // Where the letters are small, none of them reaches into the next row.
        for (const core::Underline kind : {Double, Curly, Dotted, Dashed}) {
            const BorderShape small = underlineShape(kind, {0, 14, 40, 2}, 1, 6);
            for (const BorderRect &rect : small.rects)
                QVERIFY(rect.area.bottom() <= 16);
            for (const QPolygonF &line : small.lines)
                QVERIFY(line.boundingRect().bottom() + 0.5 <= 16);
        }
    }
};

QTEST_MAIN(RowLayoutTest)
#include "tst_row_layout.moc"
