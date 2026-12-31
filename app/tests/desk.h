#pragma once

#include <QDesktopServices>
#include <QDir>
#include <QFile>
#include <QQmlApplicationEngine>
#include <QQuickWindow>
#include <QTemporaryDir>
#include <QTest>

#ifndef Q_OS_WIN
#include <QDBusConnection>
#endif

#include <functional>
#include <utility>

#include "glass_window.h"
#include "terminal_view.h"
#include "workspace.h"

/// Stands in for the desktop, so that a test opens nothing on the real one.
class Desktop : public QObject
{
    Q_OBJECT

public:
    Desktop()
    {
        for (const char *scheme : {"http", "https", "file"})
            QDesktopServices::setUrlHandler(QLatin1StringView(scheme), this, "open");
    }
    static Desktop &instance()
    {
        static Desktop desktop;
        return desktop;
    }
    QList<QUrl> opened;

public Q_SLOTS:
    void open(const QUrl &address) { opened += address; }
};

#ifndef Q_OS_WIN
/// The desktop's notifications, made up.
class Notifications : public QObject
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.freedesktop.Notifications")

public:
    /// The connection of the made-up desktop, apart from the program's own.
    static QDBusConnection bus()
    {
        return QDBusConnection::connectToBus(QDBusConnection::SessionBus, QStringLiteral("desktop"));
    }
    bool begin()
    {
        return bus().registerObject(QStringLiteral("/org/freedesktop/Notifications"), this,
                                    QDBusConnection::ExportScriptableContents)
            && bus().registerService(QStringLiteral("org.freedesktop.Notifications"));
    }
    struct Told
    {
        uint id;
        uint replaces;
        QString head;
        QString body;
        QVariantMap hints;
    };
    QList<Told> told;
    QList<uint> takenBack;

public Q_SLOTS:
    Q_SCRIPTABLE uint Notify(const QString &, uint replaces, const QString &, const QString &head, const QString &body,
                             const QStringList &, const QVariantMap &hints, int)
    {
        const uint id = replaces != 0 ? replaces : ++m_last;
        told += {id, replaces, head, body, hints};
        return id;
    }
    Q_SCRIPTABLE void CloseNotification(uint id) { takenBack += id; }

Q_SIGNALS:
    Q_SCRIPTABLE void ActionInvoked(uint id, const QString &action);
    Q_SCRIPTABLE void ActivationToken(uint id, const QString &token);
    Q_SCRIPTABLE void NotificationClosed(uint id, uint reason);

private:
    uint m_last = 0;
};

/// A home of its own for a test: folders, settings, saved data and a shell.
class Home
{
public:
    explicit Home(const QByteArray &script = "stty raw -echo; exec cat")
    {
        qputenv("XDG_DATA_HOME", path("data").toUtf8());
        qputenv("XDG_CONFIG_HOME", path("config").toUtf8());
        qputenv("HOME", folder("home").toUtf8());
        QDir::setCurrent(path("home"));
        write("shell", "#!/bin/sh\n" + script);
        // Otherwise the window asks its first question.
        write("config/seaglass/settings.toml", "beginning = \"known\"\n");
        QFile::setPermissions(path("shell"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        qputenv("SHELL", path("shell").toUtf8());
        // Nothing moves, so that a test never waits for it.
        write("config/kdeglobals", "[KDE]\nAnimationDurationFactor=0\n");
        // The editor writes down what it should open.
        write("bin/code", "#!/bin/sh\nprintf '%s' \"$*\" > '" + path("edited").toUtf8() + "'\n");
        QFile::setPermissions(path("bin/code"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        // The window asks Claude Code about itself. Never the real one: in this
        // home, it would change where its own program is.
        write("bin/claude", "#!/bin/sh\n[ -x \"$HOME/bin/claude\" ] && exec \"$HOME/bin/claude\" \"$@\"\nexit 1\n");
        QFile::setPermissions(path("bin/claude"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        static const QByteArray programs = qgetenv("PATH");
        qputenv("PATH", path("bin").toUtf8() + ':' + programs);
        Desktop::instance().opened.clear();
    }
    QString path(const char *name) const { return m_folder.filePath(QString::fromUtf8(name)); }
    QString folder(const char *name) const
    {
        QDir().mkpath(path(name));
        return path(name);
    }
    void write(const char *name, const QByteArray &text) const
    {
        QDir().mkpath(QFileInfo(path(name)).path());
        QFile file(path(name));
        if (file.open(QFile::WriteOnly))
            file.write(text);
    }
    QByteArray read(const char *name) const
    {
        QFile file(path(name));
        return file.open(QFile::ReadOnly) ? file.readAll() : QByteArray();
    }

private:
    QTemporaryDir m_folder;
};

/// What was said in a conversation, as Claude Code saves it.
inline void saveTalk(const Home &home, const char *account, const char *id, const QByteArray &folder,
                     const QByteArray &question, const QByteArray &reply)
{
    const auto line = [&](const char *who, const QByteArray &text) {
        return QByteArray("{\"type\":\"") + who + "\",\"timestamp\":\"2026-12-20T10:00:00.000Z\",\"cwd\":\"" + folder
            + "\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"" + text + "\"}]}}\n";
    };
    home.write((QByteArray("home/") + account + "/projects/x/" + id + ".jsonl").constData(),
               line("user", question) + line("assistant", reply));
}
#endif

/// The real window.
class Desk
{
public:
    Desk()
    {
        m_engine.loadFromModule("Seaglass", "Main");
        if (m_engine.rootObjects().isEmpty())
            return;
        window = qobject_cast<QQuickWindow *>(m_engine.rootObjects().constFirst());
        if (!QTest::qWaitForWindowExposed(window))
            return;
        window->requestActivate();
        if (!QTest::qWaitForWindowActive(window))
            return;
        workspace = window->findChild<Workspace *>();
        glass = window->findChild<Glass *>();
        view = viewOf(workspace->focused());
    }
    QQuickItem *item(const char *name) const
    {
        const QList<QQuickItem *> found = all(name);
        return found.isEmpty() ? window->findChild<QQuickItem *>(QLatin1StringView(name)) : found.constFirst();
    }
    /// What the window draws, which knows the rows and panels of its lists.
    QList<QQuickItem *> all(const char *name) const
    {
        QList<QQuickItem *> found;
        const std::function<void(QQuickItem *)> look = [&](QQuickItem *item) {
            if (item->objectName() == QLatin1StringView(name))
                found += item;
            for (QQuickItem *child : item->childItems())
                look(child);
        };
        look(window->contentItem());
        return found;
    }
    static QQuickItem *in(QQuickItem *item, const char *name)
    {
        if (item->objectName() == QLatin1StringView(name))
            return item;
        for (QQuickItem *child : item->childItems()) {
            if (QQuickItem *found = in(child, name))
                return found;
        }
        return nullptr;
    }
    QQuickItem *withId(const char *name, int id) const
    {
        for (QQuickItem *item : all(name)) {
            if (item->property("itemId").toInt() == id)
                return item;
        }
        return nullptr;
    }
    /// Goes to the group of settings in which this one stands.
    void toSetting(const char *name) const
    {
        for (QQuickItem *up = in(item("settings"), name); up; up = up->parentItem()) {
            if (up->objectName() == QLatin1StringView("settingsGroup") && !up->isVisible())
                click(withId("groupName", up->property("itemId").toInt()));
        }
    }
    QQuickItem *panel(int id) const { return withId("panel", id); }
    /// Its row in the sidebar, which comes with the next frame.
    QQuickItem *row(int id) const
    {
        QQuickItem *found = nullptr;
        const bool there = QTest::qWaitFor([&] { return (found = withId("sessionRow", id)) != nullptr; }, 2000);
        return there ? found : nullptr;
    }
    TerminalView *viewOf(int id) const
    {
        const QQuickItem *found = panel(id);
        return found ? found->property("view").value<TerminalView *>() : nullptr;
    }
    QColor colourOf(const char *name) const { return item(name)->property("color").value<QColor>(); }
    QObject *look() { return m_engine.singletonInstance<QObject *>("Seaglass", "Look"); }
    bool says(const QString &words) const
    {
        return QTest::qWaitFor([&] { return item("barText")->property("text").toString() == words; }, 3000);
    }
    static QString textOf(const TerminalView *view)
    {
        QString text;
        for (int row = 0; const RowLayout *line = view->rowAt(row); ++row)
            text += line->shownOrder().trimmed() + u'\n';
        return text;
    }
    static bool shows(const TerminalView *view, const QString &words)
    {
        return QTest::qWaitFor([&] { return textOf(view).contains(words); }, 5000);
    }
    /// Presses a key by its place on the keyboard, as Linux numbers it.
    void press(quint32 position, Qt::KeyboardModifiers modifiers = {}, Qt::Key key = Qt::Key_unknown,
               const QString &text = {}) const
    {
#ifdef Q_OS_WIN
        // Those the tests use have the same numbers there.
        const quint32 code = position;
#else
        const quint32 code = position + 8;
#endif
        for (const QEvent::Type type : {QEvent::KeyPress, QEvent::KeyRelease}) {
            QKeyEvent event(type, key, modifiers, code, 0, 0, text);
            QCoreApplication::sendEvent(window, &event);
        }
    }
    static QPoint centre(const QQuickItem *item) { return item->mapToScene(item->boundingRect().center()).toPoint(); }
    /// Waits until the window has put everything in its place.
    void settle(const QQuickItem *item) const
    {
        QPoint last(-1, -1);
        const bool still = QTest::qWaitFor([&] {
            QTest::qWait(30);
            return centre(item) == std::exchange(last, centre(item));
        }, 2000);
        QVERIFY(still);
    }
    void click(const QQuickItem *item, Qt::MouseButton button = Qt::LeftButton) const
    {
        settle(item);
        QTest::mouseClick(window, button, {}, centre(item));
    }
    void drag(QPoint from, QPoint to) const
    {
        QTest::mousePress(window, Qt::LeftButton, {}, from);
        for (int step = 1; step <= 10; ++step)
            QTest::mouseMove(window, from + (to - from) * step / 10, 5);
        QTest::mouseRelease(window, Qt::LeftButton, {}, to, 5);
    }

    QQuickWindow *window = nullptr;
    Workspace *workspace = nullptr;
    /// The first session's.
    TerminalView *view = nullptr;
    Glass *glass = nullptr;

private:
    QQmlApplicationEngine m_engine;
};

// Places on the keyboard, as Linux numbers them.
constexpr quint32 KeyT = 20;
constexpr quint32 KeyW = 17;
constexpr quint32 KeyD = 32;
constexpr quint32 KeyJ = 36;
constexpr quint32 KeyB = 48;
constexpr quint32 KeyK = 37;
constexpr quint32 KeyTab = 15;
constexpr quint32 KeyEnter = 28;
constexpr Qt::KeyboardModifiers Both = Qt::ControlModifier | Qt::ShiftModifier;
