#pragma once

// Made-up calls to other AIs for the pictures: some that are over, and one that
// goes on until the pictures are taken.

#include <QDateTime>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>
#include <QTimeZone>

#include "desk.h"

/// Each works as long as the one that started it: a Claude Code for the call, so
/// that no real one is the nearest, and a Codex with its conversation open.
constexpr const char *CallerPlay = R"(#!/bin/bash
CLAUDE_CODE_SESSION_ID=$1 "${0%/*}/codex" "$2" &
while kill -0 $PPID; do sleep 1; done 2> /dev/null
)";
constexpr const char *CalledPlay = R"(#!/bin/bash
exec 8>> "$1"
while kill -0 $PPID; do sleep 1; done 2> /dev/null
)";

class SceneCalls
{
public:
    SceneCalls(const Home &home, bool english)
        : m_home(home)
        , m_english(english)
    {
    }

    /// The conversation where most of them are made, with two messages.
    void save() const
    {
        const QByteArray name = QByteArray("home/.claude/projects/x/") + Main + ".jsonl";
        QByteArray lines = m_home.read(name.constData());
        lines.replace("2026-12-20T10:00:00.000Z", at(m_now - 240).toUtf8());
        const QJsonObject before{{"type", "user"},
                                 {"timestamp", at(m_now - 2400)},
                                 {"cwd", "/home/me"},
                                 {"message", QJsonObject{{"content", told("اقترح غلافًا للمقال واسأل غيرك عنه", "Draw a cover for the article and ask the others")}}}};
        m_home.write(name.constData(), line(before) + lines);

        codex(1, Main, m_now - 2300, 95, told("أيّ الأغلفة الثلاثة أوضح في حجم صغير؟", "Which of the three covers is clearest when it is small?"),
              {{"ImageView", "cover-1.png"}, {"ImageView", "cover-2.png"}, {"ImageView", "cover-3.png"}},
              told("الثاني أوضحها. عنوانه يُقرأ حتى بعرض 120 بكسل.", "The second one. Its title can be read even at 120 pixels."));
        another(2, Main, m_now - 2290, 41, told("راجع عنوان الغلاف من حيث اللغة", "Check the words on the cover"),
                told("العنوان سليم، والأفضل حذف النقطة في آخره.", "The title is right. Leave out the full stop at its end."));
        codex(3, Main, m_now - 2100, 62, told("ارسم الغلاف الثاني بلون أهدأ", "Draw the second cover in a calmer colour"),
              {{"CommandExecution", "magick cover-2.png calm.png"}}, told("حُفظ الغلاف في calm.png.", "The cover is saved as calm.png."));

        codex(4, Main, m_now - 200, 72,
              told("راجع الملف ArticleBody.astro. هل يكفي الوسم dir=\"ltr\" ليبقى اسم الملف سليمًا داخل الفقرة العربية؟ اذكر أي حالة لا يغطيها هذا الحل.",
                   "Look at ArticleBody.astro. Is the class enough to keep the name of a file on one line? Name any case that it leaves out."),
              {{"CommandExecution", "rg -n '<code' src"}, {"CommandExecution", "npm test"}, {"WebSearch", "code element direction"}},
              told("## يكفي، مع استثناء واحد\n\nالوسم `dir=\"ltr\"` يعزل الاسم عن الفقرة:\n\n- الأسماء اللاتينية: **سليمة**.\n- الأسماء العربية مثل `تقرير.pdf`: تحتاج إلى `dir=\"auto\"`.\n\n```html\n<code dir=\"auto\">{file.name}</code>\n```",
                   "## It is, with one exception\n\nThe class `name` keeps a name on one line:\n\n- Short names: **right**.\n- Names longer than the page: they need `overflow-wrap`.\n\n```css\ncode.name { overflow-wrap: anywhere; }\n```"));
        codex(5, Main, m_now - 150, 20, told("جرّب الصفحة في متصفح قديم", "Try the page in an old browser"),
              {{"CommandExecution", "npx playwright test"}}, QString());
        codex(6, Main, m_now - 45, 0, told("هل بقي مكان آخر في الموقع تظهر فيه الأسماء مقلوبة؟", "Is there any other place where a name breaks in two?"),
              {{"CommandExecution", "rg -l 'file.name' src"}, {"CommandExecution", "sed -n 1,80p src/pages/files.astro"}, {"CommandExecution", "npm run build"}},
              told("وجدت موضعين آخرين، وأتحقق منهما الآن.", "I found two more places and look at them now."), true);

        // The other conversations have some, too.
        for (int call = 10; call < 21; ++call)
            another(call, "00000000-0000-4000-8000-0000000000a4", m_now - 4000 + call * 60, 30, QStringLiteral("Translate the release notes"), QStringLiteral("Done."));
        for (int call = 21; call < 24; ++call)
            codex(call, "00000000-0000-4000-8000-000000000002", m_now - 9000 + call * 60, 30, QStringLiteral("Check the export"), {}, QStringLiteral("It is right."));
        another(24, "00000000-0000-4000-8000-000000000002", m_now - 7000, 30, QStringLiteral("Check the export"), QStringLiteral("It is right."));
    }

    /// The person asked something in the fourth one, too.
    void goOn() const
    {
        const QByteArray name = QByteArray("home/.codex/sessions/2027/01/01/rollout-2027-01-01T10-00-00-") + idOf(4).toUtf8() + ".jsonl";
        m_home.write(name.constData(),
                     m_home.read(name.constData())
                         + talk(m_now - 90, 12, told("وماذا عن أسماء المجلدات؟", "And what about the names of folders?"), {},
                                told("ينطبق عليها الحل نفسه.", "The same works for them."), false));
        const QJsonArray called{"codex", m_home.path("home/.codex"), idOf(4)};
        m_home.write("data/seaglass/calls",
                     m_home.read("data/seaglass/calls") + line({{"turns", QJsonArray{called, QJsonArray{QJsonArray{m_now - 100, true}}}}}));
    }

    /// Conversations of the person's own with both, and a command that asked Codex.
    void chats() const
    {
        const QString harbor = m_home.path("Harbor");
        begun(31, false, harbor, m_now - 5400, told("رتّب أعمدة جدول المد والجزر", "Put the columns of the tide table in order"),
              told("رتّبت الأعمدة: الوقت، ثم الارتفاع، ثم المحطة.", "The columns are in order: time, height, station."));
        begun(32, true, harbor, m_now - 4800, told("راجع جدول المد والجزر", "Check the tide table"),
              told("الجدول سليم.", "The table is right."));
        const QString question = told("اقترح عنوانًا لصفحة المد والجزر", "Find a title for the page about tides");
        m_home.write("home/.gemini/antigravity-cli/history.jsonl",
                     line({{"display", question}, {"timestamp", (m_now - 3000) * 1000}, {"workspace", harbor}, {"conversationId", idOf(33)}}));
        m_home.write((QByteArray("home/.gemini/antigravity-cli/brain/") + idOf(33).toUtf8() + "/.system_generated/logs/transcript_full.jsonl").constData(),
                     line({{"step_index", 1}, {"type", "USER_INPUT"}, {"status", "DONE"}, {"created_at", at(m_now - 3000)},
                           {"content", QStringLiteral("<USER_REQUEST>\n%1\n</USER_REQUEST>").arg(question)}})
                         + line({{"step_index", 2}, {"type", "PLANNER_RESPONSE"}, {"status", "DONE"}, {"created_at", at(m_now - 2980)},
                                 {"content", told("«المد والجزر هذا الأسبوع» واضح وقصير.", "“Tides this week” is short and clear.")}}));
    }

private:
    static constexpr const char *Main = "00000000-0000-4000-8000-0000000000a1";

    static QString at(qint64 seconds) { return QDateTime::fromSecsSinceEpoch(seconds, QTimeZone::UTC).toString(Qt::ISODateWithMs); }
    static QByteArray line(const QJsonObject &object) { return QJsonDocument(object).toJson(QJsonDocument::Compact) + '\n'; }
    static QString idOf(int number) { return QStringLiteral("0199c001-0000-7000-8000-%1").arg(number, 12, 10, QLatin1Char('0')); }
    QString told(const char *arabic, const char *english) const { return QString::fromUtf8(m_english ? english : arabic); }

    void keep(const char *assistant, const char *folder, int number, const QString &file, const char *by, qint64 began, qint64 lasted, const char *state) const
    {
        const QJsonObject call{{"by", QJsonArray{"claude", m_home.path("home/.claude"), by}},
                               {"to", QJsonArray{assistant, m_home.path(folder), idOf(number)}},
                               {"file", file},
                               {"folder", m_home.path("home")},
                               {"began", began},
                               {"ended", began + lasted},
                               {"state", state}};
        m_home.write("data/seaglass/calls", m_home.read("data/seaglass/calls") + line({{"call", call}}));
    }

    /// What Codex writes down about a question and its answer.
    static QByteArray talk(qint64 began, qint64 lasted, const QString &question, const QList<std::pair<const char *, QString>> &steps,
                           const QString &answer, bool runs)
    {
        QByteArray lines;
        const auto event = [&](qint64 when, const QJsonObject &payload) {
            lines += line({{"timestamp", at(when)}, {"type", "event_msg"}, {"payload", payload}});
        };
        const auto item = [&](const QJsonObject &step) { event(began + 2, {{"type", "item_completed"}, {"item", step}}); };
        const auto words = [](const QString &text) { return QJsonArray{QJsonObject{{"type", "text"}, {"text", text}}}; };
        event(began, {{"type", "task_started"}});
        item({{"type", "UserMessage"}, {"content", words(question)}});
        if (runs)
            item({{"type", "AgentMessage"}, {"content", words(answer)}});
        for (const auto &[type, about] : steps) {
            QJsonObject step{{"type", type}, {"path", about}, {"query", about}, {"status", "completed"}};
            if (QLatin1StringView(type) == QLatin1StringView("CommandExecution"))
                step["command"] = QJsonArray{"bash", "-lc", about};
            item(step);
        }
        if (!runs && !answer.isEmpty())
            event(began + lasted, {{"type", "item_completed"}, {"item", QJsonObject{{"type", "AgentMessage"}, {"content", words(answer)}}}});
        if (!runs)
            event(began + lasted, {{"type", "task_complete"}, {"last_agent_message", answer}});
        return lines;
    }

    /// A conversation with Codex that no AI asked for.
    void begun(int number, bool byCommand, const QString &folder, qint64 began, const QString &question, const QString &answer) const
    {
        const QJsonObject from{{"cwd", folder}, {"source", byCommand ? "exec" : "vscode"}, {"originator", byCommand ? "codex_exec" : "codex-tui"}};
        m_home.write((QByteArray("home/.codex/sessions/2027/01/01/rollout-2027-01-01T10-00-00-") + idOf(number).toUtf8() + ".jsonl").constData(),
                     line({{"timestamp", at(began)}, {"type", "session_meta"}, {"payload", from}}) + talk(began, 40, question, {}, answer, false));
    }

    void codex(int number, const char *by, qint64 began, qint64 lasted, const QString &question,
               const QList<std::pair<const char *, QString>> &steps, const QString &answer, bool runs = false) const
    {
        const QByteArray name = QByteArray("home/.codex/sessions/2027/01/01/rollout-2027-01-01T10-00-00-") + idOf(number).toUtf8() + ".jsonl";
        m_home.write(name.constData(), talk(began, lasted, question, steps, answer, runs));
        if (!runs)
            return keep("codex", "home/.codex", number, m_home.path(name), by, began, lasted, answer.isEmpty() ? "failed" : "answered");

        for (const auto &[file, play] : {std::pair{"home/calls/claude", CallerPlay}, std::pair{"home/calls/codex", CalledPlay}}) {
            m_home.write(file, play);
            QFile::setPermissions(m_home.path(file), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        }
        auto *process = new QProcess(qApp);
        QProcessEnvironment room = QProcessEnvironment::systemEnvironment();
        room.insert(QStringLiteral("CLAUDE_CONFIG_DIR"), m_home.path("home/.claude"));
        process->setProcessEnvironment(room);
        process->start(m_home.path("home/calls/claude"), {QString::fromLatin1(by), m_home.path(name)});
    }

    /// One to Antigravity.
    void another(int number, const char *by, qint64 began, qint64 lasted, const QString &question, const QString &answer) const
    {
        const auto step = [&](int index, const char *type, const QString &text) {
            return line({{"step_index", index}, {"type", type}, {"status", "DONE"}, {"created_at", at(began + (index > 1 ? lasted : 0))}, {"content", text}});
        };
        const QByteArray folder = QByteArray("home/.gemini/antigravity-cli/brain/") + idOf(number).toUtf8() + "/.system_generated/logs/";
        m_home.write((folder + "transcript_full.jsonl").constData(),
                     step(1, "USER_INPUT", QStringLiteral("<USER_REQUEST>\n%1\n</USER_REQUEST>").arg(question)) + step(2, "PLANNER_RESPONSE", answer));
        keep("agy", "home/.gemini/antigravity-cli", number, m_home.path(folder + "transcript_full.jsonl"), by, began, lasted, "answered");
    }

    const Home &m_home;
    const bool m_english;
    const qint64 m_now = QDateTime::currentSecsSinceEpoch();
};
