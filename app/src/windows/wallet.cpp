#include "wallet.h"

#include <QTimer>

#include <windows.h>
// After the one above.
#include <wincred.h>

#include <utility>

namespace {

std::wstring nameOf(const QString &entry)
{
    return QStringLiteral("Seaglass/%1").arg(entry).toStdWString();
}

} // namespace

void Wallet::read(const QString &entry, std::function<void(const QString &)> then)
{
    QString secret;
    CREDENTIALW *found = nullptr;
    if (CredReadW(nameOf(entry).c_str(), CRED_TYPE_GENERIC, 0, &found)) {
        secret = QString::fromUtf8(reinterpret_cast<const char *>(found->CredentialBlob), static_cast<qsizetype>(found->CredentialBlobSize));
        CredFree(found);
    }
    QTimer::singleShot(0, this, [then = std::move(then), secret] { then(secret); });
}

void Wallet::write(const QString &entry, const QString &secret, std::function<void(bool)> then)
{
    std::wstring name = nameOf(entry);
    std::wstring person = L"Seaglass";
    QByteArray bytes = secret.toUtf8();
    CREDENTIALW kept{};
    kept.Type = CRED_TYPE_GENERIC;
    kept.TargetName = name.data();
    kept.UserName = person.data();
    kept.CredentialBlob = reinterpret_cast<LPBYTE>(bytes.data());
    kept.CredentialBlobSize = static_cast<DWORD>(bytes.size());
    // It stays on this computer.
    kept.Persist = CRED_PERSIST_LOCAL_MACHINE;
    const bool done = CredWriteW(&kept, 0);
    QTimer::singleShot(0, this, [then = std::move(then), done] { then(done); });
}

void Wallet::forget(const QString &entry)
{
    CredDeleteW(nameOf(entry).c_str(), CRED_TYPE_GENERIC, 0);
}
