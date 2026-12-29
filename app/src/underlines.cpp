#include "underlines.h"

#include <algorithm>
#include <cmath>
#include <numbers>

BorderShape underlineShape(core::Underline kind, const QRectF &room, int light, double cell)
{
    const double from = room.left();
    const double to = room.right();
    // The others need more room than a single line, and small letters leave less.
    const double top = kind == core::Underline::Single ? room.top() : std::min(room.top(), room.bottom() - 3 * light);
    BorderShape shape;
    const auto add = [&](double left, double right, double y, double height) {
        const double start = std::max(from, left);
        const double end = std::min(to, right);
        if (end > start)
            shape.rects.append({{start, y, end - start, height}});
    };
    // Parts of one size. Where they are depends on the row and not on `from`,
    // so that they go on in the next piece.
    const auto repeat = [&](double first, double step, double length, double height) {
        for (double at = std::floor(from / step) * step + first; at < to; at += step)
            add(at, at + length, top, height);
    };
    switch (kind) {
    case core::Underline::Single:
        add(from, to, top, light);
        break;
    case core::Underline::Double:
        add(from, to, top, light);
        add(from, to, top + 2 * light, light);
        break;
    case core::Underline::Curly: {
        const double middle = top + light;
        const auto point = [&](double x) {
            return QPointF(x, middle + 1.5 * light * std::sin(2 * std::numbers::pi * x / cell));
        };
        const double step = cell / 12;
        QPolygonF wave{point(from)};
        for (double x = (std::floor(from / step) + 1) * step; x < to; x += step)
            wave.append(point(x));
        wave.append(point(to));
        shape.lines.append(wave);
        break;
    }
    case core::Underline::Dotted: {
        const double dot = std::ceil(1.5 * light);
        repeat(0, 2 * dot, dot, dot);
        break;
    }
    case core::Underline::Dashed:
        repeat(cell / 4, cell, cell / 2, light);
        break;
    default:
        break;
    }
    return shape;
}
