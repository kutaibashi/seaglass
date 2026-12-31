#pragma once

#include <QColor>
#include <QFont>
#include <QList>
#include <QRectF>
#include <QString>
#include <QTextLayout>

#include <memory>
#include <optional>
#include <utility>
#include <vector>

#include "bridge/src/lib.rs.h"
#include "colours.h"

/// The fonts, sizes and colours text is drawn with.
struct Style
{
    double cell = 0;
    double line = 0;
    /// From the top of a line to the feet of its letters.
    double ascent = 0;
    /// How wide a blank beside Arabic is. It is much narrower than a cell.
    double blank = 0;
    QFont latin;
    QFont arabic;
    Colours colours;
    /// Claude runs, so a line that is grey from end to end is what the person said.
    bool tellsOwn = false;

    static Style make(double points, const Colours &colours = Colours::of(Tint::Smoke, true), bool naskh = false,
                      const QString &latin = QStringLiteral("IBM Plex Mono"), double space = 1.45);
};

/// Places the letters of one row. What is drawn, clicked and selected all comes
/// from here, so they never disagree.
class RowLayout
{
public:
    /// Text ready to draw. Its left end is at `x`, its first line at `y`.
    struct Piece
    {
        std::unique_ptr<QTextLayout> text;
        double x = 0;
        double y = 0;
        /// For every UTF-16 unit, its cell.
        std::vector<quint16> cellOf;
    };
    /// Another colour for some cells of a word whose letters are joined.
    struct Overlay
    {
        std::size_t piece = 0;
        QRectF area;
        QColor colour;
    };
    struct Border
    {
        int cell = 0;
        char32_t sign = 0;
        QColor colour;
        double x = 0;
    };
    /// Neighbouring cells with a colour behind, under or through them.
    struct Band
    {
        QRectF area;
        QColor colour;
        /// For those under letters, what kind of line it is.
        core::Underline line = core::Underline::None;
        bool operator==(const Band &) const = default;
    };

    RowLayout(const core::RowData &row, const Style &style);

    /// Where the letter of a cell is drawn.
    QRectF letterOf(int cell) const;
    double xOf(int cell) const { return letterOf(cell).left(); }
    /// The areas that belong to some cells, joined where they touch.
    QList<QRectF> rectsOf(int from, int to) const;
    int cellAt(double x) const;
    /// Whether a place is in the half of a letter that is read last.
    bool isPastMiddle(int cell, double x) const;
    /// Where the letter typed at a cell will appear: the edge between two letters.
    double cursorX(int cell) const;
    /// Its text starts at the right.
    bool startsRight() const { return m_startsRight; }
    int columns() const { return m_columns; }
    /// So many of its first cells are drawn by the row above, which finishes the
    /// word that was cut at its edge.
    int given() const { return m_given; }
    /// So many cells of the next row are drawn here. They are counted on behind
    /// the last cell of this one, wherever a cell is asked for or told.
    int taken() const { return m_taken; }
    /// So many cells of the row above are drawn here, before the first of its
    /// own. They are counted first, wherever a cell is asked for or told.
    int led() const { return m_led; }
    /// So many of its last cells are drawn by the row below.
    int lent() const { return m_lent; }
    /// It is what the person said to Claude. Its ground is left to the view,
    /// which lays one band behind all lines of a message.
    bool isOwn() const { return m_own; }
    /// What a row says, in the order it is read, without the blanks at its end.
    struct Reading
    {
        QString text;
        /// For every UTF-16 unit, its cell.
        std::vector<int> cellOf;
    };
    Reading reading() const;
    /// The letters from left to right, for tests.
    QString shownOrder() const;

    const std::vector<Piece> &pieces() const { return m_pieces; }
    const QList<Border> &borders() const { return m_borders; }
    QList<Overlay> overlays() const;
    QList<Band> grounds() const;
    QList<Band> underlines() const;
    QList<Band> strikes() const;

private:
    struct Look
    {
        QColor text;
        /// As the program chose it, for borders and pictures made of blocks.
        QColor shape;
        QColor ground;
        bool bold = false;
        bool italic = false;
        bool hidden = false;
        bool strike = false;
        core::Underline underline = core::Underline::None;
        /// The colour of that line, if it has one of its own.
        QColor line = QColor();
        bool operator==(const Look &) const = default;
    };
    /// A stretch whose text runs from the right, or an island in a line.
    struct Running
    {
        int start = 0;
        int body = 0;
        int end = 0;
        /// How many cells the text is moved in from the right.
        int inset = 0;
        bool flows = false;
        /// Where it is drawn.
        double left = 0;
        double right = 0;
    };
    /// From a cell on, how far everything stands from its place on the grid.
    struct Shift
    {
        int from = 0;
        double by = 0;
    };
    struct Interval
    {
        double left = 0;
        double right = 0;
        /// The next letter stands to the left of it.
        bool fromRight = false;
    };
    struct Places
    {
        std::vector<Interval> letters;
        std::vector<Interval> areas;
        std::vector<QString> shown;
    };
    const Look &lookOf(int cell) const;
    /// Places all letters. Arabic in a command gets so much of its room.
    void place(const core::RowData &row, double share);
    /// The left edge of a cell. In a command it moves with the words before it.
    double edgeOf(int cell) const;
    /// Whether some cells belong to a command or a sentence, and need not keep to the grid.
    bool isLoose(int from, int to) const;
    /// Whether the cells are in their places again from here on.
    bool isEndOfLoose(int cell) const;
    /// The width of the row.
    double wide() const { return (m_columns - m_led) * m_style.cell; }
    void addGrid(const QString &text, const std::vector<quint16> &cellOf, int end);
    void addRunning(const QString &text, const std::vector<quint16> &cellOf, Running running, double share);
    /// Lays out a text that may hold Arabic. `room` 0 means as wide as it likes.
    /// `fills` widens the blanks until the text fills its room.
    /// Tells how wide it is.
    double addText(const QString &text, std::vector<quint16> cellOf, bool rightToLeft, double left, double room,
                   Qt::Alignment side, bool fills);
    /// The gaps are what a blank is wider or narrower than a cell.
    std::unique_ptr<QTextLayout> layOut(const QString &text, const std::vector<quint16> &cellOf, bool rightToLeft,
                                        double scale, double latinGap, double arabicGap) const;
    const Places &places() const;
    /// Where the cells end that are drawn here.
    int endOfCells() const { return m_columns + m_taken; }
    /// The island or right-to-left stretch a cell is in.
    const Running *runningAt(int cell) const;
    template<typename Pick> QList<Band> bands(Pick pick) const;

    Style m_style;
    int m_columns = 0;
    int m_given = 0;
    int m_taken = 0;
    int m_led = 0;
    int m_lent = 0;
    std::vector<std::pair<int, int>> m_loose;
    std::vector<Shift> m_shifts;
    bool m_startsRight = false;
    bool m_own = false;
    std::vector<Look> m_looks;
    std::vector<quint16> m_lookOf;
    std::vector<Piece> m_pieces;
    std::vector<Running> m_running;
    QList<Border> m_borders;
    /// The second halves of wide letters on the grid.
    std::vector<int> m_halves;
    /// Worked out only when asked for: most rows are only drawn.
    mutable std::optional<Places> m_places;
};
