#include "starting.h"

#include <QCoreApplication>
#include <QDir>
#include <QFontDatabase>
#include <QGuiApplication>
#include <QIcon>
#include <QSettings>

#include <shobjidl.h>
#include <windows.h>
// After the one above.
#include <shellapi.h>

#include "one_window.h"

QStringList Starting::arguments(int, char *[])
{
    // Those of `main` have lost every letter that is not in one old table.
    int count = 0;
    wchar_t **words = CommandLineToArgvW(GetCommandLineW(), &count);
    QStringList found;
    for (int i = 1; words && i < count; ++i)
        found += QString::fromWCharArray(words[i]);
    LocalFree(words);
    return found;
}

void Starting::say(const QString &words, bool fault)
{
    const DWORD which = fault ? STD_ERROR_HANDLE : STD_OUTPUT_HANDLE;
    HANDLE out = GetStdHandle(which);
    // A program with a window has no console, unless somebody passed one on.
    if ((!out || out == INVALID_HANDLE_VALUE) && AttachConsole(ATTACH_PARENT_PROCESS))
        out = CreateFileW(L"CONOUT$", GENERIC_READ | GENERIC_WRITE, FILE_SHARE_WRITE, nullptr, OPEN_EXISTING, 0, nullptr);
    if (!out || out == INVALID_HANDLE_VALUE)
        return;
    QString line = words + u'\n';
    line.replace(u'\n', QStringLiteral("\r\n"));
    DWORD written = 0;
    DWORD mode = 0;
    if (GetConsoleMode(out, &mode)) {
        const std::wstring wide = line.toStdWString();
        WriteConsoleW(out, wide.data(), static_cast<DWORD>(wide.size()), &written, nullptr);
    } else {
        const QByteArray bytes = line.toUtf8();
        WriteFile(out, bytes.constData(), static_cast<DWORD>(bytes.size()), &written, nullptr);
    }
}

void Starting::prepare(QGuiApplication &)
{
    const QDir here(QCoreApplication::applicationDirPath());
    const QDir fonts(here.filePath(QStringLiteral("fonts")));
    for (const QString &font : fonts.entryList({QStringLiteral("*.ttf"), QStringLiteral("*.otf")}, QDir::Files))
        QFontDatabase::addApplicationFont(fonts.filePath(font));

    QIcon icon;
    for (const int size : {16, 24, 32, 48, 64, 256})
        icon.addFile(QStringLiteral(":/logo/seaglass-%1.png").arg(size));
    QGuiApplication::setWindowIcon(icon);

    // Whose windows and notifications these are. Windows looks the name up for
    // a program that nobody installed.
    const QString name = OneWindow::name();
    SetCurrentProcessExplicitAppUserModelID(name.toStdWString().c_str());
    QSettings known(QStringLiteral("HKEY_CURRENT_USER\\Software\\Classes\\AppUserModelId\\") + name, QSettings::NativeFormat);
    known.setValue(QStringLiteral("DisplayName"), QStringLiteral("Seaglass"));
    known.setValue(QStringLiteral("IconUri"), QDir::toNativeSeparators(here.filePath(QStringLiteral("seaglass.png"))));
}

QStringList Starting::keepers()
{
    return {QStringLiteral("seaglass-keeper.exe")};
}
