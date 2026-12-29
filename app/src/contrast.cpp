#include "contrast.h"

#include <algorithm>
#include <array>
#include <cmath>

namespace {

/// How bright a colour is to the eye, as WCAG 2 measures it.
double brightness(const QColor &colour)
{
    static const auto light = [] {
        std::array<double, 256> table{};
        for (std::size_t value = 0; value < table.size(); ++value) {
            const double part = static_cast<double>(value) / 255;
            table[value] = part <= 0.04045 ? part / 12.92 : std::pow((part + 0.055) / 1.055, 2.4);
        }
        return table;
    }();
    const auto of = [](int value) { return light[static_cast<std::size_t>(value)]; };
    return 0.2126 * of(colour.red()) + 0.7152 * of(colour.green()) + 0.0722 * of(colour.blue());
}

double between(double a, double b)
{
    return (std::max(a, b) + 0.05) / (std::min(a, b) + 0.05);
}

} // namespace

QColor mixed(const QColor &from, const QColor &to, double share)
{
    const auto part = [share](int a, int b) { return static_cast<int>(std::lround(a + (b - a) * share)); };
    return {part(from.red(), to.red()), part(from.green(), to.green()), part(from.blue(), to.blue())};
}

double contrast(const QColor &a, const QColor &b)
{
    return between(brightness(a), brightness(b));
}

QColor readable(const QColor &text, const QColor &panel, double solid, double least)
{
    const double darkest = brightness(mixed(Qt::black, panel, solid));
    const double lightest = brightness(mixed(Qt::white, panel, solid));
    const auto reached = [&](const QColor &colour) {
        const double own = brightness(colour);
        return std::min(between(own, darkest), between(own, lightest));
    };
    if (reached(text) >= least)
        return text;
    constexpr int Steps = 100;
    for (int step = 1; step <= Steps; ++step) {
        for (const QColor &end : {QColor(Qt::white), QColor(Qt::black)}) {
            const QColor moved = mixed(text, end, static_cast<double>(step) / Steps);
            if (reached(moved) >= least)
                return moved;
        }
    }
    return reached(Qt::white) >= reached(Qt::black) ? Qt::white : Qt::black;
}
