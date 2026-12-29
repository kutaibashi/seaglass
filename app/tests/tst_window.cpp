#include <QGuiApplication>
#include <QInputMethodEvent>
#include <QTest>

#include "colours.h"
#include "desk.h"
#include "interface.h"

class WindowTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void theBarShowsWhoWaitsElsewhere()
    {
        // The first one asks, and works on after a letter.
        const Home home("[ -e second ] && exec sleep 9; : > second; stty raw -echo\n"
                        "printf '\\033]2;my <b>work</b>\\033\\\\'; head -c1 > /dev/null\n"
                        "printf '\\033]7501;state=blocked:app=claude-code\\033\\\\'; head -c1 > /dev/null\n"
                        "printf '\\033]7501;state=working:app=claude-code\\033\\\\'; sleep 9");
        const Desk desk;
        QVERIFY(desk.view && desk.glass);
        QVERIFY(desk.says(QStringLiteral("Search or run anything")));
        QTRY_COMPARE(desk.window->title(), QStringLiteral("my <b>work</b>"));
        const int asks = desk.workspace->focused();
        const QColor quiet = desk.colourOf("bar");
        QTest::keyClick(desk.window, Qt::Key_A);
        QTRY_COMPARE(desk.workspace->waitingCount(), 1);
        // It is before the eyes of the person, who needs no bar for it.
        QVERIFY(desk.says(QStringLiteral("Search or run anything")));
        QCOMPARE(desk.colourOf("bar"), quiet);
        QVERIFY(!desk.item("openSearch")->isVisible());
        desk.workspace->act(Workspace::Act::NewSession);
        QVERIFY(desk.says(QStringLiteral("Claude needs you")));
        QCOMPARE(desk.colourOf("bar"), QColor(0xffb52e));
        // The search has a button while the bar speaks.
        desk.click(desk.item("openSearch"));
        QTRY_VERIFY(desk.item("palette")->isVisible());
        QTest::keyClick(desk.window, Qt::Key_Escape);
        desk.click(desk.item("goThere"));
        QTRY_COMPARE(desk.workspace->focused(), asks);
        QVERIFY(desk.says(QStringLiteral("Search or run anything")));
        // The mouse is over it now.
        QCOMPARE(desk.colourOf("bar").rgb(), quiet.rgb());
    }

    void dayAndNightReachEverything()
    {
        // The program hears of it, too.
        const Home home("stty raw -echo; printf '\\033[?2031h'; exec cat -v");
        Desk desk;
        QVERIFY(desk.view && desk.glass);
        QVERIFY(desk.view->property("night").toBool());
        // Nothing blurs here, so nothing may shine through.
        QCOMPARE(desk.colourOf("panel"), Colours::of(Tint::Smoke, true).ground);
        QTest::qWait(100);
        desk.look()->setProperty("night", false);
        QVERIFY(QTest::qWaitFor([&] {
            const RowLayout *row = desk.view->rowAt(0);
            return row && row->shownOrder().contains(QStringLiteral("[?997;2n"));
        }, 3000));
        QCOMPARE(desk.colourOf("panel"), Colours::of(Tint::Smoke, false).ground);
        const RowLayout *row = desk.view->rowAt(0);
        QCOMPARE(row->pieces().front().text->formats().constFirst().format.foreground().color(), Colours::of(Tint::Smoke, false).text);
    }

    void theGapsMoveAndTheEdgesResize()
    {
        const Home home("sleep 9");
        const Desk desk;
        QVERIFY(desk.view && desk.glass);
        const double wide = desk.window->width();
        const double high = desk.window->height();
        const Glass &glass = *desk.glass;
        QCOMPARE(glass.edgesAt({2, high / 2}), Qt::Edges(Qt::LeftEdge));
        QCOMPARE(glass.edgesAt({wide - 2, high - 2}), Qt::RightEdge | Qt::BottomEdge);
        // Near a corner, both edges are meant.
        QCOMPARE(glass.edgesAt({2, 15}), Qt::LeftEdge | Qt::TopEdge);
        QCOMPARE(glass.edgesAt({10, high / 2}), Qt::Edges());
        desk.window->showMaximized();
        QCOMPARE(glass.edgesAt({2, high / 2}), Qt::Edges());
    }

    void composedTextLeavesTheLineReadable()
    {
        // In an English line the next letters come on the right, in an Arabic one on the left.
        for (const auto &[prompt, right] : {std::pair("your name: ", false), std::pair("اكتب اسمك هنا ", true)}) {
            const Home home(QByteArray("printf '\\033[?25l") + prompt + "'; sleep 9");
            const Desk desk;
            QVERIFY(desk.view && desk.glass);
            QVERIFY(QTest::qWaitFor([&] {
                return desk.view->rowAt(0) && !desk.view->rowAt(0)->shownOrder().trimmed().isEmpty();
            }, 3000));
            QInputMethodEvent composing(QStringLiteral("مرحبا"), {});
            QCoreApplication::sendEvent(desk.view, &composing);
            const double cursor = desk.view->rowAt(0)->cursorX(int(QString::fromUtf8(prompt).size()));
            const QRectF area = desk.view->composingArea();
            QVERIFY(area.width() > 0);
            QVERIFY(qAbs((right ? area.right() : area.left()) - cursor) <= 2);
        }
    }

    void theWindowIsOnePieceOfGlass()
    {
        const Home home("sleep 9");
        const Desk desk;
        QVERIFY(desk.view && desk.glass);
        const QRect whole(QPoint(), desk.window->size());
        const QRegion region = desk.glass->region();
        QCOMPARE(region.boundingRect(), whole);
        QVERIFY(!region.contains(QPoint(1, 1)) && region.contains(whole.center()));
        // The blur comes in whole units. A step outside the curve would show.
        const double radius = desk.item("body")->property("radius").toDouble();
        QCOMPARE(radius, 14.0);
        for (const QRect &part : region) {
            if (part.bottom() >= radius)
                continue;
            for (const double y : {double(part.top()), double(part.top() + part.height())})
                QVERIFY(QLineF({radius, radius}, {double(part.left()), y}).length() <= radius + 0.01);
        }
        // Where it fills the screen, it has no corners.
        desk.window->showMaximized();
        QTRY_COMPARE(desk.item("body")->property("radius").toDouble(), 0.0);
        QTRY_VERIFY(desk.glass->region().contains(QPoint(0, 0)));
    }

    void theBarFindsRoomInAnyWindow()
    {
        const Home home("sleep 9");
        const Desk desk;
        QVERIFY(desk.view && desk.glass);
        const auto area = [&](const char *name) {
            const QQuickItem *item = desk.item(name);
            return item->mapRectToScene(item->boundingRect());
        };
        QVERIFY(qAbs(area("bar").center().x() - desk.window->width() / 2.0) < 1);
        desk.window->resize(400, 300);
        QTRY_VERIFY(area("bar").right() < area("toggleSidebar").left());
        QVERIFY(area("bar").left() >= 10 && area("bar").width() > 120);
    }

    void aPressOnTheRimOfThePanelDoesNotMoveTheWindow()
    {
        const Home home("sleep 9");
        const Desk desk;
        QVERIFY(desk.view && desk.glass);
        const QQuickItem *panel = desk.item("panel");
        const QPointF rim = panel->mapToScene({4, panel->height() / 2});
        QTest::mousePress(desk.window, Qt::LeftButton, {}, rim.toPoint());
        QVERIFY(desk.window->mouseGrabberItem() != desk.glass);
        QTest::mouseRelease(desk.window, Qt::LeftButton, {}, rim.toPoint());
        QTest::mousePress(desk.window, Qt::LeftButton, {}, {10, desk.window->height() / 2});
        QCOMPARE(desk.window->mouseGrabberItem(), desk.glass);
        QTest::mouseRelease(desk.window, Qt::LeftButton, {}, {10, desk.window->height() / 2});
        QVERIFY(desk.view->hasActiveFocus());
    }

    /// Last, because the language stays.
    void theWindowSpeaksArabic()
    {
        prepareInterface(*qGuiApp, QLocale(QLocale::Arabic, QLocale::Syria));
        const Home home("printf '\\033]7501;state=blocked:app=claude-code\\033\\\\'; sleep 9");
        const Desk desk;
        QVERIFY(desk.view && desk.glass);
        // The mark in front makes it an Arabic sentence, though its first letter is Latin.
        desk.workspace->act(Workspace::Act::NewSession);
        desk.workspace->act(Workspace::Act::NewSession);
        QVERIFY(desk.says(QStringLiteral("جلستان تنتظرانك")));
        desk.workspace->close(desk.workspace->rows()->rows()[1].id);
        QVERIFY(desk.says(QStringLiteral("\u200fClaude ينتظرك")));
        // The buttons change sides, the terminal does not.
        const QQuickItem *close = desk.item("closeWindow");
        QVERIFY(close->mapToScene(QPointF()).x() < 100);
    }
};

QTEST_MAIN(WindowTest)
#include "tst_window.moc"
