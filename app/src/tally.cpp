#include "tally.h"

#include <QTimerEvent>

#include "words.h"

namespace {

constexpr int AgainMs = 4000;

} // namespace

void Tally::setActive(bool active)
{
    if (active == m_active)
        return;
    m_active = active;
    Q_EMIT asked();
    ask();
}

void Tally::setBusy(bool busy)
{
    if (busy == m_busy)
        return;
    m_busy = busy;
    Q_EMIT asked();
    // Also when the work is over: that is when the most has changed.
    ask();
}

void Tally::ask()
{
    if (m_active && m_busy)
        m_again.start(AgainMs, this);
    else
        m_again.stop();
    if (!m_active || !m_workspace)
        return;
    if (!m_differ) {
        try {
            m_differ.emplace(core::open_differ());
        } catch (const rust::Error &) {
            // The numbers are missing then, and nothing else.
            m_active = false;
            return;
        }
        m_wake = std::make_unique<QSocketNotifier>((*m_differ)->wake_fd(), QSocketNotifier::Read);
        connect(m_wake.get(), &QSocketNotifier::activated, this, &Tally::take);
    }
    const QString folder = m_workspace->workFolder(m_session);
    if (folder != m_folder) {
        m_folder = folder;
        ++m_turn;
        become(0, 0, 0);
    }
    if (!folder.isEmpty())
        (*m_differ)->count(m_turn, toRust(folder.toUtf8()));
}

void Tally::take()
{
    const core::ChangesData news = (*m_differ)->take();
    if (!news.fresh || news.turn != m_turn)
        return;
    int added = 0;
    int removed = 0;
    for (const core::ChangeData &change : news.files) {
        added += static_cast<int>(change.added);
        removed += static_cast<int>(change.removed);
    }
    // Without Git there is no file, either.
    become(static_cast<int>(news.files.size()), added, removed);
}

void Tally::become(int files, int added, int removed)
{
    if (files == m_files && added == m_added && removed == m_removed)
        return;
    m_files = files;
    m_added = added;
    m_removed = removed;
    Q_EMIT changed();
}

void Tally::timerEvent(QTimerEvent *event)
{
    if (event->timerId() == m_again.timerId())
        ask();
    else
        QObject::timerEvent(event);
}
