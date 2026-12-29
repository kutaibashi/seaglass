#pragma once

#include "borders.h"
#include "bridge/src/lib.rs.h"

/// The line under some cells. All sizes are in pixels of the screen. `room`
/// goes from the top of a single line to the end of the row, `light` is how
/// thick a line is and `cell` how wide a cell. Two pieces of a line that touch
/// look like one.
BorderShape underlineShape(core::Underline kind, const QRectF &room, int light, double cell);
