#pragma once

#include <QList>
#include <QPolygonF>
#include <QRectF>

/// A filled part of a border sign.
struct BorderRect
{
    QRectF area;
    /// 1 is solid; the shades `░▒▓` are less.
    double strength = 1;
};

/// What a border sign or an underline is made of.
struct BorderShape
{
    QList<BorderRect> rects;
    /// Round corners and diagonals, drawn as wide as a light line.
    QList<QPolygonF> lines;
    /// Filled shapes without dents, such as the arrows of a prompt.
    QList<QPolygonF> fills = {};
};

/// Whether we draw this sign ourselves, so that neighbours meet without a gap
/// whatever the height of a line is. The second kind are the arrows, half
/// circles and slants between the parts of a prompt: few fonts have them, and
/// some have other letters in their place.
constexpr bool isBorder(char32_t sign)
{
    return (sign >= 0x2500 && sign <= 0x259F) || (sign >= 0xE0B0 && sign <= 0xE0BF);
}

/// The shape of a border sign that fills `cell`. Give all sizes in whole
/// pixels of the screen; `light` is the width of a light line.
BorderShape borderShape(char32_t sign, const QRectF &cell, int light);
