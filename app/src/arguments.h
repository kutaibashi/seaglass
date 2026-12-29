#pragma once

#include <QString>
#include <QStringList>

/// What the person wants from this start.
struct Start
{
    enum What {
        /// The window, in `folder` if there is one, with a session that runs
        /// `command` if there is one, under `title` if there is one.
        Window,
        /// Only `words`, without a window.
        Tell,
        /// Nothing, because of what `words` says.
        Wrong,
        /// Something of the window that is there: a session in `folder` with the
        /// command `line`, the page `folder` or `words` for the person.
        Open,
        Show,
        Say,
    };
    What what = Window;
    QString folder;
    QString words;
    QString line;
    QStringList command{};
    QString title{};
};

/// Reads what stands behind the program's name. Folders are looked for from `here`.
Start readArguments(const QStringList &arguments, const QString &here);
