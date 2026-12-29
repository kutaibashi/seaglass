#include <QGuiApplication>
#include <QSet>
#include <QTest>

#include <algorithm>
#include <cmath>

#include "desk.h"
#include "interface.h"

namespace {

/// A shell that tells how it stands when a letter arrives.
constexpr const char *Teller = R"(stty raw -echo
printf ready
while :; do
  case $(head -c1) in
    w) printf '\033]7501;state=working:app=claude-code\033\\' ;;
    b) printf '\033]7501;state=blocked:app=claude-code\033\\' ;;
    r) set -m; sleep 30 ;;
    *) break ;;
  esac
done
)";

QRectF areaOf(const QQuickItem *item)
{
    return item->mapRectToScene(item->boundingRect());
}

qsizetype shownRows(const Desk &desk)
{
    const auto rows = desk.all("sessionRow") + desk.all("projectRow");
    return std::ranges::count_if(rows, [](const QQuickItem *row) { return row->isVisible(); });
}

double brightness(const QColor &colour)
{
    const auto part = [](double value) { return value <= 0.04045 ? value / 12.92 : std::pow((value + 0.055) / 1.055, 2.4); };
    return 0.2126 * part(colour.redF()) + 0.7152 * part(colour.greenF()) + 0.0722 * part(colour.blueF());
}

double contrast(const QColor &one, const QColor &other)
{
    const double a = brightness(one);
    const double b = brightness(other);
    return (std::max(a, b) + 0.05) / (std::min(a, b) + 0.05);
}

} // namespace

class StageTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void upToFourFillTheStage()
    {
        const Home home;
        const Desk desk;
        desk.window->resize(1300, 800);
        const QQuickItem *stage = desk.item("stage");
        const QQuickItem *side = desk.item("sidebar");
        QTRY_COMPARE(stage->width(), 1300.0 - 10 * 3 - 272);
        QCOMPARE(areaOf(side), QRectF(10, 52, 272, 800 - 52 - 10));
        QCOMPARE(areaOf(stage), QRectF(292, 52, 1300 - 292 - 10, 800 - 52 - 10));
        const double wide = stage->width();
        const double high = stage->height();
        const double halfWide = (wide - 10) / 2;
        const double halfHigh = (high - 10) / 2;
        const auto areas = [&] {
            QList<QRectF> found;
            for (const int session : desk.workspace->shown()) {
                const QQuickItem *panel = desk.panel(session);
                found += QRectF(panel->x(), panel->y(), panel->width(), panel->height());
            }
            return found;
        };
        QCOMPARE(areas(), QList<QRectF>({{0, 0, wide, high}}));
        desk.press(KeyD, Both);
        QCOMPARE(areas(), QList<QRectF>({{0, 0, halfWide, high}, {halfWide + 10, 0, halfWide, high}}));
        desk.press(KeyD, Both);
        const QList<QRectF> three = areas();
        QCOMPARE(three.size(), 3);
        QCOMPARE(three[0], QRectF(0, 0, halfWide, high));
        QCOMPARE(three[1], QRectF(halfWide + 10, 0, halfWide, halfHigh));
        QCOMPARE(three[2], QRectF(halfWide + 10, halfHigh + 10, halfWide, halfHigh));
        desk.press(KeyD, Both);
        const QList<QRectF> four = areas();
        QCOMPARE(four.size(), 4);
        for (const QRectF &area : four)
            QCOMPARE(area.size(), QSizeF(halfWide, halfHigh));
        for (int one = 0; one < 4; ++one) {
            for (int other = 0; other < one; ++other)
                QVERIFY(!four[one].intersects(four[other]));
        }
        // A fifth does not fit beside them.
        desk.press(KeyD, Both);
        QVERIFY(desk.workspace->shown().size() <= 4);
    }

    void aSmallWindowHidesTheSidebar()
    {
        const Home home;
        const Desk desk;
        const QQuickItem *side = desk.item("sidebar");
        const QQuickItem *stage = desk.item("stage");
        QVERIFY(side->isVisible());
        desk.workspace->act(Workspace::Act::NewSession);
        desk.window->resize(1000, 700);
        QTRY_VERIFY(!side->isVisible());
        QCOMPARE(stage->width(), 1000.0 - 20);
        // The key shows it over the session, which keeps its size.
        desk.press(KeyB, Both);
        QVERIFY(side->isVisible());
        QCOMPARE(stage->width(), 1000.0 - 20);
        const int first = desk.workspace->rows()->rows()[1].id;
        QVERIFY(first != desk.workspace->focused());
        desk.click(desk.row(first));
        QCOMPARE(desk.workspace->focused(), first);
        QVERIFY(!side->isVisible());
        QVERIFY(desk.viewOf(first)->hasActiveFocus());
        // In a big window the key takes it away until it is asked for again.
        desk.window->resize(1300, 700);
        QTRY_VERIFY(side->isVisible());
        desk.press(KeyB, Both);
        QVERIFY(!side->isVisible());
        QCOMPARE(stage->width(), 1300.0 - 20);
        desk.press(KeyB, Both);
        QVERIFY(side->isVisible());
    }

    void theListIsUsedWithTheKeys()
    {
        const Home home;
        const Desk desk;
        const int first = desk.workspace->focused();
        desk.workspace->act(Workspace::Act::NewSession);
        const int second = desk.workspace->focused();
        QMetaObject::invokeMethod(desk.item("sidebar"), "takeFocus");
        QVERIFY(desk.item("rows")->hasActiveFocus());
        QTest::keyClick(desk.window, Qt::Key_Up);
        // Above the first one there is only the name of the group.
        QTest::keyClick(desk.window, Qt::Key_Up);
        QCOMPARE(desk.workspace->focused(), second);
        QTest::keyClick(desk.window, Qt::Key_Return);
        QCOMPARE(desk.workspace->focused(), first);
        QVERIFY(desk.viewOf(first)->hasActiveFocus());
        QMetaObject::invokeMethod(desk.item("sidebar"), "takeFocus");
        QTest::keyClick(desk.window, Qt::Key_Down);
        QTest::keyClick(desk.window, Qt::Key_Escape);
        QCOMPARE(desk.workspace->focused(), first);
        QVERIFY(desk.viewOf(first)->hasActiveFocus());
        // F2 names a session; an empty name gives the old one back.
        QMetaObject::invokeMethod(desk.item("sidebar"), "takeFocus");
        QTest::keyClick(desk.window, Qt::Key_F2);
        for (const char letter : {'s', 'e', 'r', 'v', 'e', 'r'})
            QTest::keyClick(desk.window, letter);
        QTest::keyClick(desk.window, Qt::Key_Return);
        QCOMPARE(desk.in(desk.row(first), "rowTitle")->property("text").toString(), QStringLiteral("server"));
        QVERIFY(desk.viewOf(first)->hasActiveFocus());
    }

    void sessionsAreDraggedIntoOrderAndBeside()
    {
        const Home home;
        const Desk desk;
        const int first = desk.workspace->focused();
        desk.workspace->act(Workspace::Act::NewSession);
        const int second = desk.workspace->focused();
        desk.workspace->act(Workspace::Act::NewSession);
        const int third = desk.workspace->focused();
        const auto order = [&] {
            QList<int> ids;
            for (const RowsModel::Row &row : desk.workspace->rows()->rows()) {
                if (row.kind == RowsModel::Kind::Session)
                    ids += row.id;
            }
            return ids;
        };
        QCOMPARE(order(), QList<int>({first, second, third}));
        desk.settle(desk.row(third));
        const QPoint half(0, 15);
        desk.drag(desk.centre(desk.row(third)), desk.centre(desk.row(first)) - half);
        QCOMPARE(order(), QList<int>({third, first, second}));
        desk.settle(desk.row(third));
        desk.drag(desk.centre(desk.row(third)), desk.centre(desk.row(second)) + half);
        QCOMPARE(order(), QList<int>({first, second, third}));
        // Only a drag of a hidden one onto the stage puts it there.
        QCOMPARE(desk.workspace->shown(), QList<int>{third});
        desk.settle(desk.row(first));
        desk.drag(desk.centre(desk.row(first)), desk.centre(desk.item("stage")));
        QCOMPARE(desk.workspace->shown(), QList<int>({third, first}));
        QCOMPARE(order(), QList<int>({first, second, third}));
    }

    void projectsHoldTheSessionsOfTheirFolder()
    {
        const Home home;
        const Desk desk;
        const QString site = home.folder("site");
        const QString shop = home.folder("shop");
        // As if the person had chosen it behind the + button.
        desk.workspace->addProject(QUrl::fromLocalFile(site));
        const int inSite = desk.workspace->focused();
        QCOMPARE(desk.workspace->rows()->rows()[0].title, QStringLiteral("site"));
        QCOMPARE(desk.workspace->rows()->rows()[1].id, inSite);
        QTRY_COMPARE(desk.in(desk.panel(inSite), "panelTitle")->property("text").toString(), QStringLiteral("Commands"));
        const auto named = [&](const QString &title) {
            const auto headers = desk.all("projectRow");
            const auto found = std::ranges::find_if(headers, [&](const QQuickItem *row) { return row->property("title") == title; });
            return found == headers.end() ? nullptr : *found;
        };
        // Its own + opens another one there.
        QTRY_VERIFY(named(QStringLiteral("site")));
        desk.click(desk.in(named(QStringLiteral("site")), "openHere"));
        QCOMPARE(desk.workspace->rows()->rows()[2].project, desk.workspace->rows()->rows()[0].id);
        // A session elsewhere offers its folder.
        desk.workspace->openAt(shop);
        const int inShop = desk.workspace->focused();
        QQuickItem *offer = nullptr;
        QTRY_VERIFY((offer = desk.in(desk.panel(inShop), "makeProject")) && offer->isVisible());
        desk.click(offer);
        QTRY_COMPARE(desk.workspace->rows()->rows()[3].title, QStringLiteral("shop"));
        QVERIFY(!offer->isVisible());
        // A drag on its name moves the whole project.
        QTRY_VERIFY(named(QStringLiteral("shop")));
        desk.settle(named(QStringLiteral("shop")));
        desk.drag(desk.centre(named(QStringLiteral("shop"))), desk.centre(named(QStringLiteral("site"))) - QPoint(0, 8));
        QCOMPARE(desk.workspace->rows()->rows()[0].title, QStringLiteral("shop"));
        // Every row is drawn once, and nothing of the ones that are gone.
        QTRY_COMPARE(shownRows(desk), desk.workspace->rows()->rowCount());
        // Removing it keeps its sessions.
        const int before = desk.workspace->panes()->rowCount();
        desk.workspace->removeProject(desk.workspace->rows()->rows()[0].id);
        QCOMPARE(desk.workspace->panes()->rowCount(), before);
    }

    void aProjectHasItsOwnClaudeAccount()
    {
        const Home home;
        const Desk desk;
        desk.workspace->addProject(QUrl::fromLocalFile(home.folder("site")));
        const auto accountItems = [&] {
            QList<QQuickItem *> shown;
            for (QQuickItem *item : desk.all("accountItem")) {
                if (item->isVisible())
                    shown += item;
            }
            return shown;
        };
        // The header of "Other" is such a row, too.
        const auto site = [&]() -> QQuickItem * {
            for (QQuickItem *row : desk.all("projectRow")) {
                if (row->property("title") == QStringLiteral("site"))
                    return row;
            }
            return nullptr;
        };
        QTRY_VERIFY(site());
        desk.settle(site());
        // With one account, there is nothing to choose.
        home.folder("home/.claude/projects");
        desk.click(site(), Qt::RightButton);
        QTRY_VERIFY(desk.item("menuGround") && desk.item("menuGround")->isVisible());
        QVERIFY(accountItems().isEmpty());
        QTest::keyClick(desk.window, Qt::Key_Escape);
        QTRY_VERIFY(!desk.item("menuGround") || !desk.item("menuGround")->isVisible());
        const QString work = home.folder("home/.claude-work/projects").chopped(9);
        desk.click(site(), Qt::RightButton);
        QTRY_COMPARE(accountItems().size(), 3);
        const auto text = [&](int at) { return accountItems()[at]->property("text").toString(); };
        QCOMPARE(QStringList({text(0), text(1), text(2)}),
                 QStringList({QStringLiteral("As in the shell"), QStringLiteral("default"), QStringLiteral("work")}));
        QVERIFY(accountItems()[0]->property("checked").toBool());
        desk.click(accountItems()[2]);
        QTRY_COMPARE(desk.workspace->rows()->rows()[0].account, work);
        // The menu says so the next time.
        QTRY_VERIFY(accountItems().isEmpty());
        desk.click(site(), Qt::RightButton);
        QTRY_COMPARE(accountItems().size(), 3);
        QVERIFY(accountItems()[2]->property("checked").toBool());
        QVERIFY(!accountItems()[0]->property("checked").toBool());
    }

    void aProjectHasAColourBesideItsName()
    {
        const Home home;
        const QString site = home.folder("site");
        int session = 0;
        {
            const Desk desk;
            desk.workspace->addProject(QUrl::fromLocalFile(site));
            session = desk.workspace->focused();
            const auto shown = [&](QQuickItem *in, const char *name) {
                const QQuickItem *item = desk.in(in, name);
                return item && item->isVisible();
            };
            QTRY_VERIFY(desk.row(session));
            QVERIFY(!shown(desk.row(session), "rowColour"));
            QVERIFY(!shown(desk.panel(session), "panelColour"));
            // The header of "Other" is such a row, too.
            QQuickItem *project = nullptr;
            for (QQuickItem *row : desk.all("projectRow")) {
                if (row->property("title") == QStringLiteral("site"))
                    project = row;
            }
            QVERIFY(project);
            desk.settle(project);
            desk.click(project, Qt::RightButton);
            QTRY_VERIFY(desk.item("projectColour") && desk.item("projectColour")->isVisible());
            desk.click(desk.item("projectColour"));
            QTRY_COMPARE(desk.all("colourItem").size(), 7);
            QTRY_VERIFY(desk.all("colourItem")[3]->isVisible());
            QCOMPARE(desk.all("colourItem")[3]->property("text").toString(), QStringLiteral("Green"));
            desk.settle(desk.all("colourItem")[3]);
            desk.click(desk.all("colourItem")[3]);
            QTRY_VERIFY(shown(project, "rowColour"));
            QVERIFY(shown(desk.panel(session), "panelColour"));
        }
        // It is still there the next time.
        const Desk desk;
        QCOMPARE(desk.workspace->rows()->rows()[0].colour, 3);
    }

    void theMenuOfASessionNamesAndCloses()
    {
        const Home home;
        const Desk desk;
        desk.workspace->act(Workspace::Act::NewSession);
        const int second = desk.workspace->focused();
        const int first = desk.workspace->rows()->rows()[1].id;
        desk.click(desk.row(second), Qt::RightButton);
        QQuickItem *close = nullptr;
        QTRY_VERIFY((close = desk.item("closeRow")) && close->isVisible());
        desk.click(close);
        QTRY_VERIFY(!desk.withId("sessionRow", second));
        QCOMPARE(desk.workspace->focused(), first);
    }

    void everyStateHasAWordAndAColour()
    {
        const Home home(Teller);
        Desk desk;
        const int id = desk.workspace->focused();
        QVERIFY(desk.shows(desk.view, QStringLiteral("ready")));
        const QQuickItem *word = desk.in(desk.row(id), "rowWord");
        const QQuickItem *sign = desk.in(desk.row(id), "rowSign");
        const QQuickItem *onPanel = desk.in(desk.panel(id), "panelWord");
        QTest::keyClick(desk.window, Qt::Key_W);
        QTRY_COMPARE(onPanel->property("text").toString(), QStringLiteral("working"));
        QVERIFY(sign->isVisible() && !word->isVisible());
        QTest::keyClick(desk.window, Qt::Key_B);
        QTRY_COMPARE(word->property("text").toString(), QStringLiteral("needs you"));
        QVERIFY(word->isVisible() && !sign->isVisible());
        QCOMPARE(desk.panel(id)->property("border").value<QObject *>()->property("color").value<QColor>(), QColor(0xffb52e));
        QCOMPARE(Workspace::wordFor(core::StateKind::Finished, true), QStringLiteral("reply finished"));
        QCOMPARE(Workspace::wordFor(core::StateKind::Finished, false), QStringLiteral("finished"));
        QCOMPARE(Workspace::wordFor(core::StateKind::Failed, false), QStringLiteral("failed"));

        // Readable whatever shines through, by day and by night.
        const auto over = [](const QColor &colour, const QColor &behind, double solid) {
            const auto mix = [&](float one, float other) { return float(one * solid + other * (1 - solid)); };
            return QColor::fromRgbF(mix(colour.redF(), behind.redF()), mix(colour.greenF(), behind.greenF()), mix(colour.blueF(), behind.blueF()));
        };
        for (const bool night : {true, false}) {
            for (const int tint : {0, 1, 2}) {
                desk.look()->setProperty("night", night);
                desk.look()->setProperty("tint", tint);
                const auto colour = [&](const char *name) { return desk.look()->property(name).value<QColor>(); };
                const auto clear = [&](const char *name, const QColor &ground, double least) {
                    return contrast(colour(name), ground) >= least;
                };
                // The window's own page, whatever ground the sessions have.
                const QColor page = Colours::of(static_cast<Tint>(tint), night).ground;
                for (const QColor &behind : {QColor(Qt::black), QColor(Qt::white)}) {
                    const QColor side = over(colour("side"), behind, desk.look()->property("sideSolid").toDouble());
                    QVERIFY(clear("text", side, 7));
                    // The marked row, too.
                    for (const QColor &row : {side, over(page, side, 0.3), over(page, side, 0.8)}) {
                        for (const char *name : {"text", "sideDim", "sideWaits", "sideFailed", "sideFinished", "sideWorking"})
                            QVERIFY2(clear(name, row, 4.5), name);
                    }
                    const QColor seen = over(page, side, desk.look()->property("sessionSolid").toDouble());
                    QVERIFY(clear("text", seen, 7));
                    for (const char *name : {"dim", "waits", "failed", "finished", "working", "focus"})
                        QVERIFY2(clear(name, seen, 4.5), name);
                }
                for (const char *name : {"notice", "button", "buttonHovered"})
                    QVERIFY2(clear("text", colour(name), 4.5), name);
                QVERIFY(clear("dim", colour("notice"), 4.5));
                QVERIFY(clear("inkOnFocus", colour("focus"), 7));
                QVERIFY(clear("inkOnWaiting", colour("waiting"), 7));
            }
        }
    }

    void closingAsksWhenSomethingWouldStop()
    {
        const Home home(Teller);
        const Desk desk;
        const int id = desk.workspace->focused();
        QVERIFY(desk.shows(desk.view, QStringLiteral("ready")));
        QTest::keyClick(desk.window, Qt::Key_R);
        QTRY_COMPARE(desk.workspace->stops(id), QStringList{QStringLiteral("sleep")});
        const QQuickItem *question = desk.item("question");
        desk.press(KeyW, Both);
        QVERIFY(question->isVisible());
        QCOMPARE(question->property("names").toStringList(), desk.workspace->stops(id));
        // The keyboard is on the harmless answer.
        QVERIFY(desk.item("keepOpen")->hasActiveFocus());
        QTest::keyClick(desk.window, Qt::Key_Return);
        QVERIFY(!question->isVisible());
        QVERIFY(desk.panel(id));
        QVERIFY(desk.view->hasActiveFocus());
        desk.press(KeyW, Both);
        // What lies behind the question can't be reached.
        desk.press(KeyT, Both);
        QCOMPARE(desk.workspace->panes()->rowCount(), 1);
        // Not even when a session comes to the front, as after a click on an alert.
        desk.workspace->openAt(home.path("home"));
        const int other = desk.workspace->focused();
        QVERIFY(other != id);
        QVERIFY(question->isVisible());
        QVERIFY(desk.item("keepOpen")->hasActiveFocus());
        QTest::keyClick(desk.window, Qt::Key_Escape);
        QVERIFY(!question->isVisible());
        QVERIFY(desk.viewOf(other)->hasActiveFocus());
        desk.press(KeyW, Both);
        QVERIFY(desk.shows(desk.viewOf(id), QStringLiteral("ready")));
        QTRY_COMPARE(desk.workspace->panes()->rowCount(), 1);
        // The window asks, too, and says once what runs twice.
        desk.press(KeyT, Both);
        QVERIFY(desk.shows(desk.viewOf(desk.workspace->focused()), QStringLiteral("ready")));
        QTest::keyClick(desk.window, Qt::Key_R);
        QTRY_COMPARE(desk.workspace->stops(0), QStringList{QStringLiteral("sleep ×2")});
        desk.window->close();
        QVERIFY(desk.window->isVisible());
        QVERIFY(question->isVisible());
        QTest::keyClick(desk.window, Qt::Key_Tab);
        QVERIFY(desk.item("sure")->hasActiveFocus());
        QTest::keyClick(desk.window, Qt::Key_Return);
        QTRY_VERIFY(!desk.window->isVisible());
    }

    void anIdleShellClosesAtOnce()
    {
        const Home home;
        const Desk desk;
        QTRY_VERIFY(desk.view->rowAt(0));
        desk.press(KeyW, Both);
        QVERIFY(!desk.item("question")->isVisible());
        QTRY_VERIFY(desk.item("empty")->isVisible());
        desk.click(desk.item("firstSession"));
        QTRY_COMPARE(desk.workspace->shown().size(), 1);
        desk.settle(desk.row(desk.workspace->focused()));
        QCOMPARE(shownRows(desk), 2);
        // The same from the list, where the keys have a row.
        QMetaObject::invokeMethod(desk.item("sidebar"), "takeFocus");
        desk.press(KeyW, Both);
        desk.press(KeyT, Both);
        QTRY_COMPARE(desk.workspace->shown().size(), 1);
        desk.settle(desk.row(desk.workspace->focused()));
        QCOMPARE(shownRows(desk), 2);
        desk.window->close();
        QVERIFY(!desk.window->isVisible());
    }

    void exitTakesItsSessionAway()
    {
        const Home home("stty -echo; read -r line; exit 0");
        const Desk desk;
        desk.workspace->act(Workspace::Act::NewSession);
        const int second = desk.workspace->focused();
        QTRY_VERIFY(desk.viewOf(second)->rowAt(0));
        // Later than a shell that breaks while it starts.
        QTest::qWait(2100);
        QTest::keyClick(desk.window, Qt::Key_Return);
        QTRY_VERIFY(!desk.panel(second));
        QCOMPARE(desk.workspace->panes()->rowCount(), 1);
    }

    void aSessionThatCouldNotStartTriesAgain()
    {
        prepareInterface(*qGuiApp, QLocale(QLocale::English));
        const Home home;
        QFile::remove(home.path("shell"));
        const Desk desk;
        const QQuickItem *ending = desk.in(desk.panel(desk.workspace->focused()), "ending");
        QTRY_VERIFY(ending->isVisible());
        const auto says = [&](const QString &words) { return ending->property("text").toString().contains(words); };
        QVERIFY(says(QStringLiteral("could not start: it was not found")));
        // It follows the language.
        desk.workspace->changeSetting(QStringLiteral("language"), QStringLiteral("\"ar\""));
        QVERIFY(says(QStringLiteral("غير موجود")));
        desk.workspace->changeSetting(QStringLiteral("language"), QStringLiteral("\"en\""));
        home.write("shell", "#!/bin/sh\nstty raw -echo; printf better; exec cat");
        QFile::setPermissions(home.path("shell"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        QTest::keyClick(desk.window, Qt::Key_Return);
        QVERIFY(desk.shows(desk.view, QStringLiteral("better")));
        QVERIFY(!ending->isVisible());
    }

    /// Last, because the language stays.
    void inArabicTheWindowMirrors()
    {
        prepareInterface(*qGuiApp, QLocale(QLocale::Arabic, QLocale::Syria));
        const Home home;
        const Desk desk;
        desk.press(KeyD, Both);
        const QQuickItem *side = desk.item("sidebar");
        QCOMPARE(areaOf(side).right(), desk.window->width() - 10.0);
        const QList<int> shown = desk.workspace->shown();
        // The first one is on the right.
        QVERIFY(areaOf(desk.panel(shown[0])).left() > areaOf(desk.panel(shown[1])).right());
        const QQuickItem *row = desk.row(shown[0]);
        desk.settle(row);
        const QQuickItem *title = desk.in(desk.row(shown[0]), "rowTitle");
        QCOMPARE(title->property("text").toString(), QStringLiteral("الأوامر"));
        QVERIFY(areaOf(title).center().x() < areaOf(desk.in(desk.row(shown[0]), "rowIcon")).center().x());
    }
};

QTEST_MAIN(StageTest)
#include "tst_stage.moc"
