// The first hours of somebody who has never used a terminal, for pictures. Run
// by tools/hidden-screen.sh with -p WISH -x build/app/beginner.
//
//   beginner question|typing|done|failed|leave|password|more|stop|several|asks|grave|way|install|tasks|found|lesson [narrow|narrowest]

#include <QGuiApplication>
#include <QTimer>

#include "bash.h"
#include "interface.h"

/// Asks as Claude Code does, for the command in ~/.wish.
constexpr const char *Asks = R"sh(#!/bin/bash
[ "$1" = -p ] && exit
account=${CLAUDE_CONFIG_DIR:-$HOME/.claude}; mkdir -p "$account/sessions"
read -r stat < /proc/$$/stat; set -- $stat
printf '{"sessionId":"3f2b8c1e-0000-4000-8000-123456789abc","cwd":"%s","procStart":"%s","status":"waiting"}' "$PWD" "${22}" > "$account/sessions/$$.json"
wide=$(tput cols)
rule() { printf '\033[2m'; printf "$1%.0s" $(seq $wide); printf '\033[m\n'; }
printf '\033[48;2;50;50;50m❯ %s\033[K\033[m\n\n' "$(cat ~/.said)"
rule ─; printf ' \033[1mBash command\033[m\n'; rule ╌; fold -s -w $((wide - 6)) ~/.wish | sed '1s/^/ │ /; 2,$s/^/ │  /'; rule ╌
printf ' Do you want to proceed?\n \033[36m❯ 1. Yes\033[m\n   2. Yes, and switch to auto mode\n   3. No\n\n \033[2mesc to cancel\033[m\n'
sleep 600
)sh";

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    prepareInterface(app, QLocale::system());
    QFile chosen(qEnvironmentVariable("XDG_CONFIG_HOME") + QStringLiteral("/seaglass/settings.toml"));
    const QByteArray settings = chosen.open(QFile::ReadOnly) ? chosen.readAll() : QByteArray();
    const QStringList wishes = QGuiApplication::arguments();
    const auto wants = [&](const char *wish) { return wishes.contains(QLatin1StringView(wish)); };
    const bool arabic = QGuiApplication::layoutDirection() == Qt::RightToLeft;
    const Home home;
    prepare(home);
    home.write("home/.bashrc", "PS1='\\[\\e[36m\\]\\W\\[\\e[m\\] $ '\nPATH=~/bin:$PATH\nunset CLAUDE_CONFIG_DIR\n");
    const QByteArray pictures = arabic ? "صور قديمة" : "old photos";
    for (int number = 1; number <= 213; ++number)
        home.write("home/" + pictures + "/" + QByteArray::number(number) + ".jpg", "x");
    home.write(arabic ? "home/رسالة.txt" : "home/letter.txt", "x\n");
    home.write(arabic ? "home/وصفات.txt" : "home/recipes.txt", "x\n");
    home.write("home/bin/claude", Asks);
    QFile::setPermissions(home.path("home/bin/claude"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
    home.write("home/.said", arabic ? "رتّب الصور في مجلد جديد من فضلك" : "Please sort the photos into a new folder");
    home.write("home/.wish", wants("grave") ? "rm -rf '" + pictures + "'\n" : "mkdir -p 2026 && cp '" + pictures + "'/*.jpg 2026 && ls 2026 | wc -l\n");
    if (wants("question"))
        QFile::remove(home.path("config/seaglass/settings.toml"));
    else
        home.write("config/seaglass/settings.toml", settings + "\nbeginning = \"learn\"\nguide = true\ncareful = true\neasy_copy = true\ntasks = true\n");
    if (wants("way") || wants("install"))
        home.write("config/seaglass/settings.toml", settings + "\nbeginning = \"claude\"\nguide = true\ncareful = true\neasy_copy = true\n");
    if (wants("install")) {
        QFile::remove(home.path("home/bin/claude"));
        qputenv("PATH", "/usr/bin:/bin");
    }
    Desk desk;
    if (wants("narrowest"))
        desk.window->resize(440, 700);
    else if (wants("narrow"))
        desk.window->resize(640, 700);
    else
        desk.window->resize(1100, 640);
    if (!wants("question")) {
        const auto waits = [&] { return desk.view && desk.view->prompt() >= 0; };
        const auto run = [&](const QString &line) {
            type(desk, line);
            QTest::qWait(700);
        };
        const QString folder = QStringLiteral("'") + QString::fromUtf8(pictures) + QStringLiteral("'");
        if (!QTest::qWaitFor(waits, 5000))
            return 1;
        desk.view->forceActiveFocus();
        if (wants("way") || wants("install") || wants("lesson")) {
            QTest::qWaitFor([&] { return desk.item("guideWay")->isVisible(); }, 5000);
            desk.click(desk.item("guideWay"));
            QTest::qWait(500);
            if (wants("lesson")) {
                desk.view = desk.viewOf(desk.workspace->focused());
                QTest::qWaitFor(waits, 5000);
                for (const char *line : {"ls", "cat story.txt"})
                    run(QString::fromLatin1(line));
                write(desk, QStringLiteral("cd letters"));
            }
            return QGuiApplication::exec();
        }
        run(QStringLiteral("ls"));
        if (wants("tasks") || wants("found")) {
            desk.press(25, Both);
            if (wants("found"))
                write(desk, arabic ? QStringLiteral("كيف أحذف ملف") : QStringLiteral("how do I delete a file"));
        }
        if (wants("typing"))
            write(desk, QStringLiteral("cp -r ") + folder + (arabic ? QStringLiteral(" نسخة && ls -lh") : QStringLiteral(" copy && ls -lh")));
        if (wants("done"))
            run(arabic ? QStringLiteral("mkdir رحلة") : QStringLiteral("mkdir trip"));
        if (wants("failed"))
            run(arabic ? QStringLiteral("cat رساله.txt") : QStringLiteral("cat Letter.txt"));
        if (wants("leave"))
            run(QStringLiteral("man ls"));
        if (wants("password"))
            run(QStringLiteral("read -s -p '[sudo] password: ' x"));
        if (wants("more"))
            run(arabic ? QStringLiteral("echo 'مرحبا") : QStringLiteral("echo 'hello"));
        if (wants("stop"))
            run(QStringLiteral("rm -r ") + folder);
        if (wants("several"))
            run((arabic ? QStringLiteral("rm رسالة.txt") : QStringLiteral("rm letter.txt")) + QStringLiteral("; rm -rf ~"));
        if (wants("asks") || wants("grave"))
            run(QStringLiteral("clear; claude"));
    }
    return QGuiApplication::exec();
}
