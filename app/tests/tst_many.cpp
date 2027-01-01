#include <QBuffer>
#include <QPainter>
#include <QQmlProperty>
#include <QStyleHints>

#include <algorithm>

#include "bash.h"
#include "interface.h"
#include "recent.h"
#include "words.h"

namespace {

constexpr quint32 KeyLeft = 105;
constexpr quint32 KeyRight = 106;
constexpr int Soon = 5000;

QByteArray talkFile()
{
    return "home/.claude/projects/x/" + QByteArray(Id) + ".jsonl";
}

QByteArray said(const char *who, const char *text)
{
    return QByteArray("{\"type\":\"") + who + "\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"" + text + "\"}]}}\n";
}

QByteArray changed(const char *file)
{
    return QByteArray("{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Edit\",\"input\":{\"file_path\":\"") + file + "\"}}]}}\n";
}

/// A message with a picture whose sides can be told apart.
QByteArray withPicture(int number, QSize size)
{
    QImage image(size, QImage::Format_RGB32);
    image.fill(QColor(0x1f, 0x6f, 0xb5));
    QPainter painter(&image);
    painter.fillRect(0, 0, size.width(), size.height() / 5, QColor(0xe8, 0xa3, 0x3d));
    painter.end();
    QByteArray bytes;
    QBuffer buffer(&bytes);
    buffer.open(QBuffer::WriteOnly);
    image.save(&buffer, "PNG");
    return "{\"type\":\"user\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"[Image #1]\"},"
           "{\"type\":\"image\",\"source\":{\"type\":\"base64\",\"media_type\":\"image/png\",\"data\":\""
        + bytes.toBase64() + "\"}}]},\"imagePasteIds\":[" + QByteArray::number(number) + "]}\n";
}

void begin(const Home &home)
{
    prepare(home);
    if (qEnvironmentVariableIsSet("SEAGLASS_PICTURES"))
        home.write("config/seaglass/settings.toml", "beginning = \"known\"\nkeep_running = false\ntheme = \"night\"\nglass = \"blue\"\n");
}

/// For looking at, if somebody wants that: SEAGLASS_PICTURES names a folder.
void keep(const Desk &desk, const char *name)
{
    if (const QString folder = qEnvironmentVariable("SEAGLASS_PICTURES"); !folder.isEmpty()) {
        QTest::qWait(500);
        desk.window->grabWindow().save(folder + u'/' + QString::fromLatin1(name) + QStringLiteral(".png"));
    }
}

QString textIn(QQuickItem *item, const char *name)
{
    const QQuickItem *part = item ? Desk::in(item, name) : nullptr;
    return part && part->isVisible() ? part->property("text").toString() : QString();
}

QQuickItem *shown(const Desk &desk, const char *name)
{
    // Every session has some of them.
    const QList<QQuickItem *> found = desk.all(name);
    const auto item = std::ranges::find_if(found, &QQuickItem::isVisible);
    return item == found.end() ? nullptr : *item;
}

void hover(const Desk &desk, const QQuickItem *item, QPointF at)
{
    QTest::mouseMove(desk.window, item->mapToScene(at).toPoint());
}

void hover(const Desk &desk, const QQuickItem *item) { hover(desk, item, item->boundingRect().center()); }

/// Types into a session that has not the keyboard.
void typeInto(TerminalView *view, const QString &line)
{
    const auto press = [&](quint32 position, int key, const QString &text) {
        for (const QEvent::Type kind : {QEvent::KeyPress, QEvent::KeyRelease}) {
            QKeyEvent event(kind, key, Qt::NoModifier, position == 0 ? 0 : position + 8, 0, 0, text);
            QCoreApplication::sendEvent(view, &event);
        }
    };
    for (const QChar letter : line)
        press(0, Qt::Key_unknown, letter);
    press(KeyEnter, Qt::Key_Return, QStringLiteral("\r"));
}

/// Runs the made-up Claude Code in a session of its own and leaves it at rest.
int openClaude(const Desk &desk)
{
    desk.workspace->act(Workspace::Act::NewSession);
    if (!ready(desk))
        return 0;
    const int id = desk.workspace->focused();
    type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
    const bool runs = QTest::qWaitFor([&] { return desk.workspace->runsClaude(id); }, Soon);
    return runs ? id : 0;
}

} // namespace

/// Finding one's way among many sessions.
class ManyTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void init() { qunsetenv("SEAGLASS_TEST_AWAY"); }
    void cleanup() { QGuiApplication::setLayoutDirection(Qt::LeftToRight); }

    void aSessionTellsWhatItIsAboutBesideItsRow()
    {
        const Home home;
        begin(home);
        home.write(talkFile().constData(),
                   said("user", "أصلح أسماء الملفات من فضلك") + said("assistant", "أصلحت الملفين.\\n\\nهل أشغّل **الاختبارات** أيضًا؟"));
        const Desk desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        type(desk, QStringLiteral("printf 'one\\nاثنان\\n'"));
        QVERIFY(ready(desk));
        const int claude = openClaude(desk);
        QVERIFY(claude > 0);
        desk.workspace->rename(claude, QStringLiteral("A name that is much too long for the sidebar, so nobody can read its end"));
        desk.workspace->act(Workspace::Act::NewSession);
        QVERIFY(ready(desk));

        QVERIFY(!shown(desk, "peek"));
        hover(desk, desk.row(claude));
        QTRY_VERIFY(shown(desk, "peek"));
        QQuickItem *peek = desk.item("peek");
        QCOMPARE(textIn(peek, "peekTitle"), desk.workspace->titleOf(claude));
        QTRY_COMPARE_WITH_TIMEOUT(desk.all("peekWords").size(), 2, Soon);
        QTRY_COMPARE_WITH_TIMEOUT(desk.all("peekWords").at(0)->property("text").toString(), QStringLiteral("أصلح أسماء الملفات من فضلك"), Soon);
        QCOMPARE(desk.all("peekWords").at(1)->property("text").toString(), QStringLiteral("أصلحت الملفين.\nهل أشغّل الاختبارات أيضًا؟"));
        // It lies beside the sidebar, inside the window.
        const QRectF at = peek->mapRectToScene(peek->boundingRect());
        const QQuickItem *side = desk.item("sidebar");
        QVERIFY(at.left() >= side->mapToScene({side->width(), 0}).x());
        QVERIFY(at.top() >= 0 && at.bottom() <= desk.window->height());
        keep(desk, "1-peek-claude");

        // Another one, where commands ran, shows its last lines.
        hover(desk, desk.row(first));
        QTRY_COMPARE_WITH_TIMEOUT(peek->property("session").toInt(), first, Soon);
        QTRY_VERIFY_WITH_TIMEOUT(shown(desk, "peekLines"), Soon);
        keep(desk, "2-peek-commands");
        // The one in sight says only its name.
        hover(desk, desk.row(desk.workspace->focused()));
        QTRY_COMPARE(peek->property("session").toInt(), desk.workspace->focused());
        QVERIFY(!shown(desk, "peekLines") && !desk.all("peekWords").at(0)->isVisible());
        hover(desk, desk.viewOf(desk.workspace->focused()));
        QTRY_VERIFY(!shown(desk, "peek"));
    }

    void aRowSaysWhatClaudeSaidOrAsks()
    {
        const Home home;
        begin(home);
        const auto wrote = [&](const QByteArray &talk, int minutes) {
            home.write(talkFile().constData(), talk);
            QFile file(home.path(talkFile().constData()));
            QVERIFY(file.open(QFile::ReadWrite));
            QVERIFY(file.setFileTime(QDateTime::currentDateTime().addSecs(-60 * minutes - 5), QFileDevice::FileModificationTime));
        };
        const QByteArray talk = said("user", "شغّل الاختبارات") + said("assistant", "أصلحت الملفين.\\n\\nهل أشغّل **الاختبارات** أيضًا؟");
        wrote(talk, 130);
        const Desk desk;
        QVERIFY(ready(desk));
        const int claude = openClaude(desk);
        QVERIFY(claude > 0);
        QQuickItem *row = desk.row(claude);
        QTRY_COMPARE_WITH_TIMEOUT(textIn(row, "rowWords"), QStringLiteral("هل أشغّل الاختبارات أيضًا؟"), Soon);
        // What rests tells how old it is.
        QCOMPARE(textIn(row, "rowSince"), QStringLiteral("2 h"));
        wrote(talk + R"({"type":"assistant","message":{"content":[{"type":"tool_use","id":"a","name":"Bash","input":{"command":"npm test"}}]}})" + '\n', 0);
        type(desk, QStringLiteral("busy"));
        QTRY_COMPARE_WITH_TIMEOUT(textIn(row, "rowWords"), QStringLiteral("Running ") + isolated(QStringLiteral("npm test")), Soon);
        type(desk, QStringLiteral("waiting"));
        QTRY_COMPARE_WITH_TIMEOUT(textIn(row, "rowWords"), QStringLiteral("Run %1?").arg(isolated(QStringLiteral("npm test"))), Soon);
        QCOMPARE(textIn(row, "rowWord"), QStringLiteral("needs you"));
        keep(desk, "9-row-asks");
    }

    void anArabicLineReadsFromTheRight()
    {
        const auto isFromTheRight = [](const QString &text) { return fromItsSide(text).isRightToLeft(); };
        QVERIFY(isFromTheRight(QStringLiteral("Astro يبني الصفحات ببطء")));
        QVERIFY(isFromTheRight(QStringLiteral("أصلحت الملفين")));
        QVERIFY(!isFromTheRight(QStringLiteral("The file موقعي is there")));
        QCOMPARE(fromItsSide(QStringLiteral("npm test")), QStringLiteral("npm test"));
    }

    void theBranchStandsOnceBesideTheProject()
    {
        const Home home;
        begin(home);
        const QString folder = home.folder("site");
        home.write("site/.git/HEAD", "ref: refs/heads/menu\n");
        home.write("site/other/.git/HEAD", "ref: refs/heads/colours\n");
        const Desk desk;
        QVERIFY(ready(desk));
        desk.workspace->addProject(QUrl::fromLocalFile(folder));
        QVERIFY(ready(desk));
        const int id = desk.workspace->focused();
        const auto head = [&] { return textIn(desk.withId("projectRow", desk.workspace->projectNumberOf(id)), "projectBranch"); };
        QTRY_COMPARE_WITH_TIMEOUT(head(), QStringLiteral("menu"), Soon);
        QCOMPARE(textIn(desk.row(id), "rowBranch"), QString());
        // One that works on another branch says so itself.
        desk.workspace->act(Workspace::Act::NewSession);
        QVERIFY(ready(desk));
        const int other = desk.workspace->focused();
        type(desk, QStringLiteral("cd other"));
        QTRY_COMPARE_WITH_TIMEOUT(textIn(desk.row(other), "rowBranch"), QStringLiteral("colours"), Soon);
        QCOMPARE(head(), QStringLiteral("menu"));
    }

    void anAddressOfAServerOpensWithOnePress()
    {
        const Home home;
        begin(home);
        const Desk desk;
        QVERIFY(ready(desk));
        QQuickItem *row = desk.row(desk.workspace->focused());
        QCOMPARE(textIn(row, "rowAddress"), QString());
        type(desk, QStringLiteral("echo Local: http://localhost:4321/; read line"));
        QTRY_COMPARE_WITH_TIMEOUT(textIn(row, "rowAddress"), QStringLiteral("localhost:4321"), Soon);
        keep(desk, "10-row-address");
        desk.click(Desk::in(row, "rowAddress"));
        QTRY_COMPARE(Desktop::instance().opened, QList<QUrl>{QUrl(QStringLiteral("http://localhost:4321/"))});
        // From the right it begins below the name as well, and knows its width.
        // The list makes its rows anew when it is turned around.
        QTest::failOnWarning(QRegularExpression(QStringLiteral("Binding loop")));
        QGuiApplication::setLayoutDirection(Qt::RightToLeft);
        const auto inRow = [&desk](const char *name) { return Desk::in(desk.row(desk.workspace->focused()), name); };
        const auto end = [&inRow](const char *name) { return inRow(name)->x() + inRow(name)->width(); };
        QTRY_VERIFY(desk.row(desk.workspace->focused()) && inRow("rowAddress"));
        QTRY_COMPARE(end("rowAddress"), end("rowTitle"));
        QCOMPARE(inRow("rowAddress")->width(), inRow("rowAddress")->property("implicitContentWidth").toReal());
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_COMPARE_WITH_TIMEOUT(textIn(desk.row(desk.workspace->focused()), "rowAddress"), QString(), Soon);
    }

    void anEarlierConversationGoesOnWithOnePress()
    {
        const Home home;
        begin(home);
        saveTalk(home, ".claude-work", Id, home.path("home").toUtf8(), "ألوان الموقع", "اخترت ثلاثة.");
        const Desk desk;
        QVERIFY(ready(desk));
        QTRY_COMPARE_WITH_TIMEOUT(desk.all("earlierTalk").size(), 1, Soon);
        QCOMPARE(desk.item("earlierTalk")->property("text").toString(), QStringLiteral("ألوان الموقع"));
        keep(desk, "11-earlier");
        // It can be folded away, and that lasts.
        desk.click(desk.item("earlierHead"));
        QTRY_COMPARE(desk.all("earlierTalk").size(), 0);
        QVERIFY(!shown(desk, "allConversations"));
        desk.click(desk.item("earlierHead"));
        QTRY_COMPARE(desk.all("earlierTalk").size(), 1);

        desk.click(shown(desk, "allConversations"));
        QTRY_VERIFY(shown(desk, "palette"));
        QTRY_COMPARE_WITH_TIMEOUT(desk.all("found").size(), 1, Soon);
        desk.press(0, {}, Qt::Key_Escape);
        QTRY_VERIFY(!shown(desk, "palette"));

        const int before = desk.workspace->focused();
        desk.click(desk.item("earlierTalk"));
        QTRY_VERIFY(desk.workspace->focused() != before);
        QTRY_VERIFY_WITH_TIMEOUT(desk.workspace->runsClaude(desk.workspace->focused()), Soon);
        // What is open is not listed twice.
        QTRY_VERIFY(!shown(desk, "earlier"));
        QVERIFY(home.read("home/arguments").contains(QByteArray("--resume ") + Id));
    }

    void aRowHasItsButtonsUnderTheMouse()
    {
        const Home home;
        begin(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        desk.workspace->act(Workspace::Act::NewSession);
        QVERIFY(ready(desk));
        QQuickItem *row = desk.row(first);
        QVERIFY(!Desk::in(row, "rowClose")->isVisible());
        hover(desk, row);
        QTRY_VERIFY(Desk::in(row, "rowClose")->isVisible());
        keep(desk, "12-row-buttons");
        desk.click(Desk::in(row, "rowMenu"));
        const auto *menu = desk.window->findChild<QObject *>(QStringLiteral("sessionMenu"));
        QTRY_VERIFY(menu->property("visible").toBool());
        QVERIFY(desk.workspace->focused() != first);
        desk.press(0, {}, Qt::Key_Escape);
        QTRY_VERIFY(!menu->property("visible").toBool());
        hover(desk, row);
        desk.click(Desk::in(row, "rowClose"));
        QTRY_VERIFY(desk.withId("sessionRow", first) == nullptr);
    }

    void theGroundGoesWithTheKeyboard()
    {
        const Home home;
        begin(home);
        home.write("config/kdeglobals", "[KDE]\nAnimationDurationFactor=1\n");
        const Desk desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        desk.workspace->act(Workspace::Act::NewSession);
        QVERIFY(ready(desk));
        const QQuickItem *place = desk.item("place");
        const auto isAt = [&](int id) {
            const QQuickItem *row = desk.row(id);
            return place->isVisible() && qFuzzyCompare(1 + place->y(), 1 + row->y()) && qFuzzyCompare(place->height(), row->height());
        };
        QTRY_VERIFY(isAt(desk.workspace->focused()));
        desk.workspace->show(first);
        QVERIFY(!isAt(first));
        QTRY_VERIFY(isAt(first));
        // Nothing is left of it where its project is folded.
        desk.workspace->setFolded(desk.workspace->projectNumberOf(first), true);
        QTRY_VERIFY(!place->isVisible());
    }

    void theSignTurnsWhileSomethingWorks()
    {
        const Home home;
        begin(home);
        const auto angle = [](const Desk &desk) { return desk.window->property("visible").toBool() ? const_cast<Desk &>(desk).look()->property("turn").toReal() : -1; };
        {
            home.write("config/kdeglobals", "[KDE]\nAnimationDurationFactor=1\n");
            const Desk desk;
            QVERIFY(ready(desk));
            QCOMPARE(angle(desk), 0);
            type(desk, QStringLiteral("read line"));
            QTRY_VERIFY(Desk::in(desk.row(desk.workspace->focused()), "rowSign")->isVisible());
            const qreal before = angle(desk);
            QTRY_VERIFY(angle(desk) != before);
            desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
            QVERIFY(ready(desk));
            QTRY_COMPARE(const_cast<Desk &>(desk).look()->property("turning").toInt(), 0);
        }
        // Not where the desktop wants no movement.
        home.write("config/kdeglobals", "[KDE]\nAnimationDurationFactor=0\n");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("read line"));
        QTRY_VERIFY(Desk::in(desk.row(desk.workspace->focused()), "rowSign")->isVisible());
        QTest::qWait(150);
        QCOMPARE(angle(desk), 0);
    }

    void whatCanBePressedShowsAHand()
    {
        const Home home;
        begin(home);
        saveTalk(home, ".claude-work", Id, home.path("home").toUtf8(), "ألوان الموقع", "اخترت ثلاثة.");
        const Desk desk;
        QVERIFY(ready(desk));
        QTRY_COMPARE_WITH_TIMEOUT(desk.all("earlierTalk").size(), 1, Soon);
        const auto cursorAt = [&](const QPoint &at) {
            QTest::mouseMove(desk.window, at);
            QCoreApplication::processEvents();
            return desk.window->cursor().shape();
        };
        desk.settle(desk.item("allConversations"));
        const auto cursorOver = [&](QQuickItem *item) { return cursorAt(desk.centre(item)); };
        // Those in sight, not scrolled away.
        const auto isInSight = [&](const QQuickItem *item) {
            if (!item->isVisible() || !item->isEnabled() || item->width() < 1 || item->height() < 1)
                return false;
            const QPointF middle = item->mapToScene({item->width() / 2, item->height() / 2});
            for (const QQuickItem *around = item->parentItem(); around; around = around->parentItem()) {
                if (around->clip() && !around->contains(around->mapFromScene(middle)))
                    return false;
            }
            return QRectF({}, desk.window->size()).contains(middle);
        };
        int buttons = 0;
        const auto check = [&](QQuickItem *inside) {
            QList<QQuickItem *> items{inside};
            while (!items.isEmpty()) {
                QQuickItem *item = items.takeFirst();
                items += item->childItems();
                if (item->inherits("QQuickAbstractButton") && isInSight(item)) {
                    QVERIFY2(cursorOver(item) == Qt::PointingHandCursor, qPrintable(item->objectName() + u' ' + item->property("text").toString()));
                    ++buttons;
                }
            }
        };
        check(desk.item("sidebar"));
        QCOMPARE(cursorOver(desk.row(desk.workspace->focused())), Qt::PointingHandCursor);
        QCOMPARE(cursorOver(desk.item("bar")), Qt::PointingHandCursor);
        QCOMPARE(cursorOver(desk.item("closeWindow")), Qt::PointingHandCursor);
        QCOMPARE(cursorOver(desk.item("sidebarEdge")), Qt::SplitHCursor);
        // Text is still text.
        QCOMPARE(cursorOver(desk.viewOf(desk.workspace->focused())), Qt::IBeamCursor);
        QVERIFY(buttons >= 5);

        // A menu, whose lines can all be pressed.
        desk.click(desk.row(desk.workspace->focused()), Qt::RightButton);
        QTRY_VERIFY(shown(desk, "closeRow"));
        QCOMPARE(cursorOver(shown(desk, "closeRow")), Qt::PointingHandCursor);
        desk.press(0, {}, Qt::Key_Escape);
        QTRY_VERIFY(!shown(desk, "closeRow"));

        // A panel, where nothing of what lies under it shows through.
        desk.click(desk.item("openSettings"));
        QTRY_VERIFY(shown(desk, "settings"));
        for (int group = 0; group < 7; ++group) {
            QQuickItem *name = desk.withId("groupName", group);
            QCOMPARE(cursorOver(name), Qt::PointingHandCursor);
            desk.click(name);
            check(desk.item("settings"));
            for (QQuickItem *choice : desk.all("choice"))
                QVERIFY(!isInSight(choice) || cursorOver(choice) == Qt::PointingHandCursor);
        }
        QCOMPARE(cursorAt({4, desk.window->height() / 2}), Qt::ArrowCursor);
        desk.press(0, {}, Qt::Key_Escape);
        QTRY_VERIFY(!shown(desk, "settings"));

        desk.click(desk.item("bar"));
        QTRY_VERIFY(!desk.all("found").isEmpty());
        QQuickItem *found = desk.all("found").at(0);
        // Its heading is above it.
        QCOMPARE(cursorAt(found->mapToScene({found->width() / 2, found->height() - 12}).toPoint()), Qt::PointingHandCursor);
    }

    void theGroundUnderTheMouseComesAndGoes()
    {
        const Home home;
        begin(home);
        const auto share = [](const Desk &desk) { return desk.item("toggleSidebar")->property("background").value<QQuickItem *>()->property("share").toReal(); };
        // As on a desktop with a mouse.
        QGuiApplication::styleHints()->setUseHoverEffects(true);
        for (const bool moves : {true, false}) {
            home.write("config/kdeglobals", moves ? "[KDE]\nAnimationDurationFactor=1\n" : "[KDE]\nAnimationDurationFactor=0\n");
            const Desk desk;
            QVERIFY(ready(desk));
            QCOMPARE(share(desk), 0);
            desk.settle(desk.item("toggleSidebar"));
            hover(desk, desk.item("toggleSidebar"));
            QTRY_COMPARE(share(desk), 0.14);
            hover(desk, desk.viewOf(desk.workspace->focused()));
            // It goes slowly, or at once where nothing may move.
            QCOMPARE(share(desk) > 0, moves);
            QTRY_COMPARE(share(desk), 0);
        }
    }

    void whatHappenedMeanwhileIsToldOnTheReturn()
    {
        qputenv("SEAGLASS_TEST_AWAY", "840");
        const Home home;
        begin(home);
        home.write(talkFile().constData(), said("user", "أصلح الأسماء") + changed("/old"));
        const Desk desk;
        QVERIFY(ready(desk));
        const int other = desk.workspace->focused();
        const int claude = openClaude(desk);
        QVERIFY(claude > 0);
        type(desk, QStringLiteral("busy"));
        QTRY_COMPARE_WITH_TIMEOUT(desk.row(claude)->property("state_").toInt(), static_cast<int>(Workspace::State::Working), Soon);
        desk.workspace->show(other);
        QTRY_VERIFY(desk.viewOf(other)->hasActiveFocus());
        QVERIFY(!shown(desk, "away"));
        // Claude goes on alone, and is done.
        const QByteArray before = home.read(talkFile().constData());
        home.write(talkFile().constData(),
                   before + changed("/a/one") + changed("/a/two") + changed("/a/one")
                       + said("assistant", "أصلحت الملفين، ونجحت الاختبارات كلها.\\n\\nهل أحذف القاعدة القديمة أيضًا؟"));
        typeInto(desk.viewOf(claude), QStringLiteral("idle"));
        QTRY_VERIFY_WITH_TIMEOUT(desk.row(claude)->property("unread").toBool(), Soon);
        // What is new stands out in the list.
        QCOMPARE(Desk::in(desk.row(claude), "rowTitle")->property("font").value<QFont>().weight(), QFont::Bold);
        keep(desk, "3-unread");

        // The key that goes to who waits comes here, too.
        desk.press(KeyJ, Both);
        QTRY_COMPARE(desk.workspace->focused(), claude);
        QTRY_VERIFY_WITH_TIMEOUT(shown(desk, "away"), Soon);
        QQuickItem *away = shown(desk, "away");
        QCOMPARE(textIn(away, "awayHead"), QStringLiteral("While you were away for 14 min"));
        QCOMPARE(textIn(away, "awayEvent"), QStringLiteral("Claude is done"));
        QTRY_COMPARE_WITH_TIMEOUT(textIn(away, "awayFiles"), QStringLiteral("Files changed: 2"), Soon);
        QCOMPARE(textIn(away, "awaySaid"), QStringLiteral("هل أحذف القاعدة القديمة أيضًا؟"));
        QVERIFY(!desk.row(claude)->property("unread").toBool());
        // The few lines there are go on below it, with the cursor.
        const TerminalView *view = desk.viewOf(claude);
        QTRY_VERIFY(view->mapToScene({0, 0}).y() >= away->mapToScene({0, away->height()}).y());
        keep(desk, "4-away");
        // It leads to the reply, and is gone once the person works here.
        desk.click(Desk::in(away, "awayRead"));
        QTRY_VERIFY(shown(desk, "reading"));
        desk.workspace->show(claude);
        desk.viewOf(claude)->forceActiveFocus();
        write(desk, QStringLiteral("x"));
        QTRY_VERIFY(!shown(desk, "away"));
    }

    void howLongItWasIsSaidRightInArabic()
    {
        // Not "25 minutes ago", as beside a row.
        prepareWords(*qGuiApp, QLocale(QLocale::English));
        QVERIFY(speak(QLocale::Arabic));
        QCOMPARE(Recent::lasting(25), QStringLiteral("25 دقيقة"));
        QCOMPARE(Recent::lasting(2), QStringLiteral("دقيقتان"));
        QCOMPARE(Recent::lasting(3 * 60 + 5), QStringLiteral("3 ساعات"));
        QCOMPARE(Recent::lasting(2 * 24 * 60), QStringLiteral("يومان"));
        QVERIFY(speak(QLocale::English));
        QCOMPARE(Recent::lasting(25), QStringLiteral("25 min"));
        QCOMPARE(Recent::took(59), QString());
        QCOMPARE(Recent::took(60), QStringLiteral("1 min"));
    }

    void aCommandThatFailedMeanwhileIsTold()
    {
        qputenv("SEAGLASS_TEST_AWAY", "7200");
        const Home home;
        begin(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        // Only what took long is worth a word.
        type(desk, QStringLiteral("sleep 15.2; false"));
        desk.workspace->act(Workspace::Act::NewSession);
        QVERIFY(ready(desk));
        QTRY_VERIFY_WITH_TIMEOUT(desk.row(first)->property("unread").toBool(), 20'000);
        desk.workspace->show(first);
        QTRY_VERIFY_WITH_TIMEOUT(shown(desk, "away"), Soon);
        QCOMPARE(textIn(shown(desk, "away"), "awayHead"), QStringLiteral("While you were away for 2 h"));
        QVERIFY(textIn(shown(desk, "away"), "awayEvent").contains(QStringLiteral("failed")));
        QVERIFY(!Desk::in(shown(desk, "away"), "awayRead")->isVisible());
        desk.click(Desk::in(shown(desk, "away"), "awayClose"));
        QTRY_VERIFY(!shown(desk, "away"));
        // Whoever wants none of it gets none.
        QVERIFY(desk.workspace->changeSetting(QStringLiteral("tell_away"), QStringLiteral("false")));
        QVERIFY(!desk.workspace->tellAway());
    }

    void aFoldedProjectStillSaysWhoNeedsThePerson()
    {
        const Home home;
        begin(home);
        const QString folder = home.folder("home/موقعي");
        const Desk desk;
        QVERIFY(ready(desk));
        const int outside = desk.workspace->focused();
        desk.workspace->addProject(QUrl::fromLocalFile(folder));
        QVERIFY(ready(desk));
        const int claude = desk.workspace->focused();
        const int project = desk.workspace->projectNumberOf(claude);
        QVERIFY(project > 0);
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QTRY_VERIFY_WITH_TIMEOUT(desk.workspace->runsClaude(claude), Soon);
        const auto projectRow = [&] { return desk.withId("projectRow", project); };
        // One click folds it, and its sessions are still there.
        desk.click(Desk::in(projectRow(), "rowTitle"));
        QTRY_VERIFY(!desk.withId("sessionRow", claude));
        QVERIFY(desk.panel(claude)->isVisible());
        QCOMPARE(textIn(projectRow(), "foldedCount"), QStringLiteral("1"));
        QCOMPARE(textIn(projectRow(), "foldedWord"), QString());
        desk.workspace->show(outside);
        typeInto(desk.viewOf(claude), QStringLiteral("waiting"));
        QTRY_COMPARE_WITH_TIMEOUT(textIn(projectRow(), "foldedWord"), QStringLiteral("needs you"), Soon);
        keep(desk, "5-folded");
        // The keys come by, open it and fold it again.
        desk.press(48, Both);
        desk.press(48, Both);
        QVERIFY(QMetaObject::invokeMethod(desk.item("sidebar"), "takeFocus"));
        const auto isCurrent = [&](const QQuickItem *row) { return row && desk.item("rows")->property("currentItem").value<QQuickItem *>() == row; };
        for (int step = 0; step < 4 && !isCurrent(projectRow()); ++step)
            desk.press(103, {}, Qt::Key_Up);
        QVERIFY(isCurrent(projectRow()));
        desk.press(KeyRight, {}, Qt::Key_Right);
        QTRY_VERIFY(desk.row(claude));
        desk.press(KeyLeft, {}, Qt::Key_Left);
        QTRY_VERIFY(!desk.withId("sessionRow", claude));
        // Renaming needs its row.
        QVERIFY(QMetaObject::invokeMethod(desk.item("sidebar"), "rename", claude));
        QTRY_VERIFY(desk.row(claude));
    }

    void theSidebarCanBeMadeWider()
    {
        const Home home;
        begin(home);
        {
            const Desk desk;
            QVERIFY(ready(desk));
            QQuickItem *side = desk.item("sidebar");
            QCOMPARE(side->width(), 272.0);
            const QPoint edge = Desk::centre(desk.item("sidebarEdge"));
            desk.drag(edge, edge + QPoint(100, 0));
            QTRY_COMPARE(side->width(), 372.0);
            // The sessions give way.
            const QQuickItem *panel = desk.panel(desk.workspace->focused());
            QVERIFY(panel->mapToScene({0, 0}).x() >= side->mapToScene({side->width(), 0}).x());
            desk.drag(edge + QPoint(100, 0), edge - QPoint(400, 0));
            QTRY_COMPARE(side->width(), 220.0);
            desk.drag(Desk::centre(desk.item("sidebarEdge")), edge + QPoint(60, 0));
            QTRY_COMPARE(side->width(), 332.0);
            keep(desk, "6-wider");
        }
        const Desk desk;
        QTRY_COMPARE(desk.item("sidebar")->width(), 332.0);
        QTest::mouseDClick(desk.window, Qt::LeftButton, {}, Desk::centre(desk.item("sidebarEdge")));
        QTRY_COMPARE(desk.item("sidebar")->width(), 272.0);
    }

    void aClosedSessionComesBackWithOnePress()
    {
        const Home home;
        begin(home);
        const Desk desk;
        QVERIFY(ready(desk));
        desk.workspace->act(Workspace::Act::NewSession);
        QVERIFY(ready(desk));
        desk.workspace->rename(desk.workspace->focused(), QStringLiteral("ملاحظات"));
        const auto count = [&] { return desk.workspace->panes()->rows().size(); };
        const auto before = count();
        desk.press(KeyW, Both);
        QTRY_COMPARE(count(), before - 1);
        QQuickItem *toast = desk.item("closedToast");
        QTRY_VERIFY(toast->isVisible());
        QVERIFY(textIn(toast, "toastText").contains(QStringLiteral("ملاحظات")));
        keep(desk, "7-closed");
        desk.click(Desk::in(toast, "toastAction"));
        QTRY_COMPARE(count(), before);
        QVERIFY(!toast->isVisible());
        QTRY_COMPARE(desk.workspace->titleOf(desk.workspace->focused()), QStringLiteral("ملاحظات"));
    }

    void thePictureBehindItsNameIsShown()
    {
        const Home home;
        begin(home);
        home.write(talkFile().constData(), withPicture(1, {900, 600}) + withPicture(2, {60, 40}));
        const Desk desk;
        QVERIFY(ready(desk));
        const int claude = openClaude(desk);
        QVERIFY(claude > 0);
        type(desk, QStringLiteral("ما هذا؟ [Image #1] and [Image #2]"));
        TerminalView *view = desk.viewOf(claude);
        int row = -1;
        QTRY_VERIFY([&] {
            for (int at = 0; view->rowAt(at); ++at) {
                if (view->rowAt(at)->reading().text.contains(QStringLiteral("[Image #1]")))
                    row = at;
            }
            return row >= 0;
        }());
        const auto placeOf = [&](const QString &name) {
            const RowLayout::Reading reading = view->rowAt(row)->reading();
            const int cell = reading.cellOf[static_cast<std::size_t>(reading.text.indexOf(name) + 3)];
            return view->rowAt(row)->letterOf(cell).center() + QPointF(0, row * view->cellSize().height());
        };
        hover(desk, view, placeOf(QStringLiteral("[Image #1]")));
        QTRY_COMPARE(view->pointedPicture(), 1);
        QTRY_VERIFY_WITH_TIMEOUT(shown(desk, "pictureTip"), Soon);
        QQuickItem *tip = shown(desk, "pictureTip");
        const QRectF at = tip->mapRectToScene(tip->boundingRect());
        const double share = at.width() / at.height();
        QVERIFY2(share > 1.4 && share < 1.6, qPrintable(QString::number(share)));
        QVERIFY(at.width() <= 580 && at.width() > 300);
        // Not over the words themselves.
        QVERIFY(!at.contains(view->mapToScene(placeOf(QStringLiteral("[Image #1]")))));
        keep(desk, "8-picture");
        // A small one stays small.
        hover(desk, view, placeOf(QStringLiteral("[Image #2]")));
        QTRY_VERIFY_WITH_TIMEOUT(shown(desk, "pictureTip") && tip->width() < 100, Soon);
        hover(desk, view, {view->width() / 2, view->height() - 5});
        QTRY_VERIFY(!shown(desk, "pictureTip"));
        QCOMPARE(view->pointedPicture(), 0);
    }
};

QTEST_MAIN(ManyTest)

#include "tst_many.moc"
