// A long day in the window: six sessions that never rest, somebody typing, and
// every panel opened and closed again and again. Writes down once a minute what
// the program holds and how fast letters are seen, and judges it at the end.
//
//   long MINUTES FOLDER
//
// Run by tools/long-test.sh. FOLDER gets minutes.jsonl and result.json.

#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>

#include <cmath>
#include <map>
#include <utility>

#include "desk.h"
#include "interface.h"
#include "measure.h"

namespace {

/// What runs in the sessions. A new one does what the file `part` says.
constexpr const char *Play = R"play(exec bash --norc -c '
cd "$LONG" || exit
part=$(cat part)
exec 9<> <(:)
rest() { read -rt "$1" -u 9; }
say() { printf "\033]7501;state=%s:app=claude-code\033\\" "$1"; }
n=0
case $part in
arabic)
    while :; do
        printf "%s المشروع مبني على Qt بلا مشكلة، والملف src/main.rs فيه %s سطرًا من النص العربي مع كلمات English في وسطه.\n" $((++n)) $((n % 997))
        rest 0.05
    done ;;
colour)
    while :; do
        printf -v digits "%0150d" $((++n))
        printf "\033[%dm%s\033[0m \033[1m%s\033[0m \033[48;5;%dm%s\033[0m\n" $((31 + n % 7)) "/usr/share/doc/file-$n.txt" "$digits" $((n % 256)) "تم"
        rest 0.05
    done ;;
full)
    printf "\033[?1049h\033[?25l"
    while :; do
        printf "\033[H\033[?2026h"
        for ((row = 1; row <= 30; ++row)); do
            printf "\033[%d;1H\033[7m %5d \033[0m │ العملية %d │ %6d%% │ /usr/bin/program-%d\033[K" $row $((n * row % 99999)) $row $((n * row % 100)) $row
        done
        printf "\033[?2026l"
        ((++n))
        rest 0.1
    done ;;
claude)
    talk=$HOME/.claude/projects/x/00000000-0000-4000-8000-000000000001.jsonl
    while :; do
        say working
        printf "● أصلحت الملف رقم %d، ونجحت الاختبارات.\n" $((++n))
        rest 4
        say blocked
        rest 2
        say working
        rest 2
        # Two hundred replies are a long conversation already.
        ((n > 200)) || printf "{\"type\":\"user\",\"timestamp\":\"2026-12-20T10:00:00.000Z\",\"cwd\":\"%s\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"سؤال %d\"}]}}\n{\"type\":\"assistant\",\"timestamp\":\"2026-12-20T10:00:00.000Z\",\"cwd\":\"%s\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"جواب **%d** عن `main.rs`\"}]}}\n" "$HOME" $n "$HOME" $n >> "$talk"
        say done
        rest 12
    done ;;
shell)
    PS1="$ " exec bash --norc -i ;;
*)
    stty -icanon -echo min 1
    exec cat ;;
esac
')play";

int entries(const char *folder)
{
    return static_cast<int>(QDir(QString::fromUtf8(folder)).entryList(QDir::AllEntries | QDir::System | QDir::NoDotAndDotDot).size());
}

double median(const std::vector<QJsonObject> &minutes, std::size_t from, std::size_t to, const char *name)
{
    std::vector<double> values;
    for (std::size_t i = from; i < to; ++i)
        values.push_back(minutes[i].value(QLatin1StringView(name)).toDouble());
    return percentile(values, 0.5);
}

/// Why the day was not good, or nothing.
QJsonArray judge(const std::vector<QJsonObject> &minutes)
{
    QJsonArray why;
    const std::size_t count = minutes.size();
    const double early = median(minutes, count / 4, count / 2, "mb");
    const double late = median(minutes, count * 3 / 4, count, "mb");
    if (late > early * 1.10)
        why += QStringLiteral("memory grew from %1 to %2 MB").arg(early, 0, 'f', 1).arg(late, 0, 'f', 1);
    // Here a letter waits for the picture beside it, and the hidden screen shows
    // sixty a second; `figures` measures it on the real one.
    const double before = median(minutes, count / 4, count / 2, "key_95_ms");
    const double after = median(minutes, count * 3 / 4, count, "key_95_ms");
    if (after > before * 1.25 || after > 30)
        why += QStringLiteral("letters went from %1 to %2 ms").arg(before, 0, 'f', 1).arg(after, 0, 'f', 1);
    for (const char *name : {"threads", "files"}) {
        const double first = minutes.front().value(QLatin1StringView(name)).toDouble();
        const double last = minutes.back().value(QLatin1StringView(name)).toDouble();
        if (std::abs(last - first) > 5)
            why += QStringLiteral("%1 went from %2 to %3").arg(QLatin1StringView(name)).arg(first).arg(last);
    }
    for (const QJsonObject &minute : minutes) {
        const QString at = QString::number(minute.value(QStringLiteral("minute")).toInt());
        if (minute.value(QStringLiteral("keys_never_shown")).toInt() > 0)
            why += QStringLiteral("lost letters in minute ") + at;
        if (const QString silent = minute.value(QStringLiteral("silent")).toString(); !silent.isEmpty())
            why += QStringLiteral("nothing new in %1 in minute %2").arg(silent, at);
    }
    return why;
}

} // namespace

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    prepareInterface(app, QLocale::system());
    const int length = app.arguments().value(1).toInt();
    const QString folder = app.arguments().value(2);
    if (length < 4 || folder.isEmpty())
        return 2;
    const Home home(Play);
    qputenv("LONG", home.path("home").toUtf8());
    QDir().mkpath(home.path("home/.claude/projects/x"));
    home.write("home/part", "typing");
    const Desk desk;
    if (!desk.view)
        return 1;
    desk.window->showMaximized();
    Workspace &work = *desk.workspace;
    Stopwatch watch(desk.window);

    std::map<QString, int> sessions;
    std::map<QString, int> screens;
    const auto begin = [&](const QString &part) {
        home.write("home/part", part.toUtf8());
        if (part != QStringLiteral("typing"))
            work.act(Workspace::Act::NewSession);
        live(700);
        const int id = work.focused();
        sessions[part] = id;
        QObject::connect(desk.viewOf(id), &TerminalView::screenTaken, desk.window, [&screens, part] { ++screens[part]; });
    };
    const QStringList parts{QStringLiteral("typing"), QStringLiteral("arabic"), QStringLiteral("colour"),
                            QStringLiteral("full"),   QStringLiteral("claude"), QStringLiteral("shell")};
    for (const QString &part : parts)
        begin(part);
    TerminalView *typing = desk.viewOf(sessions[QStringLiteral("typing")]);
    watch.watch(typing);

    const auto letters = [&](const QString &text) {
        for (const QChar letter : text) {
            desk.press(0, {}, Qt::Key_unknown, letter);
            live(15);
        }
    };
    const auto escape = [&] {
        desk.press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b"));
        live(100);
    };
    QFile out(folder + QStringLiteral("/minutes.jsonl"));
    if (!out.open(QFile::WriteOnly))
        return 1;
    std::vector<QJsonObject> minutes;
#ifdef LONG_TEST_LEAK
    std::vector<QByteArray> leak;
#endif
    QElapsedTimer clock;
    clock.start();
    for (int minute = 1; minute <= length; ++minute) {
        screens.clear();
        // Every session has the stage for a while, beside the one with the typing.
        QStringList silent;
        for (const QString &part : parts) {
            if (part == QStringLiteral("typing"))
                continue;
            work.showAlone(sessions[part]);
            work.show(sessions[part]);
            live(300);
            if (part == QStringLiteral("shell")) {
                letters(QStringLiteral("ls -la /usr/bin | head -60"));
                desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
            }
            live(part == QStringLiteral("claude") ? 6000 : 1500);
            if (screens[part] == 0)
                silent += part;
            work.showBeside(sessions[QStringLiteral("typing")], sessions[part]);
            work.show(sessions[QStringLiteral("typing")]);
            // A line of its own: a blank typed at the very end of one changes nothing.
            desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
            live(200);
            for (int i = 0; i < 12; ++i) {
                const std::size_t before = watch.shown.size();
                const std::size_t frames = watch.frames.size();
                const QString letter = QStringLiteral("سلام hello ").mid(i % 11, 1);
                watch.press(typing, letter);
                if (watch.shown.size() == before || watch.shown.back() > 100)
                    qWarning() << "minute" << minute << "beside" << part << "letter" << i << letter << "after"
                               << (watch.shown.size() == before ? -1 : watch.shown.back()) << "ms, taken"
                               << watch.taken << "frames" << watch.frames.size() - frames << "at" << clock.elapsed()
                               << "ms, shows" << Desk::textOf(typing).trimmed().split(u'\n').last();
                live(15 + i % 7);
            }
        }
        // Every panel, over the made-up Claude.
        work.showAlone(sessions[QStringLiteral("claude")]);
        work.show(sessions[QStringLiteral("claude")]);
        desk.press(25, Both);
        letters(QStringLiteral("سؤال"));
        live(300);
        escape();
        desk.press(33, Both);
        letters(QStringLiteral("ملف"));
        live(200);
        escape();
        desk.press(18, Both);
        letters(QStringLiteral("رسالة رقم %1").arg(minute));
        live(700);
        escape();
        QMetaObject::invokeMethod(desk.item("reading"), "showTalk", 0,
                                  Talk{QStringLiteral("claude"), home.path("home/.claude"),
                                       QStringLiteral("00000000-0000-4000-8000-000000000001"), home.path("home")});
        live(1500);
        QMetaObject::invokeMethod(desk.item("reading"), "close");
        live(100);
        // One session goes and another comes, as over a day.
        work.close(sessions[QStringLiteral("shell")]);
        live(300);
        begin(QStringLiteral("shell"));
#ifdef LONG_TEST_LEAK
        leak.emplace_back(4 << 20, 'x');
#endif
        const qint64 left = 60'000LL * minute - clock.elapsed();
        if (left > 0)
            live(static_cast<int>(left));

        const QJsonObject line{
            {QStringLiteral("minute"), minute},
            {QStringLiteral("mb"), std::round(megabytes() * 10) / 10},
            {QStringLiteral("threads"), entries("/proc/self/task")},
            {QStringLiteral("files"), entries("/proc/self/fd")},
            {QStringLiteral("key_95_ms"), percentile(watch.shown, 0.95)},
            {QStringLiteral("key_worst_ms"), percentile(watch.shown, 1)},
            {QStringLiteral("keys_never_shown"), std::exchange(watch.missed, 0)},
            {QStringLiteral("silent"), silent.join(QStringLiteral(", "))},
        };
        watch.shown.clear();
        watch.frames.clear();
        minutes.push_back(line);
        out.write(QJsonDocument(line).toJson(QJsonDocument::Compact) + '\n');
        out.flush();
    }
    const QJsonArray why = judge(minutes);
    const QJsonObject result{
        {QStringLiteral("ok"), why.isEmpty()},
        {QStringLiteral("minutes"), length},
        {QStringLiteral("why"), why},
        {QStringLiteral("mb_second_quarter"), median(minutes, minutes.size() / 4, minutes.size() / 2, "mb")},
        {QStringLiteral("mb_last_quarter"), median(minutes, minutes.size() * 3 / 4, minutes.size(), "mb")},
    };
    QFile end(folder + QStringLiteral("/result.json"));
    if (!end.open(QFile::WriteOnly))
        return 1;
    end.write(QJsonDocument(result).toJson());
    work.quit();
    return why.isEmpty() ? 0 : 1;
}
