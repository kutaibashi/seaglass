#pragma once

class QRegion;
class QWindow;

/// What the desktop does for a window of glass. Every system has its own part.
namespace DesktopGlass
{

/// Whether the desktop blurs what lies behind a window.
bool blurs();
/// Once the window is there, before it is seen.
void prepare(QWindow *window);
/// Blurs the desktop there, darker in the night where the desktop has a say.
void blur(QWindow *window, const QRegion &region, bool night);
/// The window hangs from the upper edge of the screen.
void hang(QWindow *window);

} // namespace DesktopGlass
