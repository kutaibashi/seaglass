#pragma once

#include <QJsonDocument>
#include <QJsonObject>
#include <QTcpServer>
#include <QTcpSocket>

/// A server that speaks as a model does. It is on this computer, and no model.
class Model : public QTcpServer
{
    Q_OBJECT

public:
    struct Request
    {
        QByteArray head;
        QJsonObject body;
    };
    QList<Request> requests;
    /// What it answers with.
    int status = 200;
    QByteArray fault;
    QList<QByteArray> pieces{"It is ", "not there."};
    QByteArray reason = "end_turn";
    /// It stops speaking after the pieces.
    bool silent = false;
    /// It wants this key.
    QByteArray key;
    int gone = 0;

    Model()
    {
        connect(this, &QTcpServer::newConnection, this, [this] {
            while (QTcpSocket *socket = nextPendingConnection()) {
                connect(socket, &QTcpSocket::readyRead, this, [this, socket] { read(socket); });
                connect(socket, &QTcpSocket::disconnected, this, [this, socket] {
                    ++gone;
                    socket->deleteLater();
                });
            }
        });
        listen(QHostAddress::LocalHost);
    }
    QByteArray address() const { return "http://127.0.0.1:" + QByteArray::number(serverPort()); }

private:
    void read(QTcpSocket *socket)
    {
        QByteArray &all = m_read[socket];
        all += socket->readAll();
        const qsizetype end = all.indexOf("\r\n\r\n");
        if (end < 0)
            return;
        const QByteArray head = all.first(end).toLower();
        const qsizetype at = head.indexOf("content-length: ");
        const qsizetype length = head.mid(at + 16, head.indexOf('\r', at) - at - 16).toLongLong();
        if (all.size() < end + 4 + length)
            return;
        requests.append({all.first(end), QJsonDocument::fromJson(all.sliced(end + 4, length)).object()});
        m_read.remove(socket);
        answer(socket, head);
    }
    void answer(QTcpSocket *socket, const QByteArray &head)
    {
        const bool known = key.isEmpty() || head.contains("x-api-key: " + key.toLower());
        const int code = known ? status : 401;
        if (code != 200) {
            const QByteArray text = "{\"type\":\"error\",\"error\":{\"type\":\"any\",\"message\":\"" + fault + "\"}}";
            socket->write("HTTP/1.1 " + QByteArray::number(code) + " No\r\nContent-Type: application/json\r\nContent-Length: "
                          + QByteArray::number(text.size()) + "\r\nConnection: close\r\n\r\n" + text);
            socket->disconnectFromHost();
            return;
        }
        socket->write("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n");
        const auto event = [&](const char *name, const QJsonObject &data) {
            socket->write(QByteArray("event: ") + name + "\ndata: " + QJsonDocument(data).toJson(QJsonDocument::Compact) + "\n\n");
        };
        event("message_start", {{"type", "message_start"}});
        event("ping", {{"type", "ping"}});
        for (const QByteArray &piece : std::as_const(pieces))
            event("content_block_delta",
                  {{"type", "content_block_delta"},
                   {"index", 0},
                   {"delta", QJsonObject{{"type", "text_delta"}, {"text", QString::fromUtf8(piece)}}}});
        if (silent)
            return;
        event("message_delta", {{"type", "message_delta"}, {"delta", QJsonObject{{"stop_reason", QString::fromUtf8(reason)}}}});
        if (reason != "broken")
            event("message_stop", {{"type", "message_stop"}});
        socket->disconnectFromHost();
    }
    QHash<QTcpSocket *, QByteArray> m_read;
};
