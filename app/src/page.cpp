#include "page.h"

#include <QAbstractTextDocumentLayout>
#include <QTextBlock>
#include <QTextCursor>
#include <QTextDocument>
#include <QTextTable>
#include <QVariantMap>

#include <algorithm>
#include <utility>

#include "bridge/src/lib.rs.h"
#include "interface.h"
#include "words.h"

namespace {

// How far lists, quotes and code stand in, in pixels.
constexpr int ListStep = 28;
constexpr int QuoteStep = 18;
constexpr int CodeSide = 14;
constexpr int CodeAbove = 12;
/// Room for the copy button.
constexpr int CodeButton = 44;
constexpr int CellPadding = 8;
constexpr int LineHeight = 125;
/// A longer word in a table may break inside.
constexpr int LongWord = 16;

constexpr QChar Break(0x200b);

/// What a paragraph of the document is, kept in its format.
enum Property {
    Kind = QTextFormat::UserProperty + 1,
    Depth,
    Sign,
    Quoted,
    /// Its list or quote, or its table, begins on the right.
    FromRight,
};

using core::BlockKind;

/// Whether a sign is there only to keep this page in order. Those of the reply
/// itself were made visible or left out before.
bool isOurs(QChar letter)
{
    return (letter >= QChar(0x2066) && letter <= QChar(0x2069)) || letter == QChar(0x200e) || letter == Break;
}

QString cleaned(QString text)
{
    text.removeIf(isOurs);
    text.replace(QChar::LineSeparator, u'\n');
    return text;
}

/// Lets long paths break, so that a table fits its page.
QString breakable(const QString &text)
{
    QStringList words = text.split(u' ');
    for (QString &word : words) {
        if (word.size() <= LongWord)
            continue;
        QString pieces;
        int sinceBreak = 0;
        for (const QChar letter : std::as_const(word)) {
            pieces += letter;
            if (letter.isHighSurrogate())
                continue;
            if (++sinceBreak == LongWord || QStringLiteral("/._-\\:=").contains(letter)) {
                pieces += Break;
                sinceBreak = 0;
            }
        }
        word = pieces;
    }
    return words.join(u' ');
}

bool isArabic(const QString &text)
{
    return std::ranges::any_of(text, [](QChar letter) { return letter.script() == QChar::Script_Arabic; });
}

QTextBlockFormat sided(bool right)
{
    QTextBlockFormat format;
    format.setLayoutDirection(right ? Qt::RightToLeft : Qt::LeftToRight);
    format.setAlignment((right ? Qt::AlignRight : Qt::AlignLeft) | Qt::AlignAbsolute);
    format.setLineHeight(LineHeight, QTextBlockFormat::ProportionalHeight);
    return format;
}

/// Writes a page into a document.
class Writer
{
public:
    Writer(QTextDocument &document, const Page::Look &look, std::vector<Page::Link> &links, QStringList &codes)
        : m_look(look)
        , m_links(links)
        , m_codes(codes)
        , m_cursor(&document)
    {
        m_cursor.beginEditBlock();
    }
    ~Writer() { m_cursor.endEditBlock(); }
    Writer(const Writer &) = delete;
    Writer &operator=(const Writer &) = delete;

    void write(const core::BlockData &block)
    {
        const bool isCode = block.kind == BlockKind::Code;
        // Code begins on the left, but stands in the list it belongs to.
        const bool right = isCode && (block.depth > 0 || block.quoted > 0) ? m_right : block.right;
        m_right = right;
        const int inside = block.depth * ListStep + block.quoted * QuoteStep;

        QTextBlockFormat format = sided(block.right && !isCode);
        format.setProperty(Kind, static_cast<int>(block.kind));
        format.setProperty(Depth, block.depth);
        format.setProperty(Quoted, block.quoted);
        format.setProperty(FromRight, right);
        if (!block.sign.empty())
            format.setProperty(Sign, toQt(block.sign));
        format.setLeftMargin((right ? 0 : inside) + (isCode ? CodeSide : 0));
        format.setRightMargin((right ? inside : 0) + (isCode ? CodeButton : 0));
        format.setTopMargin(isCode ? CodeAbove + 8 : 0);
        format.setBottomMargin(isCode ? CodeAbove + 14 : block.depth > 0 ? 5 : 12);

        QTextCharFormat plain;
        if (block.kind == BlockKind::Heading) {
            constexpr double Sizes[] = {1.5, 1.3, 1.15};
            format.setTopMargin(m_first ? 0 : 14);
            format.setBottomMargin(8);
            plain.setFontWeight(QFont::DemiBold);
            if (block.level >= 1 && block.level <= 3)
                plain.setFontPointSize(m_look.size * Sizes[block.level - 1]);
        } else if (block.kind == BlockKind::Rule) {
            format.setLineHeight(12, QTextBlockFormat::FixedHeight);
        } else if (block.quoted > 0) {
            plain.setForeground(m_look.dim);
        }

        if (block.kind == BlockKind::Table) {
            table(block, format);
        } else {
            begin(format);
            if (isCode) {
                m_codes += cleaned(textOf(block.runs));
                m_cursor.insertText(textOf(block.runs).replace(u'\n', QChar::LineSeparator), mono(plain));
            } else {
                write(block.runs, plain, false);
            }
        }
        m_first = false;
    }

private:
    static QString textOf(const rust::Vec<core::RunData> &runs)
    {
        QString text;
        for (const core::RunData &run : runs)
            text += toQt(run.text);
        return text;
    }
    QTextCharFormat mono(QTextCharFormat format) const
    {
        format.setFontFamilies(QStringList(QStringLiteral("IBM Plex Mono")) + arabicFamilies(m_look.naskh));
        return format;
    }
    /// Goes on in a new paragraph.
    void begin(const QTextBlockFormat &format)
    {
        if (m_open)
            m_cursor.setBlockFormat(format);
        else
            // The look of code before it must not go on.
            m_cursor.insertBlock(format, QTextCharFormat());
        m_open = false;
    }
    void write(const rust::Vec<core::RunData> &runs, const QTextCharFormat &plain, bool breaks)
    {
        QString address;
        for (const core::RunData &run : runs) {
            QTextCharFormat format = run.code ? mono(plain) : plain;
            const QString text = toQt(run.text);
            if (run.strong)
                format.setFontWeight(QFont::Bold);
            // Arabic letters don't lean.
            if (run.slanted && isArabic(text))
                format.setFontWeight(std::max(format.fontWeight(), static_cast<int>(QFont::Medium)));
            else if (run.slanted)
                format.setFontItalic(true);
            format.setFontStrikeOut(run.struck);
            if (run.code)
                format.setBackground(m_look.code);
            const QString leads = toQt(run.link);
            if (!leads.isEmpty()) {
                if (leads != address)
                    m_links.push_back({leads, {}});
                m_links.back().text += text;
                format.setAnchor(true);
                format.setAnchorHref(QString::number(m_links.size() - 1));
                format.setForeground(m_look.link);
                format.setFontUnderline(true);
            }
            address = leads;
            QString shown = breaks ? breakable(text) : text;
            m_cursor.insertText(shown.replace(u'\n', QChar::LineSeparator), format);
        }
    }
    void table(const core::BlockData &block, QTextBlockFormat format)
    {
        const int columns = static_cast<int>(block.columns);
        const int rows = columns > 0 ? static_cast<int>(block.cells.size()) / columns : 0;
        if (rows == 0)
            return;
        // Qt gives an empty paragraph before a table no room.
        begin(QTextBlockFormat());
        QTextTableFormat shape;
        shape.setBorder(0);
        shape.setCellSpacing(0);
        shape.setCellPadding(CellPadding);
        shape.setWidth(QTextLength(QTextLength::PercentageLength, 100));
        shape.setLeftMargin(format.leftMargin());
        shape.setRightMargin(format.rightMargin());
        shape.setBottomMargin(14);
        shape.setProperty(FromRight, block.right);
        QTextTable *table = m_cursor.insertTable(rows, columns, shape);
        for (int index = 0; index < rows * columns; ++index) {
            const core::CellData &cell = block.cells[static_cast<std::size_t>(index)];
            const int column = index % columns;
            // Qt puts the first column on the left, whatever the direction.
            QTextCursor at = table->cellAt(index / columns, block.right ? columns - 1 - column : column).firstCursorPosition();
            QTextBlockFormat inside = sided(core::starts_right(toRust(textOf(cell.runs).toUtf8())));
            const bool atRight = block.right == (cell.place == core::CellPlace::Start);
            inside.setAlignment(cell.place == core::CellPlace::Middle ? Qt::Alignment(Qt::AlignHCenter)
                                                                       : (atRight ? Qt::AlignRight : Qt::AlignLeft) | Qt::AlignAbsolute);
            at.setBlockFormat(inside);
            std::swap(at, m_cursor);
            QTextCharFormat plain;
            if (index < columns)
                plain.setFontWeight(QFont::DemiBold);
            write(cell.runs, plain, true);
            std::swap(at, m_cursor);
        }
        m_cursor.movePosition(QTextCursor::End);
        // The paragraph after a table is there already. As the last one it
        // should be small.
        QTextBlockFormat last;
        last.setLineHeight(1, QTextBlockFormat::FixedHeight);
        m_cursor.setBlockFormat(last);
        m_open = true;
    }

    const Page::Look &m_look;
    std::vector<Page::Link> &m_links;
    QStringList &m_codes;
    QTextCursor m_cursor;
    /// The paragraph with the cursor is not used yet.
    bool m_open = true;
    bool m_first = true;
    bool m_right = false;
};

QVariantMap rectangle(double x, double y, double width, double height)
{
    return {{QStringLiteral("x"), x}, {QStringLiteral("y"), y}, {QStringLiteral("width"), width}, {QStringLiteral("height"), height}};
}

} // namespace

void Page::clear(QTextDocument &document)
{
    const double margin = document.documentMargin();
    document.setUndoRedoEnabled(false);
    document.clear();
    document.setDocumentMargin(margin);
    m_links.clear();
    m_codes.clear();
    m_cut = false;
}

void Page::fill(QTextDocument &document, const QString &markdown, const Look &look)
{
    clear(document);
    const core::PageData page = core::page(toRust(markdown.toUtf8()));
    m_cut = page.cut;
    Writer writer(document, look, m_links, m_codes);
    for (const core::BlockData &block : page.blocks)
        writer.write(block);
}

const Page::Link *Page::link(const QString &number) const
{
    bool isNumber = false;
    const std::size_t index = number.toUInt(&isNumber);
    return isNumber && index < m_links.size() ? &m_links[index] : nullptr;
}

QString Page::plain(const QTextDocument &document, int from, int to) const
{
    QString text;
    bool wasItem = false;
    // Of a paragraph, as far as it is chosen.
    const auto part = [&](const QTextBlock &block) {
        const int begin = std::max(from - block.position(), 0);
        const int end = std::min(to - block.position(), block.length() - 1);
        return end > begin ? cleaned(block.text().mid(begin, end - begin)) : QString();
    };
    const auto add = [&](const QString &more, bool isItem) {
        if (!text.isEmpty())
            text += isItem && wasItem ? QStringLiteral("\n") : QStringLiteral("\n\n");
        text += more;
        wasItem = isItem;
    };
    for (auto place = document.rootFrame()->begin(); !place.atEnd(); ++place) {
        if (const auto *table = qobject_cast<QTextTable *>(place.currentFrame())) {
            if (table->lastPosition() < from || table->firstPosition() >= to)
                continue;
            // What is chosen inside is a rectangle, like the one that is shown.
            const QTextTableCell first = table->cellAt(std::max(from, table->firstPosition()));
            const QTextTableCell last = table->cellAt(std::min(to, table->lastPosition()));
            const bool isInside = from >= table->firstPosition() && to <= table->lastPosition();
            if (isInside && first == last) {
                add(part(document.findBlock(from)), false);
                continue;
            }
            const auto [left, right] = isInside ? std::minmax({first.column(), last.column()}) : std::minmax({0, table->columns() - 1});
            const bool fromRight = table->format().boolProperty(FromRight);
            QStringList rows;
            for (int row = first.row(); row <= last.row(); ++row) {
                QStringList cells;
                for (int column = left; column <= right; ++column) {
                    const QTextTableCell cell = table->cellAt(row, fromRight ? right + left - column : column);
                    cells += cleaned(cell.firstCursorPosition().block().text()).replace(u'\n', u' ');
                }
                rows += cells.join(u'\t');
            }
            add(rows.join(u'\n'), false);
            continue;
        }
        const QTextBlock block = place.currentBlock();
        const QTextBlockFormat format = block.blockFormat();
        if (!format.hasProperty(Kind) || block.position() + block.length() <= from || block.position() >= to)
            continue;
        const int depth = format.intProperty(Depth);
        const QString chosen = part(block);
        if (chosen.isEmpty())
            continue;
        const QString sign = from <= block.position() ? format.stringProperty(Sign) : QString();
        add(sign.isEmpty() ? chosen : QString(2 * (depth - 1), u' ') + sign + u' ' + chosen, depth > 0);
    }
    return text;
}

Page::Marks Page::marks(const QTextDocument &document) const
{
    Marks marks;
    const QAbstractTextDocumentLayout *layout = document.documentLayout();
    const double width = document.textWidth();
    for (auto place = document.rootFrame()->begin(); !place.atEnd(); ++place) {
        if (const auto *table = qobject_cast<QTextTable *>(place.currentFrame())) {
            const QRectF area = layout->frameBoundingRect(place.currentFrame());
            for (int row = 0; row + 1 < table->rows(); ++row) {
                double bottom = 0;
                for (int column = 0; column < table->columns(); ++column) {
                    const QTextBlock last = table->cellAt(row, column).lastCursorPosition().block();
                    bottom = std::max(bottom, layout->blockBoundingRect(last).bottom());
                }
                QVariantMap line = rectangle(area.x(), bottom + CellPadding, area.width(), 1);
                line.insert(QStringLiteral("strong"), row == 0);
                marks.lines += line;
            }
            continue;
        }
        const QTextBlock block = place.currentBlock();
        const QTextBlockFormat format = block.blockFormat();
        if (!format.hasProperty(Kind))
            continue;
        const auto kind = static_cast<BlockKind>(format.intProperty(Kind));
        const bool right = format.boolProperty(FromRight);
        const QRectF area = layout->blockBoundingRect(block);
        const int depth = format.intProperty(Depth);
        const int quoted = format.intProperty(Quoted);
        const int inside = depth * ListStep + quoted * QuoteStep;
        const double left = right ? 0 : inside;
        const double wide = width - inside;
        if (kind == BlockKind::Code)
            marks.codes += rectangle(left, area.y() - CodeAbove, wide, area.height() + 2 * CodeAbove);
        else if (kind == BlockKind::Rule)
            marks.lines += rectangle(left, area.center().y(), wide, 1);
        if (const QString sign = format.stringProperty(Sign); !sign.isEmpty()) {
            const QTextLine line = block.layout()->lineAt(0);
            QVariantMap mark = rectangle(right ? width - inside : inside, area.y(), 0, line.isValid() ? line.height() : area.height());
            mark.insert(QStringLiteral("text"), sign);
            mark.insert(QStringLiteral("right"), right);
            marks.signs += mark;
        }
        for (int quote = 0; quote < quoted; ++quote) {
            const double from = depth * ListStep + quote * QuoteStep;
            const double top = area.y() - format.topMargin();
            marks.bars += rectangle(right ? width - from - 3 : from, top, 3, area.height() + format.topMargin() + format.bottomMargin());
        }
    }
    return marks;
}
