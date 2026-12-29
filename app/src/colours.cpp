#include "colours.h"

#include "contrast.h"

namespace {

/// A page lies on the glass of the window, so little of the desktop reaches it.
constexpr double Solid = 0.95;

// Black at night and white by day stay grounds: as letters they are moved to
// where they can be read, like any other colour. None is the amber that says
// whose turn it is. Only the cursor may have that one.

const std::array<Colours, 3> &nights()
{
    static const std::array<Colours, 3> colours{{
        {QColor(0xf4f0ea), QColor(0x0f0e10), Solid, QColor(0xe6e0d7), QColor(0xffb52e),
         {QColor(0x2c292e), QColor(0xff9f8c), QColor(0x98d8a4), QColor(0xecd08f),
          QColor(0x9cc0ff), QColor(0xd9b3f5), QColor(0x8fd6d8), QColor(0xd8d3cb),
          QColor(0xa39d95), QColor(0xffbdae), QColor(0xb9e8c1), QColor(0xf8e3b0),
          QColor(0xbcd5ff), QColor(0xead0ff), QColor(0xb5ebec), QColor(0xffffff)}},
        {QColor(0xeef2fc), QColor(0x0b1128), Solid, QColor(0xb9ccff), QColor(0xffb52e),
         {QColor(0x222f5c), QColor(0xff9f98), QColor(0x92dbb0), QColor(0xefd592),
          QColor(0x8fb4ff), QColor(0xd3b0ff), QColor(0x86d3ee), QColor(0xd3daec),
          QColor(0x97a5c8), QColor(0xffbdb8), QColor(0xb3ebc9), QColor(0xf9e6b5),
          QColor(0xb3ccff), QColor(0xe5ceff), QColor(0xb0e6f8), QColor(0xffffff)}},
        {QColor(0xe9f0f1), QColor(0x0c181d), Solid, QColor(0x8be3f0), QColor(0x8be3f0),
         {QColor(0x22353c), QColor(0xff9384), QColor(0x7fe0aa), QColor(0xefd28a),
          QColor(0x7fb8ff), QColor(0xd6a8ff), QColor(0x7fd4e6), QColor(0xd3dee0),
          QColor(0x93a6ab), QColor(0xffb3a8), QColor(0xa5efc5), QColor(0xf9e3ad),
          QColor(0xa9d0ff), QColor(0xe6c9ff), QColor(0xa8ebf7), QColor(0xffffff)}},
    }};
    return colours;
}

const std::array<Colours, 3> &days()
{
    static const std::array<Colours, 3> colours{{
        {QColor(0x1c1a18), QColor(0xfffefc), Solid, QColor(0x4a4239), QColor(0xc87900),
         {QColor(0x1c1a18), QColor(0xb02a17), QColor(0x1d6b38), QColor(0x7a4a00),
          QColor(0x1f5aa6), QColor(0x8232a8), QColor(0x0c5f69), QColor(0xe3dfd9),
          QColor(0x6b655d), QColor(0x98200f), QColor(0x12552a), QColor(0x6b3900),
          QColor(0x153f78), QColor(0x6b2690), QColor(0x07485a), QColor(0x3a3631)}},
        {QColor(0x131b38), QColor(0xfcfdff), Solid, QColor(0x26408f), QColor(0x26408f),
         {QColor(0x131b38), QColor(0xb0232a), QColor(0x156a45), QColor(0x7a4a00),
          QColor(0x1f55b5), QColor(0x7b35ab), QColor(0x0b5c7a), QColor(0xdbe2f0),
          QColor(0x5a678a), QColor(0x981a22), QColor(0x0c5535), QColor(0x6b3900),
          QColor(0x163c80), QColor(0x64278f), QColor(0x07465f), QColor(0x2b3557)}},
        {QColor(0x12262b), QColor(0xf8fcfc), Solid, QColor(0x0c5c69), QColor(0x0c5c69),
         {QColor(0x12262b), QColor(0xb3271a), QColor(0x0f6b41), QColor(0x7a4a00),
          QColor(0x0b5f91), QColor(0x8232a8), QColor(0x0c5c69), QColor(0xd9e5e7),
          QColor(0x476067), QColor(0x9c1f14), QColor(0x0b5a36), QColor(0x6b3900),
          QColor(0x074a73), QColor(0x6b2690), QColor(0x07485a), QColor(0x2c4248)}},
    }};
    return colours;
}

} // namespace

QColor Colours::own() const
{
    const bool night = contrast(ground, Qt::white) > contrast(ground, Qt::black);
    return mixed(ground, text, night ? 0.1 : 0.07);
}

QColor Colours::ofToken(Token token) const
{
    switch (token) {
    case Token::Word:
        return sixteen[12];
    case Token::Number:
        return sixteen[13];
    case Token::Text:
        return sixteen[14];
    default:
        return mixed(text, ground, 0.18);
    }
}

const Colours &Colours::of(Tint tint, bool night)
{
    return (night ? nights() : days())[static_cast<std::size_t>(tint)];
}
