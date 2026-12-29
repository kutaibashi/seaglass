#include <QDBusContext>
#include <QDBusMessage>
#include <QJsonArray>
#include <QJsonObject>
#include <QNetworkRequest>
#include <QPointer>
#include <QTest>

#include "bash.h"
#include "helper.h"
#include "model.h"

// The helper: what goes out is seen first, and what comes back never runs.

namespace {

/// The wallet of the desktop, made up.
class Purse : public QObject, protected QDBusContext
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.KWallet")

public:
    QMap<QString, QString> kept;
    int opened = 0;
    /// It answers only when it is let.
    bool waits = false;
    QDBusMessage asked;
    void answer(const QString &key)
    {
        waits = false;
        Notifications::bus().send(asked.createReply(key));
    }

public Q_SLOTS:
    Q_SCRIPTABLE QString networkWallet() { return QStringLiteral("made-up"); }
    Q_SCRIPTABLE int open(const QString &wallet, qlonglong, const QString &)
    {
        ++opened;
        return wallet == QStringLiteral("made-up") ? 7 : -1;
    }
    Q_SCRIPTABLE bool createFolder(int handle, const QString &, const QString &) { return handle == 7; }
    Q_SCRIPTABLE int writePassword(int, const QString &folder, const QString &entry, const QString &value, const QString &)
    {
        kept[folder + u'|' + entry] = value;
        return 0;
    }
    Q_SCRIPTABLE QString readPassword(int, const QString &folder, const QString &entry, const QString &)
    {
        if (waits) {
            setDelayedReply(true);
            asked = message();
        }
        return kept.value(folder + u'|' + entry);
    }
    Q_SCRIPTABLE int removeEntry(int, const QString &folder, const QString &entry, const QString &)
    {
        kept.remove(folder + u'|' + entry);
        return 0;
    }
    Q_SCRIPTABLE int close(int, bool, const QString &) { return 0; }
};

void turnOn(const Home &home, const QByteArray &address)
{
    home.write("config/seaglass/settings.toml", "ai = true\nai_address = \"" + address + "\"\nai_model = \"stand-in\"\n");
}

QString text(const Desk &desk, const char *name) { return desk.item(name)->property("text").toString(); }

QString answer(const Desk &desk)
{
    auto *document = desk.item("helperAnswer")->property("textDocument").value<QQuickTextDocument *>();
    return document->textDocument()->toPlainText();
}

QString problem(const Desk &desk)
{
    const QQuickItem *item = desk.item("helperProblem");
    return item->isVisible() ? item->property("text").toString() : QString();
}

bool sees(const Desk &desk, const char *name)
{
    return QTest::qWaitFor([&] { return desk.item(name) && desk.item(name)->isVisible(); }, 5000);
}

void open(const Desk &desk)
{
    QVERIFY(QMetaObject::invokeMethod(desk.item("helper"), "begin", Q_ARG(TerminalView *, desk.view), Q_ARG(bool, false)));
    QVERIFY(sees(desk, "helperCard"));
}

/// What the only message of a request says.
QString said(const Model::Request &request)
{
    const QJsonArray messages = request.body["messages"].toArray();
    return messages.size() == 1 ? messages[0]["content"].toString() : QStringLiteral("not one message");
}

} // namespace

class HelperTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void initTestCase()
    {
        // Never the real desktop.
        QVERIFY(qEnvironmentVariableIsSet("SEAGLASS_TEST_BUS"));
        QVERIFY(Notifications::bus().registerObject(QStringLiteral("/modules/kwalletd6"), &m_purse,
                                                    QDBusConnection::ExportScriptableSlots));
        QVERIFY(Notifications::bus().registerService(QStringLiteral("org.kde.kwalletd6")));
    }
    void init()
    {
        m_purse.kept.clear();
        m_purse.opened = 0;
    }

    void withoutTheSettingThereIsNone()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        QVERIFY(!desk.workspace->offers(Workspace::Act::Ask));
        QVERIFY(desk.workspace->changeSetting(QStringLiteral("ai"), QStringLiteral("true")));
        QVERIFY(desk.workspace->offers(Workspace::Act::Ask));
        QCOMPARE(desk.workspace->aiModel(), QStringLiteral("claude-opus-5-6"));
    }

    void whatGoesOutIsSeenFirst()
    {
        const Model model;
        const Home home;
        prepare(home);
        turnOn(home, model.address());
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("cat /not-there"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("No such file")));
        QVERIFY(ready(desk));
        open(desk);
        QTRY_VERIFY(text(desk, "helperAttached").startsWith(QStringLiteral("$ cat /not-there\n")));
        QVERIFY(text(desk, "helperAttached").contains(QStringLiteral("No such file")));
        // Not only filled in, but in sight.
        QTRY_VERIFY(desk.item("helperAttached")->isVisible() && desk.item("helperAttached")->height() > 0);
        QVERIFY(text(desk, "helperWhere").contains(QStringLiteral("127.0.0.1")));
        QTest::qWait(300);
        QVERIFY(model.requests.isEmpty());
        // Without a question, what happened is explained.
        desk.click(desk.item("helperSend"));
        QTRY_COMPARE(answer(desk), QStringLiteral("It is not there."));
        QCOMPARE(model.requests.size(), 1);
        const Model::Request &request = model.requests.constFirst();
        QVERIFY(request.head.startsWith("POST /v1/messages HTTP/1.1"));
        QCOMPARE(request.body["model"].toString(), QStringLiteral("stand-in"));
        QVERIFY(request.body["stream"].toBool());
        QVERIFY(said(request).contains(QStringLiteral("cat /not-there")));
        QVERIFY(said(request).contains(QStringLiteral("No such file")));
        // A model on this computer needs no key, and the wallet stays shut.
        QVERIFY(!request.head.toLower().contains("x-api-key"));
        QCOMPARE(m_purse.opened, 0);
        QCOMPARE(problem(desk), QString());
    }

    void whatIsTakenOutStaysHere()
    {
        const Model model;
        const Home home;
        prepare(home);
        turnOn(home, model.address());
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo secret-word"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("secret-word")));
        QVERIFY(ready(desk));
        open(desk);
        QTRY_VERIFY(text(desk, "helperAttached").contains(QStringLiteral("secret-word")));
        desk.item("helperAttached")->setProperty("text", QString());
        // With nothing at all there is nothing to send.
        QVERIFY(!desk.item("helperSend")->isEnabled());
        desk.item("helperQuestion")->forceActiveFocus();
        write(desk, QStringLiteral("how do I list files"));
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_COMPARE(model.requests.size(), 1);
        QCOMPARE(said(model.requests.constFirst()), QStringLiteral("how do I list files"));
    }

    void aCommandIsPutAtThePromptAndDoesNotRun()
    {
        Model model;
        model.pieces = {"Use this:\n\n```\ntouch ", "made-by-it\n```\n"};
        const Home home;
        prepare(home);
        turnOn(home, model.address());
        const Desk desk;
        QVERIFY(ready(desk));
        open(desk);
        desk.item("helperQuestion")->setProperty("text", QStringLiteral("make a file"));
        desk.click(desk.item("helperSend"));
        QVERIFY(sees(desk, "putCode"));
        // The same button stays there, whatever else is written.
        const QPointer<QQuickItem> put = desk.item("putCode");
        QTRY_VERIFY(answer(desk).contains(QStringLiteral("made-by-it")));
        QTest::qWait(200);
        QVERIFY(put);
        desk.click(put);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("me> touch made-by-it")));
        QTRY_VERIFY(desk.view->hasActiveFocus());
        QVERIFY(!desk.item("helperCard")->isVisible());
        QTest::qWait(500);
        QVERIFY(!QFile::exists(home.path("home/made-by-it")));
    }

    void aKeyIsAskedForAndKeptInTheWallet()
    {
        Model model;
        model.key = "sk-made-up";
        const Home home;
        prepare(home);
        turnOn(home, model.address());
        {
            const Desk desk;
            QVERIFY(ready(desk));
            open(desk);
            desk.item("helperQuestion")->setProperty("text", QStringLiteral("hello"));
            desk.click(desk.item("helperSend"));
            QVERIFY(sees(desk, "helperKey"));
            desk.item("helperKey")->forceActiveFocus();
            write(desk, QStringLiteral("sk-made-up"));
            // Nobody reads it over a shoulder.
            QVERIFY(!desk.item("helperKey")->property("displayText").toString().contains(QStringLiteral("made")));
            desk.click(desk.item("helperSave"));
            QTRY_COMPARE(m_purse.kept.size(), 1);
            QCOMPARE(m_purse.kept.firstKey(), QStringLiteral("Seaglass|") + QString::fromUtf8(model.address()));
            QCOMPARE(m_purse.kept.first(), QStringLiteral("sk-made-up"));
            QCOMPARE(text(desk, "helperKey"), QString());
            QVERIFY(!home.read("config/seaglass/settings.toml").contains("sk-made-up"));
            QVERIFY(sees(desk, "helperSend"));
            // The question still stands there.
            desk.click(desk.item("helperSend"));
            QTRY_COMPARE(answer(desk), QStringLiteral("It is not there."));
        }
        const Desk desk;
        QVERIFY(ready(desk));
        open(desk);
        desk.item("helperQuestion")->setProperty("text", QStringLiteral("hello"));
        desk.click(desk.item("helperSend"));
        QTRY_COMPARE(answer(desk), QStringLiteral("It is not there."));
        // It can be forgotten.
        desk.click(desk.item("helperChange"));
        QVERIFY(sees(desk, "helperForget"));
        desk.click(desk.item("helperForget"));
        QTRY_VERIFY(m_purse.kept.isEmpty());
    }

    void aKeyFromBeforeTheNewNameStillCounts()
    {
        Model model;
        model.key = "sk-made-up";
        m_purse.kept[QStringLiteral("Arabic Terminal|") + QString::fromUtf8(model.address())] = QStringLiteral("sk-made-up");
        const Home home;
        prepare(home);
        turnOn(home, model.address());
        const Desk desk;
        QVERIFY(ready(desk));
        open(desk);
        desk.item("helperQuestion")->setProperty("text", QStringLiteral("hello"));
        desk.click(desk.item("helperSend"));
        QTRY_COMPARE(answer(desk), QStringLiteral("It is not there."));
        desk.click(desk.item("helperChange"));
        QVERIFY(sees(desk, "helperForget"));
        desk.click(desk.item("helperForget"));
        QTRY_VERIFY(m_purse.kept.isEmpty());
    }

    void aKeyIsNotKeptForAnAddressThatCouldNotBeSaved()
    {
        const Home home;
        prepare(home);
        turnOn(home, "https://one.invalid");
        const Desk desk;
        QVERIFY(ready(desk));
        open(desk);
        desk.click(desk.item("helperChange"));
        QVERIFY(sees(desk, "helperAddress"));
        desk.item("helperAddress")->setProperty("text", QStringLiteral("https://two.invalid"));
        desk.item("helperKey")->setProperty("text", QStringLiteral("sk-of-two"));
        const QString folder = home.path("config/seaglass");
        QVERIFY(QFile::setPermissions(folder, QFile::ReadOwner | QFile::ExeOwner));
        desk.click(desk.item("helperSave"));
        QTest::qWait(300);
        QVERIFY(QFile::setPermissions(folder, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner));
        QVERIFY(m_purse.kept.isEmpty());
        // It says so, and what was typed is still there.
        QVERIFY(problem(desk).contains(QStringLiteral("saved")));
        QVERIFY(desk.item("helperKey")->isVisible());
        desk.click(desk.item("helperSave"));
        QTRY_COMPARE(m_purse.kept.value(QStringLiteral("Seaglass|https://two.invalid")), QStringLiteral("sk-of-two"));
        QCOMPARE(m_purse.kept.size(), 1);
        QCOMPARE(problem(desk), QString());
    }

    void aForgottenKeyDoesNotComeBack()
    {
        const Home home;
        prepare(home);
        turnOn(home, "https://one.invalid");
        const Desk desk;
        QVERIFY(ready(desk));
        open(desk);
        m_purse.waits = true;
        desk.item("helperQuestion")->setProperty("text", QStringLiteral("hello"));
        desk.click(desk.item("helperSend"));
        QTRY_VERIFY(m_purse.asked.type() == QDBusMessage::MethodCallMessage);
        desk.click(desk.item("helperStop"));
        desk.click(desk.item("helperChange"));
        desk.click(desk.item("helperForget"));
        m_purse.answer(QStringLiteral("sk-old"));
        QTest::qWait(200);
        desk.click(desk.item("helperSend"));
        // So it is asked for.
        QVERIFY(sees(desk, "helperKey"));
    }

    void aSessionInItsOwnWindowGetsTheCommandItself()
    {
        Model model;
        model.pieces = {"```\ntouch here\n```\n"};
        const Home home;
        prepare(home);
        turnOn(home, model.address());
        home.write("config/seaglass/settings.toml",
                   home.read("config/seaglass/settings.toml") + "more_windows = true\n");
        const Desk desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        desk.workspace->act(Workspace::Act::NewSession);
        const int second = desk.workspace->focused();
        QVERIFY(ready(desk));
        TerminalView *here = desk.viewOf(second);
        const QPointer<QQuickItem> panel = desk.panel(first);
        desk.workspace->setApart(first, true);
        QTRY_VERIFY(panel && panel->window() && panel->window() != desk.window);
        QQuickWindow *own = panel->window();
        QVERIFY(QTest::qWaitForWindowActive(own));
        auto *view = panel->property("view").value<TerminalView *>();
        QVERIFY(QMetaObject::invokeMethod(panel, "helpRequested", Q_ARG(TerminalView *, view), Q_ARG(bool, false)));
        // The box is in the main window, which comes to the front.
        QVERIFY(QTest::qWaitForWindowActive(desk.window));
        QVERIFY(sees(desk, "helperCard"));
        desk.item("helperQuestion")->setProperty("text", QStringLiteral("make a file"));
        desk.click(desk.item("helperSend"));
        QVERIFY(sees(desk, "putCode"));
        desk.click(desk.item("putCode"));
        QVERIFY(Desk::shows(view, QStringLiteral("me> touch here")));
        QVERIFY(QTest::qWaitForWindowActive(own));
        QVERIFY(!Desk::textOf(here).contains(QStringLiteral("touch")));
    }

    void aKeyGoesOnlyWhereItBelongs()
    {
        m_purse.kept[QStringLiteral("Seaglass|https://one.invalid")] = QStringLiteral("sk-of-one");
        const Home home;
        prepare(home);
        turnOn(home, "https://two.invalid");
        const Desk desk;
        QVERIFY(ready(desk));
        open(desk);
        desk.item("helperQuestion")->setProperty("text", QStringLiteral("hello"));
        desk.click(desk.item("helperSend"));
        QVERIFY(sees(desk, "helperKey"));
        // Without a lock on the way, nothing goes to another computer.
        QVERIFY(desk.workspace->changeSetting(QStringLiteral("ai_address"), QStringLiteral("\"http://one.invalid\"")));
        desk.click(desk.item("helperBack"));
        desk.click(desk.item("helperSend"));
        QTRY_VERIFY(problem(desk).contains(QStringLiteral("https://")));
        QVERIFY(!Helper::place(QStringLiteral("http://one.invalid")).isValid());
        QVERIFY(!Helper::place(QStringLiteral("http://127.0.0.1.one.invalid")).isValid());
        QVERIFY(!Helper::place(QStringLiteral("https://me:word@one.invalid")).isValid());
        QCOMPARE(Helper::place(QStringLiteral("http://localhost:11434/v1/")).toString(), QStringLiteral("http://localhost:11434"));
    }

    void onlyClaudeIsAskedInItsOwnWay()
    {
        const QUrl claude(QStringLiteral("https://api.anthropic.com"));
        const QNetworkRequest request = Helper::request(claude, QStringLiteral("claude-opus-5-6"), "sk-made-up");
        QCOMPARE(request.url(), QUrl(QStringLiteral("https://api.anthropic.com/v1/messages")));
        QCOMPARE(request.rawHeader("x-api-key"), QByteArray("sk-made-up"));
        QCOMPARE(request.rawHeader("anthropic-version"), QByteArray("2026-10-21"));
        QCOMPARE(request.rawHeader("anthropic-beta"), QByteArray("server-side-fallback-2026-07-01"));
        // The key follows nobody who sends it elsewhere.
        QCOMPARE(request.attribute(QNetworkRequest::RedirectPolicyAttribute).toInt(),
                 static_cast<int>(QNetworkRequest::ManualRedirectPolicy));
        const QJsonObject body = Helper::body(claude, QStringLiteral("claude-opus-5-6"), QStringLiteral("a"), QStringLiteral("b"));
        QCOMPARE(body["fallbacks"].toString(), QStringLiteral("default"));
        QVERIFY(!body.contains(QStringLiteral("temperature")));
        const QUrl here(QStringLiteral("http://127.0.0.1:1"));
        QCOMPARE(Helper::request(here, QStringLiteral("any"), {}).rawHeader("anthropic-version"), QByteArray("2023-06-01"));
        QVERIFY(!Helper::body(here, QStringLiteral("any"), QStringLiteral("a"), {}).contains(QStringLiteral("fallbacks")));
    }

    void faultsAreSaid_data()
    {
        QTest::addColumn<int>("status");
        QTest::addColumn<QByteArray>("reason");
        QTest::addColumn<QString>("words");
        QTest::newRow("busy") << 529 << QByteArray() << QStringLiteral("busy");
        QTest::newRow("too often") << 429 << QByteArray() << QStringLiteral("too much");
        QTest::newRow("no such model") << 404 << QByteArray() << QStringLiteral("stand-in");
        QTest::newRow("something else") << 400 << QByteArray() << QStringLiteral("what it says");
        QTest::newRow("declined") << 200 << QByteArray("refusal") << QStringLiteral("declined");
        QTest::newRow("too long") << 200 << QByteArray("max_tokens") << QStringLiteral("too long");
        QTest::newRow("broken off") << 200 << QByteArray("broken") << QStringLiteral("broke off");
    }
    void faultsAreSaid()
    {
        QFETCH(int, status);
        QFETCH(QByteArray, reason);
        QFETCH(QString, words);
        Model model;
        model.status = status;
        model.reason = reason;
        model.fault = "what it says";
        const Home home;
        prepare(home);
        turnOn(home, model.address());
        const Desk desk;
        QVERIFY(ready(desk));
        open(desk);
        desk.item("helperQuestion")->setProperty("text", QStringLiteral("hello"));
        desk.click(desk.item("helperSend"));
        QTRY_VERIFY2(problem(desk).contains(words), qPrintable(problem(desk)));
        // What came until then stays.
        QCOMPARE(answer(desk), status == 200 ? QStringLiteral("It is not there.") : QString());
        QVERIFY(desk.item("helperSend")->isEnabled());
    }

    void nobodyThereIsSaid()
    {
        QByteArray address;
        {
            const Model model;
            address = model.address();
        }
        const Home home;
        prepare(home);
        turnOn(home, address);
        const Desk desk;
        QVERIFY(ready(desk));
        open(desk);
        desk.item("helperQuestion")->setProperty("text", QStringLiteral("hello"));
        desk.click(desk.item("helperSend"));
        QTRY_VERIFY(problem(desk).contains(QStringLiteral("127.0.0.1")));
    }

    void itCanBeStopped()
    {
        Model model;
        model.silent = true;
        const Home home;
        prepare(home);
        turnOn(home, model.address());
        const Desk desk;
        QVERIFY(ready(desk));
        open(desk);
        desk.item("helperQuestion")->setProperty("text", QStringLiteral("hello"));
        desk.click(desk.item("helperSend"));
        QTRY_COMPARE(answer(desk), QStringLiteral("It is not there."));
        desk.click(desk.item("helperStop"));
        QTRY_COMPARE(model.gone, 1);
        QCOMPARE(answer(desk), QStringLiteral("It is not there."));
        QCOMPARE(problem(desk), QString());
        // Whoever closes it stops it, too.
        desk.click(desk.item("helperSend"));
        QTRY_COMPARE(model.requests.size(), 2);
        desk.press(1, {}, Qt::Key_Escape);
        QTRY_COMPARE(model.gone, 2);
        QTRY_VERIFY(desk.view->hasActiveFocus());
    }

private:
    Purse m_purse;
};

QTEST_MAIN(HelperTest)
#include "tst_helper.moc"
