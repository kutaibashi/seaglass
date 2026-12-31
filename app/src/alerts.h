#pragma once

#include <QHash>
#include <QObject>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

#include "workspace.h"

/// Tells the person through the desktop what happened in a session out of
/// sight, and takes it back once they have seen it.
class Alerts : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace READ workspace WRITE setWorkspace NOTIFY workspaceChanged)

public:
    explicit Alerts(QObject *parent = nullptr);
    ~Alerts() override;

    Workspace *workspace() const { return m_workspace; }
    void setWorkspace(Workspace *workspace);
    /// Whether the desktop still shows one, which can be clicked.
    Q_INVOKABLE bool anyShown() const { return !m_shown.isEmpty(); }

Q_SIGNALS:
    void workspaceChanged();
    /// The person clicked one. The token lets the window come to the front.
    void clicked(int session, const QString &token);

private Q_SLOTS:
    void acted(uint id, const QString &action);
    void tokenCame(uint id, const QString &token);
    void closed(uint id);

private:
    struct Shown
    {
        /// 0 until the desktop has answered.
        uint id = 0;
        /// Seen before the desktop had answered.
        bool over = false;
    };

    // How this system is asked, in the folder of the system.
    void listen();
    void show(int session, const QString &head, const QString &body, bool stays, bool heard);
    static void close(uint id);

    void tell(int session, int kind, int code, const QString &text);
    void takeBack(int session);
    void takeBackGone();
    int sessionOf(uint id) const;

    Workspace *m_workspace = nullptr;
    QHash<int, Shown> m_shown;
    QString m_token;
};
