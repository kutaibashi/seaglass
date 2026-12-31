#include "alerts.h"

#include <algorithm>
#include <utility>

#include "words.h"

Alerts::Alerts(QObject *parent)
    : QObject(parent)
{
    listen();
}

Alerts::~Alerts()
{
    for (const Shown &shown : std::as_const(m_shown)) {
        if (shown.id != 0)
            close(shown.id);
    }
}

void Alerts::setWorkspace(Workspace *workspace)
{
    if (workspace == m_workspace)
        return;
    if (m_workspace)
        disconnect(m_workspace, nullptr, this, nullptr);
    m_workspace = workspace;
    if (m_workspace) {
        connect(m_workspace, &Workspace::alerted, this, &Alerts::tell);
        connect(m_workspace, &Workspace::seen, this, &Alerts::takeBack);
        connect(m_workspace, &Workspace::changed, this, &Alerts::takeBackGone);
    }
    Q_EMIT workspaceChanged();
}

void Alerts::tell(int session, int kind, int code, const QString &text)
{
    const QString name = m_workspace->placeOf(session);
    const QString place = isolated(name);
    const QString command = isolated(text);
    QString head;
    QString body = text;
    switch (static_cast<core::AlertKind>(kind)) {
    case core::AlertKind::NeedsYou:
        head = m_workspace->needsYou(session);
        break;
    case core::AlertKind::StillNeedsYou:
        // The desktop shows it anew only when the one before is gone.
        takeBack(session);
        head = m_workspace->stillNeedsYou(session);
        break;
    case core::AlertKind::ReplyFinished:
        head = m_workspace->finishedReply(session);
        break;
    case core::AlertKind::CommandFailed:
        head = tr("%1 failed (%2)").arg(command).arg(code);
        body = name;
        break;
    case core::AlertKind::Message:
        // Whose words these are has to be clear.
        head = name.isEmpty() ? tr("A program says") : tr("A program says in %1").arg(place);
        break;
    default:
        head = tr("%1 finished").arg(command);
        body = name;
        break;
    }
    // A question stays until it is seen.
    const auto what = static_cast<core::AlertKind>(kind);
    const bool stays = what == core::AlertKind::NeedsYou || what == core::AlertKind::StillNeedsYou;
    m_shown[session].over = false;
    show(session, head, body, stays, m_workspace->has(QLatin1StringView("alert_sound")));
}

void Alerts::takeBack(int session)
{
    const auto shown = m_shown.find(session);
    if (shown == m_shown.end())
        return;
    if (shown->id == 0) {
        shown->over = true;
        return;
    }
    close(shown->id);
    m_shown.erase(shown);
}

void Alerts::takeBackGone()
{
    const auto &panes = m_workspace->panes()->rows();
    for (const int session : m_shown.keys()) {
        if (std::ranges::find(panes, session, &RowsModel::Row::id) == panes.end())
            takeBack(session);
    }
}

int Alerts::sessionOf(uint id) const
{
    for (const auto &[session, shown] : m_shown.asKeyValueRange()) {
        if (shown.id == id && id != 0)
            return session;
    }
    return 0;
}

void Alerts::tokenCame(uint id, const QString &token)
{
    if (sessionOf(id) != 0)
        m_token = token;
}

void Alerts::acted(uint id, const QString &action)
{
    const int session = sessionOf(id);
    if (session == 0 || action != QLatin1StringView("default"))
        return;
    Q_EMIT clicked(session, std::exchange(m_token, {}));
}

void Alerts::closed(uint id)
{
    m_shown.remove(sessionOf(id));
}
