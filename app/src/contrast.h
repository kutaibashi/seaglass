#pragma once

#include <QColor>

/// `from` with a share of `to` in it, from 0 to 1.
QColor mixed(const QColor &from, const QColor &to, double share);

/// How well one colour is told from another, from 1 to 21.
double contrast(const QColor &a, const QColor &b);

/// The text colour, moved toward white or black only as far as it must be to
/// reach `least` on a panel, whatever is behind the panel. `solid` is how much
/// of the panel itself is seen, from 0 to 1.
QColor readable(const QColor &text, const QColor &panel, double solid, double least = 4.5);
