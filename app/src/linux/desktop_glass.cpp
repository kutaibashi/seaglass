#include "desktop_glass.h"

#include <KWindowEffects>

#include <QRegion>

bool DesktopGlass::blurs()
{
    return KWindowEffects::isEffectAvailable(KWindowEffects::BlurBehind);
}

void DesktopGlass::prepare(QWindow *)
{
}

void DesktopGlass::blur(QWindow *window, const QRegion &region, bool)
{
    KWindowEffects::enableBlurBehind(window, !region.isEmpty(), region);
}

void DesktopGlass::hang(QWindow *window)
{
    KWindowEffects::slideWindow(window, KWindowEffects::TopEdge);
}
