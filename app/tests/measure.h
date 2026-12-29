#pragma once

// How long letters take to be seen, and what the program holds meanwhile. For
// the programs that measure: figures and long.

#include <QCoreApplication>
#include <QDir>
#include <QElapsedTimer>
#include <QEventLoop>
#include <QFile>
#include <QKeyEvent>
#include <QMutex>
#include <QQuickWindow>
#include <QTimer>

#include <algorithm>
#include <functional>
#include <vector>

#include "terminal_view.h"

inline double percentile(std::vector<double> values, double part)
{
    if (values.empty())
        return -1;
    std::ranges::sort(values);
    return values[static_cast<std::size_t>(part * static_cast<double>(values.size() - 1))];
}

/// Lets the window work for a while. (QTest::qWait sleeps in steps of 10 ms,
/// and the window with it, which would be measured as slowness.)
inline void live(int milliseconds, const std::function<bool()> &done = {})
{
    QEventLoop loop;
    QTimer end;
    end.setTimerType(Qt::PreciseTimer);
    end.setSingleShot(true);
    QObject::connect(&end, &QTimer::timeout, &loop, &QEventLoop::quit);
    QTimer look;
    look.setTimerType(Qt::PreciseTimer);
    if (done) {
        QObject::connect(&look, &QTimer::timeout, &loop, [&] {
            if (done())
                loop.quit();
        });
        look.start(1);
    }
    end.start(milliseconds);
    loop.exec();
}

inline int processes()
{
    const QString path = QStringLiteral("/proc/self/task/%1/children").arg(QCoreApplication::applicationPid());
    QFile file(path);
    return file.open(QFile::ReadOnly) ? static_cast<int>(file.readAll().simplified().split(' ').size()) : -1;
}

/// What this program alone holds in memory.
inline double megabytes()
{
    QFile file(QStringLiteral("/proc/self/smaps_rollup"));
    if (!file.open(QFile::ReadOnly))
        return -1;
    double sum = 0;
    for (const QByteArray &line : file.readAll().split('\n')) {
        if (line.startsWith("Private_"))
            sum += line.simplified().split(' ').value(1).toDouble();
    }
    return sum / 1024;
}

inline void type(TerminalView *view, const QString &text)
{
    for (const QChar &letter : text) {
        QKeyEvent down(QEvent::KeyPress, 0, Qt::NoModifier, letter);
        QCoreApplication::sendEvent(view, &down);
    }
}

/// Presses a key by its place on the keyboard, as Linux numbers it.
inline void pressKey(TerminalView *view, quint32 position, Qt::Key key, Qt::KeyboardModifiers modifiers, const QString &text)
{
    // Wayland counts from 8.
    QKeyEvent down(QEvent::KeyPress, key, modifiers, position + 8, 0, 0, text);
    QCoreApplication::sendEvent(view, &down);
}

/// Times letters from the press to the end of the frame that shows them.
class Stopwatch
{
public:
    explicit Stopwatch(QQuickWindow *window)
    {
        m_clock.start();
        QObject::connect(window, &QQuickWindow::afterFrameEnd, window, [this] {
            const QMutexLocker lock(&m_mutex);
            frames.push_back(m_clock.nsecsElapsed());
            if (m_inFrame) {
                shown.push_back(static_cast<double>(frames.back() - m_pressed) / 1e6);
                m_pressed = 0;
                m_inFrame = false;
            }
        }, Qt::DirectConnection);
    }

    void watch(TerminalView *view)
    {
        QObject::connect(view, &TerminalView::screenTaken, view, [this, view] {
            const QMutexLocker lock(&m_mutex);
            m_inFrame = m_inFrame || (m_pressed != 0 && m_view == view);
        });
    }

    /// Types one letter and waits until it is on the screen.
    void press(TerminalView *view, const QString &letter)
    {
        {
            const QMutexLocker lock(&m_mutex);
            m_view = view;
            m_pressed = m_clock.nsecsElapsed();
            m_inFrame = false;
        }
        type(view, letter);
        live(3000, [this] {
            const QMutexLocker lock(&m_mutex);
            return m_pressed == 0;
        });
        const QMutexLocker lock(&m_mutex);
        taken = m_inFrame;
        if (m_pressed != 0)
            ++missed;
        m_pressed = 0;
    }

    qint64 now() const { return m_clock.nsecsElapsed(); }

    std::vector<double> shown;
    std::vector<qint64> frames;
    int missed = 0;
    /// The window had the letter that was never shown.
    bool taken = false;

private:
    QElapsedTimer m_clock;
    QMutex m_mutex;
    TerminalView *m_view = nullptr;
    qint64 m_pressed = 0;
    bool m_inFrame = false;
};
