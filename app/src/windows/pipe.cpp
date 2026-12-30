#include "pipe.h"

#include <QCoreApplication>
#include <QJsonDocument>
#include <QLocalSocket>
#include <QTimer>

#include <windows.h>

#include <utility>
#include <vector>

namespace {

/// One that hangs must not keep the person from a terminal.
constexpr int Long = 3000;
/// More than any command line of Windows.
constexpr qint64 Most = 1 << 20;

/// Pipes have one list for everybody at the computer.
QString whole(const QString &name)
{
    DWORD desktop = 0;
    ProcessIdToSessionId(GetCurrentProcessId(), &desktop);
    return name + u'.' + QString::number(desktop) + u'.' + qEnvironmentVariable("USERNAME");
}

HANDLE handleOf(const QLocalSocket &socket)
{
    return reinterpret_cast<HANDLE>(socket.socketDescriptor());
}

/// Whose program it is, and with how many rights it runs. Nothing when that can't
/// be said.
struct Person
{
    std::vector<BYTE> sid;
    DWORD rights = 0;
};

Person personOf(ULONG process)
{
    Person person;
    HANDLE handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, process);
    HANDLE token = nullptr;
    if (handle && OpenProcessToken(handle, TOKEN_QUERY, &token)) {
        DWORD size = 0;
        GetTokenInformation(token, TokenUser, nullptr, 0, &size);
        std::vector<BYTE> about(size);
        if (size > 0 && GetTokenInformation(token, TokenUser, about.data(), size, &size)) {
            PSID sid = reinterpret_cast<const TOKEN_USER *>(about.data())->User.Sid;
            const auto *bytes = static_cast<const BYTE *>(sid);
            person.sid.assign(bytes, bytes + GetLengthSid(sid));
        }
        GetTokenInformation(token, TokenIntegrityLevel, nullptr, 0, &size);
        about.assign(size, 0);
        if (size > 0 && GetTokenInformation(token, TokenIntegrityLevel, about.data(), size, &size)) {
            PSID level = reinterpret_cast<const TOKEN_MANDATORY_LABEL *>(about.data())->Label.Sid;
            person.rights = *GetSidSubAuthority(level, DWORD(*GetSidSubAuthorityCount(level) - 1));
        }
        CloseHandle(token);
    }
    if (handle)
        CloseHandle(handle);
    return person;
}

/// Whether another program is this person's, and may do no less than we may.
/// Otherwise one without the rights of the administrator could have a window that
/// has them carry out a command.
bool isEqual(ULONG process)
{
    const Person own = personOf(GetCurrentProcessId());
    const Person other = personOf(process);
    return !own.sid.empty() && other.sid == own.sid && own.rights > 0 && other.rights >= own.rights;
}

} // namespace

Pipe::Pipe(QString name, Answer answer, QObject *parent)
    : QObject(parent)
    , m_name(std::move(name))
    , m_answer(std::move(answer))
{
    connect(&m_server, &QLocalServer::newConnection, this, &Pipe::hear);
}

bool Pipe::listen()
{
    m_server.setSocketOptions(QLocalServer::UserAccessOption);
    return m_server.listen(whole(m_name));
}

void Pipe::hear()
{
    while (QLocalSocket *socket = m_server.nextPendingConnection()) {
        connect(socket, &QLocalSocket::disconnected, socket, &QObject::deleteLater);
        QTimer::singleShot(Long, socket, [socket] { socket->abort(); });
        const auto read = [this, socket] {
            if (socket->bytesAvailable() > Most)
                return socket->abort();
            if (!socket->canReadLine())
                return;
            const QJsonObject question = QJsonDocument::fromJson(socket->readLine()).object();
            ULONG process = 0;
            if (!GetNamedPipeClientProcessId(handleOf(*socket), &process) || !isEqual(process))
                return socket->abort();
            socket->write(QJsonDocument(m_answer(question, process)).toJson(QJsonDocument::Compact) + '\n');
            socket->flush();
        };
        connect(socket, &QLocalSocket::readyRead, this, read);
        read();
    }
}

std::optional<QJsonObject> Pipe::ask(const QString &name, const QJsonObject &question, bool comesForward)
{
    QLocalSocket socket;
    socket.connectToServer(whole(name));
    if (!socket.waitForConnected(Long))
        return {};
    // Somebody else may have taken the name before the person came.
    ULONG process = 0;
    if (!GetNamedPipeServerProcessId(handleOf(socket), &process) || !isEqual(process))
        return {};
    if (comesForward)
        AllowSetForegroundWindow(process);
    socket.write(QJsonDocument(question).toJson(QJsonDocument::Compact) + '\n');
    while (!socket.canReadLine()) {
        if (!socket.waitForReadyRead(Long))
            return {};
    }
    return QJsonDocument::fromJson(socket.readLine()).object();
}
