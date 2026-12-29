#include "pictures.h"

#include <QQuickWindow>
#include <QSGImageNode>
#include <QSGTexture>

#include <algorithm>

std::optional<ShownPicture> cropped(const ShownPicture &picture, const QRectF &room)
{
    const QRectF area = picture.area.intersected(room);
    if (area.isEmpty())
        return std::nullopt;
    const double across = picture.part.width() / picture.area.width();
    const double down = picture.part.height() / picture.area.height();
    ShownPicture left = picture;
    left.area = area;
    left.part = {picture.part.left() + (area.left() - picture.area.left()) * across,
                 picture.part.top() + (area.top() - picture.area.top()) * down, area.width() * across, area.height() * down};
    return left;
}

PictureNodes::PictureNodes()
    : m_layers{new QSGNode, new QSGNode, new QSGNode}
{
}

// The nodes don't own their textures, and don't use them while they go away.
PictureNodes::~PictureNodes() = default;

void PictureNodes::show(QQuickWindow &window, const QList<ShownPicture> &pictures, const Images &images)
{
    if (pictures == m_shown)
        return;
    m_shown = pictures;
    for (QSGNode *layer : m_layers) {
        while (QSGNode *old = layer->firstChild()) {
            layer->removeChildNode(old);
            delete old;
        }
    }
    std::erase_if(m_textures, [&](const auto &entry) {
        return std::ranges::none_of(pictures, [&](const ShownPicture &shown) { return shown.image == entry.first; });
    });
    for (const ShownPicture &shown : pictures) {
        const auto image = images.find(shown.image);
        if (image == images.end())
            continue;
        std::unique_ptr<QSGTexture> &texture = m_textures[shown.image];
        if (!texture)
            texture.reset(window.createTextureFromImage(image->second, QQuickWindow::TextureHasMipmaps));
        if (!texture)
            continue;
        QSGImageNode *node = window.createImageNode();
        node->setTexture(texture.get());
        node->setOwnsTexture(false);
        node->setFiltering(QSGTexture::Linear);
        node->setMipmapFiltering(QSGTexture::Linear);
        node->setRect(shown.area);
        node->setSourceRect(shown.part);
        layer(shown.layer)->appendChildNode(node);
    }
}
