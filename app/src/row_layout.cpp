#include "row_layout.h"

#include <QFontInfo>
#include <QFontMetricsF>
#include <QGlyphRun>
#include <QRawFont>

#include <algorithm>
#include <cmath>
#include <limits>
#include <numeric>

#include "borders.h"
#include "contrast.h"
#include "interface.h"

namespace {

// How much a blank differs from the width of a cell, in cells.
constexpr double NarrowestGap = -0.4;
constexpr double WidestGap = 1;

/// The contrast of words that are read, and not only seen.
constexpr double Clear = 7;

/// Whether the Arabic font draws this. Marks and Arabic punctuation too.
bool isArabic(QChar letter)
{
    const char16_t c = letter.unicode();
    return (c >= 0x0600 && c <= 0x06FF) || (c >= 0x0750 && c <= 0x077F) || (c >= 0x0870 && c <= 0x08FF)
        || (c >= 0xFB50 && c <= 0xFDFF) || (c >= 0xFE70 && c <= 0xFEFC) || c == 0x200C || c == 0x200D;
}

/// Signs that stand at a word and belong to it.
bool isPunctuation(QChar letter)
{
    return QStringView(u".,:;!?()[]{}\"'«»“”‘’…–—").contains(letter);
}

/// Signs of the kind prompts put between two coloured parts.
bool joinsGrounds(QChar letter)
{
    const char16_t c = letter.unicode();
    return c >= 0xE0B0 && c <= 0xE0D7;
}

/// Direction marks the core adds for the drawing.
bool isMark(QChar letter)
{
    const char16_t c = letter.unicode();
    return c == 0x200E || (c >= 0x2066 && c <= 0x2069);
}

/// Whether the next word is Latin, so that a sign before it stands between two
/// Latin words.
bool goesOnInLatin(QStringView rest)
{
    for (const QChar letter : rest) {
        // A part that keeps its own direction says nothing about what is around it.
        if (isMark(letter) || isArabic(letter))
            return false;
        if (letter.isLetterOrNumber())
            return true;
    }
    return false;
}

/// For every letter whether the Arabic font draws it: Arabic, and the signs at
/// an Arabic word, which would stand away from it in the width of a cell. So
/// would those that end an Arabic sentence behind a Latin word.
std::vector<bool> arabicParts(const QString &text, bool rightToLeft)
{
    constexpr QStringView Enders = u".,:;!?…";
    constexpr QStringView Openers = u"([{«“‘";
    constexpr QStringView Closers = u")]}»”’";
    std::vector<bool> parts(static_cast<std::size_t>(text.size()));
    const auto partAt = [&parts](qsizetype at) { return parts.begin() + at; };
    std::vector<qsizetype> open;
    // What the word had so far. Signs before it wait for its first letter.
    enum class Word { Empty, Latin, Arabic };
    Word word = Word::Empty;
    qsizetype begins = 0;
    // Parts that keep their own direction, as file names do.
    int inside = 0;
    bool wasInside = false;
    for (qsizetype at = 0; at < text.size(); ++at) {
        const QChar letter = text[at];
        const bool arabic = isArabic(letter);
        if (letter == u' ') {
            word = Word::Empty;
            begins = at + 1;
        } else if (isPunctuation(letter)) {
            *partAt(at) = word == Word::Arabic
                || (rightToLeft && word == Word::Latin && inside == 0 && Enders.contains(letter)
                    && (wasInside || !goesOnInLatin(QStringView(text).sliced(at + 1))));
            if (Openers.contains(letter)) {
                open.push_back(at);
            } else if (const qsizetype pair = Closers.indexOf(letter); pair >= 0) {
                // Both signs of a pair look the same, whatever is between them.
                const auto opener = std::find_if(open.rbegin(), open.rend(), [&](qsizetype before) { return text[before] == Openers[pair]; });
                if (opener != open.rend()) {
                    *partAt(at) = *partAt(*opener);
                    open.erase(std::prev(opener.base()), open.end());
                }
            }
        } else if (letter == u'-' || letter == u'/') {
            // Only between two Arabic words. Elsewhere they begin a name or an option.
            *partAt(at) = word == Word::Arabic && at + 1 < text.size() && isArabic(text[at + 1]);
        } else if (isMark(letter)) {
            if (letter.unicode() == 0x2069)
                inside = std::max(0, inside - 1);
            else if (letter.unicode() != 0x200E)
                ++inside;
            wasInside = letter.unicode() == 0x2069 || (wasInside && inside == 0);
        } else {
            wasInside = false;
            if (arabic && word == Word::Empty) {
                for (qsizetype before = begins; before < at; ++before)
                    *partAt(before) = isPunctuation(text[before]);
            }
            *partAt(at) = arabic;
            word = arabic ? Word::Arabic : Word::Latin;
        }
    }
    return parts;
}

/// Whether the monospaced font surely has this letter in the width of a cell.
bool isPlain(QStringView letter)
{
    if (letter.size() != 1)
        return false;
    const char16_t c = letter[0].unicode();
    return c >= 0x20 && c < 0x0250 && c != 0x7F && c != 0xAD;
}

QTextOption options(bool rightToLeft)
{
    QTextOption option(Qt::AlignLeft | Qt::AlignAbsolute);
    option.setTextDirection(rightToLeft ? Qt::RightToLeft : Qt::LeftToRight);
    option.setWrapMode(QTextOption::NoWrap);
    option.setUseDesignMetrics(true);
    return option;
}

void setLine(QTextLayout &layout)
{
    layout.beginLayout();
    QTextLine line = layout.createLine();
    // Wider than any line, so that nothing is pushed or cut.
    line.setLineWidth(1e6);
    layout.endLayout();
}

double widthOf(const QTextLayout &layout)
{
    return layout.lineAt(0).naturalTextWidth();
}

bool isBlank(const core::RowData &row)
{
    return std::ranges::all_of(row.stretches, [](const core::StretchData &stretch) {
        return std::ranges::all_of(stretch.text, [](char letter) { return letter == ' '; });
    });
}

/// The ground of a line that says what the person said to Claude, as Claude Code
/// sent it, or 0. It is a grey, or one of the numbered colours that are used as
/// one, and goes from the first cell to the last. What Claude changed is green or red.
/// In a narrower page such a line goes on in the next row, and may end in it.
quint32 ownGround(const core::RowData &row, const Colours &colours)
{
    if (row.look_of.empty() || row.looks.empty())
        return 0;
    const auto groundOf = [&row](std::size_t cell) {
        const core::LookData &look = row.looks[std::min<std::size_t>(row.look_of[cell], row.looks.size() - 1)];
        return look.inverse ? 0U : look.ground;
    };
    const quint32 ground = groundOf(0);
    if (!ground || (groundOf(row.look_of.size() - 1) != ground && !isBlank(row) && !row.ground_goes_on))
        return 0;
    const QColor seen = QColor::fromRgb(ground);
    const auto [least, most] = std::minmax({seen.red(), seen.green(), seen.blue()});
    constexpr int Grey = 12;
    const bool numbered = std::ranges::any_of(std::array{0, 7, 8, 15}, [&](int number) {
        return colours.sixteen[static_cast<std::size_t>(number)].rgb() == seen.rgb();
    });
    return most - least <= Grey || numbered ? ground : 0;
}

/// Letters that are drawn as one shape, and where.
struct Cluster
{
    int from = 0;
    int to = 0;
    double left = 0;
    double right = 0;
    bool rightToLeft = false;
};

/// The shapes of a line, in the order of its text. They leave no gaps.
std::vector<Cluster> clustersOf(const QTextLayout &layout)
{
    std::vector<Cluster> clusters;
    const QList<QGlyphRun> runs = layout.glyphRuns(-1, -1, QTextLayout::RetrieveGlyphIndexes
                                                               | QTextLayout::RetrieveGlyphPositions
                                                               | QTextLayout::RetrieveStringIndexes);
    for (const QGlyphRun &run : runs) {
        const QList<QPointF> positions = run.positions();
        const QList<qsizetype> indexes = run.stringIndexes();
        const QList<QPointF> advances = run.rawFont().advancesForGlyphIndexes(run.glyphIndexes());
        for (qsizetype glyph = 0; glyph < std::min(positions.size(), indexes.size()); ++glyph) {
            // Vowel marks stand on their letter and take no room.
            if (glyph < advances.size() && advances[glyph].x() <= 0)
                continue;
            const auto from = static_cast<int>(indexes[glyph]);
            clusters.push_back({from, from, positions[glyph].x(), 0, run.isRightToLeft()});
        }
    }
    // A mark shares its place with the letter after it, and must come first to
    // be the one without a width.
    const QString text = layout.text();
    std::ranges::stable_sort(clusters, [&text](const Cluster &a, const Cluster &b) {
        return a.left != b.left ? a.left < b.left : isMark(text[a.from]) && !isMark(text[b.from]);
    });
    const double end = layout.lineAt(0).naturalTextRect().right();
    for (std::size_t index = 0; index < clusters.size(); ++index)
        clusters[index].right = index + 1 < clusters.size() ? clusters[index + 1].left : end;
    // The isolating marks have a shape of no width.
    std::erase_if(clusters, [](const Cluster &cluster) { return cluster.right - cluster.left < 0.01; });
    std::ranges::stable_sort(clusters, {}, &Cluster::from);
    const auto length = static_cast<int>(text.size());
    for (std::size_t index = 0; index < clusters.size(); ++index) {
        std::size_t next = index + 1;
        while (next < clusters.size() && clusters[next].from == clusters[index].from)
            ++next;
        clusters[index].to = next < clusters.size() ? clusters[next].from : length;
    }
    return clusters;
}

} // namespace

Style Style::make(double points, const Colours &colours, bool naskh, const QString &latin, double space)
{
    Style style;
    style.colours = colours;
    QStringList families{latin, QStringLiteral("IBM Plex Mono")};
#ifdef Q_OS_WIN
    // They come with the program, for the signs. As wide as a letter, as on Linux.
    families += {QStringLiteral("DejaVu Sans Mono"), QStringLiteral("Noto Sans Symbols 2")};
#endif
    style.latin.setFamilies(families << QStringLiteral("monospace"));
    style.latin.setPointSizeF(points);
    style.latin.setHintingPreference(QFont::PreferNoHinting);
    // Joined letters such as `fi` would leave the grid.
    for (const char *feature : {"liga", "clig", "calt"})
        style.latin.setFeature(*QFont::Tag::fromString(QLatin1StringView(feature)), 0);
    style.arabic.setFamilies(arabicFamilies(naskh));
    style.arabic.setPointSizeF(points * 1.12);
    style.arabic.setHintingPreference(QFont::PreferNoHinting);
    style.blank = QFontMetricsF(style.arabic).horizontalAdvance(u' ');

    // Measured the way it will be drawn.
    constexpr int Letters = 64;
    QTextLayout sample(QString(Letters, QLatin1Char('0')), style.latin);
    sample.setTextOption(options(false));
    setLine(sample);
    style.cell = widthOf(sample) / Letters;
    const QFontMetricsF metrics(style.latin);
    style.line = std::round(QFontInfo(style.latin).pixelSize() * space);
    style.ascent = std::round((style.line - metrics.height()) / 2 + metrics.ascent());
    return style;
}

RowLayout::RowLayout(const core::RowData &row, const Style &style)
    : m_style(style)
    , m_columns(static_cast<int>(row.look_of.size()) - row.taken)
    , m_given(row.given)
    , m_taken(row.taken)
    , m_led(row.led)
    , m_lent(row.lent)
    , m_startsRight(row.right)
{
    const quint32 own = style.tellsOwn ? ownGround(row, style.colours) : 0;
    m_own = own != 0 && !isBlank(row);
    const QColor band = own ? style.colours.own() : QColor();
    for (const core::LookData &look : row.looks) {
        Look drawn{look.text ? QColor::fromRgb(look.text) : style.colours.text,
                   QColor(),
                   look.ground ? QColor::fromRgb(look.ground) : QColor(),
                   look.bold,
                   look.italic,
                   look.hidden,
                   look.strike,
                   look.underline,
                   look.line ? QColor::fromRgb(look.line) : QColor()};
        const bool onBand = own && look.ground == own;
        if (onBand)
            drawn.ground = band;
        if (look.inverse) {
            const QColor text = drawn.text;
            drawn.text = drawn.ground.isValid() ? drawn.ground : style.colours.ground;
            drawn.ground = text;
        }
        if (look.dim)
            drawn.text = mixed(drawn.text, drawn.ground.isValid() ? drawn.ground : style.colours.ground, 0.4);
        drawn.shape = drawn.text;
        // What was strongest on the grey of Claude Code is as strong on ours,
        // whatever time of day it was written for.
        if (onBand && !look.inverse && contrast(drawn.text, QColor::fromRgb(own)) >= Clear)
            drawn.text = style.colours.text;
        // The person must be able to read whatever a program chose.
        drawn.text = drawn.ground.isValid() && !look.text ? readable(drawn.text, drawn.ground, 1, Clear)
            : drawn.ground.isValid() ? readable(drawn.text, drawn.ground, 1)
                                            : readable(drawn.text, style.colours.ground, style.colours.solid);
        // The view draws it.
        if (onBand && !look.inverse)
            drawn.ground = QColor();
        m_looks.push_back(drawn);
    }
    if (m_looks.empty())
        m_looks.push_back({style.colours.text, style.colours.text, QColor()});
    m_lookOf.assign(row.look_of.begin(), row.look_of.end());

    for (std::size_t at = 0; at + 1 < row.loose.size(); at += 2)
        m_loose.emplace_back(row.loose[at], row.loose[at + 1]);
    place(row, 1);
    if (m_led == 0)
        return;
    // The word from the row above may be wider than was guessed.
    int last = 0;
    for (const Piece &piece : m_pieces) {
        const QString text = piece.text->text();
        for (qsizetype at = 0; at < text.size(); ++at) {
            if (text[at] != u' ')
                last = std::max<int>(last, piece.cellOf[static_cast<std::size_t>(at)]);
        }
    }
    const Running *running = runningAt(last);
    const double end = running ? running->right : edgeOf(last + 1);
    double arabic = 0;
    for (const Running &part : m_running)
        arabic += part.right - part.left;
    if (end > wide() + 0.01 && arabic > 0)
        place(row, std::max(0.5, 1 - (end - wide()) / arabic));
}

void RowLayout::place(const core::RowData &row, double share)
{
    m_pieces.clear();
    m_running.clear();
    m_borders.clear();
    m_halves.clear();
    m_shifts.clear();
    for (const core::StretchData &stretch : row.stretches) {
        const QString text = QString::fromUtf8(stretch.text.data(), static_cast<qsizetype>(stretch.text.size()));
        const std::vector<quint16> cellOf(stretch.cell_of.begin(), stretch.cell_of.end());
        if (stretch.kind == core::Kind::Grid)
            addGrid(text, cellOf, stretch.end);
        else
            addRunning(text, cellOf, {stretch.start, stretch.body, stretch.end, stretch.inset, stretch.kind == core::Kind::Flow}, share);
    }
}

double RowLayout::edgeOf(int cell) const
{
    double by = 0;
    const auto holds = [&](const std::pair<int, int> &loose) {
        return cell >= loose.first && (cell < loose.second || loose.second >= m_columns);
    };
    if (const auto loose = std::ranges::find_if(m_loose, holds); loose != m_loose.end()) {
        for (const Shift &shift : m_shifts) {
            if (shift.from > loose->first && shift.from <= cell)
                by = shift.by;
        }
    }
    return cell * m_style.cell + by;
}

bool RowLayout::isLoose(int from, int to) const
{
    return std::ranges::any_of(m_loose, [&](const auto &loose) { return from >= loose.first && to <= loose.second; });
}

bool RowLayout::isEndOfLoose(int cell) const
{
    return std::ranges::any_of(m_loose, [&](const auto &loose) { return cell == loose.second; });
}

const RowLayout::Look &RowLayout::lookOf(int cell) const
{
    const auto index = static_cast<std::size_t>(cell);
    const std::size_t look = index < m_lookOf.size() ? m_lookOf[index] : 0;
    return m_looks[look < m_looks.size() ? look : 0];
}

void RowLayout::addGrid(const QString &text, const std::vector<quint16> &cellOf, int end)
{
    const auto size = static_cast<std::size_t>(text.size());
    const auto letterEnd = [&](std::size_t from) {
        std::size_t to = from + 1;
        while (to < size && cellOf[to] == cellOf[from])
            ++to;
        return to;
    };
    const auto part = [&](std::size_t from, std::size_t to) {
        return QStringView(text).sliced(static_cast<qsizetype>(from), static_cast<qsizetype>(to - from));
    };
    std::size_t at = 0;
    while (at < size) {
        const std::size_t next = letterEnd(at);
        const int cell = cellOf[at];
        const Look &look = lookOf(cell);
        const QStringView letter = part(at, next);
        if (letter == u" " || look.hidden) {
            at = next;
            continue;
        }
        if (isPlain(letter)) {
            // As many letters as the font sets evenly, in one piece.
            std::size_t to = next;
            while (to < size && cellOf[to] == cellOf[to - 1] + 1 && !isEndOfLoose(cellOf[to]) && isPlain(part(to, letterEnd(to)))
                   && lookOf(cellOf[to]) == look)
                ++to;
            const QString run = part(at, to).toString();
            addText(run, {cellOf.begin() + static_cast<std::ptrdiff_t>(at), cellOf.begin() + static_cast<std::ptrdiff_t>(to)},
                    false, edgeOf(cell), 0, Qt::AlignLeft, false);
            at = to;
            continue;
        }
        const QList<uint> signs = letter.toUcs4();
        if (signs.size() == 1 && isBorder(signs[0])) {
            m_borders.append({cell, signs[0], look.shape, edgeOf(cell)});
        } else {
            // Another font draws it, which knows nothing of our cells.
            const int after = next < size ? cellOf[next] : end;
            for (int half = cell + 1; half < after; ++half)
                m_halves.push_back(half);
            addText(letter.toString(), std::vector<quint16>(next - at, cellOf[at]), false, edgeOf(cell),
                    (after - cell) * m_style.cell, Qt::AlignHCenter, false);
        }
        at = next;
    }
}

void RowLayout::addRunning(const QString &text, const std::vector<quint16> &cellOf, Running running, double share)
{
    running.left = edgeOf(running.start);
    running.right = running.left + (running.end - running.start) * m_style.cell;
    if (!running.flows && isLoose(running.start, running.end)) {
        // As wide as its words. What stands behind it follows.
        double room = running.right - running.left;
        if (share < 1)
            room = std::min(room, addText(text, cellOf, true, running.left, room, Qt::AlignLeft, false) * share);
        if (share < 1)
            m_pieces.pop_back();
        running.right = running.left + addText(text, cellOf, true, running.left, room, Qt::AlignLeft, false);
        m_running.push_back(running);
        m_shifts.push_back({running.end, running.right - running.end * m_style.cell});
        return;
    }
    m_running.push_back(running);
    const auto split = std::lower_bound(cellOf.begin(), cellOf.end(), static_cast<quint16>(running.body));
    const auto length = static_cast<qsizetype>(split - cellOf.begin());
    const double right = running.right;
    const double bodyRight = right - running.inset * m_style.cell;

    // The marker keeps its cells, counted from the right.
    const QString marker = text.first(length);
    const QString sign = marker.trimmed();
    if (!sign.isEmpty()) {
        const qsizetype blanks = marker.indexOf(sign);
        const auto first = cellOf.begin() + blanks;
        const auto after = first + sign.size();
        const int end = after == split ? running.body : *after;
        addText(sign, {first, after}, true, right - (end - running.start) * m_style.cell, (end - *first) * m_style.cell,
                Qt::AlignHCenter, false);
    }
    const double left = running.left;
    addText(text.sliced(length), {split, cellOf.end()}, true, left, bodyRight - left,
            running.flows ? Qt::AlignRight : Qt::AlignHCenter, !running.flows);
}

double RowLayout::addText(const QString &text, std::vector<quint16> cellOf, bool rightToLeft, double left, double room,
                          Qt::Alignment side, bool fills)
{
    if (text.isEmpty())
        return 0;
    // What a blank is wider or narrower than a cell.
    double latinGap = 0;
    double arabicGap = fills ? 0 : m_style.blank - m_style.cell;
    double scale = 1;
    std::unique_ptr<QTextLayout> layout = layOut(text, cellOf, rightToLeft, scale, latinGap, arabicGap);
    double width = widthOf(*layout);
    const auto again = [&] {
        layout = layOut(text, cellOf, rightToLeft, scale, latinGap * scale, arabicGap * scale);
        width = widthOf(*layout);
    };
    if (room > 0) {
        const auto gaps = static_cast<double>(text.count(QLatin1Char(' ')));
        if (gaps > 0 && fills && width < room) {
            latinGap = arabicGap = std::min((room - width) / gaps, WidestGap * m_style.cell);
            again();
        } else if (gaps > 0 && width > room) {
            // Narrower blanks first, then smaller letters.
            latinGap = NarrowestGap * m_style.cell;
            arabicGap = std::min(latinGap, m_style.blank - m_style.cell);
            again();
        }
        if (width > room + 0.01) {
            scale = room / width;
            again();
        }
        // Letters shrink in steps of a pixel, so the first guess can miss.
        while (width > room + 0.01 && scale > 0.2) {
            scale *= 0.97;
            again();
        }
    }
    const QTextLine line = layout->lineAt(0);
    double x = left;
    if (side == Qt::AlignRight)
        x += room - width;
    else if (side == Qt::AlignHCenter)
        x += (room - width) / 2;
    double baseline = m_style.ascent - line.ascent();
    // A sign that shrank would stand at the feet of the letters.
    if (side == Qt::AlignHCenter && !fills)
        baseline -= (1 - scale) * QFontMetricsF(m_style.latin).capHeight() / 2;
    m_pieces.push_back({std::move(layout), x - line.naturalTextRect().left(), baseline, std::move(cellOf)});
    return width;
}

std::unique_ptr<QTextLayout> RowLayout::layOut(const QString &text, const std::vector<quint16> &cellOf,
                                               bool rightToLeft, double scale, double latinGap, double arabicGap) const
{
    QList<QTextLayout::FormatRange> formats;
    const auto fontFor = [&](bool arabic, bool besideArabic, const Look &look) {
        QFont font = arabic ? m_style.arabic : m_style.latin;
        if (scale != 1)
            font.setPointSizeF(font.pointSizeF() * scale);
        font.setBold(look.bold);
        // Arabic has no slanted letters.
        font.setItalic(look.italic && !arabic);
        font.setWordSpacing(besideArabic ? arabicGap : latinGap);
        return font;
    };
    const std::vector<bool> parts = arabicParts(text, rightToLeft);
    bool wasArabic = false;
    bool wasGap = false;
    const Look *look = nullptr;
    for (qsizetype at = 0; at < text.size(); ++at) {
        const bool arabic = parts[static_cast<std::size_t>(at)];
        const bool joins = isArabic(text[at]);
        const Look &here = lookOf(cellOf[static_cast<std::size_t>(at)]);
        // Sentences look torn when their blanks are as wide as a cell.
        const bool gap = at > 0 && text[at] == u' '
            && (parts[static_cast<std::size_t>(at - 1)] || (at + 1 < text.size() && parts[static_cast<std::size_t>(at + 1)]));
        // Joined letters stay one piece whatever their colours are.
        if (look && arabic == wasArabic && gap == wasGap && (here == *look || (joins && isArabic(text[at - 1])))) {
            ++formats.last().length;
            continue;
        }
        wasArabic = arabic;
        wasGap = gap;
        look = &here;
        QTextCharFormat format;
        format.setFont(fontFor(arabic, gap, here));
        format.setForeground(here.hidden         ? QColor(Qt::transparent)
                             : joinsGrounds(text[at]) ? here.shape
                                                      : here.text);
        formats.append({static_cast<int>(at), 1, format});
    }
    auto layout = std::make_unique<QTextLayout>(text, m_style.latin);
    layout->setTextOption(options(rightToLeft));
    layout->setFormats(formats);
    layout->setCacheEnabled(true);
    setLine(*layout);
    return layout;
}

QList<RowLayout::Overlay> RowLayout::overlays() const
{
    QList<Overlay> found;
    for (std::size_t index = 0; index < m_pieces.size(); ++index) {
        const Piece &piece = m_pieces[index];
        const QString text = piece.text->text();
        const Look *word = nullptr;
        int last = -1;
        for (qsizetype at = 0; at < text.size(); ++at) {
            if (!isArabic(text[at])) {
                word = nullptr;
                continue;
            }
            const int cell = piece.cellOf[static_cast<std::size_t>(at)];
            const Look &here = lookOf(cell);
            if (!word)
                word = &here;
            if (cell != last && here.text != word->text) {
                const QRectF area = letterOf(cell);
                Overlay *before = found.isEmpty() ? nullptr : &found.last();
                if (before && before->piece == index && last == cell - 1 && before->colour == here.text
                    && lookOf(last).text == here.text)
                    before->area |= area;
                else
                    found.append({index, area, here.text});
            }
            last = cell;
        }
    }
    return found;
}

const RowLayout::Places &RowLayout::places() const
{
    if (m_places)
        return *m_places;
    const auto columns = static_cast<std::size_t>(endOfCells());
    Places places{std::vector<Interval>(columns), std::vector<Interval>(columns), std::vector<QString>(columns)};
    for (int cell = 0; cell < endOfCells(); ++cell) {
        const auto index = static_cast<std::size_t>(cell);
        const double left = edgeOf(cell);
        places.letters[index] = {left, left + m_style.cell};
        places.shown[index] = QStringLiteral(" ");
    }
    places.areas = places.letters;
    // What the words left free belongs to the last cell before the next column.
    for (const auto &[from, to] : m_loose) {
        if (to > from && to <= m_columns)
            places.areas[static_cast<std::size_t>(to - 1)].right = to * m_style.cell;
    }

    std::vector<bool> set(columns, false);
    for (const Piece &piece : m_pieces) {
        const QString text = piece.text->text();
        for (const Cluster &cluster : clustersOf(*piece.text)) {
            // Letters drawn as one shape, such as `لا`, share its width.
            std::vector<std::size_t> cells;
            for (int at = cluster.from; at < cluster.to; ++at) {
                const std::size_t cell = piece.cellOf[static_cast<std::size_t>(at)];
                if (isMark(text[at]) || cell >= columns)
                    continue;
                if (cells.empty() || cells.back() != cell) {
                    cells.push_back(cell);
                    if (!set[cell])
                        places.shown[cell].clear();
                }
                places.shown[cell] += cluster.rightToLeft ? QChar(text[at].mirroredChar()) : text[at];
            }
            const double width = (cluster.right - cluster.left) / static_cast<double>(std::max<std::size_t>(cells.size(), 1));
            for (std::size_t index = 0; index < cells.size(); ++index) {
                const std::size_t place = cluster.rightToLeft ? cells.size() - 1 - index : index;
                const double left = piece.x + cluster.left + static_cast<double>(place) * width;
                Interval &letter = places.letters[cells[index]];
                if (set[cells[index]])
                    letter = {std::min(letter.left, left), std::max(letter.right, left + width), letter.fromRight};
                else
                    letter = {left, left + width, cluster.rightToLeft};
                set[cells[index]] = true;
            }
        }
    }
    for (const Border &border : m_borders)
        places.shown[static_cast<std::size_t>(border.cell)] = QString::fromUcs4(&border.sign, 1);

    for (const Running &running : m_running) {
        const auto start = static_cast<std::size_t>(running.start);
        const auto body = static_cast<std::size_t>(running.body);
        const auto end = running.end >= m_columns ? columns : static_cast<std::size_t>(running.end);
        const double left = running.left;
        const double right = running.right;
        const double bodyRight = right - running.inset * m_style.cell;
        // Before the text, cells are counted from the right. Where a line goes on
        // there are none: its first blank and what the row above took have no room.
        const bool counts = running.flows && running.body - running.start == running.inset;
        for (std::size_t cell = start; cell < std::min(body, end); ++cell) {
            const double edge = counts ? right - static_cast<double>(cell - start) * m_style.cell : bodyRight;
            places.areas[cell] = {counts ? edge - m_style.cell : edge, edge, true};
            if (!set[cell])
                places.letters[cell] = places.areas[cell];
            if (static_cast<int>(cell) < m_given)
                places.shown[cell].clear();
        }
        std::size_t used = end;
        while (used > body && !set[used - 1])
            --used;
        // The second half of a wide letter has no text of its own.
        double lowest = used > body ? right : bodyRight;
        for (std::size_t cell = body; cell < used; ++cell) {
            if (!set[cell] && cell > body) {
                places.letters[cell] = places.letters[cell - 1];
                places.shown[cell].clear();
            }
            places.areas[cell] = places.letters[cell];
            lowest = std::min(lowest, places.letters[cell].left);
        }
        // The blanks after the text share what is left.
        const double step = used < end ? (lowest - left) / static_cast<double>(end - used) : 0;
        for (std::size_t cell = used; cell < end; ++cell) {
            const double edge = lowest - static_cast<double>(cell - used) * step;
            places.areas[cell] = {edge - step, edge, true};
            places.letters[cell] = {std::max(edge - m_style.cell, edge - step), edge, true};
        }
        // Nothing between the edges of the stretch belongs to nobody.
        const double textRight = counts ? bodyRight : right;
        const auto widen = [&](bool toRight) {
            Interval *outer = nullptr;
            for (std::size_t cell = body; cell < end; ++cell) {
                Interval &area = places.areas[cell];
                if (!outer || (toRight ? area.right > outer->right : area.left < outer->left))
                    outer = &area;
            }
            if (outer)
                (toRight ? outer->right : outer->left) = toRight ? textRight : left;
        };
        widen(true);
        widen(false);
    }
    for (const int half : m_halves) {
        const auto index = static_cast<std::size_t>(half);
        places.letters[index] = places.letters[index - 1];
        places.shown[index].clear();
    }
    m_places = std::move(places);
    return *m_places;
}

QRectF RowLayout::letterOf(int cell) const
{
    if (cell < 0 || cell >= endOfCells())
        return {cell * m_style.cell, 0, m_style.cell, m_style.line};
    const Interval &letter = places().letters[static_cast<std::size_t>(cell)];
    return {letter.left, 0, letter.right - letter.left, m_style.line};
}

QList<QRectF> RowLayout::rectsOf(int from, int to) const
{
    const auto &areas = places().areas;
    const int first = std::clamp(from, m_given, endOfCells() - m_lent);
    const int last = std::clamp(to, first, endOfCells() - m_lent);
    std::vector<Interval> wanted(areas.begin() + first, areas.begin() + last);
    std::sort(wanted.begin(), wanted.end(), [](Interval a, Interval b) { return a.left < b.left; });
    QList<QRectF> rects;
    for (const Interval &area : wanted) {
        if (!rects.isEmpty() && area.left <= rects.last().right() + 0.5)
            rects.last().setRight(std::max(rects.last().right(), area.right));
        else
            rects.append({area.left, 0, area.right - area.left, m_style.line});
    }
    if (m_led == 0)
        return rects;
    // Its last cells are blank and stand behind the edge.
    const QRectF room(0, 0, wide(), m_style.line);
    for (QRectF &rect : rects)
        rect &= room;
    rects.removeIf([](const QRectF &rect) { return rect.isEmpty(); });
    return rects;
}

const RowLayout::Running *RowLayout::runningAt(int cell) const
{
    const auto found = std::ranges::find_if(
        m_running, [cell](const Running &running) { return cell >= running.start && cell < running.end; });
    return found == m_running.end() ? nullptr : &*found;
}

double RowLayout::cursorX(int cell) const
{
    if (cell < 0 || cell > m_columns)
        return cell * m_style.cell;
    const Places &all = places();
    const auto letter = [&all](int at) { return all.letters[static_cast<std::size_t>(at)]; };
    const auto after = [&letter](int at) { return letter(at).fromRight ? letter(at).left : letter(at).right; };
    const auto start = [&letter](int at) { return letter(at).fromRight ? letter(at).right : letter(at).left; };
    const auto isShown = [&all](int at) { return all.shown[static_cast<std::size_t>(at)] != u" "; };
    // Before the first letter of a word that runs the other way, that word's
    // own beginning tells it from the place after its last letter.
    const bool turns = cell > 0 && cell < m_columns && letter(cell).fromRight != letter(cell - 1).fromRight;
    if (turns && isShown(cell) && !isShown(cell - 1))
        return start(cell);
    if (cell > 0 && runningAt(cell - 1))
        return after(cell - 1);

    // A blank after the last word of a line may still go on with that word.
    constexpr int Blanks = 2;
    const auto isBlank = [&](int at) { return !runningAt(at) && all.shown[static_cast<std::size_t>(at)] == u" "; };
    int before = cell;
    while (before > 0 && cell - before < Blanks && isBlank(before - 1))
        --before;
    if (before > 0 && before < cell && runningAt(before - 1)) {
        int rest = cell;
        while (rest < m_columns && isBlank(rest))
            ++rest;
        if (rest == m_columns)
            return after(before - 1);
    }

    if (cell == m_columns)
        return edgeOf(cell);
    return start(cell);
}

int RowLayout::cellAt(double x) const
{
    const auto &letters = places().letters;
    int best = m_given;
    double nearest = std::numeric_limits<double>::max();
    for (int cell = m_given; cell < endOfCells() - m_lent; ++cell) {
        const Interval &letter = letters[static_cast<std::size_t>(cell)];
        const double distance = std::max({letter.left - x, x - letter.right, 0.0});
        if (distance < nearest) {
            nearest = distance;
            best = cell;
        }
    }
    return best;
}

bool RowLayout::isPastMiddle(int cell, double x) const
{
    const auto &letters = places().letters;
    if (cell < 0 || static_cast<std::size_t>(cell) >= letters.size())
        return false;
    const Interval &letter = letters[static_cast<std::size_t>(cell)];
    const double middle = (letter.left + letter.right) / 2;
    return letter.fromRight ? x < middle : x > middle;
}

RowLayout::Reading RowLayout::reading() const
{
    // Lines around text are blanks here: nobody wants to hear them.
    std::vector<QString> said(static_cast<std::size_t>(endOfCells()), QStringLiteral(" "));
    std::vector<bool> set(said.size(), false);
    for (const int half : m_halves) {
        if (half < m_columns)
            said[static_cast<std::size_t>(half)].clear();
    }
    for (const Piece &piece : m_pieces) {
        const QString text = piece.text->text();
        std::optional<std::size_t> last;
        for (qsizetype at = 0; at < text.size(); ++at) {
            const std::size_t cell = piece.cellOf[static_cast<std::size_t>(at)];
            if (isMark(text[at]) || cell >= said.size())
                continue;
            // The second halves of wide letters.
            for (std::size_t half = last.value_or(cell) + 1; half < cell; ++half)
                said[half].clear();
            last = cell;
            if (!set[cell])
                said[cell].clear();
            set[cell] = true;
            said[cell] += text[at];
        }
    }
    Reading reading;
    for (int cell = m_given; cell < endOfCells(); ++cell) {
        const QString &letter = lookOf(cell).hidden ? QStringLiteral(" ") : said[static_cast<std::size_t>(cell)];
        reading.text += letter;
        reading.cellOf.insert(reading.cellOf.end(), static_cast<std::size_t>(letter.size()), cell);
    }
    while (reading.text.endsWith(u' '))
        reading.text.chop(1);
    reading.cellOf.resize(static_cast<std::size_t>(reading.text.size()));
    return reading;
}

QString RowLayout::shownOrder() const
{
    const Places &all = places();
    std::vector<std::size_t> order(all.letters.size());
    std::iota(order.begin(), order.end(), 0U);
    std::stable_sort(order.begin(), order.end(),
                     [&](std::size_t a, std::size_t b) { return all.letters[a].left < all.letters[b].left; });
    QString shown;
    for (const std::size_t cell : order)
        shown += all.shown[cell];
    return shown;
}

template<typename Pick> QList<RowLayout::Band> RowLayout::bands(Pick pick) const
{
    QList<Band> bands;
    for (int cell = m_given; cell < endOfCells();) {
        const Band band = pick(lookOf(cell));
        int to = cell + 1;
        while (to < endOfCells() && pick(lookOf(to)) == band)
            ++to;
        if (band.colour.isValid()) {
            for (const QRectF &area : rectsOf(cell, to))
                bands.append({area, band.colour, band.line});
        }
        cell = to;
    }
    return bands;
}

QList<RowLayout::Band> RowLayout::grounds() const
{
    return bands([](const Look &look) { return Band{{}, look.ground}; });
}

QList<RowLayout::Band> RowLayout::underlines() const
{
    return bands([](const Look &look) {
        if (look.underline == core::Underline::None)
            return Band{};
        return Band{{}, look.line.isValid() ? look.line : look.text, look.underline};
    });
}

QList<RowLayout::Band> RowLayout::strikes() const
{
    return bands([](const Look &look) { return Band{{}, look.strike ? look.text : QColor()}; });
}
