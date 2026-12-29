#pragma once

#include <QKeyEvent>

#include "bridge/src/lib.rs.h"

/// A Qt key event as the core wants it. Nothing is remembered between events,
/// so no modifier can get stuck when the layout changes.
core::KeyPress keyPress(const QKeyEvent &event);

/// What a key does in the window, by its place, so it is the same in every
/// layout. Without a desk, the usual keys count.
core::ActKind actOf(const core::KeyPress &press, const core::Desk *desk);

/// Whether the key only changes others, such as Shift.
bool isModifier(const core::KeyPress &press);
