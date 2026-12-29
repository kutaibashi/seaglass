#include <QImage>
#include <QClipboard>
#include <QGuiApplication>
#include <QInputMethodEvent>
#include <QTest>

#include <algorithm>
#include <memory>
#include <vector>

#include "bash.h"
#include "desk.h"

namespace {

/// What the sidebar says, line by line.
QStringList told(const Desk &desk)
{
    QStringList lines;
    for (const RowsModel::Row &row : desk.workspace->rows()->rows())
        lines += (row.kind == RowsModel::Kind::Project ? QStringLiteral("# ") : QStringLiteral("- ")) + row.title;
    return lines;
}

constexpr quint32 KeyV = 47;

/// How far the strongest letter of a row stands out from its ground.
int strength(const Desk &desk, const TerminalView *view, int row)
{
    const QImage picture = desk.window->grabWindow();
    const double scale = picture.devicePixelRatio();
    const QRectF line(view->rowAt(row)->letterOf(0).topLeft(), QSizeF(120, view->rowAt(row)->letterOf(0).height()));
    const QRect place = QRectF(view->mapToScene(line.topLeft() + QPointF(0, row * line.height())) * scale,
                               line.size() * scale).toRect() & picture.rect();
    int darkest = 255;
    int lightest = 0;
    for (int y = place.top(); y <= place.bottom(); ++y) {
        for (int x = place.left(); x <= place.right(); ++x) {
            const int grey = qGray(picture.pixel(x, y));
            darkest = std::min(darkest, grey);
            lightest = std::max(lightest, grey);
        }
    }
    return lightest - darkest;
}

} // namespace

class RestoreTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void sixSessionsComeBack()
    {
        const Home home;
        prepare(home);
        QStringList before;
        int claude = 0;
        int server = 0;
        int named = 0;
        double size = 0;
        {
            const Desk desk;
            Workspace &work = *desk.workspace;
            // Two sessions outside every project.
            QVERIFY(ready(desk));
            work.act(Workspace::Act::NewSession);
            QVERIFY(ready(desk));
            // Claude, in the second account, and a command that goes on.
            work.addProject(QUrl::fromLocalFile(home.folder("home/موقعي")));
            claude = work.focused();
            QVERIFY(ready(desk));
            type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude-work claude"));
            QVERIFY(desk.shows(desk.viewOf(claude), QStringLiteral("status idle")));
            type(desk, QStringLiteral("save"));
            QTRY_VERIFY(QFile::exists(home.path("home/.claude-work/projects/x/") + QString::fromUtf8(Id)
                                      + QStringLiteral(".jsonl")));
            work.act(Workspace::Act::NewSession);
            server = work.focused();
            QVERIFY(ready(desk));
            type(desk, QStringLiteral("echo printed; echo x >> ../ran; sleep 50"));
            QVERIFY(desk.shows(desk.viewOf(server), QStringLiteral("\nprinted")));
            // Another project, put first, with two sessions in another order.
            work.addProject(QUrl::fromLocalFile(home.folder("home/Harbor")));
            const int plain = work.focused();
            QVERIFY(ready(desk));
            work.act(Workspace::Act::NewSession);
            named = work.focused();
            QVERIFY(ready(desk));
            work.rename(named, QStringLiteral("الخادم"));
            work.moveSession(named, plain);
            QList<int> projects;
            for (const RowsModel::Row &row : work.rows()->rows()) {
                if (row.kind == RowsModel::Kind::Project && row.id != 0)
                    projects += row.id;
            }
            QCOMPARE(projects.size(), 2);
            work.moveProject(projects[1], projects[0]);
            work.act(Workspace::Act::Bigger);
            work.act(Workspace::Act::Bigger);
            size = work.textSize();
            work.showAlone(claude);
            work.showBeside(server, claude);
            work.show(claude);
            QTRY_COMPARE(work.shown(), QList<int>({claude, server}));
            QTRY_VERIFY(told(desk).contains(QStringLiteral("- إصلاح الموقع")));
            before = told(desk);
            QCOMPARE(before.size(), 9);
            // The command would stop, so the window asks.
            desk.window->close();
            QTRY_VERIFY(desk.item("question")->isVisible());
            desk.click(desk.item("sure"));
            QTRY_VERIFY(!desk.window->isVisible());
        }
        QCOMPARE(home.read("home/ran"), "x\n");

        const Desk desk;
        Workspace &work = *desk.workspace;
        // The command does not run any more, so it names nothing.
        before.replaceInStrings(QStringLiteral("- echo printed; echo x >> ../ran; sleep 50"), QStringLiteral("- Commands"));
        QCOMPARE(told(desk), before);
        QCOMPARE(work.shown(), QList<int>({claude, server}));
        QCOMPARE(work.focused(), claude);
        QCOMPARE(work.textSize(), size);
        QTRY_VERIFY(desk.viewOf(claude)->hasActiveFocus());
        QCOMPARE(work.panes()->rowCount(), 6);

        // Old output stands dimmed above the new prompt.
        TerminalView *old = desk.viewOf(server);
        QVERIFY(desk.shows(old, QStringLiteral("\nprinted")));
        QTRY_VERIFY(textRows(old).last().startsWith(QStringLiteral("me>")));
        const qsizetype printed = textRows(old).indexOf(QStringLiteral("printed"));
        const qsizetype prompt = textRows(old).size() - 1;
        QVERIFY(printed >= 0 && printed < prompt);
        QTRY_VERIFY(strength(desk, old, static_cast<int>(printed)) < strength(desk, old, static_cast<int>(prompt)));

        // The conversation waits for a word, and Enter goes on with it once.
        const QQuickItem *talk = Desk::in(desk.panel(claude), "offer");
        QTRY_VERIFY(talk->isVisible());
        // Its words can be read beside another session, too.
        for (const int id : {claude, server}) {
            QQuickItem *title = Desk::in(desk.panel(id), "offerTitle");
            QVERIFY(title && title->isVisible());
            QVERIFY(!title->property("truncated").toBool());
            QVERIFY(title->height() < 40);
        }
        QCOMPARE(desk.viewOf(claude)->offerText(), QStringLiteral("إصلاح الموقع"));
        QVERIFY(!Desk::textOf(desk.viewOf(claude)).contains(QStringLiteral("--resume")));
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QVERIFY(!talk->isVisible());
        // The line may be longer than a row.
        const auto screen = [&] { return textRows(desk.viewOf(claude)).join(QString()); };
        const bool typed = QTest::qWaitFor([&] { return screen().contains(QStringLiteral("claude --resume ") + QString::fromUtf8(Id)); }, 3000);
        QVERIFY2(typed, qPrintable(textRows(desk.viewOf(claude)).join(u'|')));
        QTRY_COMPARE(home.read("home/arguments"), QByteArray("--resume ") + Id + " in "
                         + home.path("home/.claude-work").toUtf8() + '\n');

        // The command is offered and has not run. Escape puts it away.
        const QQuickItem *again = Desk::in(desk.panel(server), "offer");
        QVERIFY(again->isVisible());
        QCOMPARE(old->offerText(), QStringLiteral("echo printed; echo x >> ../ran; sleep 50"));
        work.show(server);
        QTRY_VERIFY(old->hasActiveFocus());
        desk.press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b"));
        QVERIFY(!again->isVisible());
        QTest::qWait(300);
        QCOMPARE(home.read("home/ran"), "x\n");
    }

    void typingPutsAnOfferAway()
    {
        const Home home;
        prepare(home);
        {
            const Desk desk;
            QVERIFY(ready(desk));
            type(desk, QStringLiteral("echo x >> ran; sleep 50"));
            QTRY_COMPARE(home.read("home/ran"), "x\n");
            desk.window->close();
            desk.click(desk.item("sure"));
            QTRY_VERIFY(!desk.window->isVisible());
        }
        const Desk desk;
        const QQuickItem *offer = Desk::in(desk.panel(desk.workspace->focused()), "offer");
        QTRY_VERIFY(offer->isVisible());
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo mine"));
        QVERIFY(!offer->isVisible());
        QVERIFY(desk.shows(desk.view, QStringLiteral("\nmine")));
        QCOMPARE(home.read("home/ran"), "x\n");
    }

    void textFromElsewherePutsAnOfferAwayToo()
    {
        const Home home;
        prepare(home);
        for (const bool paste : {true, false}) {
            QFile::remove(home.path("home/ran"));
            {
                const Desk desk;
                QVERIFY(ready(desk));
                type(desk, QStringLiteral("echo x >> ran; sleep 50"));
                QTRY_COMPARE(home.read("home/ran"), "x\n");
                desk.window->close();
                desk.click(desk.item("sure"));
                QTRY_VERIFY(!desk.window->isVisible());
            }
            const Desk desk;
            const QQuickItem *offer = Desk::in(desk.panel(desk.workspace->focused()), "offer");
            QTRY_VERIFY(offer->isVisible());
            QVERIFY(ready(desk));
            const QString text = QStringLiteral("echo mine ");
            if (paste) {
                QGuiApplication::clipboard()->setText(text);
                desk.press(KeyV, Qt::ControlModifier | Qt::ShiftModifier);
            } else {
                QInputMethodEvent written;
                written.setCommitString(text);
                QCoreApplication::sendEvent(desk.view, &written);
            }
            QVERIFY(!offer->isVisible());
            desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
            QVERIFY(desk.shows(desk.view, QStringLiteral("\nmine\n")));
            QCOMPARE(home.read("home/ran"), "x\n");
            type(desk, QStringLiteral("exit"));
            QTRY_VERIFY(desk.workspace->shown().isEmpty());
        }
    }

};

QTEST_MAIN(RestoreTest)
#include "tst_restore.moc"
