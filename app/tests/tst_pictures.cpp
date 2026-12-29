#include <QQuickWindow>
#include <QTemporaryDir>
#include <QTest>

#include "pictures.h"
#include "terminal_view.h"

namespace {

/// One pixel of a colour, as a program sends it: red, green and blue.
const QByteArray Red = "/wAA";
const QByteArray Green = "AP8A";

QByteArray picture(const QByteArray &pixel, const QByteArray &how)
{
    return "\x1b_Ga=T,q=2,f=24,s=1,v=1," + how + ';' + pixel + "\x1b\\";
}

/// A window with a session that prints something and then runs a script.
class Screen
{
public:
    explicit Screen(const QByteArray &output, const QString &then = QStringLiteral("sleep 20"))
    {
        QFile file(path("output"));
        if (file.open(QFile::WriteOnly))
            file.write(output);
        file.close();
        const QString script = QStringLiteral("stty raw -echo; cd '%1'; cat output; %2");
        view.setProperty("program", QStringList{QStringLiteral("/bin/sh"), QStringLiteral("-c"), script.arg(m_folder.path(), then)});
        view.setSize({800, 300});
        window.setColor(Qt::black);
        window.resize(800, 300);
        view.setParentItem(window.contentItem());
        static_cast<QQmlParserStatus &>(view).componentComplete();
        window.show();
    }
    QString path(const char *name) const { return m_folder.filePath(QString::fromUtf8(name)); }
    /// Waits for so many pictures.
    bool shows(qsizetype pictures) const
    {
        return QTest::qWaitFor([&] { return view.pictures().size() == pictures; }, 3000);
    }
    /// The colour in the middle of a cell.
    QColor at(int row, int cell)
    {
        const QImage seen = window.grabWindow();
        const QSizeF size = view.cellSize();
        return seen.pixelColor((QPointF((cell + 0.5) * size.width(), (row + 0.5) * size.height()) * seen.devicePixelRatio()).toPoint());
    }
    /// Whether a cell has one colour and no letter.
    bool isPlain(int row, int cell)
    {
        const QImage seen = window.grabWindow();
        const QSizeF size = view.cellSize() * seen.devicePixelRatio();
        const QImage part = seen.copy(
            QRectF(cell * size.width(), row * size.height(), size.width(), size.height()).toRect().adjusted(1, 1, -1, -1));
        for (int y = 0; y < part.height(); ++y) {
            for (int x = 0; x < part.width(); ++x) {
                if (part.pixel(x, y) != part.pixel(0, 0))
                    return false;
            }
        }
        return true;
    }

private:
    QTemporaryDir m_folder;

public:
    QQuickWindow window;
    TerminalView view;
};

} // namespace

class PicturesTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void theWordsOfThePersonLieOnOneBand()
    {
        const QByteArray own = "\x1b[48;2;50;50;50m";
        Screen screen("one\r\n\r\n" + own + "\xe2\x9d\xaf first\x1b[K\r\n  second\x1b[K\x1b[m\r\n\r\nthree\r\n" + own
                      + "\xe2\x9d\xaf again\x1b[K\x1b[m\r\n");
        QVERIFY(QTest::qWaitFor([&] { return screen.view.property("filled").toDouble() >= 7 * screen.view.cellSize().height(); }, 3000));
        QCOMPARE(screen.view.ownAreas(), QList<QRectF>());
        QVERIFY(screen.view.setProperty("claude", true));
        const double line = screen.view.cellSize().height();
        const QList<QRectF> areas = screen.view.ownAreas();
        QCOMPARE(areas.size(), 2);
        // Two lines are one band, a little larger than its text on every side.
        QCOMPARE(areas[0], QRectF(-10, 2 * line - 4, 820, 2 * line + 8));
        QCOMPARE(areas[1], QRectF(-10, 6 * line - 4, 820, line + 8));
        QVERIFY(screen.view.setProperty("claude", false));
        QCOMPARE(screen.view.ownAreas(), QList<QRectF>());
    }

    void aPictureIsDrawnWhereTheProgramPutIt()
    {
        Screen screen("\x1b[2;3H" + picture(Red, "i=7,c=4,r=2"),
                      QStringLiteral("while [ ! -e go ]; do sleep 0.02; done; printf '\\033_Ga=d,d=I,i=7\\033\\\\'; sleep 20"));
        QVERIFY(screen.shows(1));
        const QSizeF cell = screen.view.cellSize();
        const QRectF area = screen.view.pictures().constFirst().area;
        // The program counts in whole pixels, and a cell is a little more or less.
        const QRectF wanted(2 * cell.width(), cell.height(), 4 * cell.width(), 2 * cell.height());
        QVERIFY(qAbs(area.left() - wanted.left()) < 0.01 && qAbs(area.right() - wanted.right()) < 0.01);
        QVERIFY(qAbs(area.top() - wanted.top()) < 0.01 && qAbs(area.bottom() - wanted.bottom()) < 0.01);
        QCOMPARE(screen.at(1, 2), QColor(Qt::red));
        QCOMPARE(screen.at(2, 5), QColor(Qt::red));
        QCOMPARE(screen.at(1, 1), QColor(Qt::black));
        QCOMPARE(screen.at(2, 6), QColor(Qt::black));
        QCOMPARE(screen.at(0, 3), QColor(Qt::black));
        QFile go(screen.path("go"));
        QVERIFY(go.open(QFile::WriteOnly));
        QVERIFY(screen.shows(0));
        QCOMPARE(screen.at(1, 2), QColor(Qt::black));
    }

    void aPictureLiesOverOrUnderTheText()
    {
        // Each on a row of its own. Grounds are not drawn without a graphics
        // card; tour.cpp looks at those.
        Screen screen(picture(Red, "c=2,r=1,C=1") + "M\r\n" + picture(Green, "c=2,r=1,C=1,z=-1") + "M\r\n"
                      + picture(Red, "c=2,r=1,C=1,z=-2000000000") + "M");
        QVERIFY(screen.shows(3));
        QCOMPARE(screen.at(0, 1), QColor(Qt::red));
        QCOMPARE(screen.at(1, 1), QColor(Qt::green));
        QCOMPARE(screen.at(2, 1), QColor(Qt::red));
        QVERIFY(screen.isPlain(0, 0));
        QVERIFY(!screen.isPlain(1, 0));
        QVERIFY(!screen.isPlain(2, 0));
    }

    void whatIsBehindShowsThroughAPicture()
    {
        // Red at half its strength.
        Screen screen("\x1b_Ga=T,q=2,f=32,s=1,v=1,c=2,r=1;/wAAgA==\x1b\\");
        QVERIFY(screen.shows(1));
        const QColor seen = screen.at(0, 0);
        QVERIFY2(qAbs(seen.red() - 128) < 4 && seen.green() == 0 && seen.blue() == 0, qPrintable(seen.name()));
    }

    void aPictureEndsWhereTheTextEnds()
    {
        const ShownPicture whole{7, core::Layer::OverText, {-10, 20, 40, 40}, {100, 0, 80, 20}};
        const auto left = cropped(whole, {0, 0, 100, 50});
        QVERIFY(left.has_value());
        QCOMPARE(left->area, QRectF(0, 20, 30, 30));
        QCOMPARE(left->part, QRectF(120, 0, 60, 15));
        QCOMPARE(cropped(whole, {-50, 0, 200, 200}), whole);
        QCOMPARE(cropped(whole, {0, 0, 100, 20}), std::nullopt);
    }

    void programsLearnHowBigACellIs()
    {
        // Pictures are made to fit it.
        Screen screen("", QStringLiteral("stty min 0 time 20; printf '\\033[16t'; dd bs=64 count=1 2> /dev/null | tr -d '\\033'; sleep 20"));
        const double ratio = screen.window.effectiveDevicePixelRatio();
        const QSizeF cell = screen.view.cellSize() * ratio;
        const QString wanted = QStringLiteral("[6;%1;%2t").arg(qRound(cell.height())).arg(qRound(cell.width()));
        const auto first = [&] { return screen.view.rowAt(0) ? screen.view.rowAt(0)->shownOrder().trimmed() : QString(); };
        QTRY_COMPARE(first(), wanted);
    }
};

QTEST_MAIN(PicturesTest)
#include "tst_pictures.moc"
