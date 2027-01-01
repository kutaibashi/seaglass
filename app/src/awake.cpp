#include "awake.h"

#include <algorithm>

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
        return (row.claude || !row.assistant.isEmpty()) && row.state == static_cast<int>(core::StateKind::Working);
    };
    m_wanted = m_workspace && m_workspace->stayAwake() && std::ranges::any_of(m_workspace->panes()->rows(), works);
    if (!m_wanted)
        letGo();
    else if (!m_cookie && !m_asking)
        ask();
}
