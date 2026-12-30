// The first hours of somebody who has never used a terminal, for pictures. Run
// by tools/hidden-screen.sh with -p WISH -x build/app/beginner.
//
//   beginner question|typing|done|failed|leave|password|more|stop [narrow]

#include <QGuiApplication>
#include <QTimer>

#include "bash.h"
#include "interface.h"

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
    if (wants("question"))
        QFile::remove(home.path("config/seaglass/settings.toml"));
    else
        home.write("config/seaglass/settings.toml", settings + "\nbeginning = \"learn\"\nguide = true\ncareful = true\neasy_copy = true\ntasks = true\n");
    const Desk desk;
    if (wants("narrow"))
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
        run(QStringLiteral("ls"));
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
    }
    return QGuiApplication::exec();
}
