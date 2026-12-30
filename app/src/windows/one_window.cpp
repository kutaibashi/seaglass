#include "one_window.h"

#include <QJsonArray>
#include <QTimer>
#include <QWindow>

#include <windows.h>

QString OneWindow::name()
{
    return QStringLiteral("io.github.kutaibashi.Seaglass");
}

OneWindow::OneWindow(QObject *parent)
    : QObject(parent)
    , m_pipe(name(), [this](const QJsonObject &wish, uint) {
        const QString folder = wish.value(QStringLiteral("folder")).toString();
        const QStringList command = wish.value(QStringLiteral("command")).toVariant().toStringList();
        const QString title = wish.value(QStringLiteral("title")).toString();
        // Whoever asks waits for the answer first.
        QTimer::singleShot(0, this, [this, folder, command, title] {
            if (command.isEmpty())
                Q_EMIT wanted(folder, {});
            else
                Q_EMIT commandWanted(folder, command, title, {});
        });
        return QJsonObject{{QStringLiteral("done"), true}};
    })
{
}

OneWindow::~OneWindow()
{
    if (m_first)
        CloseHandle(m_first);
}

bool OneWindow::claim()
{
    // It is there as long as one program holds it.
    const std::wstring sign = QStringLiteral("Local\\%1").arg(name()).toStdWString();
    m_first = CreateMutexW(nullptr, FALSE, sign.c_str());
    if (!m_first || GetLastError() == ERROR_ALREADY_EXISTS)
        return false;
    m_pipe.listen();
    return true;
}

bool OneWindow::handOver(const QString &folder, const QString &token)
{
    return handOver(folder, {}, {}, token);
}

bool OneWindow::handOver(const QString &folder, const QStringList &command, const QString &title, const QString &)
{
    return Pipe::ask(name(), {{QStringLiteral("folder"), folder},
                              {QStringLiteral("command"), QJsonArray::fromStringList(command)},
                              {QStringLiteral("title"), title}}, true)
        .has_value();
}

void OneWindow::raise(QWindow *window, const QString &)
{
    if (window->windowStates().testFlag(Qt::WindowMinimized))
        window->setWindowStates(window->windowStates() & ~Qt::WindowMinimized);
    window->raise();
    window->requestActivate();
}
