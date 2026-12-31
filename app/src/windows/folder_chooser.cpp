#include "folder_chooser.h"

#include <QDir>
#include <QGuiApplication>
#include <QTimer>
#include <QWindow>

#include <shobjidl.h>
#include <windows.h>
#include <wrl/client.h>

using Microsoft::WRL::ComPtr;

void FolderChooser::open()
{
    if (m_asking)
        return;
    m_asking = true;
    // It has a loop of its own, and whoever asks must be done first.
    QTimer::singleShot(0, this, [this] {
        ask();
        m_asking = false;
    });
}

void FolderChooser::ask()
{
    const bool saves = !m_suggested.isEmpty();
    ComPtr<IFileDialog> dialog;
    if (FAILED(CoCreateInstance(saves ? CLSID_FileSaveDialog : CLSID_FileOpenDialog, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&dialog)))) {
        Q_EMIT unavailable();
        return;
    }
    FILEOPENDIALOGOPTIONS options = 0;
    dialog->GetOptions(&options);
    dialog->SetOptions(options | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR | (!saves && m_filter.isEmpty() ? FOS_PICKFOLDERS : 0));
    dialog->SetTitle(m_title.toStdWString().c_str());
    const std::wstring kind = m_filter.toStdWString();
    if (!kind.empty()) {
        const std::wstring names = (QStringLiteral("*.") + m_endings.join(QStringLiteral(";*."))).toStdWString();
        const COMDLG_FILTERSPEC filter{kind.c_str(), names.c_str()};
        dialog->SetFileTypes(1, &filter);
    }
    if (saves)
        dialog->SetFileName(m_suggested.toStdWString().c_str());
    ComPtr<IShellItem> start;
    const std::wstring folder = QDir::toNativeSeparators(m_folder).toStdWString();
    if (!folder.empty() && SUCCEEDED(SHCreateItemFromParsingName(folder.c_str(), nullptr, IID_PPV_ARGS(&start))))
        dialog->SetFolder(start.Get());

    const QWindow *owner = QGuiApplication::focusWindow();
    const HRESULT shown = dialog->Show(owner ? reinterpret_cast<HWND>(owner->winId()) : nullptr);
    ComPtr<IShellItem> found;
    PWSTR path = nullptr;
    if (SUCCEEDED(shown) && SUCCEEDED(dialog->GetResult(&found)) && SUCCEEDED(found->GetDisplayName(SIGDN_FILESYSPATH, &path))) {
        const QUrl chosenPlace = QUrl::fromLocalFile(QString::fromWCharArray(path));
        CoTaskMemFree(path);
        Q_EMIT chosen(chosenPlace);
    } else if (FAILED(shown) && shown != HRESULT_FROM_WIN32(ERROR_CANCELLED)) {
        Q_EMIT unavailable();
    }
}
