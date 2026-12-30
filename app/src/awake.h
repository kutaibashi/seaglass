#pragma once

#include <QObject>
#include <QtQml/qqmlregistration.h>

#include <optional>

#include "workspace.h"

/// Keeps the computer from going to sleep by itself while Claude works. The
/// person can still send it to sleep, and the desktop shows who asks for this.
class Awake : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace READ workspace WRITE setWorkspace NOTIFY workspaceChanged)

public:
    using QObject::QObject;
    ~Awake() override;

    Workspace *workspace() const { return m_workspace; }
    void setWorkspace(Workspace *workspace);

Q_SIGNALS:
    void workspaceChanged();

private:
    void look();
    // How this system is asked, in the folder of the system.
    void ask();
    void letGo();

    Workspace *m_workspace = nullptr;
    bool m_wanted = false;
    /// The desktop has not answered yet. Only Linux answers later.
    bool m_asking = false;
    std::optional<uint> m_cookie;
};
