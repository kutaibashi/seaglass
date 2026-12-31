#pragma once

#include <QString>
#include <QStringList>
#include <QUrl>

#include "bridge/src/lib.rs.h"

/// How a link is opened: by a program, or by whatever the desktop uses.
struct Opening
{
    /// Empty when the desktop decides.
    QString program;
    QStringList arguments;
    QUrl address;
};

/// Text goes to the editor, at its line. That is a command with `{file}` and
/// `{line}`. Files that could do something when opened are shown in their folder
/// instead.
Opening openingOf(const QUrl &address, int line, const QString &editor);

/// Opens it, a file at its line.
void openPlace(const QUrl &address, int line, const QString &editor);

/// Whether it is a text to read as a page: a Markdown file without a line that
/// somebody means.
bool isPage(const QUrl &address, int line);

/// The address of a link that was found.
QUrl urlOf(const core::Link &link);

/// An address as a shell reads it: in quotes where it would not stay one word.
/// In Fish a backslash means something in quotes too, so it stands outside of them.
/// On Windows it is written for PowerShell, which takes round quotes for straight ones.
QString asWord(const QString &address);
