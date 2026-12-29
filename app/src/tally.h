#pragma once

#include <QBasicTimer>
#include <QObject>
#include <QPointer>
#include <QSocketNotifier>
#include <QtQml/qqmlregistration.h>

#include <memory>
#include <optional>

#include "workspace.h"

/// How many files and lines are not committed yet where a session works. Only
/// the numbers; what they are is told by `ChangesModel`.
class Tally : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace MEMBER m_workspace NOTIFY asked REQUIRED)
    Q_PROPERTY(int session MEMBER m_session NOTIFY asked REQUIRED)
    /// The person sees it. Only then it looks.
    Q_PROPERTY(bool active READ isActive WRITE setActive NOTIFY asked)
    /// The files change by themselves now, so it looks again and again.
    Q_PROPERTY(bool busy READ isBusy WRITE setBusy NOTIFY asked)
    Q_PROPERTY(int files READ files NOTIFY changed)
    Q_PROPERTY(int added READ added NOTIFY changed)
    Q_PROPERTY(int removed READ removed NOTIFY changed)

public:
    using QObject::QObject;

    bool isActive() const { return m_active; }
    void setActive(bool active);
    bool isBusy() const { return m_busy; }
    void setBusy(bool busy);
    int files() const { return m_files; }
    int added() const { return m_added; }
    int removed() const { return m_removed; }
    /// Looks now. The answer comes later.
    Q_INVOKABLE void ask();

Q_SIGNALS:
    void asked();
    void changed();

protected:
    void timerEvent(QTimerEvent *event) override;

private:
    void take();
    void become(int files, int added, int removed);

    QPointer<Workspace> m_workspace;
    std::optional<rust::Box<core::Differ>> m_differ;
    std::unique_ptr<QSocketNotifier> m_wake;
    QBasicTimer m_again;
    QString m_folder;
    /// Counts the folders, so that no answer comes to the wrong one.
    quint32 m_turn = 0;
    int m_session = 0;
    int m_files = 0;
    int m_added = 0;
    int m_removed = 0;
    bool m_active = false;
    bool m_busy = false;
};
