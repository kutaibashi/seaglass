#include <QGuiApplication>
#include <QPainter>
#include <QPixmap>
#include <QRasterWindow>

/// What lies behind a window that is being photographed: a picture, a colour
/// or stripes. See tools/hidden-screen.sh.
class Backdrop : public QRasterWindow
{
public:
    explicit Backdrop(const QString &back)
        : m_back(back)
        , m_picture(isColour() ? QPixmap() : QPixmap(back))
    {
        setFlag(Qt::WindowStaysOnBottomHint);
    }

protected:
    void paintEvent(QPaintEvent *) override
    {
        QPainter painter(this);
        const QRect all(QPoint(), size());
        painter.fillRect(all, isColour() ? QColor(m_back) : QColor(Qt::white));
        if (!m_picture.isNull()) {
            painter.setRenderHint(QPainter::SmoothPixmapTransform);
            QRect area(QPoint(), m_picture.size().scaled(size(), Qt::KeepAspectRatioByExpanding));
            area.moveCenter(all.center());
            painter.drawPixmap(area, m_picture);
        } else if (m_back == QLatin1StringView("stripes")) {
            for (int x = 0; x < width(); x += 32)
                painter.fillRect(x, 0, 16, height(), Qt::black);
        }
    }

private:
    bool isColour() const { return m_back.startsWith(QLatin1Char('#')); }

    QString m_back;
    QPixmap m_picture;
};

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    Backdrop backdrop(QGuiApplication::arguments().value(1));
    backdrop.showFullScreen();
    return QGuiApplication::exec();
}
