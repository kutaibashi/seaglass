#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QQmlEngine>
#include <QSignalSpy>
#include <QTcpServer>
#include <QTcpSocket>
#include <QUrlQuery>

#include "bash.h"
#include "interface.h"
#include "portal.h"
#include "updates.h"

namespace {

constexpr const char *Settings = "config/seaglass/settings.toml";
constexpr const char *Memory = "data/seaglass/updates.json";

/// Answers as GitHub does when it is asked for the newest version.
class Releases : public QTcpServer
{
    Q_OBJECT

public:
    QList<QByteArray> asked;
    int status = 200;
    QByteArray answer = version("v9.8.7");

    Releases()
    {
        connect(this, &QTcpServer::newConnection, this, [this] {
            while (QTcpSocket *socket = nextPendingConnection()) {
                connect(socket, &QTcpSocket::disconnected, socket, &QObject::deleteLater);
                connect(socket, &QTcpSocket::readyRead, this, [this, socket] {
                    asked += socket->readAll();
                    socket->write("HTTP/1.1 " + QByteArray::number(status) + " x\r\nContent-Length: " + QByteArray::number(answer.size())
                                  + "\r\nConnection: close\r\n\r\n" + answer);
                    socket->disconnectFromHost();
                });
            }
        });
        listen(QHostAddress::LocalHost);
    }
    QUrl address() const { return QUrl(QStringLiteral("http://127.0.0.1:%1/latest").arg(serverPort())); }
    static QByteArray version(const char *tag)
    {
        QJsonArray files;
        for (const char *name : {"seaglass_9.8.7_amd64.deb", "seaglass-9.8.7-1.fc45.x86_64.rpm", "seaglass-9.8.7-1-x86_64.pkg.tar.zst"})
            files += QJsonObject{{QStringLiteral("name"), QLatin1StringView(name)}};
        return QJsonDocument(QJsonObject{{QStringLiteral("tag_name"), QLatin1StringView(tag)},
                                         {QStringLiteral("body"), QStringLiteral("- Tides are shown.")},
                                         {QStringLiteral("assets"), files}})
            .toJson();
    }
};

QString said(const Desk &desk) { return desk.item("newsText")->property("text").toString(); }
bool shown(const Desk &desk, const char *name) { return desk.item(name)->isVisible(); }

void openAbout(const Desk &desk)
{
    desk.click(desk.item("openSettings"));
    desk.click(desk.withId("groupName", 7));
    desk.settle(desk.item("checkVersion"));
}
QString noteOf(const Desk &desk)
{
    const QQuickItem *setting = desk.item("checkVersion")->parentItem()->parentItem();
    return setting->property("text").toString() + QStringLiteral(" | ") + setting->property("note").toString();
}
/// A setting may stand far down.
void pressSetting(const Desk &desk, const char *name)
{
    QQuickItem *button = desk.item(name);
    button->forceActiveFocus(Qt::TabFocusReason);
    desk.settle(button);
    desk.click(button);
}

} // namespace

class UpdatesTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void initTestCase()
    {
        // Never the real desktop, nor the real GitHub.
        QVERIFY(qEnvironmentVariableIsSet("SEAGLASS_TEST_BUS"));
        QDBusConnection bus = Notifications::bus();
        QVERIFY(bus.registerObject(QStringLiteral("/org/freedesktop/portal/desktop"), &m_portal, QDBusConnection::ExportScriptableSlots));
        QVERIFY(bus.registerService(QStringLiteral("org.freedesktop.portal.Desktop")));
        Updates::soon = 50;
        Updates::often = 50;
    }
    void init()
    {
        prepareInterface(*qGuiApp, QLocale(QLocale::English));
        Updates::place.clear();
        Updates::program.clear();
        Updates::again = false;
        Updates::prepare();
    }

    void aNewerVersionIsSaidInTheSidebar()
    {
        const Home home;
        prepare(home);
        home.write("system/var/lib/dpkg/info/seaglass.list", {});
        Updates::root = home.path("system") + u'/';
        Updates::program = QStringLiteral("/usr/bin/seaglass");
        Releases github;
        Updates::place = github.address();
        {
            const Desk desk;
            QVERIFY(ready(desk));
            QTRY_VERIFY(shown(desk, "news"));
            QCOMPARE(said(desk), QStringLiteral("Seaglass 9.8.7 is out."));
            // It names no person and no computer, and is asked once a day.
            QTest::qWait(300);
            QCOMPARE(github.asked.size(), 1);
            const QByteArray head = github.asked.constFirst();
            QVERIFY(head.startsWith("GET /latest HTTP/1.1\r\n") && head.contains("User-Agent: Seaglass\r\n"));
            QVERIFY(!head.contains("Cookie") && !head.contains(APP_VERSION));
            desk.click(desk.item("whatIsNew"));
            QTRY_VERIFY(desk.item("reading")->isVisible());
            QTRY_VERIFY(home.read("home/.cache/seaglass/What's new.md").contains("- Tides are shown."));
            // The command waits at the prompt for the person.
            desk.click(desk.item("getVersion"));
            const QString command = QStringLiteral("me> wget -O ~/.cache/seaglass/seaglass_9.8.7_amd64.deb "
                                                   "https://github.com/kutaibashi/seaglass/releases/download/v9.8.7/seaglass_9.8.7_amd64.deb "
                                                   "&& sudo apt install ~/.cache/seaglass/seaglass_9.8.7_amd64.deb");
            // It takes more than one row.
            QTRY_COMPARE(textRows(desk.viewOf(desk.workspace->focused())).join(QString()).remove(u' '), QString(command).remove(u' '));
            QVERIFY(QTest::qWaitFor([&] { return desk.viewOf(desk.workspace->focused())->hasActiveFocus(); }));
            QVERIFY(QDir(home.path("home/.cache/seaglass")).entryList({QStringLiteral("*.deb")}).isEmpty());
        }
        {
            // Asked today already, it is still known.
            const Desk desk;
            QTRY_VERIFY(shown(desk, "news"));
            QTest::qWait(300);
            QCOMPARE(github.asked.size(), 1);
            desk.click(desk.item("skipVersion"));
            QVERIFY(!shown(desk, "news"));
        }
        const Desk desk;
        QTest::qWait(300);
        QVERIFY(!shown(desk, "news"));
        // Whoever looks for it finds it all the same.
        openAbout(desk);
        QVERIFY(noteOf(desk).startsWith(QStringLiteral("Seaglass 9.8.7 is out")));
    }

    void aDayLaterItAsksAgain()
    {
        const Home home;
        Releases github;
        Updates::place = github.address();
        const auto asked = [](qint64 ago) {
            return "{\"seen\":\"" APP_VERSION "\",\"asked\":" + QByteArray::number(QDateTime::currentSecsSinceEpoch() - ago) + "}";
        };
        home.write(Memory, asked(23 * 3600));
        {
            const Desk desk;
            QTest::qWait(300);
            QCOMPARE(github.asked.size(), 0);
        }
        home.write(Memory, asked(25 * 3600));
        const Desk desk;
        QTRY_COMPARE(github.asked.size(), 1);
        QTRY_VERIFY(shown(desk, "news"));
    }

    void turnedOffItAsksOnlyWhenToldTo()
    {
        const Home home;
        home.write(Settings, "beginning = \"known\"\ncheck_updates = false\n");
        Releases github;
        Updates::place = github.address();
        const Desk desk;
        QTest::qWait(300);
        QCOMPARE(github.asked.size(), 0);
        openAbout(desk);
        QCOMPARE(noteOf(desk), QStringLiteral("New versions | Not asked yet"));
        // Busy, it has no version to tell.
        github.status = 403;
        desk.click(desk.item("checkVersion"));
        QTRY_COMPARE(noteOf(desk), QStringLiteral("New versions | GitHub gave no answer that helps. Try again later."));
        github.status = 200;
        github.answer = Releases::version("v" APP_VERSION);
        desk.click(desk.item("checkVersion"));
        QTRY_VERIFY(noteOf(desk).startsWith(QStringLiteral("This is the newest version | Asked: ")));
        QVERIFY(!shown(desk, "news"));
        github.close();
        desk.click(desk.item("checkVersion"));
        QTRY_VERIFY(noteOf(desk).endsWith(QStringLiteral("GitHub could not be reached. Are you online?")));
        pressSetting(desk, "check_updates");
        QVERIFY(home.read(Settings).contains("check_updates = true"));
    }

    void whatIsNoVersionIsNotBelieved()
    {
        const Home home;
        Releases github;
        Updates::place = github.address();
        Updates updates;
        for (const char *tag : {"nightly", "v9.8.7; reboot", "v9.8.7\n", "9", "v0.0.1", "", "../9.8.7"}) {
            github.answer = Releases::version(tag);
            updates.ask();
            QTRY_VERIFY(!updates.isAsking());
            QVERIFY2(updates.newest().isEmpty() && updates.command().isEmpty(), tag);
        }
        github.answer = "<html>";
        updates.ask();
        QTRY_VERIFY(!updates.isAsking());
        QVERIFY(updates.newest().isEmpty() && !updates.problem().isEmpty());
    }

    void eachSystemHasItsCommand_data()
    {
        QTest::addColumn<QByteArray>("file");
        QTest::addColumn<QByteArray>("text");
        QTest::addColumn<QString>("line");
        const QString from = QStringLiteral("https://github.com/kutaibashi/seaglass/releases/download/v9.8.7/");
        QTest::newRow("Fedora") << QByteArray("etc/os-release") << QByteArray("NAME=x\nID=fedora\nVERSION_ID=45\n")
                                << QString(QStringLiteral("sudo dnf install ") + from + QStringLiteral("seaglass-9.8.7-1.fc45.x86_64.rpm"));
        QTest::newRow("an older Fedora") << QByteArray("etc/os-release") << QByteArray("ID=fedora\nVERSION_ID=43\n") << QString();
        QTest::newRow("Arch") << QByteArray("var/lib/pacman/local/seaglass-0.3.0-1/desc") << QByteArray()
                              << QString(QStringLiteral("sudo pacman -U ") + from + QStringLiteral("seaglass-9.8.7-1-x86_64.pkg.tar.zst"));
        QTest::newRow("another") << QByteArray("etc/os-release") << QByteArray("ID=void\n") << QString();
    }
    void eachSystemHasItsCommand()
    {
        QFETCH(const QByteArray, file);
        QFETCH(const QByteArray, text);
        QFETCH(const QString, line);
        const Home home;
        home.write(("system/" + file).constData(), text);
        Updates::root = home.path("system") + u'/';
        Releases github;
        Updates::place = github.address();
        Updates::program = QStringLiteral("/usr/bin/seaglass");
        Updates updates;
        updates.ask();
        QTRY_COMPARE(updates.newest(), QStringLiteral("9.8.7"));
        QCOMPARE(updates.command(), line);
        // Built by the person, no package replaces it.
        Updates::program = home.path("seaglass");
        QCOMPARE(updates.command(), QString());
        QCOMPARE(updates.page(), QUrl(QStringLiteral("https://github.com/kutaibashi/seaglass/releases/tag/v9.8.7")));
    }

    void aNewVersionSaysSoOnce()
    {
        const Home home;
        // The first one here has nothing to compare it with.
        Updates::prepare();
        {
            const Desk desk;
            QTRY_VERIFY(home.read(Memory).contains(APP_VERSION));
            QVERIFY(!shown(desk, "news"));
        }
        home.write(Memory, "{\"seen\":\"0.2.2\"}");
        {
            const Desk desk;
            QTRY_VERIFY(shown(desk, "news"));
            QCOMPARE(said(desk), QStringLiteral("This is Seaglass " APP_VERSION " now."));
            desk.click(desk.item("whatIsNew"));
            QTRY_VERIFY(desk.item("reading")->isVisible());
            QVERIFY(home.read("home/.cache/seaglass/What's new.md").startsWith("# Changes"));
            QVERIFY(!shown(desk, "news"));
        }
        {
            const Desk desk;
            QTest::qWait(200);
            QVERIFY(!shown(desk, "news"));
        }
        // Versions before this one remembered nothing.
        QVERIFY(QFile::remove(home.path(Memory)));
        Updates::prepare();
        const Desk desk;
        QTRY_VERIFY(shown(desk, "news"));
        desk.click(desk.item("newsSeen"));
        QVERIFY(!shown(desk, "news"));
    }

    void anotherProgramIsNoticed()
    {
        const Home home;
        const auto install = [&](const char *version) {
            QFile::remove(home.path("seaglass"));
            home.write("seaglass", QByteArray("#!/bin/sh\necho seaglass ") + version + "\n");
            QFile::setPermissions(home.path("seaglass"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        };
        install(APP_VERSION);
        Updates::program = home.path("seaglass");
        const Desk desk;
        QTest::qWait(200);
        QVERIFY(!shown(desk, "news"));
        install("10.0.0");
        QTRY_VERIFY(shown(desk, "news"));
        QCOMPARE(said(desk), QStringLiteral("Seaglass 10.0.0 was installed. It opens with a restart. Your sessions go on."));
        desk.click(desk.item("newsSeen"));
        QTest::qWait(200);
        QVERIFY(!shown(desk, "news"));
        install("10.0.10");
        QTRY_VERIFY(shown(desk, "news"));
        desk.click(desk.item("restart"));
        // What runs there would stop here, because nothing keeps it.
        if (desk.item("question")->isVisible())
            desk.click(desk.item("sure"));
        QTRY_VERIFY(!desk.window->isVisible());
        QVERIFY(Updates::again);
    }

    void thePageAboutItLeadsOn()
    {
        const Home home;
        const Desk desk;
        openAbout(desk);
        pressSetting(desk, "reportProblem");
        QTRY_COMPARE(Desktop::instance().opened.size(), 1);
        const QUrl form = Desktop::instance().opened.constFirst();
        QCOMPARE(form.adjusted(QUrl::RemoveQuery), QUrl(QStringLiteral("https://github.com/kutaibashi/seaglass/issues/new")));
        const QUrlQuery filled(form);
        QCOMPARE(filled.queryItemValue(QStringLiteral("version")), QStringLiteral("seaglass " APP_VERSION));
        QVERIFY(filled.queryItemValue(QStringLiteral("system"), QUrl::FullyDecoded).contains(QSysInfo::prettyProductName()));
        // Nothing of the person is in it.
        QVERIFY(!form.toString().contains(home.path("home")) && !form.toString().contains(QSysInfo::machineHostName()));
        pressSetting(desk, "showGuide");
        QTRY_VERIFY(desk.item("reading")->isVisible());
        QVERIFY(!desk.item("settings")->isVisible());
        const QByteArray guide = home.read("home/.cache/seaglass/Guide.md");
        QVERIFY(guide.startsWith("# Using Seaglass") && !guide.contains("](../"));
    }

    void settingsAreSavedBroughtBackAndReset()
    {
        const Home home;
        const Desk desk;
        const auto told = [&](const char *words) {
            return QTest::qWaitFor([&] {
                return shown(desk, "settingsToast") && Desk::in(desk.item("settingsToast"), "toastText")->property("text").toString() == QLatin1StringView(words);
            });
        };
        desk.click(desk.item("openSettings"));
        desk.workspace->changeSetting(QStringLiteral("alerts"), QStringLiteral("false"));
        desk.workspace->changeSetting(QStringLiteral("keep_output"), QStringLiteral("false"));
        const QByteArray mine = home.read(Settings);
        desk.click(desk.withId("groupName", 5));
        m_portal.folder = home.path("copy.toml");
        pressSetting(desk, "saveSettings");
        QVERIFY(told("The settings are saved."));
        QCOMPARE(home.read("copy.toml"), mine);

        pressSetting(desk, "resetSettings");
        QTRY_VERIFY(shown(desk, "question"));
        desk.click(desk.item("sure"));
        QVERIFY(told("The settings are as on the first day."));
        QVERIFY(desk.workspace->alerts());
        // The first question is not asked again.
        QCOMPARE(desk.workspace->beginning(), QStringLiteral("known"));
        desk.click(Desk::in(desk.item("settingsToast"), "toastAction"));
        QCOMPARE(home.read(Settings), mine);

        // With kept output, a copy without it asks first.
        desk.workspace->changeSetting(QStringLiteral("keep_output"), QStringLiteral("true"));
        pressSetting(desk, "bringSettingsBack");
        QTRY_VERIFY(shown(desk, "question"));
        desk.click(desk.item("sure"));
        QVERIFY(told("The settings are those of the file."));
        QCOMPARE(home.read(Settings), mine);

        home.write("copy.toml", "# Notes\nbuy bread\n");
        pressSetting(desk, "bringSettingsBack");
        QVERIFY(told("This is no settings file of Seaglass. Nothing was changed."));
        QCOMPARE(home.read(Settings), mine);
        m_portal.folder.clear();
    }

private:
    Portal m_portal;
};

QTEST_MAIN(UpdatesTest)
#include "tst_updates.moc"
