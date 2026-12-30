#include "one_window.h"

#include <KWindowSystem>

#include <QDBusMessage>
#include <QUrl>
#include <QWindow>

namespace {

QString tokenIn(const QVariantMap &details)
{
    return details.value(QStringLiteral("activation-token")).toString();
}

} // namespace

QString OneWindow::name()
{
    return QStringLiteral("io.github.kutaibashi.Seaglass");
}

QString OneWindow::path()
{
    return QStringLiteral("/io/github/kutaibashi/Seaglass");
}

OneWindow::OneWindow(const QDBusConnection &bus, QObject *parent)
    : QObject(parent)
    , m_bus(bus)
{
}

bool OneWindow::claim()
{
    // Whoever finds the name must find somebody behind it.
    m_bus.registerObject(path(), this, QDBusConnection::ExportScriptableSlots);
    return m_bus.registerService(name());
}

bool OneWindow::handOver(const QString &folder, const QString &token)
{
    if (folder.isEmpty())
        return ask("Activate", {}, token);
    return ask("Open", {QStringList{QUrl::fromLocalFile(folder).toString(QUrl::FullyEncoded)}}, token);
}

bool OneWindow::handOver(const QString &folder, const QStringList &command, const QString &title, const QString &token)
{
    return ask("ActivateAction", {QStringLiteral("run"), QVariantList{folder, command, title}}, token);
}

bool OneWindow::ask(const char *what, const QVariantList &values, const QString &token)
{
    QDBusMessage call = QDBusMessage::createMethodCall(name(), path(), QStringLiteral("org.freedesktop.Application"), QLatin1StringView(what));
    call.setArguments(values + QVariantList{QVariantMap{{QStringLiteral("activation-token"), token}}});
    // One that hangs must not keep the person from a terminal.
    return m_bus.call(call, QDBus::Block, 3000).type() == QDBusMessage::ReplyMessage;
}

void OneWindow::Activate(const QVariantMap &details)
{
    Q_EMIT wanted({}, tokenIn(details));
}

void OneWindow::Open(const QStringList &places, const QVariantMap &details)
{
    for (const QString &place : places) {
        if (const QUrl url(place); url.isLocalFile())
            Q_EMIT wanted(url.toLocalFile(), tokenIn(details));
    }
}

// Whoever reaches this bus can have systemd start any program, so this opens
// no new door.
void OneWindow::ActivateAction(const QString &action, const QVariantList &values, const QVariantMap &details)
{
    if (action != QStringLiteral("run") || values.size() != 3)
        return;
    if (const QStringList command = values[1].toStringList(); !command.isEmpty())
        Q_EMIT commandWanted(values[0].toString(), command, values[2].toString(), tokenIn(details));
}

void OneWindow::raise(QWindow *window, const QString &token)
{
    if (window->windowStates().testFlag(Qt::WindowMinimized))
        window->setWindowStates(window->windowStates() & ~Qt::WindowMinimized);
    if (!token.isEmpty())
        KWindowSystem::setCurrentXdgActivationToken(token);
    window->requestActivate();
    KWindowSystem::activateWindow(window);
}
