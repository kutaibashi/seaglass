#pragma once

#include <QColor>
#include <QRectF>
#include <QSGNode>
#include <QSGSimpleRectNode>

#include <cstdint>
#include <initializer_list>
#include <unordered_map>

#include "pictures.h"
#include "row_layout.h"

class QQuickWindow;

/// Turns the layout of a row into nodes for the graphics card.
class RowPainter
{
public:
    RowPainter(QQuickWindow &window, const Style &style);

    /// The coloured grounds of the cells, or null without any.
    QSGNode *paintGrounds(const RowLayout &row) const;
    /// Everything over the grounds.
    QSGNode *paintLetters(const RowLayout &row) const;

private:
    QSGNode *paintText(const RowLayout &row) const;
    QSGNode *paintBorders(const RowLayout &row) const;

    QQuickWindow &m_window;
    const Style &m_style;
    /// Pixels of the screen for one unit of length.
    double m_ratio;
};

/// All rows of a screen. A row that only moved keeps its nodes.
class ScreenNode : public QSGNode
{
public:
    ScreenNode();

    void begin();
    void place(std::uint64_t serial, const RowLayout &row, const RowPainter &painter, double y);
    /// Removes the rows that were not placed since `begin`.
    void end();
    /// The bands behind what the person said.
    void setOwn(const QList<QRectF> &areas, const QColor &colour, double ratio);
    void setSelection(const QList<QRectF> &areas, const QColor &colour);
    /// Marks what was found. The current one has a frame around it.
    void setFound(const QList<QRectF> &areas, const QList<QRectF> &current, const QColor &colour);
    /// An empty area hides the cursor.
    void setCursor(const QRectF &area, const QColor &colour);
    void setPictures(QQuickWindow &window, const QList<ShownPicture> &pictures, const Images &images)
    {
        m_pictures.show(window, pictures, images);
    }
    /// Text drawn over the screen at a point. Takes the nodes; some may be null.
    void setComposing(std::initializer_list<QSGNode *> parts, const QPointF &at);

private:
    struct Placed
    {
        QSGTransformNode *letters = nullptr;
        /// Null when no cell has a ground.
        QSGTransformNode *grounds = nullptr;
        bool used = false;
    };
    std::unordered_map<std::uint64_t, Placed> m_rows;
    QSGNode *m_own;
    QList<QRectF> m_ownAreas;
    QColor m_ownColour;
    /// Apart from the letters, because a picture may lie between them.
    QSGNode *m_grounds;
    QSGNode *m_letters;
    PictureNodes m_pictures;
    /// Over the letters, so that a coloured ground does not hide it.
    QSGNode *m_selection;
    QSGNode *m_found;
    QSGNode *m_frames;
    QSGSimpleRectNode *m_cursor;
    QSGTransformNode *m_composing;
};
