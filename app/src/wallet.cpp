#include "wallet.h"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>

#include <utility>

namespace {

/// The person may have to look for the word that opens it.
constexpr int LongEnough = 5 * 60 * 1000;

const QString Folder = QStringLiteral("Seaglass");
/// What the program was called when a key was put there until 29 December 2026.
const QString FolderBefore = QStringLiteral("Arabic Terminal");
const QString Program = QStringLiteral("seaglass");

/// Asks the wallet, and goes on with the answer, or with `otherwise`.
template <typename Answer>
void ask(QObject *parent, const char *method, const QVariantList &with, Answer otherwise, std::function<void(Answer)> then)
{
    QDBusMessage call = QDBusMessage::createMethodCall(QStringLiteral("org.kde.kwalletd6"), QStringLiteral("/modules/kwalletd6"),
                                                       QStringLiteral("org.kde.KWallet"), QLatin1StringView(method));
    call.setArguments(with);
    auto *watcher = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(call, LongEnough), parent);
    QObject::connect(watcher, &QDBusPendingCallWatcher::finished, parent,
                     [watcher, otherwise = std::move(otherwise), then = std::move(then)] {
                         watcher->deleteLater();
                         const QDBusPendingReply<Answer> reply = *watcher;
                         then(reply.isError() ? otherwise : reply.value());
                     });
}

} // namespace

void Wallet::open(std::function<void(int)> then)
{
    ask<QString>(this, "networkWallet", {}, {}, [this, then = std::move(then)](const QString &wallet) {
        if (wallet.isEmpty())
            return then(-1);
        ask<int>(this, "open", {wallet, qlonglong{0}, Program}, -1, then);
    });
}

void Wallet::read(const QString &entry, std::function<void(const QString &)> then)
{
    open([this, entry, then = std::move(then)](int handle) {
        if (handle < 0)
            return then({});
        const auto done = [this, handle, then](const QString &secret) {
            ask<int>(this, "close", {handle, false, Program}, -1, [](int) {});
            then(secret);
        };
        ask<QString>(this, "readPassword", {handle, Folder, entry, Program}, {}, [this, handle, entry, done](const QString &secret) {
            if (!secret.isEmpty())
                return done(secret);
            ask<QString>(this, "readPassword", {handle, FolderBefore, entry, Program}, {}, done);
        });
    });
}

void Wallet::write(const QString &entry, const QString &secret, std::function<void(bool)> then)
{
    open([this, entry, secret, then = std::move(then)](int handle) {
        if (handle < 0)
            return then(false);
        // It says no when the folder is there already.
        ask<bool>(this, "createFolder", {handle, Folder, Program}, false, [this, handle, entry, secret, then](bool) {
            ask<int>(this, "writePassword", {handle, Folder, entry, secret, Program}, -1, [this, handle, then](int fault) {
                ask<int>(this, "close", {handle, false, Program}, -1, [](int) {});
                then(fault == 0);
            });
        });
    });
}

void Wallet::forget(const QString &entry)
{
    open([this, entry](int handle) {
        if (handle < 0)
            return;
        ask<int>(this, "removeEntry", {handle, FolderBefore, entry, Program}, -1, [](int) {});
        ask<int>(this, "removeEntry", {handle, Folder, entry, Program}, -1, [this, handle](int) {
            ask<int>(this, "close", {handle, false, Program}, -1, [](int) {});
        });
    });
}
