#pragma once

#include <QImage>
#include <QList>
#include <QRectF>
#include <QSGNode>

#include <array>
#include <cstdint>
#include <memory>
#include <optional>
#include <unordered_map>

#include "bridge/src/lib.rs.h"

class QQuickWindow;
class QSGTexture;

/// A picture a program put on the screen, where it is drawn.
struct ShownPicture
{
    /// The number of its image.
    std::uint64_t image = 0;
    core::Layer layer = core::Layer::OverText;
    QRectF area;
    /// The part of the image to show, in its own pixels.
    QRectF part;
    bool operator==(const ShownPicture &) const = default;
};

using Images = std::unordered_map<std::uint64_t, QImage>;

/// What is left of a picture inside `room`. Nothing when it is all outside.
std::optional<ShownPicture> cropped(const ShownPicture &picture, const QRectF &room);

/// The pictures of a screen on the graphics card.
class PictureNodes
{
public:
    PictureNodes();
    ~PictureNodes();
    Q_DISABLE_COPY_MOVE(PictureNodes)

    /// Holds the pictures of one layer. Its owner is the scene it is put into.
    QSGNode *layer(core::Layer layer) const { return m_layers[static_cast<std::size_t>(layer)]; }
    void show(QQuickWindow &window, const QList<ShownPicture> &pictures, const Images &images);

private:
    std::array<QSGNode *, 3> m_layers;
    QList<ShownPicture> m_shown;
    std::unordered_map<std::uint64_t, std::unique_ptr<QSGTexture>> m_textures;
};
