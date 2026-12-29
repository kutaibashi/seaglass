#include "borders.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <numbers>
#include <string_view>

namespace {

// For each sign from U+2500: its lines up, right, down and left. 0 is none,
// 1 light, 2 heavy, 3 double. Signs of another kind have no lines here.
constexpr std::string_view Lines =
    "0101" "0202" "1010" "2020" "0000" "0000" "0000" "0000" "0000" "0000" "0000" "0000" "0110" "0210" "0120" "0220"
    "0011" "0012" "0021" "0022" "1100" "1200" "2100" "2200" "1001" "1002" "2001" "2002" "1110" "1210" "2110" "1120"
    "2120" "2210" "1220" "2220" "1011" "1012" "2011" "1021" "2021" "2012" "1022" "2022" "0111" "0112" "0211" "0212"
    "0121" "0122" "0221" "0222" "1101" "1102" "1201" "1202" "2101" "2102" "2201" "2202" "1111" "1112" "1211" "1212"
    "2111" "1121" "2121" "2112" "2211" "1122" "1221" "2212" "1222" "2122" "2221" "2222" "0000" "0000" "0000" "0000"
    "0303" "3030" "0310" "0130" "0330" "0013" "0031" "0033" "1300" "3100" "3300" "1003" "3001" "3003" "1310" "3130"
    "3330" "1013" "3031" "3033" "0313" "0131" "0333" "1303" "3101" "3303" "1313" "3131" "3333" "0000" "0000" "0000"
    "0000" "0000" "0000" "0000" "0001" "1000" "0100" "0010" "0002" "2000" "0200" "0020" "0201" "1020" "0102" "2010";
static_assert(Lines.size() == 0x80 * 4);

class Sign
{
public:
    Sign(const QRectF &cell, int light)
        : m_cell(cell)
        , m_light(light)
        , m_middle(cell.left() + std::floor((cell.width() - light) / 2) + light / 2.0,
                   cell.top() + std::floor((cell.height() - light) / 2) + light / 2.0)
    {
    }

    BorderShape lines(std::string_view weights) const
    {
        BorderShape shape;
        for (std::size_t side = 0; side < 4; ++side) {
            const int weight = weights[side] - '0';
            const int before = weights[(side + 3) % 4] - '0';
            const int after = weights[(side + 1) % 4] - '0';
            const int opposite = weights[(side + 2) % 4] - '0';
            const bool through = opposite != 0;
            if (weight > 0 && weight == opposite) {
                // One line from edge to edge, or two.
                if (side < 2 && (weight != 3 || before + after == 0)) {
                    for (const double offset : {-gap(), gap()})
                        if (weight == 3 || offset > 0)
                            add(shape, side, weight == 3 ? offset : 0, width(weight), -Far);
                }
                if (weight != 3 || before + after == 0)
                    continue;
            }
            if (weight == 3) {
                // Each of the two lines stops at the nearer line of a neighbour.
                add(shape, side, -gap(), m_light, start(before, after, through));
                add(shape, side, gap(), m_light, start(after, before, through));
            } else if (weight > 0) {
                const bool doubled = before == 3 || after == 3;
                const double from = !doubled || through ? 0 : before == after ? gap() : -gap();
                const int crossing = std::max(before, after) == 2 ? 2 : 1;
                const double overlap = before + after > 0 ? width(crossing) / 2.0 : 0;
                add(shape, side, 0, width(weight), from - overlap);
            }
        }
        return shape;
    }

    BorderShape dashes(int count, int weight, bool upright) const
    {
        BorderShape shape;
        const double length = upright ? m_cell.height() : m_cell.width();
        const double space = std::max(1.0, std::round(length / count / 3));
        for (int dash = 0; dash < count; ++dash) {
            const double from = std::round(length * dash / count);
            const double to = std::round(length * (dash + 1) / count) - space;
            const double thick = width(weight);
            shape.rects.append({upright ? QRectF(m_middle.x() - thick / 2, m_cell.top() + from, thick, to - from)
                                        : QRectF(m_cell.left() + from, m_middle.y() - thick / 2, to - from, thick)});
        }
        return shape;
    }

    BorderShape roundCorner(bool toRight, bool toBottom) const
    {
        const double endX = toRight ? m_cell.right() : m_cell.left();
        const double endY = toBottom ? m_cell.bottom() : m_cell.top();
        const double radius = std::min(std::abs(endX - m_middle.x()), std::abs(endY - m_middle.y()));
        const QPointF centre(m_middle.x() + (toRight ? radius : -radius), m_middle.y() + (toBottom ? radius : -radius));
        QPolygonF line{{endX, m_middle.y()}};
        constexpr int Steps = 12;
        for (int step = 0; step <= Steps; ++step) {
            const double angle = std::numbers::pi / 2 * step / Steps;
            line.append({centre.x() - (toRight ? 1 : -1) * radius * std::sin(angle),
                         centre.y() - (toBottom ? 1 : -1) * radius * std::cos(angle)});
        }
        line.append({m_middle.x(), endY});
        return {{}, {line}};
    }

    BorderShape diagonals(bool rising, bool falling) const
    {
        BorderShape shape;
        if (rising)
            shape.lines.append(QPolygonF{m_cell.bottomLeft(), m_cell.topRight()});
        if (falling)
            shape.lines.append(QPolygonF{m_cell.topLeft(), m_cell.bottomRight()});
        return shape;
    }

    /// What stands between two parts of a prompt, from U+E0B0. Every second one
    /// is only the line of the one before it.
    BorderShape between(int sign) const
    {
        const QPointF topLeft = m_cell.topLeft();
        const QPointF topRight = m_cell.topRight();
        const QPointF bottomLeft = m_cell.bottomLeft();
        const QPointF bottomRight = m_cell.bottomRight();
        const double middle = m_cell.center().y();
        const bool filled = sign % 2 == 0;
        const auto slant = [filled](const QPointF &from, const QPointF &to, const QPointF &corner) {
            return filled ? QPolygonF{from, to, corner} : QPolygonF{from, to};
        };
        QPolygonF points;
        switch (sign / 2) {
        case 0: points = {topLeft, QPointF(m_cell.right(), middle), bottomLeft}; break;
        case 1: points = {topRight, QPointF(m_cell.left(), middle), bottomRight}; break;
        case 2: points = halfCircle(true); break;
        case 3: points = halfCircle(false); break;
        case 4: points = slant(topLeft, bottomRight, bottomLeft); break;
        case 5: points = slant(topRight, bottomLeft, bottomRight); break;
        case 6: points = slant(topRight, bottomLeft, topLeft); break;
        default: points = slant(topLeft, bottomRight, topRight); break;
        }
        BorderShape shape;
        (filled ? shape.fills : shape.lines).append(points);
        return shape;
    }

    /// A part of the cell, in eighths.
    BorderRect part(int left, int top, int right, int bottom, double strength = 1) const
    {
        const auto x = [this](int eighths) { return m_cell.left() + std::round(m_cell.width() * eighths / 8); };
        const auto y = [this](int eighths) { return m_cell.top() + std::round(m_cell.height() * eighths / 8); };
        return {QRectF(QPointF(x(left), y(top)), QPointF(x(right), y(bottom))), strength};
    }

private:
    /// The curve of a half circle that fills the cell, with its flat side at
    /// one edge.
    QPolygonF halfCircle(bool toRight) const
    {
        QPolygonF curve;
        constexpr int Steps = 24;
        for (int step = 0; step <= Steps; ++step) {
            const double angle = std::numbers::pi * step / Steps;
            const double out = m_cell.width() * std::sin(angle);
            curve.append({toRight ? m_cell.left() + out : m_cell.right() - out,
                          m_cell.center().y() - m_cell.height() / 2 * std::cos(angle)});
        }
        return curve;
    }

    /// Past the edge of any cell.
    static constexpr double Far = 1e6;

    double width(int weight) const { return weight == 2 ? 3 * m_light : m_light; }
    /// How far each line of a double line is from the middle.
    double gap() const { return 1.5 * m_light; }

    double start(int near, int far, bool through) const
    {
        const double from = near == 3 ? gap() : far == 3 && !through ? -gap() : 0;
        return from - (near + far > 0 ? m_light / 2.0 : 0);
    }

    /// A line towards one side: 0 up, 1 right, 2 down, 3 left. `offset` moves it
    /// towards the side before (counting clockwise when negative).
    void add(BorderShape &shape, std::size_t side, double offset, double thick, double from) const
    {
        const double half = thick / 2;
        const double x = m_middle.x();
        const double y = m_middle.y();
        QRectF area;
        switch (side) {
        case 0:
            area = {QPointF(x + offset - half, m_cell.top()), QPointF(x + offset + half, y - from)};
            break;
        case 1:
            area = {QPointF(x + from, y + offset - half), QPointF(m_cell.right(), y + offset + half)};
            break;
        case 2:
            area = {QPointF(x - offset - half, y + from), QPointF(x - offset + half, m_cell.bottom())};
            break;
        default:
            area = {QPointF(m_cell.left(), y - offset - half), QPointF(x - from, y - offset + half)};
        }
        area = area.intersected(m_cell);
        if (!area.isEmpty())
            shape.rects.append({area});
    }

    QRectF m_cell;
    int m_light;
    QPointF m_middle;
};

/// Quarters of a cell: 1 top left, 2 top right, 4 bottom left, 8 bottom right.
constexpr std::array<int, 10> Quarters = {4, 8, 1, 1 + 4 + 8, 1 + 8, 1 + 2 + 4, 1 + 2 + 8, 2, 2 + 4, 2 + 4 + 8};

} // namespace

BorderShape borderShape(char32_t sign, const QRectF &cell, int light)
{
    const Sign drawn(cell, light);
    switch (sign) {
    case 0x2504: case 0x2505: case 0x2506: case 0x2507:
        return drawn.dashes(3, sign % 2 ? 2 : 1, sign >= 0x2506);
    case 0x2508: case 0x2509: case 0x250A: case 0x250B:
        return drawn.dashes(4, sign % 2 ? 2 : 1, sign >= 0x250A);
    case 0x254C: case 0x254D: case 0x254E: case 0x254F:
        return drawn.dashes(2, sign % 2 ? 2 : 1, sign >= 0x254E);
    case 0x256D: return drawn.roundCorner(true, true);
    case 0x256E: return drawn.roundCorner(false, true);
    case 0x256F: return drawn.roundCorner(false, false);
    case 0x2570: return drawn.roundCorner(true, false);
    case 0x2571: return drawn.diagonals(true, false);
    case 0x2572: return drawn.diagonals(false, true);
    case 0x2573: return drawn.diagonals(true, true);
    case 0x2580: return {{drawn.part(0, 0, 8, 4)}, {}};
    case 0x2590: return {{drawn.part(4, 0, 8, 8)}, {}};
    case 0x2591: return {{drawn.part(0, 0, 8, 8, 0.25)}, {}};
    case 0x2592: return {{drawn.part(0, 0, 8, 8, 0.5)}, {}};
    case 0x2593: return {{drawn.part(0, 0, 8, 8, 0.75)}, {}};
    case 0x2594: return {{drawn.part(0, 0, 8, 1)}, {}};
    case 0x2595: return {{drawn.part(7, 0, 8, 8)}, {}};
    default: break;
    }
    if (sign >= 0xE0B0 && sign <= 0xE0BF)
        return drawn.between(static_cast<int>(sign - 0xE0B0));
    if (sign >= 0x2500 && sign < 0x2580)
        return drawn.lines(Lines.substr((sign - 0x2500) * 4, 4));
    if (sign >= 0x2581 && sign <= 0x2588)
        return {{drawn.part(0, 8 - static_cast<int>(sign - 0x2580), 8, 8)}, {}};
    if (sign >= 0x2589 && sign <= 0x258F)
        return {{drawn.part(0, 0, static_cast<int>(0x2590 - sign), 8)}, {}};
    BorderShape shape;
    if (sign >= 0x2596 && sign <= 0x259F) {
        const int quarters = Quarters[sign - 0x2596];
        for (int quarter = 0; quarter < 4; ++quarter) {
            if (quarters & (1 << quarter)) {
                const int left = quarter % 2 * 4;
                const int top = quarter / 2 * 4;
                shape.rects.append(drawn.part(left, top, left + 4, top + 4));
            }
        }
    }
    return shape;
}
