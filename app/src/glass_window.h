#pragma once

#include <QList>
#include <QPointF>
#include <QQmlListProperty>
#include <QQuickItem>
#include <QRegion>

/// Lies behind everything in a window without a frame: blurs the desktop under
/// its panels, and moves and resizes the window where nothing else takes a press.
class Glass : public QQuickItem
{
    Q_OBJECT
    QML_ELEMENT
    /// Items with a `radius`.
    Q_PROPERTY(QQmlListProperty<QQuickItem> panels READ panels CONSTANT)
    /// Whether the desktop blurs. Without it the panels must be solid.
    Q_PROPERTY(bool blurred READ blurred NOTIFY blurredChanged)
    /// The window hangs from the upper edge of the screen. Nobody moves it, and
    /// it slides down and up.
    Q_PROPERTY(bool hangs READ hangs WRITE setHangs NOTIFY hangsChanged)
    /// The colours are those of the night. The glass of Windows follows them.
    Q_PROPERTY(bool night READ night WRITE setNight NOTIFY nightChanged)

public:
    explicit Glass(QQuickItem *parent = nullptr);

    QQmlListProperty<QQuickItem> panels() { return {this, &m_panels}; }
    /// Brings the window before the person, who wished it with this token.
    Q_INVOKABLE void raise(const QString &token);
    bool blurred() const { return m_blurred; }
    bool hangs() const { return m_hangs; }
    void setHangs(bool hangs);
    bool night() const { return m_night; }
    void setNight(bool night);
    /// The edges of the window that a press at a point pulls.
    Qt::Edges edgesAt(QPointF at) const;
    /// Where the desktop is blurred, in the units of the window.
    QRegion region() const;

Q_SIGNALS:
    void blurredChanged();
    void hangsChanged();
    void nightChanged();

protected:
    void componentComplete() override;
    void geometryChange(const QRectF &now, const QRectF &before) override;
    void itemChange(ItemChange change, const ItemChangeData &data) override;
    void updatePolish() override;
    void hoverMoveEvent(QHoverEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void mouseDoubleClickEvent(QMouseEvent *event) override;

private:
    void watch(QQuickItem *panel);

    QList<QQuickItem *> m_panels;
    bool m_blurred = false;
    bool m_hangs = false;
    bool m_night = false;
    bool m_wasNight = false;
    QRegion m_region;
    QPointF m_pressed;
};
