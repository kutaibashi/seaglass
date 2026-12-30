#pragma once

#include <QJsonObject>
#include <QLocalServer>

#include <functional>
#include <optional>

/// Hears one question of another start of this program, or of a program in a
/// session, and answers it. Only programs of the same person get in.
class Pipe : public QObject
{
    Q_OBJECT

public:
    /// With what was asked and the number of the process that asked.
    using Answer = std::function<QJsonObject(const QJsonObject &, uint)>;

    Pipe(QString name, Answer answer, QObject *parent = nullptr);

    bool listen();

    /// Asks whoever listens there. Nothing when nobody does, or one with fewer rights. When the person has
    /// just started us, the other may bring its window to the front instead.
    static std::optional<QJsonObject> ask(const QString &name, const QJsonObject &question, bool comesForward);

private:
    void hear();

    QString m_name;
    Answer m_answer;
    QLocalServer m_server;
};
