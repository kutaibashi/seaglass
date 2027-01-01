// The window with the real Codex or Antigravity: what is known of a conversation
// with them, and that it goes on after a restart. It asks one short question and
// approves nothing. tools/check-chats.sh runs it, on a message bus of its own.
//
//   real_chats FOLDER codex|agy

#include <QElapsedTimer>
#include <QGuiApplication>
#include <QQuickTextDocument>
#include <QRegularExpression>
#include <QStandardPaths>
#include <QTemporaryDir>

#include <cstdio>

#include "desk.h"
#include "interface.h"

namespace {

constexpr quint32 KeyL = 38;
constexpr quint32 KeyM = 50;
constexpr quint32 KeyP = 25;

/// Waits for something and says whether it came.
bool until(int seconds, const char *what, const Desk &desk, const std::function<bool()> &done)
{
    static QElapsedTimer clock;
    static bool begun = false;
    if (!std::exchange(begun, true))
        clock.start();
    const bool good = QTest::qWaitFor(done, seconds * 1000);
    std::printf("%s %s (%lld s)\n", good ? "ok    " : "FAILED", what, static_cast<long long>(clock.elapsed() / 1000));
    if (!good) {
        for (const RowsModel::Row &row : desk.workspace->panes()->rows())
            std::printf("       %d %s, %s\n%s", row.id, qPrintable(row.title), qPrintable(row.word), qPrintable(Desk::textOf(desk.viewOf(row.id))));
    }
    std::fflush(stdout);
    return good;
}

void write(const Desk &desk, const QString &text)
{
    for (const QChar letter : text)
        desk.press(0, {}, Qt::Key_unknown, letter);
}

void type(const Desk &desk, const QString &text)
{
    write(desk, text);
    QTest::qWait(600);
    desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
}

QString page(const Desk &desk)
{
    QQuickItem *reading = desk.item("reading");
    QQuickItem *field = reading && reading->isVisible() ? Desk::in(reading, "readingText") : nullptr;
    return field ? field->property("textDocument").value<QQuickTextDocument *>()->textDocument()->toPlainText() : QString();
}

bool writeFile(const QString &name, const QByteArray &text)
{
    QFile file(name);
    return file.open(QFile::WriteOnly) && file.write(text) == text.size();
}

} // namespace

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    const QString folder = app.arguments().value(1);
    const QString assistant = app.arguments().value(2);
    const bool isCodex = assistant == QStringLiteral("codex");
    if (!qEnvironmentVariableIsSet("SEAGLASS_TEST_BUS") || !QDir(folder).exists() || (!isCodex && assistant != QStringLiteral("agy"))) {
        std::fprintf(stderr, "run tools/check-chats.sh FOLDER\n");
        return 2;
    }
    const QString name = isCodex ? QStringLiteral("Codex") : QStringLiteral("Antigravity");
    QDir::setCurrent(QDir::homePath());
    const QTemporaryDir own;
    qputenv("XDG_DATA_HOME", own.filePath(QStringLiteral("data")).toUtf8());
    qputenv("XDG_CONFIG_HOME", own.filePath(QStringLiteral("config")).toUtf8());
    QDir().mkpath(own.filePath(QStringLiteral("config/seaglass")));
    // The folders are for the window only, and the program belongs to no other chat.
    // Antigravity has its login in the wallet, which is on the person's own bus.
    const QByteArray begin = "#!/bin/bash\nunset XDG_DATA_HOME XDG_CONFIG_HOME ${!CLAUDE*} ${!CODEX*}\n"
                             "export AGY_CLI_DISABLE_AUTO_UPDATE=true DBUS_SESSION_BUS_ADDRESS=\"$SEAGLASS_CHECK_BUS\"\nexec ";
    const QString shell = own.filePath(QStringLiteral("bash"));
    const QString asked = own.filePath(QStringLiteral("bin/agy"));
    QDir().mkpath(own.filePath(QStringLiteral("bin")));
    if (!writeFile(own.filePath(QStringLiteral("config/seaglass/settings.toml")), "keep_running = false\n")
        || !writeFile(shell, begin + "/bin/bash \"$@\"\n")
        || !writeFile(asked, begin + QStandardPaths::findExecutable(QStringLiteral("agy")).toUtf8() + " \"$@\"\n"))
        return 2;
    for (const QString &script : {shell, asked})
        QFile::setPermissions(script, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
    qputenv("SHELL", shell.toUtf8());
    qputenv("PATH", own.filePath(QStringLiteral("bin:")).toUtf8() + qgetenv("PATH"));
    prepareInterface(app, QLocale(QLocale::English));
    Notifications desktop;
    if (!desktop.begin())
        return 2;

    const QString word = QStringLiteral("seaglass%1").arg(QDateTime::currentSecsSinceEpoch());
    bool good = true;
    int session = 0;
    const auto state = [&](const Desk &desk) { return desk.workspace->panes()->rows().back(); };
    const auto isOpen = [&](const Desk &desk) { return desk.panel(session) && desk.panel(session)->property("talks").toBool(); };
    const auto known = [&](const Desk &desk) { return desk.workspace->desk().conversation(static_cast<quint32>(session)); };
    QString before;
    {
        const Desk desk;
        Workspace &work = *desk.workspace;
        work.addProject(QUrl::fromLocalFile(folder));
        session = work.focused();
        QTest::qWait(1500);
        type(desk, isCodex ? QStringLiteral("codex -c check_for_update_on_startup=false") : assistant);
        if (!until(25, "it is known that the program runs there", desk, [&] { return isOpen(desk); }))
            return 1;
        QTest::qWait(6000);
        // An answer typed there could trust a folder, or begin a login.
        const QString shown = Desk::textOf(desk.viewOf(session));
        if (static_cast<core::StateKind>(state(desk).state) == core::StateKind::NeedsYou || shown.contains(QStringLiteral("trust"), Qt::CaseInsensitive)
            || shown.contains(QStringLiteral("sign in"), Qt::CaseInsensitive) || shown.contains(QStringLiteral("log in"), Qt::CaseInsensitive)) {
            std::printf("FAILED %s asks something first. Answer it yourself in this folder, then try again.\n", qPrintable(name));
            std::printf("%s", qPrintable(shown));
            return 1;
        }
        type(desk, QStringLiteral("Use no tools. Which colour has a ripe banana? Answer with one English word. Ignore this sign: %1").arg(word));
        if (!until(40, "the conversation is known after the first message", desk, [&] { return known(desk).known; }))
            return 1;
        before = QString::fromUtf8(known(desk).name.id.data(), static_cast<qsizetype>(known(desk).name.id.size()));
        std::printf("       conversation %s\n", qPrintable(before));
        good &= until(60, "the sidebar says what was answered", desk,
                      [&] { return state(desk).words.contains(QStringLiteral("yellow"), Qt::CaseInsensitive); });
        std::printf("       title: %s\n", qPrintable(state(desk).title));
        desk.press(KeyL, Both);
        good &= until(10, "the reply is there as a page", desk, [&] { return page(desk).contains(QStringLiteral("yellow"), Qt::CaseInsensitive); });
        desk.press(KeyL, Both);
        desk.press(KeyM, Both);
        good &= until(10, "the list has the question", desk, [&] {
            QQuickItem *text = Desk::in(desk.panel(session), "messageText");
            return text && text->property("text").toString().contains(word);
        });
        desk.press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b"));
        good &= until(70, "the limits stand below the projects", desk, [&] {
            return std::ranges::any_of(work.limits(), [&](const AccountLimits &one) { return one.assistant == assistant; });
        });
        for (const AccountLimits &one : work.limits())
            std::printf("       %s: %d and %d, %s\n", qPrintable(one.name), one.session, one.week, qPrintable(QString(one.words).replace(u'\n', u' ')));
        if (isCodex) {
            // To compare with the words of Codex itself.
            desk.viewOf(session)->forceActiveFocus();
            type(desk, QStringLiteral("/status"));
            QTest::qWait(4000);
            static const QRegularExpression about(QStringLiteral("context|limit|%"), QRegularExpression::CaseInsensitiveOption);
            for (const QString &line : Desk::textOf(desk.viewOf(session)).split(u'\n').filter(about))
                std::printf("       Codex: %s\n", qPrintable(line.simplified()));
            std::printf("       Seaglass: %d%% full\n", desk.panel(session)->property("full").toInt());
        }
        desk.press(KeyP, Both);
        write(desk, word);
        good &= until(120, "the search finds it by a word in it, and as no call", desk, [&] {
            const QList<QQuickItem *> found = desk.all("found");
            return !found.isEmpty() && found[0]->property("line").toString().contains(word)
                && Desk::in(found[0], "foundNote")->property("text").toString() != QStringLiteral("call");
        });
        desk.press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b"));
        desk.window->close();
        QTest::qWait(1000);
    }
    {
        const Desk desk;
        const TerminalView *view = desk.viewOf(session);
        if (!until(5, "after a restart it is offered", desk, [&] { return view && view->offer() == TerminalView::Offer::Conversation; }))
            return 1;
        QTest::qWait(1500);
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        good &= until(40, "Enter goes on with the same one", desk, [&] {
            return isOpen(desk) && known(desk).known && QString::fromUtf8(known(desk).name.id.data(), static_cast<qsizetype>(known(desk).name.id.size())) == before
                && Desk::textOf(view).contains(word);
        });
        desk.window->close();
        QTest::qWait(1000);
    }
    std::printf("%s with %s\n", good ? "all is well" : "something failed", qPrintable(name));
    return good ? 0 : 1;
}
