#include "inside.h"

#include "one_window.h"
#include "workspace.h"

#include <QDBusConnectionInterface>
#include <QDBusMessage>
#include <QDBusReply>

namespace {

QString path()
{
    return OneWindow::path() + QStringLiteral("/Inside");
}

} // namespace

Inside::Inside(QDBusConnection bus, QObject *parent)
    : QObject(parent)
{
    bus.registerObject(path(), this, QDBusConnection::ExportScriptableSlots);
}

Inside::Answer Inside::ask(const QDBusConnection &bus, Wish wish, const QString &text, const QString &line)
{
    QDBusMessage call = QDBusMessage::createMethodCall(OneWindow::name(), path(),
                                                       QStringLiteral("io.github.kutaibashi.Seaglass.Inside"),
                                                       QStringLiteral("Ask"));
    // It must not start a window that nobody asked for.
    call.setAutoStartService(false);
    call << static_cast<int>(wish) << text << line;
    const QDBusReply<int> answer = bus.call(call, QDBus::Block, 3000);
    const bool known = answer.isValid() && answer.value() >= 0 && answer.value() < static_cast<int>(Answer::Nobody);
    return known ? static_cast<Answer>(answer.value()) : Answer::Nobody;
}

int Inside::Ask(int wish, const QString &text, const QString &line)
{
    if (!m_workspace || !calledFromDBus() || wish < 0 || wish > static_cast<int>(Wish::Say))
        return static_cast<int>(Answer::Wrong);
    // The bus knows it from the system. Whoever asks waits meanwhile, so the
    // number can't be another program's by now.
    const QDBusReply<uint> process = connection().interface()->servicePid(message().service());
    const uint number = process.isValid() ? process.value() : 0;
    return static_cast<int>(m_workspace->askedFromInside(number, static_cast<Wish>(wish), text, line));
}
