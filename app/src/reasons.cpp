#include "reasons.h"

#include <QCoreApplication>

#include <cerrno>

#include "words.h"

namespace {

constexpr int OfWindows = 100'000;

struct Reasons
{
    Q_DECLARE_TR_FUNCTIONS(Reasons)
};

} // namespace

QString reason(int number)
{
    switch (number) {
    case ENOENT:
    case ENOTDIR:
        return Reasons::tr("it was not found");
    case EACCES:
    case EPERM:
        return Reasons::tr("permission is missing");
    case ENOSPC:
#ifdef EDQUOT
    case EDQUOT:
#endif
        return Reasons::tr("the disk is full");
    case EROFS:
        return Reasons::tr("the disk can only be read");
    case EIO:
        return Reasons::tr("the disk has a fault");
    case ENOMEM:
        return Reasons::tr("there is not enough memory");
    case EAGAIN:
    case EMFILE:
    case ENFILE:
        return Reasons::tr("too much is open at once");
    case EISDIR:
        return Reasons::tr("there is a folder in its place");
    case ENOEXEC:
        return Reasons::tr("the file is not a program");
    case EILSEQ:
        return Reasons::tr("the file is not readable text");
    case 0:
        return Reasons::tr("the reason is unknown");
    default:
        // The core marks what only Windows knows by a large number.
        return Reasons::tr("error %1 of the system").arg(number > OfWindows ? number - OfWindows : number);
    }
}

QString inWords(const core::TroubleData &trouble)
{
    const QString what = isolated(toQt(trouble.what));
    switch (trouble.kind) {
    case core::TroubleKind::NoFolder:
        return Reasons::tr("The folder %1 is not there.").arg(what);
    case core::TroubleKind::NoTerminal:
        return Reasons::tr("The system gave no terminal: %1.").arg(reason(trouble.number));
    case core::TroubleKind::NotStarted:
        return Reasons::tr("%1 could not start: %2.").arg(what, reason(trouble.number));
    case core::TroubleKind::OtherVersion:
        return Reasons::tr("This session still runs in another version of the terminal. Starting it again stops what runs there.");
    default:
        return Reasons::tr("There is no program to run.");
    }
}
