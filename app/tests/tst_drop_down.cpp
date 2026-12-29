#include <QDBusConnection>
#include <QDBusContext>
#include <QDBusMessage>
#include <QDBusMetaType>
#include <QDBusObjectPath>
#include <QGuiApplication>
#include <QSignalSpy>
#include <QTest>

#include "bash.h"

// The session that one key brings down from the upper edge.

struct Given
{
    QString id;
    QVariantMap about;
};
Q_DECLARE_METATYPE(Given)

QDBusArgument &operator<<(QDBusArgument &to, const Given &given)
{
    to.beginStructure();
    to << given.id << given.about;
    to.endStructure();
    return to;
}

const QDBusArgument &operator>>(const QDBusArgument &from, Given &given)
{
    from.beginStructure();
    from >> given.id >> given.about;
    from.endStructure();
    return from;
}

/// The part of the desktop that gives keys, made up.
class Keys : public QObject, protected QDBusContext
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.freedesktop.portal.GlobalShortcuts")

public:
    bool gives = true;
    QList<Given> given;
    QDBusObjectPath session{QStringLiteral("/org/freedesktop/portal/desktop/session/one")};
    void press() { Q_EMIT Activated(session, given.constFirst().id, 1, {}); }

public Q_SLOTS:
    Q_SCRIPTABLE QDBusObjectPath CreateSession(const QVariantMap &options)
    {
        return answer(options, 0, {{QStringLiteral("session_handle"), session.path()}});
    }
    Q_SCRIPTABLE QDBusObjectPath BindShortcuts(const QDBusObjectPath &, const QList<Given> &keys, const QString &,
                                               const QVariantMap &options)
    {
        given = keys;
        return answer(options, gives ? 0 : 1, {{QStringLiteral("shortcuts"), QVariant::fromValue(keys)}});
    }

Q_SIGNALS:
    Q_SCRIPTABLE void Activated(const QDBusObjectPath &session, const QString &key, qulonglong time,
                                const QVariantMap &options);

private:
    QDBusObjectPath answer(const QVariantMap &options, uint result, const QVariantMap &what)
    {
        QString who = message().service().mid(1);
        who.replace(u'.', u'_');
        const QString path = QStringLiteral("/org/freedesktop/portal/desktop/request/%1/%2")
                                 .arg(who, options.value(QStringLiteral("handle_token")).toString());
        QDBusMessage answer = QDBusMessage::createSignal(path, QStringLiteral("org.freedesktop.portal.Request"),
                                                         QStringLiteral("Response"));
        answer << result << what;
        connection().send(answer);
        return QDBusObjectPath(path);
    }
};

class DropDownTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void initTestCase()
    {
        // Never the real desktop.
        QVERIFY(qEnvironmentVariableIsSet("SEAGLASS_TEST_BUS"));
        qDBusRegisterMetaType<Given>();
        qDBusRegisterMetaType<QList<Given>>();
        QVERIFY(m_desktop.begin());
        QDBusConnection bus = Notifications::bus();
        QVERIFY(bus.registerObject(QStringLiteral("/org/freedesktop/portal/desktop"), &m_keys,
                                   QDBusConnection::ExportScriptableContents));
        QVERIFY(bus.registerService(QStringLiteral("org.freedesktop.portal.Desktop")));
    }

    void oneKeyBringsTheSessionAndHidesIt()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        // Off, no key is asked for.
        QTest::qWait(100);
        QVERIFY(m_keys.given.isEmpty());
        home.write("config/seaglass/settings.toml", "drop_down = true\n");
        QTRY_COMPARE(m_keys.given.size(), 1);
        QCOMPARE(m_keys.given.constFirst().about.value(QStringLiteral("preferred_trigger")).toString(),
                 QStringLiteral("LOGO+F12"));
        QVERIFY(!drop());

        m_keys.press();
        QTRY_VERIFY(drop());
        QQuickWindow *window = drop();
        QVERIFY(QTest::qWaitForWindowActive(window));
        const int down = desk.workspace->dropped();
        QVERIFY(down != 0 && down != first);
        QCOMPARE(desk.workspace->shown(), QList<int>{first});
        TerminalView *view = viewIn(window);
        QVERIFY(view);
        QVERIFY(QTest::qWaitFor([&] { return textRows(view).last() == QStringLiteral("me>"); }, 5000));
        for (const QChar letter : QStringLiteral("until [ -e go ]; do sleep 0.05; done; printf '\\033]9;ready\\007'\r")) {
            const Qt::Key key = letter == u'\r' ? Qt::Key_Return : Qt::Key_unknown;
            QKeyEvent press(QEvent::KeyPress, key, {}, 8, 0, 0, letter);
            QCoreApplication::sendEvent(window, &press);
        }
        QVERIFY(Desk::shows(view, QStringLiteral("until")));

        // The same key hides it, and what it says there is told.
        m_keys.press();
        QTRY_VERIFY(!drop());
        desk.window->requestActivate();
        QVERIFY(QTest::qWaitForWindowActive(desk.window));
        home.write("home/go", "");
        QTRY_COMPARE(m_desktop.told.size(), 1);

        // The same session comes again, with what it had.
        m_keys.press();
        QTRY_VERIFY(drop());
        QCOMPARE(desk.workspace->dropped(), down);
        QCOMPARE(viewIn(drop()), view);
        // It hides when the person goes on elsewhere.
        QVERIFY(QTest::qWaitForWindowActive(drop()));
        desk.window->requestActivate();
        QTRY_VERIFY(!drop());

        // When the desktop's own part begins anew, it is asked again.
        m_keys.given.clear();
        QVERIFY(Notifications::bus().unregisterService(QStringLiteral("org.freedesktop.portal.Desktop")));
        QVERIFY(Notifications::bus().registerService(QStringLiteral("org.freedesktop.portal.Desktop")));
        QTRY_COMPARE(m_keys.given.size(), 1);
        m_keys.press();
        QTRY_VERIFY(drop());
        m_keys.press();
        QTRY_VERIFY(!drop());

        // Without the setting, it is one among the others.
        QSignalSpy seen(desk.workspace, &Workspace::seen);
        home.write("config/seaglass/settings.toml", "drop_down = false\n");
        QTRY_COMPARE(desk.workspace->focused(), down);
        QTRY_COMPARE(view->window(), desk.window);
        QVERIFY(desk.workspace->apart().isEmpty());
        // Whoever looks at it has seen it.
        desk.window->requestActivate();
        QTRY_VERIFY(seen.contains(QVariantList{down}));
    }

    void itStaysWhileThePersonIsThere()
    {
        const Home home;
        prepare(home);
        home.write("config/seaglass/settings.toml", "drop_down = true\n");
        m_keys.given.clear();
        const Desk desk;
        QVERIFY(ready(desk));
        QTRY_COMPARE(m_keys.given.size(), 1);
        // The window was closed while something worked, and that has ended.
        desk.window->hide();
        desk.window->setProperty("away", true);
        m_keys.press();
        QTRY_VERIFY(drop());
        TerminalView *view = viewIn(drop());
        QVERIFY(QTest::qWaitFor([&] { return textRows(view).last() == QStringLiteral("me>"); }, 5000));
        QTest::qWait(1500);
        for (const QChar letter : QStringLiteral("echo still\r")) {
            const Qt::Key key = letter == u'\r' ? Qt::Key_Return : Qt::Key_unknown;
            QKeyEvent press(QEvent::KeyPress, key, {}, 8, 0, 0, letter);
            QCoreApplication::sendEvent(drop(), &press);
        }
        QVERIFY(Desk::shows(view, QStringLiteral("\nstill\nme>")));
        desk.window->setProperty("away", false);
    }

    void anOwnWindowForItIsAWindowLikeOthers()
    {
        const Home home;
        prepare(home);
        home.write("config/seaglass/settings.toml", "drop_down = true\nmore_windows = true\n");
        m_keys.given.clear();
        const Desk desk;
        QVERIFY(ready(desk));
        QTRY_COMPARE(m_keys.given.size(), 1);
        m_keys.press();
        QTRY_VERIFY(drop());
        const int down = desk.workspace->dropped();
        desk.workspace->setApart(down, false);
        QTRY_VERIFY(!drop());
        QCOMPARE(desk.workspace->focused(), down);
        desk.workspace->setApart(down, true);
        QTRY_VERIFY(drop());
        QVERIFY(!drop()->property("drops").toBool());
    }

    void withoutAKeyItSaysSo()
    {
        const Home home;
        prepare(home);
        m_keys.gives = false;
        home.write("config/seaglass/settings.toml", "drop_down = true\n");
        const Desk desk;
        QTRY_COMPARE(desk.workspace->notices().size(), 1);
        QVERIFY(desk.workspace->notices().constFirst().contains(QStringLiteral("no key")));
    }

private:
    /// The window at the upper edge, while it shows.
    static QQuickWindow *drop()
    {
        for (QWindow *window : QGuiApplication::topLevelWindows()) {
            if (window->isVisible() && window->objectName() == QLatin1StringView("ownWindow"))
                return qobject_cast<QQuickWindow *>(window);
        }
        return nullptr;
    }
    static TerminalView *viewIn(const QQuickWindow *window)
    {
        QQuickItem *panel = Desk::in(window->contentItem(), "panel");
        return panel ? panel->property("view").value<TerminalView *>() : nullptr;
    }

    Keys m_keys;
    Notifications m_desktop;
};

QTEST_MAIN(DropDownTest)
#include "tst_drop_down.moc"
