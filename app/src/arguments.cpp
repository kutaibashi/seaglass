#include "arguments.h"

#include <QCoreApplication>
#include <QDir>
#include <QUrl>

namespace {

struct Arguments
{
    Q_DECLARE_TR_FUNCTIONS(Arguments)
};

Start wrong(const QString &why)
{
    return {Start::Wrong, {}, why + u'\n' + Arguments::tr("seaglass --help says what is possible."), {}};
}

/// What a program in one of our sessions wants of the window.
Start readWish(const QStringList &arguments, const QString &here)
{
    const QString option = arguments.constFirst();
    if (arguments.size() < 2 || arguments[1].trimmed().isEmpty())
        return wrong(Arguments::tr("Something is missing behind %1.").arg(option));
    const QString &what = arguments[1];
    if (option == QStringLiteral("--say"))
        return {Start::Say, {}, arguments.mid(1).join(u' '), {}};
    const QFileInfo place(QDir(here), what);
    const QString whole = QDir::cleanPath(place.absoluteFilePath());
    const bool opens = option == QStringLiteral("--open");
    if (opens ? !place.isDir() : !place.isFile())
        return wrong(opens ? Arguments::tr("The folder %1 is not there.").arg(what) : Arguments::tr("The file %1 is not there.").arg(what));
    if (opens && arguments.size() == 4 && arguments[2] == QStringLiteral("--put"))
        return {Start::Open, whole, {}, arguments[3]};
    if (arguments.size() > 2)
        return wrong(Arguments::tr("The option %1 is not known.").arg(arguments[2]));
    return {opens ? Start::Open : Start::Show, whole, {}, {}};
}

} // namespace

Start readArguments(const QStringList &arguments, const QString &here)
{
    static const QStringList wishes{QStringLiteral("--open"), QStringLiteral("--show"), QStringLiteral("--say")};
    if (!arguments.isEmpty() && wishes.contains(arguments.constFirst()))
        return readWish(arguments, here);
    Start start;
    QStringList places;
    bool onlyPlaces = false;
    for (qsizetype i = 0; i < arguments.size(); ++i) {
        const QString &word = arguments[i];
        if (onlyPlaces || !word.startsWith(u'-')) {
            places += word;
        } else if (word == QStringLiteral("--")) {
            onlyPlaces = true;
        } else if (word == QStringLiteral("-e") || word == QStringLiteral("-T")) {
            // Every terminal knows these two. All behind the first is the command.
            if (i + 1 == arguments.size() || arguments[i + 1].isEmpty())
                return wrong(Arguments::tr("Something is missing behind %1.").arg(word));
            if (word == QStringLiteral("-e")) {
                start.command = arguments.mid(i + 1);
                break;
            }
            start.title = arguments[++i];
        } else if (word == QStringLiteral("--version") || word == QStringLiteral("-v")) {
            return {Start::Tell, {}, QStringLiteral("seaglass ") + QStringLiteral(APP_VERSION), {}};
        } else if (word == QStringLiteral("--help") || word == QStringLiteral("-h")) {
            return {Start::Tell, {}, Arguments::tr("seaglass [FOLDER] [-T TITLE] [-e COMMAND]\n\n"
                                                   "Opens a session in a folder, or in the one you are in.\n"
                                                   "If the window is open already, the session opens there.\n\n"
                                                   "-e COMMAND      run a command there. The session closes if it went well\n"
                                                   "-T TITLE        what the session is called\n\n"
                                                   "For programs in a session, if the settings allow it:\n"
                                                   "--open FOLDER [--put COMMAND]\n"
                                                   "                open another session, with a command that waits at its prompt\n"
                                                   "--show FILE     show a Markdown file beside the session\n"
                                                   "--say WORDS     tell the person something\n\n"
                                                   "-h, --help      show this help\n"
                                                   "-v, --version   show the version"), {}};
        } else {
            return wrong(Arguments::tr("The option %1 is not known.").arg(word));
        }
    }
    if (places.isEmpty())
        return start;
    if (places.size() > 1)
        return wrong(Arguments::tr("Only one folder can be opened at a time."));
    const QString place = places.constFirst();
    const QUrl url(place);
    const QString path = url.isLocalFile() ? url.toLocalFile() : place;
    const QFileInfo folder(QDir(here), path);
    if (path.isEmpty() || !folder.isDir())
        return wrong(Arguments::tr("The folder %1 is not there.").arg(place));
    start.folder = QDir::cleanPath(folder.absoluteFilePath());
    return start;
}
