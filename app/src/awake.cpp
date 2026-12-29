#include "awake.h"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>

#include <algorithm>

namespace {

QDBusMessage call(const QString &method)
{
    return QDBusMessage::createMethodCall(QStringLiteral("org.freedesktop.PowerManagement"),
                                          QStringLiteral("/org/freedesktop/PowerManagement/Inhibit"),
                                          QStringLiteral("org.freedesktop.PowerManagement.Inhibit"), method);
}

} // namespace

Awake::~Awake()
{
    letGo();
}

void Awake::setWorkspace(Workspace *workspace)
{
    if (workspace == m_workspace)
        return;
    if (m_workspace)
        disconnect(m_workspace, nullptr, this, nullptr);
    m_workspace = workspace;
    if (m_workspace) {
        connect(m_workspace, &Workspace::changed, this, &Awake::look);
        connect(m_workspace, &Workspace::settingsChanged, this, &Awake::look);
    }
    look();
    Q_EMIT workspaceChanged();
}

void Awake::look()
{
    const auto works = [](const RowsModel::Row &row) {
        return row.claude && row.state == static_cast<int>(core::StateKind::Working);
    };
    m_wanted = m_workspace && m_workspace->stayAwake() && std::ranges::any_of(m_workspace->panes()->rows(), works);
    if (!m_wanted)
        letGo();
    else if (!m_cookie && !m_asking)
        ask();
}

void Awake::ask()
{
    m_asking = true;
    QDBusMessage message = call(QStringLiteral("Inhibit"));
    message << QStringLiteral("Seaglass") << tr("Claude is working");
    auto *watcher = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(message), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher] {
        watcher->deleteLater();
        m_asking = false;
        // A desktop without this service keeps its own ways.
        const QDBusPendingReply<uint> reply = *watcher;
        if (reply.isError())
            return;
        m_cookie = reply.value();
        if (!m_wanted)
            letGo();
    });
}

void Awake::letGo()
{
    if (!m_cookie)
        return;
    QDBusMessage message = call(QStringLiteral("UnInhibit"));
    message << *m_cookie;
    QDBusConnection::sessionBus().send(message);
    m_cookie.reset();
}
