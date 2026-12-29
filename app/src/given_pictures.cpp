#include "given_pictures.h"

#include <QFile>
#include <QFileInfo>
#include <QImage>
#include <QImageReader>
#include <QUrl>

#include <array>

#include "words.h"

namespace {

/// Of a new file with this in it, or nothing.
template <typename Write>
QString saved(const core::Desk &desk, const Write &write)
{
    const QString path = toQt(desk.new_picture());
    QFile file(path);
    // It is there already, for the person only.
    if (path.isEmpty() || !file.open(QFile::WriteOnly | QFile::Truncate))
        return {};
    const bool whole = write(file) && file.flush();
    file.close();
    if (!whole)
        file.remove();
    return whole ? path : QString();
}

QString saved(const core::Desk &desk, const QImage &picture)
{
    // Small enough, and much sooner done than the smallest.
    constexpr int Quick = 90;
    return saved(desk, [&](QFile &file) { return picture.save(&file, "PNG", Quick); });
}

/// Whether Claude Code reads such a file itself.
bool isKnown(const QString &path)
{
    static const QStringList kinds{QStringLiteral("png"), QStringLiteral("jpg"), QStringLiteral("jpeg"),
                                   QStringLiteral("gif"), QStringLiteral("webp")};
    return kinds.contains(QFileInfo(path).suffix().toLower());
}

} // namespace

std::optional<QStringList> picturesIn(const QMimeData &data, const core::Desk &desk)
{
    QStringList files;
    for (const QUrl &address : data.urls()) {
        const QString path = address.toLocalFile();
        if (path.isEmpty() || !QFileInfo(path).isFile() || QImageReader::imageFormat(path).isEmpty()) {
            files.clear();
            break;
        }
        files += path;
    }
    if (!files.isEmpty()) {
        for (QString &path : files) {
            if (isKnown(path))
                continue;
            path = saved(desk, QImage(path));
            if (path.isEmpty())
                return std::nullopt;
        }
        return files;
    }
    // Cells of a table, for example, are copied as a picture of them, too.
    if (!data.hasImage() || !data.data(QStringLiteral("text/plain")).isEmpty())
        return files;
    const QByteArray ready = data.data(QStringLiteral("image/png"));
    const QString path = ready.isEmpty() ? saved(desk, qvariant_cast<QImage>(data.imageData()))
                                         : saved(desk, [&](QFile &file) { return file.write(ready) == ready.size(); });
    if (path.isEmpty())
        return std::nullopt;
    return QStringList{path};
}
