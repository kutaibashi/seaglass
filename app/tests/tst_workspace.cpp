#include <QAbstractItemModelTester>
#include <QClipboard>
#include <QGuiApplication>
#include <QSignalSpy>
#include <QTest>

#include "desk.h"

class WorkspaceTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void rowsChangeOneByOne()
    {
        using Row = RowsModel::Row;
        const auto row = [](int id, const QString &title = {}) {
            Row made;
            made.id = id;
            made.title = title;
            return made;
        };
        RowsModel model;
        const QAbstractItemModelTester tester(&model, QAbstractItemModelTester::FailureReportingMode::QtTest);
        const QSignalSpy resets(&model, &QAbstractItemModel::modelReset);
        const QSignalSpy inserted(&model, &QAbstractItemModel::rowsInserted);
        const QSignalSpy removed(&model, &QAbstractItemModel::rowsRemoved);
        const QSignalSpy moved(&model, &QAbstractItemModel::rowsMoved);
        const QSignalSpy changed(&model, &QAbstractItemModel::dataChanged);
        model.become({row(1), row(2), row(3)});
        QCOMPARE(inserted.count(), 3);
        // The last goes first, the second is gone, one is new, one has a name.
        const std::vector<Row> next{row(3), row(1, QStringLiteral("name")), row(4)};
        model.become(next);
        QVERIFY(model.rows() == next);
        QCOMPARE(inserted.count(), 4);
        QCOMPARE(removed.count(), 1);
        QCOMPARE(moved.count(), 1);
        QCOMPARE(changed.count(), 1);
        model.become(next);
        QCOMPARE(changed.count(), 1);
        QCOMPARE(resets.count(), 0);
        // A project and a session may have the same number.
        Row project = row(4);
        project.kind = RowsModel::Kind::Project;
        model.become({project, row(4)});
        QCOMPARE(model.rowCount(), 2);
    }

    void aViewLivesAsLongAsItsSession()
    {
        const Home home;
        const Desk desk;
        const QPointer<TerminalView> first = desk.view;
        QVERIFY(first);
        const int id = desk.workspace->focused();
        desk.workspace->act(Workspace::Act::NewSession);
        const int second = desk.workspace->focused();
        QVERIFY(second != id);
        desk.workspace->act(Workspace::Act::Split);
        const int third = desk.workspace->focused();
        QCOMPARE(desk.workspace->shown(), QList<int>({second, third}));
        QTRY_VERIFY(desk.viewOf(third)->hasActiveFocus());
        desk.workspace->moveSession(third, id);
        desk.workspace->close(second);
        QTRY_VERIFY(!desk.panel(second));
        desk.workspace->show(id);
        QCOMPARE(desk.viewOf(id), first.data());
        QTRY_VERIFY(first->isVisible() && first->hasActiveFocus());
        QVERIFY(!desk.viewOf(third)->isVisible());
    }

    void aHiddenSessionTellsItsNewsButDrawsNothing()
    {
        const Home home("stty raw -echo; printf ready; head -c1 > /dev/null; sleep 0.3; printf 'later\\n'\n"
                        "printf '\\033]52;c;aGlkZGVu\\033\\\\\\033]7501;state=blocked:app=claude-code\\033\\\\'; sleep 9");
        const Desk desk;
        QVERIFY(desk.shows(desk.view, QStringLiteral("ready")));
        const int id = desk.workspace->focused();
        QGuiApplication::clipboard()->setText(QStringLiteral("before"));
        desk.press(30, {}, Qt::Key_A, QStringLiteral("a"));
        desk.workspace->act(Workspace::Act::NewSession);
        QTRY_VERIFY(!desk.view->isVisible());
        const QSignalSpy frames(desk.view, &TerminalView::screenTaken);
        QTRY_COMPARE(desk.workspace->waitingCount(), 1);
        QCOMPARE(desk.workspace->waitingSession(), id);
        QTRY_COMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("hidden"));
        QCOMPARE(frames.count(), 0);
        // What it printed meanwhile is there when it is shown again.
        desk.workspace->show(id);
        QVERIFY(desk.shows(desk.view, QStringLiteral("later")));
    }

    void aMinimisedWindowStillHears()
    {
        const Home home("stty raw -echo; printf ready; head -c1 > /dev/null; sleep 0.3\n"
                        "printf '\\033]7501;state=blocked:app=claude-code\\033\\\\'; sleep 9");
        const Desk desk;
        QVERIFY(desk.shows(desk.view, QStringLiteral("ready")));
        desk.press(30, {}, Qt::Key_A, QStringLiteral("a"));
        desk.window->showMinimized();
        QTRY_COMPARE(desk.workspace->waitingCount(), 1);
    }

    void theKeysOfTheWindowWorkEverywhere()
    {
        const Home home;
        const Desk desk;
        const auto count = [&] { return desk.workspace->panes()->rowCount(); };
        QCOMPARE(count(), 1);
        // In the terminal, on the Arabic layout.
        desk.press(KeyT, Both, Qt::Key(0x641), QStringLiteral("ف"));
        QCOMPARE(count(), 2);
        desk.press(KeyD, Both, Qt::Key_D, QStringLiteral("D"));
        QCOMPARE(count(), 3);
        QCOMPARE(desk.workspace->shown().size(), 2);
        const int last = desk.workspace->focused();
        desk.press(KeyTab, Qt::ControlModifier, Qt::Key_Tab);
        QVERIFY(desk.workspace->focused() != last);
        desk.press(KeyTab, Both, Qt::Key_Backtab);
        QCOMPARE(desk.workspace->focused(), last);
        // In the sidebar.
        QMetaObject::invokeMethod(desk.item("sidebar"), "takeFocus");
        QVERIFY(desk.item("rows")->hasActiveFocus());
        desk.press(KeyT, Both, Qt::Key_T, QStringLiteral("T"));
        QCOMPARE(count(), 4);
        // With nothing open.
        while (count() > 0)
            desk.workspace->close(desk.workspace->focused());
        QTRY_VERIFY(desk.item("empty")->isVisible());
        desk.press(KeyT, Both, Qt::Key_T, QStringLiteral("T"));
        QCOMPARE(count(), 1);
        QTRY_VERIFY(desk.viewOf(desk.workspace->focused())->hasActiveFocus());
    }

    void settingsApplyAtOnce()
    {
        const Home home;
        Desk desk;
        QCOMPARE(desk.view->textSize(), 17.0);
        QVERIFY(desk.look()->property("night").toBool());
        home.write("config/seaglass/settings.toml", "text_size = 21\ntheme = \"day\"\nsolid_panels = true\n");
        QTRY_COMPARE(desk.view->textSize(), 21.0);
        QVERIFY(!desk.look()->property("night").toBool());
        QVERIFY(desk.look()->property("solid").toBool());
        // The keys change it for all sessions.
        desk.press(13, Qt::ControlModifier, Qt::Key_Equal);
        QCOMPARE(desk.view->textSize(), 22.0);
        desk.workspace->act(Workspace::Act::NewSession);
        QCOMPARE(desk.viewOf(desk.workspace->focused())->textSize(), 22.0);
        // A line that can't be used is told.
        home.write("config/seaglass/settings.toml", "theme = \"purple\"\n");
        QTRY_VERIFY(desk.item("advice")->isVisible());
        desk.click(desk.item("adviceSeen"));
        QTRY_VERIFY(!desk.item("advice")->isVisible());
        // Once the file is right again, nothing says otherwise.
        home.write("config/seaglass/settings.toml", "theme = \"green\"\n");
        QTRY_VERIFY(desk.item("advice")->isVisible());
        home.write("config/seaglass/settings.toml", "theme = \"night\"\n");
        QTRY_VERIFY(!desk.item("advice")->isVisible());
    }

    void aSettingHidesNoOtherNotice()
    {
        const Home home;
        home.write("data/seaglass/layout.json", "{ half");
        const Desk desk;
        QCOMPARE(desk.workspace->notices().size(), 1);
        const QString damaged = desk.workspace->notices().constFirst();
        QVERIFY(damaged.contains(home.path("data")));
        QVERIFY(desk.workspace->changeSetting(QStringLiteral("solid_panels"), QStringLiteral("true")));
        QCOMPARE(desk.workspace->notices(), QStringList{damaged});
        home.write("config/seaglass/settings.toml", "theme = \"green\"\n");
        QTRY_COMPARE(desk.workspace->notices().size(), 2);
        QCOMPARE(desk.workspace->notices().constFirst(), damaged);
    }

    void theHomeFolderCanBeNamed()
    {
        const Home home;
        {
            const Desk desk;
            QVERIFY(desk.view);
            desk.workspace->quit();
        }
        {
            const Desk desk;
            QCOMPARE(desk.workspace->panes()->rowCount(), 1);
            desk.workspace->quit();
        }
        Workspace::folderNamed = true;
        const Desk desk;
        Workspace::folderNamed = false;
        QCOMPARE(desk.workspace->panes()->rowCount(), 2);
    }

    void aCommandFromOutsideHasASessionWhileItRuns()
    {
        const Home home;
        qputenv("SHELL", "/bin/bash");
        const QString made = QDir::currentPath() + QStringLiteral("/made here");
        Workspace::firstCommand = {QStringLiteral("sh"), QStringLiteral("-c"), QStringLiteral("touch \"$1\"; read -r x"), QStringLiteral("sh"), made};
        const Desk desk;
        Workspace::firstCommand.clear();
        const int first = desk.workspace->focused();
        QTRY_VERIFY(QFile::exists(made));
        QVERIFY(QFile::remove(made));
        QCOMPARE(desk.workspace->panes()->rowCount(), 1);
        desk.workspace->runAt(QDir::homePath(), {QStringLiteral("true")}, QStringLiteral("Short"));
        QVERIFY(desk.workspace->focused() != first);
        // It went well, so its session goes, and the other one is there.
        QTRY_COMPARE(desk.workspace->focused(), first);
    }
};

QTEST_MAIN(WorkspaceTest)
#include "tst_workspace.moc"
