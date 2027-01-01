#include <QClipboard>
#include <QGuiApplication>
#include <QQuickTextDocument>
#include <QTest>
#include <QTextDocument>

#include "bash.h"

namespace {

constexpr quint32 KeyL = 38;
constexpr quint32 KeyM = 50;
constexpr quint32 KeyReturn = 28;

/// A window with a made-up Codex or Antigravity in it, which somebody talks to.
struct Room
{
    explicit Room(const QString &command)
    {
        prepare(home);
        QFile script(QStringLiteral(STAND_IN_CHAT));
        ready = script.open(QFile::ReadOnly);
        const QByteArray text = script.readAll();
        for (const char *name : {"home/bin/codex", "home/bin/agy"}) {
            home.write(name, text);
            QFile::setPermissions(home.path(name), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        }
        desk = std::make_unique<Desk>();
        ready = ready && ::ready(*desk);
        session = desk->workspace->focused();
        type(*desk, command);
        ready = ready && QTest::qWaitFor([&] { return panel()->property("talks").toBool(); }, 5000);
    }
    QQuickItem *panel() const { return desk->panel(session); }
    QString toast() const
    {
        QQuickItem *found = Desk::in(panel(), "toastText");
        return found ? found->property("text").toString() : QString();
    }
    bool isKnown() const { return desk->workspace->desk().conversation(static_cast<quint32>(session)).known; }
    QQuickItem *part(const char *name) const
    {
        QQuickItem *found = Desk::in(panel(), name);
        return found && found->isVisible() ? found : nullptr;
    }
    QString read() const
    {
        QQuickItem *reading = desk->item("reading");
        QQuickItem *field = reading && reading->isVisible() ? Desk::in(reading, "readingText") : nullptr;
        if (!field)
            return {};
        return field->property("textDocument").value<QQuickTextDocument *>()->textDocument()->toPlainText().trimmed();
    }

    Home home;
    std::unique_ptr<Desk> desk;
    int session = 0;
    bool ready = false;
};

} // namespace

/// What belongs to a conversation, in sessions with Codex and Antigravity.
class ChatsTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void whatBelongsToAConversationIsThere_data()
    {
        QTest::addColumn<QString>("command");
        QTest::addColumn<QString>("name");
        QTest::newRow("codex") << QStringLiteral("codex") << QStringLiteral("Codex");
        QTest::newRow("agy") << QStringLiteral("agy") << QStringLiteral("Antigravity");
    }
    void whatBelongsToAConversationIsThere()
    {
        QFETCH(QString, command);
        QFETCH(QString, name);
        const Room room(command);
        QVERIFY(room.ready);
        const Desk &desk = *room.desk;
        QVERIFY(room.part("pageRead"));
        QVERIFY(room.part("pageMessages"));
        // Before the first message, nobody knows of a conversation.
        const QString later = QStringLiteral("The conversation with %1 is known once you have sent a message.").arg(name);
        desk.press(KeyL, Both);
        QTRY_COMPARE(desk.workspace->notices(), QStringList{later});
        desk.workspace->dismissNotices();
        desk.view->perform(static_cast<int>(Workspace::Act::CopyOutput));
        QTRY_COMPARE(room.toast(), later);
        type(desk, QStringLiteral("ask Mend the gate"));
        QTRY_VERIFY_WITH_TIMEOUT(room.isKnown(), 8000);
        type(desk, QStringLiteral("answer It is mended."));
        // The name of the session, and what was said last, in the list.
        QTRY_COMPARE_WITH_TIMEOUT(desk.workspace->panes()->rows().front().title, QStringLiteral("Mend the gate"), 8000);
        QTRY_COMPARE_WITH_TIMEOUT(desk.workspace->panes()->rows().front().words, QStringLiteral("It is mended."), 8000);
        // The reply as a page, and copied.
        desk.press(KeyL, Both);
        QTRY_COMPARE(room.read(), QStringLiteral("It is mended."));
        QCOMPARE(desk.item("readingText")->property("activeFocus").toBool(), true);
        desk.press(KeyL, Both);
        QTRY_COMPARE(room.read(), QString());
        desk.view->perform(static_cast<int>(Workspace::Act::CopyOutput));
        QTRY_COMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("It is mended."));
        QTRY_COMPARE(room.toast(), QStringLiteral("%1's last reply is copied.").arg(name));
        // Every message, and the way from there to its reply.
        desk.press(KeyM, Both);
        QTRY_VERIFY(room.part("messageText"));
        QCOMPARE(room.part("messageText")->property("text").toString(), QStringLiteral("Mend the gate"));
        desk.press(KeyReturn, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_COMPARE(room.read(), QStringLiteral("It is mended."));
        // It is only written to where that is certain to work.
        QVERIFY(!room.part("writingText"));
    }

    void anotherConversationTakesThePageWithIt()
    {
        const Room room(QStringLiteral("codex"));
        QVERIFY(room.ready);
        const Desk &desk = *room.desk;
        type(desk, QStringLiteral("ask One"));
        QTRY_VERIFY_WITH_TIMEOUT(room.isKnown(), 8000);
        type(desk, QStringLiteral("answer The first."));
        desk.press(KeyL, Both);
        QTRY_COMPARE(room.read(), QStringLiteral("The first."));
        desk.view->forceActiveFocus();
        type(desk, QStringLiteral("new"));
        QTRY_VERIFY_WITH_TIMEOUT(!room.isKnown(), 8000);
        // What was there can still be read.
        QCOMPARE(room.read(), QStringLiteral("The first."));
        type(desk, QStringLiteral("ask Two"));
        type(desk, QStringLiteral("answer The second."));
        QTRY_COMPARE_WITH_TIMEOUT(room.read(), QStringLiteral("The second."), 8000);
    }

    void itGoesOnAfterARestart()
    {
        Room room(QStringLiteral("codex"));
        QVERIFY(room.ready);
        type(*room.desk, QStringLiteral("ask Mend the gate"));
        QTRY_COMPARE_WITH_TIMEOUT(room.desk->workspace->panes()->rows().front().title, QStringLiteral("Mend the gate"), 8000);
        QTRY_VERIFY_WITH_TIMEOUT(room.isKnown(), 8000);
        room.desk.reset();
        room.desk = std::make_unique<Desk>();
        const Desk &desk = *room.desk;
        QCOMPARE(desk.workspace->panes()->rows().front().title, QStringLiteral("Mend the gate"));
        QTRY_VERIFY(room.part("offer"));
        desk.press(KeyReturn, {}, Qt::Key_Return, QStringLiteral("\r"));
        const auto screen = [&] { return textRows(desk.view).join(QString()); };
        const bool typed = QTest::qWaitFor([&] { return screen().contains(QStringLiteral("codex resume 0199c002-0000-7000-8000-000000000001")); }, 3000);
        QVERIFY2(typed, qPrintable(textRows(desk.view).join(u'|')));
        QTRY_VERIFY(room.panel()->property("talks").toBool());
        desk.press(KeyM, Both);
        QTRY_VERIFY(room.part("messageText"));
    }
};

QTEST_MAIN(ChatsTest)
#include "tst_chats.moc"
