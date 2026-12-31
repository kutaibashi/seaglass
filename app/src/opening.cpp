#include "opening.h"

#include <QDesktopServices>
#include <QFileInfo>
#include <QMimeDatabase>
#include <QProcess>
#include <QStandardPaths>

#include <algorithm>

#include "words.h"

namespace {

/// The command that opens a file. Nothing when there is no such program.
Opening edit(const QString &path, int line, const QString &editor)
{
    QStringList words = QProcess::splitCommand(editor);
    if (words.isEmpty())
        return {};
    const QString program = QStandardPaths::findExecutable(words.takeFirst());
    if (program.isEmpty())
        return {};
#ifdef Q_OS_WIN
    // The shell that runs such a file takes these for its own signs, also in the
    // name of a file.
    const bool isScript = program.endsWith(QStringLiteral(".cmd"), Qt::CaseInsensitive) || program.endsWith(QStringLiteral(".bat"), Qt::CaseInsensitive);
    if (isScript && std::ranges::any_of(path, [](QChar letter) { return QStringView(u"\"%&|<>^!").contains(letter); }))
        return {};
#endif
    const QString file = QStringLiteral("{file}");
    const QString number = QStringLiteral("{line}");
    if (!editor.contains(file))
        words += file;
    for (QString &word : words) {
        if (line <= 0)
            word.remove(u':' + number);
        word.replace(number, QString::number(std::max(1, line)));
        // Last, because the name may hold anything.
        word.replace(file, path);
    }
    return {program, words, {}};
}

} // namespace

Opening openingOf(const QUrl &address, int line, const QString &editor)
{
    if (!address.isLocalFile())
        return {{}, {}, address};
    const QFileInfo file(address.toLocalFile());
    if (file.isDir())
        return {{}, {}, address};
#ifdef Q_OS_WIN
    // It opens a file by its name alone, whatever is in it.
    constexpr auto How = QMimeDatabase::MatchExtension;
#else
    constexpr auto How = QMimeDatabase::MatchDefault;
#endif
    const QMimeType type = QMimeDatabase().mimeTypeForFile(file, How);
    const auto is = [&](const char *name) { return type.inherits(QLatin1StringView(name)); };
    if (is("text/plain")) {
        const Opening edited = edit(file.absoluteFilePath(), line, editor);
        if (!edited.program.isEmpty())
            return edited;
    }
    const QString name = type.name();
    const bool harmless = is("application/pdf") || (name == QLatin1StringView("text/plain") && !file.isExecutable())
        || (!is("text/plain") && !is("application/xml")
            && (name.startsWith(QLatin1StringView("image/")) || name.startsWith(QLatin1StringView("audio/"))
                || name.startsWith(QLatin1StringView("video/"))));
    return {{}, {}, harmless ? address : QUrl::fromLocalFile(file.absolutePath())};
}

void openPlace(const QUrl &address, int line, const QString &editor)
{
    const Opening opening = openingOf(address, line, editor);
    if (opening.program.isEmpty())
        QDesktopServices::openUrl(opening.address);
    else
        QProcess::startDetached(opening.program, opening.arguments);
}

bool isPage(const QUrl &address, int line)
{
    if (line > 0 || !address.isLocalFile())
        return false;
    const QFileInfo file(address.toLocalFile());
    const QString kind = file.suffix().toLower();
    return file.isFile() && (kind == QLatin1StringView("md") || kind == QLatin1StringView("markdown"));
}

QUrl urlOf(const core::Link &link)
{
    const QString place = toQt(link.address);
    return link.kind == core::LinkKind::File ? QUrl::fromLocalFile(place)
        : link.kind == core::LinkKind::Mail  ? QUrl(QStringLiteral("mailto:") + place)
                                             : QUrl(place);
}

QString asWord(const QString &address)
{
#ifdef Q_OS_WIN
    constexpr QStringView Plain = u"_+=:./\\-";
#else
    constexpr QStringView Plain = u"_@%+=:,./-";
#endif
    const bool isPlain = std::ranges::all_of(address, [&](QChar letter) {
        return letter.isLetterOrNumber() || letter.isMark() || Plain.contains(letter);
    });
    if (isPlain)
        return address;
    QString whole(u'\'');
    for (const QChar letter : address) {
#ifdef Q_OS_WIN
        if (letter == u'\'' || (letter >= QChar(0x2018) && letter <= QChar(0x201b)))
            whole += letter;
        whole += letter;
#else
        if (letter == u'\'' || letter == u'\\')
            whole += QStringLiteral("'\\%1'").arg(letter);
        else
            whole += letter;
#endif
    }
    return whole + u'\'';
}
