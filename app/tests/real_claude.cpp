// The window with the real Claude Code on its cheapest model: its states, the
// alert when it asks, and its conversation after a restart. It never approves
// anything. tools/check-claude.sh runs it, on a message bus of its own.
//
//   real_claude FOLDER [--vim]
//
//   --vim  only sends a long message while Claude Code's own box is in Vim mode

#include <QClipboard>
#include <QElapsedTimer>
#include <QGuiApplication>
#include <QImage>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QQuickTextDocument>
#include <QRegularExpression>
#include <QTemporaryDir>

#include <cstdio>

#include "desk.h"
#include "interface.h"

namespace {

class Check
{
public:
    Check() { m_clock.start(); }
    bool failed() const { return m_failed; }

    /// Waits for something and says whether it came.
    bool until(int seconds, const char *what, const Desk &desk, const std::function<bool()> &done)
    {
        const bool good = QTest::qWaitFor(done, seconds * 1000);
        std::printf("%s %s (%lld s)\n", good ? "ok    " : "FAILED", what,
                    static_cast<long long>(m_clock.elapsed() / 1000));
        if (!good) {
            m_failed = true;
            for (const RowsModel::Row &row : desk.workspace->panes()->rows()) {
                std::printf("       %d %s, %s\n%s", row.id, qPrintable(row.title), qPrintable(row.word),
                            qPrintable(Desk::textOf(desk.viewOf(row.id))));
            }
        }
        std::fflush(stdout);
        return good;
    }

private:
    QElapsedTimer m_clock;
    bool m_failed = false;
};

RowsModel::Row rowOf(const Desk &desk, int id)
{
    for (const RowsModel::Row &row : desk.workspace->panes()->rows()) {
        if (row.id == id)
            return row;
    }
    return {};
}

core::StateKind stateOf(const Desk &desk, int id)
{
    return static_cast<core::StateKind>(rowOf(desk, id).state);
}

void type(const Desk &desk, const QString &text)
{
    for (const QChar letter : text)
        desk.press(0, {}, Qt::Key_unknown, letter);
    QTest::qWait(600);
    desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
}

constexpr quint32 KeyE = 18;
constexpr quint32 KeyL = 38;
constexpr quint32 KeyP = 25;
constexpr quint32 KeyV = 47;

void escape(const Desk &desk) { desk.press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b")); }

/// Writes into the field that has the keyboard, line for line.
void compose(const Desk &desk, const QString &text)
{
    for (const QChar letter : text) {
        if (letter == u'\n')
            desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        else
            desk.press(0, {}, Qt::Key_unknown, letter);
    }
}

void send(const Desk &desk) { desk.press(KeyEnter, Qt::ControlModifier, Qt::Key_Return, QStringLiteral("\r")); }

QQuickItem *box(const Desk &desk, int id) { return Desk::in(desk.panel(id), "writingBox"); }

/// Several paragraphs, among them some that begin like a command.
QString longMessage(const QString &word)
{
    const QString paragraph = QStringLiteral(
        "كتبتُ هذه الفقرة لأتأكد من أن النص الطويل يصل كاملًا كما كُتب، بحروفه وتشكيله وعلامات ترقيمه؛ وفيها اسم ملف مثل "
        "src/components/ArticleBody.astro وأمر مثل npm run build ورقم مثل 1448، ثم تعود إلى العربية من دون أن ينتقل شيء من موضعه. ");
    QString text = QStringLiteral("# المطلوب\n\nاقرأ ما يلي ولا تستخدم أي أداة، ثم أجب بكلمة واحدة فقط: وصل\n\n");
    for (int part = 1; part <= 8; ++part)
        text += QString::number(part) + QStringLiteral(". ") + paragraph.trimmed() + (part % 2 == 0 ? QStringLiteral("\n\n") : QStringLiteral("\n"));
    return text + QStringLiteral("/home ليس أمرًا هنا\n! ولا هذا\n") + word;
}

/// Whether the person's message was saved in a conversation exactly like this,
/// behind the one blank that keeps Claude Code from taking its first sign for a
/// command.
bool wasSaved(const Desk &desk, int id, const QString &message)
{
    const core::ConversationData talk = desk.workspace->desk().conversation(static_cast<quint32>(id));
    const auto text = [](const rust::String &of) { return QString::fromUtf8(of.data(), static_cast<qsizetype>(of.size())); };
    const QString saved = u' ' + message;
    QDir projects(text(talk.account) + QStringLiteral("/projects"));
    for (const QString &project : projects.entryList(QDir::Dirs | QDir::NoDotAndDotDot)) {
        QFile file(projects.filePath(project) + u'/' + text(talk.conversation) + QStringLiteral(".jsonl"));
        if (!file.open(QFile::ReadOnly))
            continue;
        while (!file.atEnd()) {
            const QJsonObject line = QJsonDocument::fromJson(file.readLine()).object();
            const QJsonValue content = line[QStringLiteral("message")][QStringLiteral("content")];
            if (line[QStringLiteral("type")] != QStringLiteral("user"))
                continue;
            if (content.toString() == saved)
                return true;
            for (const QJsonValue piece : content.toArray()) {
                if (piece[QStringLiteral("text")].toString() == saved)
                    return true;
            }
        }
    }
    return false;
}

/// Sends a long message from the writing box and follows it to its reply.
void sendLong(const Desk &desk, Check &check, int claude, const QString &message)
{
    desk.press(KeyE, Both);
    check.until(3, "the writing box opens", desk, [&] { return box(desk, claude)->isVisible(); });
    compose(desk, message);
    send(desk);
    check.until(30, "a long message is typed and sent, and the box closes", desk, [&] { return !box(desk, claude)->isVisible(); });
    check.until(15, "Claude Code has it, letter for letter", desk, [&] { return wasSaved(desk, claude, message); });
    check.until(60, "and answers", desk, [&] {
        const core::StateKind state = stateOf(desk, claude);
        return state == core::StateKind::Idle || state == core::StateKind::Finished;
    });
}

} // namespace

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    const QString folder = app.arguments().value(1);
    if (!qEnvironmentVariableIsSet("SEAGLASS_TEST_BUS") || !QDir(folder).exists()) {
        std::fprintf(stderr, "run tools/check-claude.sh FOLDER\n");
        return 2;
    }
    // As from the app menu. Started in another folder, the window opens a session there.
    QDir::setCurrent(QDir::homePath());
    const QTemporaryDir own;
    qputenv("XDG_DATA_HOME", own.filePath(QStringLiteral("data")).toUtf8());
    qputenv("XDG_CONFIG_HOME", own.filePath(QStringLiteral("config")).toUtf8());
    // The window itself would ask Claude Code about the limits with these folders.
    QDir().mkpath(own.filePath(QStringLiteral("config/seaglass")));
    QFile settings(own.filePath(QStringLiteral("config/seaglass/settings.toml")));
    if (!settings.open(QFile::WriteOnly) || settings.write("claude_limits = false\n") < 0)
        return 2;
    settings.close();
    // These folders are for the window only. Claude Code would install itself in
    // them and point the person's own `claude` there.
    const QString shell = own.filePath(QStringLiteral("bash"));
    QFile script(shell);
    if (!script.open(QFile::WriteOnly)
        || script.write("#!/bin/sh\nunset XDG_DATA_HOME XDG_CONFIG_HOME\n"
                        "export DISABLE_AUTOUPDATER=1\nexec /bin/bash \"$@\"\n") < 0)
        return 2;
    script.close();
    script.setPermissions(QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
    qputenv("SHELL", shell.toUtf8());
    prepareInterface(app, QLocale(QLocale::English));
    Notifications desktop;
    if (!desktop.begin())
        return 2;

    // So that the conversation can be taken away afterwards.
    const QString known = qEnvironmentVariable("SEAGLASS_CHECK_WINDOW");
    const bool vim = app.arguments().contains(QStringLiteral("--vim"));
    Check check;
    const QString answer = QStringLiteral("الملف جاهز في src/app.ts الآن");
    const QString forbidden = own.filePath(QStringLiteral("must-not-exist"));
    int claude = 0;
    {
        const Desk desk;
        Workspace &work = *desk.workspace;
        const int other = work.focused();
        work.addProject(QUrl::fromLocalFile(folder));
        claude = work.focused();
        QTest::qWait(1500);
        type(desk, QStringLiteral("echo \"<$XDG_DATA_HOME$XDG_CONFIG_HOME>\""));
        if (!check.until(5, "Claude Code will not see the folders of this check", desk,
                         [&] { return Desk::textOf(desk.viewOf(claude)).contains(QStringLiteral("\n<>\n")); })
            || app.arguments().contains(QStringLiteral("--shell-only")))
            return check.failed() ? 1 : 0;
        type(desk, QStringLiteral("claude --model haiku --strict-mcp-config --permission-mode default"
                                  " --settings '{\"disableAllHooks\":true%1}'%2")
                       .arg(vim ? QStringLiteral(",\"editorMode\":\"vim\"") : QString(),
                            known.isEmpty() ? QString() : QStringLiteral(" --session-id ") + known));
        if (!check.until(25, "the sidebar knows that Claude Code runs there and rests", desk,
                         [&] { return rowOf(desk, claude).claude && stateOf(desk, claude) == core::StateKind::Idle; })) {
            std::printf("Claude Code may be asking something. Answer it yourself in this folder, or name\n"
                        "a folder that you trust already: tools/check-claude.sh FOLDER\n");
            return 1;
        }
        QTest::qWait(1000);
        const QString word = QStringLiteral("كلمة") + QString::number(QDateTime::currentMSecsSinceEpoch());
        const QString message = longMessage(word);
        if (vim) {
            check.until(3, "Vim mode is on", desk,
                        [&] { return Desk::textOf(desk.viewOf(claude)).contains(QStringLiteral("INSERT")); });
            sendLong(desk, check, claude, message);
            // Now letters are commands there.
            QTest::qWait(1000);
            escape(desk);
            QTest::qWait(500);
            desk.press(KeyE, Both);
            compose(desk, message);
            send(desk);
            QQuickItem *note = Desk::in(box(desk, claude), "writingNote");
            check.until(20, "in its command mode nothing is sent, and the box says so", desk, [&] {
                return box(desk, claude)->isVisible() && note->property("text").toString().contains(QStringLiteral("did not appear"))
                    && stateOf(desk, claude) != core::StateKind::Working;
            });
            desk.window->close();
            return check.failed() ? 1 : 0;
        }
        type(desk, QStringLiteral("Answer with this sentence and nothing else: ") + answer);
        check.until(15, "it is shown as working", desk,
                    [&] { return stateOf(desk, claude) == core::StateKind::Working; });
        work.show(other);
        check.until(40, "its reply, out of sight, is told by the desktop", desk, [&] {
            return desktop.told.size() == 1 && desktop.told[0].head.startsWith(QStringLiteral("Claude finished"));
        });
        work.show(claude);
        check.until(5, "looking at it takes that back", desk, [&] { return desktop.takenBack.size() == 1; });
        check.until(5, "the Arabic reply reads as it was written", desk,
                    [&] { return Desk::textOf(desk.viewOf(claude)).contains(QStringLiteral("src/app.ts")); });

        QImage red(200, 120, QImage::Format_RGB32);
        red.fill(Qt::red);
        QGuiApplication::clipboard()->setImage(red);
        desk.press(KeyE, Both);
        desk.press(KeyV, Both);
        compose(desk, QStringLiteral("Which colour fills this picture? Answer with one English word."));
        check.until(5, "a picture stands above the message", desk, [&] { return desk.all("writingPicture").size() == 1; });
        QTest::qWait(500);
        send(desk);
        check.until(20, "a picture is sent with its question", desk, [&] { return !box(desk, claude)->isVisible(); });
        check.until(40, "Claude has seen the picture", desk, [&] {
            return stateOf(desk, claude) == core::StateKind::Idle
                && Desk::textOf(desk.viewOf(claude)).contains(QRegularExpression(QStringLiteral("● *[Rr]ed")));
        });
        std::printf("      the long message has %lld letters\n", static_cast<long long>(message.size()));
        sendLong(desk, check, claude, message);
        desk.press(KeyL, Both);
        check.until(10, "the reply can be read as a page", desk, [&] {
            QQuickItem *page = Desk::in(desk.item("reading"), "readingText");
            auto *document = page->property("textDocument").value<QQuickTextDocument *>();
            return page->hasActiveFocus() && document->textDocument()->toPlainText().contains(QStringLiteral("وصل"));
        });
        escape(desk);
        desk.press(KeyP, Both);
        compose(desk, word);
        check.until(120, "the palette finds the conversation by a word in it", desk, [&] {
            const QList<QQuickItem *> found = desk.all("found");
            return !found.isEmpty() && found[0]->property("line").toString().contains(word);
        });
        escape(desk);

        desktop.told.clear();
        desktop.takenBack.clear();
        type(desk, QStringLiteral("Run this command with the Bash tool: touch ") + forbidden);
        QTest::qWait(300);
        work.show(other);
        check.until(40, "its question, out of sight, is told by the desktop", desk, [&] {
            return desktop.told.size() == 1 && desktop.told[0].head.startsWith(QStringLiteral("Claude needs you"));
        });
        check.until(3, "the bar and the sidebar say so", desk, [&] {
            return work.waitingSession() == claude && work.waitingCount() == 1
                && stateOf(desk, claude) == core::StateKind::NeedsYou;
        });
        desk.press(KeyJ, Both);
        check.until(3, "a key leads there", desk,
                    [&] { return work.focused() == claude && desk.viewOf(claude)->hasActiveFocus(); });
        desk.press(KeyE, Both);
        compose(desk, QStringLiteral("1\ny\nهذا لا يصل"));
        send(desk);
        QTest::qWait(1500);
        check.until(1, "a message is not sent while Claude asks", desk, [&] {
            return box(desk, claude)->isVisible() && stateOf(desk, claude) == core::StateKind::NeedsYou && !QFile::exists(forbidden)
                && !Desk::textOf(desk.viewOf(claude)).contains(QStringLiteral("هذا لا يصل"));
        });
        escape(desk);
        escape(desk);
        check.until(20, "refused, it rests, and nothing was run", desk, [&] {
            return stateOf(desk, claude) != core::StateKind::NeedsYou && work.waitingCount() == 0
                && work.stops(claude).isEmpty() && !QFile::exists(forbidden);
        });
        desk.window->close();
        check.until(5, "the window closes without a question", desk, [&] { return !desk.window->isVisible(); });
    }
    {
        const Desk desk;
        TerminalView *view = desk.viewOf(claude);
        if (!check.until(5, "after a restart its conversation is offered", desk,
                         [&] { return view && view->offer() == TerminalView::Offer::Conversation; }))
            return 1;
        QTest::qWait(1500);
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        check.until(30, "Enter goes on with it, in the same account", desk, [&] {
            return rowOf(desk, claude).claude && stateOf(desk, claude) == core::StateKind::Idle
                && Desk::textOf(view).contains(QStringLiteral("Run this command with"));
        });
        desk.window->close();
    }
    return check.failed() ? 1 : 0;
}
