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

/// Whose program it is. Empty when that can't be said.
std::vector<BYTE> personOf(ULONG process)
{
    std::vector<BYTE> person;
    HANDLE handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, process);
    HANDLE token = nullptr;
    if (handle && OpenProcessToken(handle, TOKEN_QUERY, &token)) {
        DWORD size = 0;
        GetTokenInformation(token, TokenUser, nullptr, 0, &size);
        std::vector<BYTE> about(size);
        if (size > 0 && GetTokenInformation(token, TokenUser, about.data(), size, &size)) {
            PSID sid = reinterpret_cast<const TOKEN_USER *>(about.data())->User.Sid;
            const auto *bytes = static_cast<const BYTE *>(sid);
            person.assign(bytes, bytes + GetLengthSid(sid));
        }
        CloseHandle(token);
    }
    if (handle)
        CloseHandle(handle);
    return person;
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
            GetNamedPipeClientProcessId(handleOf(*socket), &process);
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
    const std::vector<BYTE> own = personOf(GetCurrentProcessId());
    if (!GetNamedPipeServerProcessId(handleOf(socket), &process) || own.empty() || personOf(process) != own)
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
