#include "row_painter.h"

#include <QMatrix4x4>
#include <QPainterPath>
#include <QQuickWindow>
#include <QSGClipNode>
#include <QSGGeometryNode>
#include <QSGTextNode>
#include <QSGVertexColorMaterial>

#include <cmath>
#include <vector>

#include "borders.h"
#include "underlines.h"

namespace {

/// Collects coloured triangles into one node.
class Shapes
{
public:
    void addRect(const QRectF &area, const QColor &colour, double strength = 1)
    {
        const Corner a = corner(area.topLeft(), colour, strength);
        const Corner b = corner(area.topRight(), colour, strength);
        const Corner c = corner(area.bottomLeft(), colour, strength);
        const Corner d = corner(area.bottomRight(), colour, strength);
        m_corners.insert(m_corners.end(), {a, b, c, c, b, d});
    }

    /// A line with soft edges. `soft` is the width of one pixel.
    void addLine(const QPolygonF &line, double width, double soft, const QColor &colour)
    {
        for (qsizetype index = 0; index + 1 < line.size(); ++index) {
            const QPointF from = line[index];
            const QPointF to = line[index + 1];
            const double length = std::hypot(to.x() - from.x(), to.y() - from.y());
            if (length <= 0)
                continue;
            const QPointF across(-(to.y() - from.y()) / length, (to.x() - from.x()) / length);
            const double inner = std::max(0.0, (width - soft) / 2);
            const double outer = (width + soft) / 2;
            const double edges[] = {-outer, -inner, inner, outer};
            const double strengths[] = {0, 1, 1, 0};
            for (int band = 0; band < 3; ++band) {
                const Corner a = corner(from + across * edges[band], colour, strengths[band]);
                const Corner b = corner(to + across * edges[band], colour, strengths[band]);
                const Corner c = corner(from + across * edges[band + 1], colour, strengths[band + 1]);
                const Corner d = corner(to + across * edges[band + 1], colour, strengths[band + 1]);
                m_corners.insert(m_corners.end(), {a, b, c, c, b, d});
            }
        }
    }

    /// A shape without dents. Its slanted edges are soft.
    void addFill(const QPolygonF &points, double soft, const QColor &colour)
    {
        for (qsizetype index = 1; index + 1 < points.size(); ++index) {
            m_corners.insert(m_corners.end(), {corner(points[0], colour, 1), corner(points[index], colour, 1),
                                               corner(points[index + 1], colour, 1)});
        }
        for (qsizetype index = 0; index < points.size(); ++index) {
            const QPointF from = points[index];
            const QPointF to = points[(index + 1) % points.size()];
            if (from.x() != to.x() && from.y() != to.y())
                addLine({from, to}, soft, soft, colour);
        }
    }

    QSGNode *node() const
    {
        if (m_corners.empty())
            return nullptr;
        auto *geometry = new QSGGeometry(QSGGeometry::defaultAttributes_ColoredPoint2D(),
                                         static_cast<int>(m_corners.size()));
        geometry->setDrawingMode(QSGGeometry::DrawTriangles);
        std::copy(m_corners.begin(), m_corners.end(), geometry->vertexDataAsColoredPoint2D());
        auto *node = new QSGGeometryNode;
        node->setGeometry(geometry);
        node->setMaterial(new QSGVertexColorMaterial);
        node->setFlags(QSGNode::OwnsGeometry | QSGNode::OwnsMaterial);
        return node;
    }

private:
    using Corner = QSGGeometry::ColoredPoint2D;

    static Corner corner(const QPointF &at, const QColor &colour, double strength)
    {
        const double alpha = colour.alphaF() * strength;
        const auto part = [alpha](int value) { return static_cast<uchar>(std::lround(value * alpha)); };
        Corner corner{};
        corner.set(static_cast<float>(at.x()), static_cast<float>(at.y()), part(colour.red()), part(colour.green()),
                   part(colour.blue()), part(255));
        return corner;
    }

    std::vector<Corner> m_corners;
};

} // namespace

RowPainter::RowPainter(QQuickWindow &window, const Style &style)
    : m_window(window)
    , m_style(style)
    , m_ratio(window.effectiveDevicePixelRatio())
{
}

QSGNode *RowPainter::paintGrounds(const RowLayout &row) const
{
    Shapes grounds;
    for (const RowLayout::Band &band : row.grounds())
        grounds.addRect(band.area, band.colour);
    return grounds.node();
}

QSGNode *RowPainter::paintLetters(const RowLayout &row) const
{
    auto *root = new QSGNode;
    const auto append = [root](QSGNode *node) {
        if (node)
            root->appendChildNode(node);
    };
    append(paintText(row));

    const auto colours = row.overlays();
    for (const RowLayout::Overlay &overlay : colours) {
        const RowLayout::Piece &piece = row.pieces()[overlay.piece];
        auto *clip = new QSGClipNode;
        clip->setIsRectangular(true);
        clip->setClipRect(overlay.area);
        auto *geometry = new QSGGeometry(QSGGeometry::defaultAttributes_Point2D(), 4);
        QSGGeometry::updateRectGeometry(geometry, overlay.area);
        clip->setGeometry(geometry);
        clip->setFlag(QSGNode::OwnsGeometry);
        QSGTextNode *text = m_window.createTextNode();
        // Selecting all of it is how Qt draws a whole text in another colour.
        text->setSelectionColor(Qt::transparent);
        text->setSelectionTextColor(overlay.colour);
        text->addTextLayout({piece.x, piece.y}, piece.text.get(), 0, static_cast<int>(piece.text->text().size()));
        clip->appendChildNode(text);
        append(clip);
    }
    append(paintBorders(row));
    return root;
}

QSGNode *RowPainter::paintText(const RowLayout &row) const
{
    if (row.pieces().empty())
        return nullptr;
    QSGTextNode *node = m_window.createTextNode();
    node->setColor(m_style.colours.text);
    for (const RowLayout::Piece &piece : row.pieces())
        node->addTextLayout({piece.x, piece.y}, piece.text.get());
    return node;
}

QSGNode *RowPainter::paintBorders(const RowLayout &row) const
{
    Shapes shapes;
    const int light = std::max(1, static_cast<int>(std::lround(m_ratio * 0.8)));
    const auto scaled = [this](const QPointF &point) { return point / m_ratio; };
    const auto allScaled = [&scaled](const QPolygonF &line) {
        QPolygonF points;
        for (const QPointF &point : line)
            points.append(scaled(point));
        return points;
    };
    const auto add = [&](const BorderShape &shape, const QColor &colour) {
        for (const BorderRect &rect : shape.rects)
            shapes.addRect({scaled(rect.area.topLeft()), scaled(rect.area.bottomRight())}, colour, rect.strength);
        for (const QPolygonF &line : shape.lines)
            shapes.addLine(allScaled(line), light / m_ratio, 1 / m_ratio, colour);
        for (const QPolygonF &fill : shape.fills)
            shapes.addFill(allScaled(fill), 1 / m_ratio, colour);
    };
    for (const RowLayout::Border &border : row.borders()) {
        // Whole pixels, and neighbours share their edge.
        const double left = std::round(border.cell * m_style.cell * m_ratio);
        const double right = std::round((border.cell + 1) * m_style.cell * m_ratio);
        add(borderShape(border.sign, {left, 0, right - left, std::round(m_style.line * m_ratio)}, light), border.colour);
    }
    const double thick = light / m_ratio;
    for (const RowLayout::Band &band : row.underlines()) {
        const QPointF start(band.area.left(), m_style.ascent + 3);
        const QRectF room(start * m_ratio, QPointF(band.area.right(), m_style.line) * m_ratio);
        add(underlineShape(band.line, room, light, m_style.cell * m_ratio), band.colour);
    }
    for (const RowLayout::Band &band : row.strikes())
        shapes.addRect({band.area.left(), std::round(m_style.ascent * 0.72), band.area.width(), thick}, band.colour);
    return shapes.node();
}

ScreenNode::ScreenNode()
    : m_own(new QSGNode)
    , m_grounds(new QSGNode)
    , m_letters(new QSGNode)
    , m_selection(new QSGNode)
    , m_found(new QSGNode)
    , m_frames(new QSGNode)
    , m_cursor(new QSGSimpleRectNode)
    , m_composing(new QSGTransformNode)
{
    appendChildNode(m_own);
    appendChildNode(m_pictures.layer(core::Layer::UnderGrounds));
    appendChildNode(m_grounds);
    appendChildNode(m_pictures.layer(core::Layer::UnderText));
    appendChildNode(m_letters);
    appendChildNode(m_pictures.layer(core::Layer::OverText));
    appendChildNode(m_selection);
    appendChildNode(m_found);
    appendChildNode(m_frames);
    appendChildNode(m_cursor);
    appendChildNode(m_composing);
}

void ScreenNode::begin()
{
    for (auto &[serial, placed] : m_rows)
        placed.used = false;
}

void ScreenNode::place(std::uint64_t serial, const RowLayout &row, const RowPainter &painter, double y)
{
    Placed &placed = m_rows[serial];
    const auto movable = [](QSGNode *parent, QSGNode *drawn) {
        auto *node = new QSGTransformNode;
        node->appendChildNode(drawn);
        parent->appendChildNode(node);
        return node;
    };
    if (!placed.letters) {
        placed.letters = movable(m_letters, painter.paintLetters(row));
        if (QSGNode *grounds = painter.paintGrounds(row))
            placed.grounds = movable(m_grounds, grounds);
    }
    placed.used = true;
    QMatrix4x4 matrix;
    matrix.translate(0, static_cast<float>(y));
    for (QSGTransformNode *node : {placed.letters, placed.grounds}) {
        if (node && node->matrix() != matrix)
            node->setMatrix(matrix);
    }
}

void ScreenNode::end()
{
    std::erase_if(m_rows, [](const auto &entry) {
        const Placed &placed = entry.second;
        if (placed.used)
            return false;
        // A node leaves its parent when it goes.
        delete placed.letters;
        delete placed.grounds;
        return true;
    });
}

void ScreenNode::setOwn(const QList<QRectF> &areas, const QColor &colour, double ratio)
{
    if (areas == m_ownAreas && colour == m_ownColour)
        return;
    m_ownAreas = areas;
    m_ownColour = colour;
    while (QSGNode *old = m_own->firstChild()) {
        m_own->removeChildNode(old);
        delete old;
    }
    // As round as everything that is held or marked in the window.
    constexpr double Round = 6;
    Shapes shapes;
    for (const QRectF &area : areas) {
        QPainterPath path;
        path.addRoundedRect(area, Round, Round);
        shapes.addFill(path.toFillPolygon(), 1 / ratio, colour);
    }
    if (QSGNode *node = shapes.node())
        m_own->appendChildNode(node);
}

/// Fills areas with one colour. The nodes of the last time are used again.
static void fill(QSGNode *parent, const QList<QRectF> &areas, const QColor &colour)
{
    QSGNode *node = parent->firstChild();
    for (const QRectF &area : areas) {
        if (!node) {
            node = new QSGSimpleRectNode;
            parent->appendChildNode(node);
        }
        auto *rectangle = static_cast<QSGSimpleRectNode *>(node);
        rectangle->setRect(area);
        rectangle->setColor(colour);
        node = node->nextSibling();
    }
    while (node) {
        QSGNode *next = node->nextSibling();
        parent->removeChildNode(node);
        delete node;
        node = next;
    }
}

void ScreenNode::setSelection(const QList<QRectF> &areas, const QColor &colour)
{
    fill(m_selection, areas, colour);
}

void ScreenNode::setFound(const QList<QRectF> &areas, const QList<QRectF> &current, const QColor &colour)
{
    QColor light = colour;
    light.setAlphaF(0.3F);
    fill(m_found, areas + current, light);
    constexpr double Thick = 2;
    QList<QRectF> lines;
    for (const QRectF &area : current) {
        lines += QRectF(area.left(), area.top(), area.width(), Thick);
        lines += QRectF(area.left(), area.bottom() - Thick, area.width(), Thick);
        lines += QRectF(area.left(), area.top() + Thick, Thick, area.height() - 2 * Thick);
        lines += QRectF(area.right() - Thick, area.top() + Thick, Thick, area.height() - 2 * Thick);
    }
    fill(m_frames, lines, colour);
}

void ScreenNode::setCursor(const QRectF &area, const QColor &colour)
{
    m_cursor->setRect(area);
    m_cursor->setColor(colour);
}

void ScreenNode::setComposing(std::initializer_list<QSGNode *> parts, const QPointF &at)
{
    while (QSGNode *old = m_composing->firstChild()) {
        m_composing->removeChildNode(old);
        delete old;
    }
    QMatrix4x4 matrix;
    matrix.translate(static_cast<float>(at.x()), static_cast<float>(at.y()));
    m_composing->setMatrix(matrix);
    for (QSGNode *part : parts) {
        if (part)
            m_composing->appendChildNode(part);
    }
}
