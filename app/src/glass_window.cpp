#include "glass_window.h"

#include "desktop_glass.h"
#include "one_window.h"

#include <QGuiApplication>
#include <QQuickWindow>
#include <QStyleHints>

#include <algorithm>
#include <cmath>
#include <utility>

namespace {

/// How near the edge of the window a press resizes it.
constexpr double Edge = 6;
/// How near a corner it pulls both edges.
constexpr double Corner = 24;

Qt::CursorShape shapeFor(Qt::Edges edges)
{
    if (edges == (Qt::LeftEdge | Qt::TopEdge) || edges == (Qt::RightEdge | Qt::BottomEdge))
        return Qt::SizeFDiagCursor;
    if (edges == (Qt::RightEdge | Qt::TopEdge) || edges == (Qt::LeftEdge | Qt::BottomEdge))
        return Qt::SizeBDiagCursor;
    if (edges & (Qt::LeftEdge | Qt::RightEdge))
        return Qt::SizeHorCursor;
    return edges ? Qt::SizeVerCursor : Qt::ArrowCursor;
}

/// The whole units that lie inside a rounded rectangle. The blur only knows
/// whole units, and one that stuck out of the curve would show as a step.
QRegion inside(const QRectF &area, double radius)
{
    // A centred panel may start at a fraction.
    constexpr double Slack = 0.01;
    QRegion region;
    const int bottom = static_cast<int>(std::floor(area.bottom() + Slack));
    for (int y = static_cast<int>(std::ceil(area.top() - Slack)); y < bottom; ++y) {
        const double nearest = std::min(y - area.top(), area.bottom() - (y + 1));
        const double up = std::clamp(radius - nearest, 0.0, radius);
        const double inset = radius - std::sqrt(radius * radius - up * up);
        const int left = static_cast<int>(std::ceil(area.left() + inset - Slack));
        const int right = static_cast<int>(std::floor(area.right() - inset + Slack));
        if (right > left)
            region += QRect(left, y, right - left, 1);
    }
    return region;
}

} // namespace

Glass::Glass(QQuickItem *parent)
    : QQuickItem(parent)
{
    setAcceptedMouseButtons(Qt::LeftButton);
    setAcceptHoverEvents(true);
}

Qt::Edges Glass::edgesAt(QPointF at) const
{
    const QQuickWindow *own = window();
    if (m_hangs || !own || own->visibility() == QWindow::Maximized || own->visibility() == QWindow::FullScreen)
        return {};
    const double left = at.x();
    const double top = at.y();
    const double right = width() - left;
    const double bottom = height() - top;
    if (std::min({left, top, right, bottom}) > Edge)
        return {};
    Qt::Edges edges;
    edges.setFlag(Qt::LeftEdge, left <= Corner);
    edges.setFlag(Qt::RightEdge, right <= Corner);
    edges.setFlag(Qt::TopEdge, top <= Corner);
    edges.setFlag(Qt::BottomEdge, bottom <= Corner);
    return edges;
}

QRegion Glass::region() const
{
    QRegion region;
    for (const QQuickItem *panel : m_panels) {
        if (!panel->isVisible() || panel->width() <= 0 || panel->height() <= 0)
            continue;
        const double radius = panel->property("radius").toDouble();
        region += inside(panel->mapRectToScene(panel->boundingRect()), radius);
    }
    return region;
}

void Glass::componentComplete()
{
    QQuickItem::componentComplete();
    for (QQuickItem *panel : std::as_const(m_panels))
        watch(panel);
    polish();
}

void Glass::setHangs(bool hangs)
{
    if (hangs == m_hangs)
        return;
    m_hangs = hangs;
    if (hangs && window())
        DesktopGlass::hang(window());
    Q_EMIT hangsChanged();
}

void Glass::setNight(bool night)
{
    if (night == m_night)
        return;
    m_night = night;
    polish();
    Q_EMIT nightChanged();
}

void Glass::raise(const QString &token)
{
    if (window())
        OneWindow::raise(window(), token);
}

void Glass::watch(QQuickItem *panel)
{
    connect(panel, &QQuickItem::xChanged, this, &QQuickItem::polish);
    connect(panel, &QQuickItem::yChanged, this, &QQuickItem::polish);
    connect(panel, &QQuickItem::widthChanged, this, &QQuickItem::polish);
    connect(panel, &QQuickItem::heightChanged, this, &QQuickItem::polish);
    connect(panel, &QQuickItem::visibleChanged, this, &QQuickItem::polish);
}

void Glass::geometryChange(const QRectF &now, const QRectF &before)
{
    QQuickItem::geometryChange(now, before);
    polish();
}

void Glass::itemChange(ItemChange change, const ItemChangeData &data)
{
    if (change == ItemSceneChange && data.window)
        connect(data.window, &QWindow::visibilityChanged, this, &QQuickItem::polish);
    if (change == ItemSceneChange && data.window && m_hangs)
        DesktopGlass::hang(data.window);
    QQuickItem::itemChange(change, data);
}

void Glass::updatePolish()
{
    const bool blurred = DesktopGlass::blurs();
    if (blurred != m_blurred) {
        m_blurred = blurred;
        Q_EMIT blurredChanged();
    }
    QRegion now = region();
    if (!window() || (now == m_region && m_night == m_wasNight))
        return;
    m_region = std::move(now);
    m_wasNight = m_night;
    DesktopGlass::blur(window(), m_region, m_night);
}

void Glass::hoverMoveEvent(QHoverEvent *event)
{
    setCursor(shapeFor(edgesAt(event->position())));
}

void Glass::mousePressEvent(QMouseEvent *event)
{
    m_pressed = event->position();
    if (const Qt::Edges edges = edgesAt(m_pressed))
        window()->startSystemResize(edges);
}

void Glass::mouseMoveEvent(QMouseEvent *event)
{
    // Not at the press, which may be the first of two.
    const double moved = (event->position() - m_pressed).manhattanLength();
    if (!m_hangs && !edgesAt(m_pressed) && moved >= QGuiApplication::styleHints()->startDragDistance())
        window()->startSystemMove();
}

void Glass::mouseDoubleClickEvent(QMouseEvent *event)
{
    if (m_hangs || edgesAt(event->position()))
        return;
    if (window()->visibility() == QWindow::Maximized)
        window()->showNormal();
    else
        window()->showMaximized();
}
