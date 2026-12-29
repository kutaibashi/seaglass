#pragma once

#include "desk.h"

// The window with the real Bash and a made-up Claude Code.

/// The conversation of the made-up Claude Code.
constexpr const char *Id = "3f2b8c1e-0000-4000-8000-123456789abc";

inline void prepare(const Home &home)
{
    qputenv("SHELL", "/bin/bash");
    QFile script(QStringLiteral(STAND_IN_CLAUDE));
    QVERIFY(script.open(QFile::ReadOnly));
    QByteArray text = script.readAll();
    // It also writes down how it was called.
    text.insert(text.indexOf('\n') + 1, "[ $# = 0 ] || [ \"$1\" = -p ] || echo \"$* in $CLAUDE_CONFIG_DIR\" >> ~/arguments\n");
    home.write("home/bin/claude", text);
    QFile::setPermissions(home.path("home/bin/claude"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
    home.write("home/.bashrc", "PS1='me> '\nPATH=~/bin:$PATH\nunset CLAUDE_CONFIG_DIR\n");
}

/// The rows of a view, without the empty ones below.
inline QStringList textRows(const TerminalView *view)
{
    QStringList rows = Desk::textOf(view).split(u'\n');
    while (rows.size() > 1 && rows.last().isEmpty())
        rows.removeLast();
    return rows;
}

/// Waits until the shell of the session with the keyboard takes a command.
inline bool ready(const Desk &desk)
{
    return QTest::qWaitFor([&] {
        const TerminalView *view = desk.viewOf(desk.workspace->focused());
        return view && view->hasActiveFocus() && textRows(view).last() == QStringLiteral("me>");
    }, 5000);
}

inline void write(const Desk &desk, const QString &text)
{
    for (const QChar letter : text)
        desk.press(0, {}, Qt::Key_unknown, letter);
}

inline void type(const Desk &desk, const QString &line)
{
    write(desk, line);
    desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
}
