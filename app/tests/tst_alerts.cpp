#include <QDBusConnection>
#include <QDBusContext>
#include <QDBusMessage>
#include <QDBusObjectPath>
#include <QSignalSpy>
#include <QTest>
#include <QThread>

#include <memory>

#include "bash.h"
#include "desk.h"
#include "one_window.h"

/// The desktop's window for choosing a folder, made up.
class Portal : public QObject, protected QDBusContext
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.freedesktop.portal.FileChooser")

public:
    QString folder;
    QVariantMap wishes;

public Q_SLOTS:
    Q_SCRIPTABLE QDBusObjectPath SaveFile(const QString &parent, const QString &title, const QVariantMap &options)
    {
        return OpenFile(parent, title, options);
    }
    Q_SCRIPTABLE QDBusObjectPath OpenFile(const QString &, const QString &, const QVariantMap &options)
    {
        wishes = options;
        QString who = message().service().mid(1);
        who.replace(u'.', u'_');
        const QString path = QStringLiteral("/org/freedesktop/portal/desktop/request/%1/%2")
                                 .arg(who, options.value(QStringLiteral("handle_token")).toString());
        QDBusMessage answer = QDBusMessage::createSignal(path, QStringLiteral("org.freedesktop.portal.Request"),
                                                         QStringLiteral("Response"));
        const QStringList places{QUrl::fromLocalFile(folder).toString(QUrl::FullyEncoded)};
        answer << (folder.isEmpty() ? 1U : 0U) << QVariantMap{{QStringLiteral("uris"), places}};
        connection().send(answer);
        return QDBusObjectPath(path);
    }
};

class AlertsTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void initTestCase()
    {
        // Never the real desktop.
        QVERIFY(qEnvironmentVariableIsSet("SEAGLASS_TEST_BUS"));
        QVERIFY(m_desktop.begin());
        QDBusConnection bus = Notifications::bus();
        QVERIFY(bus.registerObject(QStringLiteral("/org/freedesktop/portal/desktop"), &m_portal,
                                   QDBusConnection::ExportScriptableSlots));
        QVERIFY(bus.registerService(QStringLiteral("org.freedesktop.portal.Desktop")));
    }
    void init()
    {
        m_desktop.told.clear();
        m_desktop.takenBack.clear();
    }

    void aHiddenQuestionIsToldOnceAndTakenBack()
    {
        const Home home(Asker);
        const Desk desk;
        const int id = desk.workspace->focused();
        desk.workspace->act(Workspace::Act::NewSession);
        QTRY_COMPARE(m_desktop.told.size(), 1);
        const Notifications::Told told = m_desktop.told.constFirst();
        QCOMPARE(told.head, QStringLiteral("Claude needs you"));
        // What a program wrote can't draw anything there.
        QCOMPARE(told.body, QStringLiteral("may I &lt;b&gt;edit&lt;/b&gt; it?"));
        QCOMPARE(told.hints.value(QStringLiteral("suppress-sound")).toBool(), true);
        QTest::qWait(1200);
        QCOMPARE(m_desktop.told.size(), 1);
        QVERIFY(m_desktop.takenBack.isEmpty());
        // A click shows the session, whatever lies over it.
        desk.press(51, Both);
        QVERIFY(desk.item("settings")->isVisible());
        Q_EMIT m_desktop.ActivationToken(told.id, QStringLiteral("token"));
        Q_EMIT m_desktop.ActionInvoked(told.id, QStringLiteral("default"));
        QTRY_COMPARE(desk.workspace->focused(), id);
        QTRY_VERIFY(!desk.item("settings")->isVisible());
        QTRY_COMPARE(m_desktop.takenBack, QList<uint>{told.id});
    }

    void anyProgramCanSaySomethingAndHowFarItIs()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const int id = desk.workspace->focused();
        const QString far = QStringLiteral("printf '\\033]9;4;1;42\\a'; until [ -e go ]; do sleep 0.05; done; printf '\\033]777;notify;Build;<b>done</b>\\a'");
        type(desk, far);
        const auto bar = [&](QQuickItem *in, const char *name) {
            const QQuickItem *item = desk.in(in, name);
            return item && item->isVisible();
        };
        QTRY_VERIFY(bar(desk.row(id), "rowProgress"));
        QVERIFY(bar(desk.panel(id), "panelProgress"));
        QCOMPARE(desk.in(desk.row(id), "rowWord")->property("text").toString(), QStringLiteral("42%"));
        QVERIFY(m_desktop.told.isEmpty());
        // It says so once nobody sees the session.
        desk.workspace->act(Workspace::Act::NewSession);
        home.write("home/go", "");
        QTRY_COMPARE(m_desktop.told.size(), 1);
        const Notifications::Told told = m_desktop.told.constFirst();
        QCOMPARE(told.head, QStringLiteral("A program says"));
        QCOMPARE(told.body, QStringLiteral("Build: &lt;b&gt;done&lt;/b&gt;"));
        QTRY_VERIFY(!bar(desk.row(id), "rowProgress"));
    }

    void theVisibleSessionNeedsNoAlert()
    {
        const Home home(Asker);
        const Desk desk;
        QTRY_COMPARE(desk.workspace->waitingCount(), 1);
        QTest::qWait(300);
        QVERIFY(m_desktop.told.isEmpty());
    }

    void alertsCanBeTurnedOff()
    {
        const Home home(Asker);
        home.write("config/seaglass/settings.toml", "alerts = false\n");
        const Desk desk;
        desk.workspace->act(Workspace::Act::NewSession);
        // Both ask, the hidden one and the visible one.
        QTRY_COMPARE(desk.workspace->waitingCount(), 2);
        QTest::qWait(300);
        QVERIFY(m_desktop.told.isEmpty());
    }

    void closingASessionTakesItsAlertBack()
    {
        const Home home(Asker);
        const Desk desk;
        const int id = desk.workspace->focused();
        desk.workspace->act(Workspace::Act::NewSession);
        QTRY_COMPARE(m_desktop.told.size(), 1);
        desk.workspace->close(id);
        QTRY_COMPARE(m_desktop.takenBack.size(), 1);
    }

    void theBarCountsAndLeadsThere()
    {
        const Home home(Asker);
        const Desk desk;
        const int first = desk.workspace->focused();
        desk.workspace->addProject(QUrl::fromLocalFile(home.folder("site")));
        const int second = desk.workspace->focused();
        // The one in sight waits, too, but the first has waited longer.
        QTRY_COMPARE(desk.workspace->waitingCount(), 2);
        QCOMPARE(desk.workspace->waitingWords(), QStringLiteral("2 sessions wait for you"));
        QCOMPARE(desk.workspace->waitingElsewhere(), 1);
        QVERIFY(desk.says(QStringLiteral("Claude needs you")));
        desk.press(KeyJ, Both);
        QCOMPARE(desk.workspace->focused(), first);
        desk.workspace->close(first);
        desk.workspace->openIn(0);
        QVERIFY(desk.workspace->focused() != second);
        QVERIFY(desk.says(QStringLiteral("Claude needs you in \u2068site\u2069")));
        desk.press(51, Both);
        QVERIFY(desk.item("settings")->isVisible());
        desk.click(desk.item("barText"));
        QTRY_COMPARE(desk.workspace->focused(), second);
        QVERIFY(!desk.item("settings")->isVisible());
    }

    void aTalkWithoutATopicIsToldByItsProject()
    {
        const Home home(Asker);
        const Desk desk;
        const int first = desk.workspace->focused();
        desk.workspace->addProject(QUrl::fromLocalFile(home.folder("site")));
        const int asks = desk.workspace->focused();
        desk.workspace->close(first);
        desk.workspace->openIn(0);
        // Claude Code calls itself so until the talk is about something.
        desk.workspace->rename(asks, QStringLiteral("Claude Code"));
        QTRY_COMPARE(desk.workspace->elsewhereSession(), asks);
        QTRY_COMPARE(desk.workspace->elsewhereWords(), QStringLiteral("Claude needs you in \u2068site\u2069"));
        desk.workspace->rename(asks, QStringLiteral("CSV export"));
        QTRY_COMPARE(desk.workspace->elsewhereWords(), QStringLiteral("Claude needs you in \u2068CSV export\u2069"));
    }

    void theSecondStartUsesTheFirstWindow()
    {
        const QString name = QStringLiteral("second");
        OneWindow first(QDBusConnection::sessionBus());
        QVERIFY(first.claim());
        QSignalSpy wanted(&first, &OneWindow::wanted);
        // The second start is another program; here it is another thread,
        // because it waits for the first one's answer.
        bool claimed = true;
        QList<bool> taken;
        const std::unique_ptr<QThread> start(QThread::create([&] {
            OneWindow second(QDBusConnection::connectToBus(QDBusConnection::SessionBus, name));
            claimed = second.claim();
            taken += second.handOver(QStringLiteral("/tmp/a مجلد"), QStringLiteral("token"));
            taken += second.handOver({}, {});
        }));
        start->start();
        QTRY_VERIFY(start->isFinished());
        QVERIFY(!claimed);
        QCOMPARE(taken, QList<bool>({true, true}));
        QTRY_COMPARE(wanted.size(), 2);
        QCOMPARE(wanted[0], QVariantList({QStringLiteral("/tmp/a مجلد"), QStringLiteral("token")}));
        QCOMPARE(wanted[1], QVariantList({QString(), QString()}));
        QDBusConnection::disconnectFromBus(name);
    }

    void theSecondStartHandsItsCommandOver()
    {
        const QString name = QStringLiteral("errand");
        OneWindow first(QDBusConnection::sessionBus());
        QVERIFY(first.claim());
        QSignalSpy wanted(&first, &OneWindow::commandWanted);
        const QStringList command{QStringLiteral("vim"), QStringLiteral("a مجلد/b")};
        bool taken = false;
        const std::unique_ptr<QThread> start(QThread::create([&] {
            OneWindow second(QDBusConnection::connectToBus(QDBusConnection::SessionBus, name));
            taken = second.handOver(QStringLiteral("/tmp/a مجلد"), command, QStringLiteral("Title"), QStringLiteral("token"));
        }));
        start->start();
        QTRY_VERIFY(start->isFinished());
        QVERIFY(taken);
        QTRY_COMPARE(wanted.size(), 1);
        QCOMPARE(wanted[0], QVariantList({QStringLiteral("/tmp/a مجلد"), command, QStringLiteral("Title"), QStringLiteral("token")}));
        QDBusConnection::disconnectFromBus(name);
    }

    void thePlusAsksTheDesktopForAFolder()
    {
        const Home home;
        const Desk desk;
        desk.click(desk.item("addProject"));
        // The person changed their mind.
        QTRY_VERIFY(m_portal.wishes.value(QStringLiteral("directory")).toBool());
        QTest::qWait(100);
        QCOMPARE(desk.workspace->panes()->rowCount(), 1);
        m_portal.folder = home.folder("مشروع جديد");
        desk.click(desk.item("addProject"));
        QTRY_COMPARE(desk.workspace->rows()->rows()[0].title, QStringLiteral("مشروع جديد"));
        QCOMPARE(desk.workspace->rows()->rows()[1].id, desk.workspace->focused());
    }

    void thePaletteAsksTheDesktopForAFile()
    {
        const Home home;
        const Desk desk;
        home.write("home/خطة.md", "أول الأمر");
        m_portal.folder = home.path("home/خطة.md");
        desk.press(25, Both);
        for (const QChar letter : QStringLiteral("markdown"))
            desk.press(0, {}, Qt::Key_unknown, letter);
        QTRY_COMPARE(desk.all("found").size(), 1);
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY(desk.item("readingQuestion")->property("text").toString().endsWith(QStringLiteral("خطة.md")));
        QVERIFY(!m_portal.wishes.value(QStringLiteral("directory")).toBool());
        QVERIFY(m_portal.wishes.contains(QStringLiteral("filters")));
        // It begins where the session is.
        QCOMPARE(m_portal.wishes.value(QStringLiteral("current_folder")).toByteArray(),
                 home.path("home").toUtf8() + '\0');
    }

    void aSessionIsSavedOrOpenedInTheEditor()
    {
        const Home home("printf 'first\\nمرحبا\\n'; exec cat");
        const Desk desk;
        QVERIFY(desk.shows(desk.view, QStringLiteral("first")));
        const auto choose = [&](const QString &words) {
            desk.press(25, Both);
            for (const QChar letter : words)
                desk.press(0, {}, Qt::Key_unknown, letter);
            QTRY_COMPARE(desk.all("found").size(), 1);
            desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        };
        m_portal.folder = home.path("home/kept.txt");
        choose(QStringLiteral("save the text of"));
        QTRY_COMPARE(home.read("home/kept.txt"), QByteArray("first\nمرحبا\n"));
        QVERIFY(m_portal.wishes.value(QStringLiteral("current_name")).toString().endsWith(QStringLiteral(".txt")));
        // Where nothing can be written, it says so.
        m_portal.folder = home.path("home/nowhere/kept.txt");
        choose(QStringLiteral("save the text of"));
        QTRY_VERIFY(desk.item("toastText") && desk.item("toastText")->property("text").toString().contains(QStringLiteral("nowhere")));
        choose(QStringLiteral("in the editor"));
        QTRY_VERIFY(home.read("edited").contains("session-"));
        const QByteArray edited = home.read("edited");
        const QString file = QString::fromUtf8(edited.sliced(edited.indexOf('/'), edited.indexOf(".txt") + 4 - edited.indexOf('/')));
        QFile text(file);
        QVERIFY(text.open(QFile::ReadOnly));
        QCOMPARE(text.readAll(), QByteArray("first\nمرحبا\n"));
        // Nobody else can read it.
        QVERIFY(!(text.permissions() & (QFile::ReadGroup | QFile::ReadOther)));
        QVERIFY(text.remove());
    }

private:
    static constexpr const char *Asker = R"sh(stty raw -echo
sleep 0.6
printf '\033]7501;state=blocked:app=claude-code:msg=%s\033\\' "$(printf 'may I <b>edit</b> it?' | base64 -w0)"
exec cat
)sh";
    Notifications m_desktop;
    Portal m_portal;
};

QTEST_MAIN(AlertsTest)
#include "tst_alerts.moc"
