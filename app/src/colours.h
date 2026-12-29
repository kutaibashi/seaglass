#pragma once

#include <QColor>

#include <array>

/// What the window is tinted with. The numbers are those of `core::Tint`.
enum class Tint { Smoke, Blue, Teal };

/// What a part of a line of code is. The numbers are those of `core::TokenKind`.
enum class Token { Word, Text, Number, Comment };

/// The colours of a session.
struct Colours
{
    QColor text;
    QColor ground;
    /// How much of the ground is seen, and not what is behind the window.
    double solid = 1;
    /// What is selected, and what has the keyboard.
    QColor focus;
    QColor cursor;
    /// The sixteen that programs call by number.
    std::array<QColor, 16> sixteen;

    /// Behind what the person said to Claude: the ground, a step nearer to the text.
    QColor own() const;
    /// The letters of such a part of code. They are read on green and red too.
    QColor ofToken(Token token) const;

    /// The ones of the window itself.
    static const Colours &of(Tint tint, bool night);
};
