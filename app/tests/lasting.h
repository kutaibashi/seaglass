#pragma once

#include <QDirIterator>
#include <QTemporaryDir>

#include <cstring>

#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

#include "workspace.h"

/// Lets sessions go on without the window while it lives, and ends them then.
class Lasting
{
public:
    Lasting()
    {
        qputenv("XDG_RUNTIME_DIR", m_runtime.path().toUtf8());
        Workspace::keeper = QStringLiteral(KEEPER);
    }
    ~Lasting()
    {
        endAll();
        Workspace::keeper.clear();
        qputenv("XDG_RUNTIME_DIR", m_before);
    }
    Q_DISABLE_COPY_MOVE(Lasting)

    QStringList sockets() const
    {
        QStringList found;
        QDirIterator all(m_runtime.path() + QStringLiteral("/seaglass"), QDir::System | QDir::NoDotAndDotDot,
                         QDirIterator::Subdirectories);
        while (all.hasNext())
            found += all.next();
        return found;
    }
    /// Ends all sessions, as a restart of the computer does.
    void endAll() const
    {
        for (const QString &path : sockets()) {
            const int window = ::socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
            const sockaddr_un place = address(path);
            if (::connect(window, reinterpret_cast<const sockaddr *>(&place), sizeof place) == 0) {
                constexpr char End[5] = {4, 0, 0, 0, 0};
                char rest[256];
                if (::send(window, End, sizeof End, MSG_NOSIGNAL) == sizeof End) {
                    while (::read(window, rest, sizeof rest) > 0) { }
                }
            }
            ::close(window);
        }
    }
    static sockaddr_un address(const QString &path)
    {
        sockaddr_un place{};
        place.sun_family = AF_UNIX;
        std::strncpy(place.sun_path, path.toUtf8().constData(), sizeof place.sun_path - 1);
        return place;
    }

private:
    QByteArray m_before = qgetenv("XDG_RUNTIME_DIR");
    QTemporaryDir m_runtime;
};
