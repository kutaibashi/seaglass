#include <QDir>
#include <QFileInfo>
#include <QGuiApplication>
#include <QLocale>
#include <QQmlApplicationEngine>
#include <QQuickWindow>

#include <algorithm>
#include <cstdio>

#include "arguments.h"
#include "inside.h"
#include "interface.h"
#include "one_window.h"
#include "workspace.h"

namespace {

/// Says something in the language of the system. This needs no screen.
int tell(int &argc, char *argv[], const QStringList &arguments, Start::What what)
{
    QCoreApplication app(argc, argv);
    prepareWords(app, QLocale::system());
    // Again, now that the words are there.
    const QByteArray words = readArguments(arguments, QDir::currentPath()).words.toLocal8Bit() + '\n';
    std::fputs(words.constData(), what == Start::Tell ? stdout : stderr);
    return what == Start::Tell ? 0 : 2;
}

struct Main
{
    Q_DECLARE_TR_FUNCTIONS(Main)
};

/// Asks the window for something, for a program in one of its sessions.
int askInside(int &argc, char *argv[], const Start &start)
{
    QCoreApplication app(argc, argv);
    prepareWords(app, QLocale::system());
    const bool says = start.what == Start::Say;
    const Inside::Wish wish = says ? Inside::Wish::Say : start.what == Start::Show ? Inside::Wish::Show : Inside::Wish::Open;
    QString why;
    switch (Inside::ask(QDBusConnection::sessionBus(), wish, says ? start.words : start.folder, start.line)) {
    case Inside::Answer::Done:
        return 0;
    case Inside::Answer::Off:
        why = Main::tr("Programs in a session may not do this. The person can allow it in the settings, under Advanced.");
        break;
    case Inside::Answer::Outside:
        why = Main::tr("Only programs in a session of Seaglass can do this.");
        break;
    case Inside::Answer::Many:
        why = Main::tr("This was asked for too often. Try again in a while.");
        break;
    case Inside::Answer::Wrong:
        why = Main::tr("This can't be shown. Only Markdown files can.");
        break;
    case Inside::Answer::Nobody:
        why = Main::tr("Seaglass has no window that answers.");
        break;
    }
    std::fputs((why.toLocal8Bit() + '\n').constData(), stderr);
    return 1;
}

/// The program that keeps sessions, beside this one or where it is installed.
QString keeper()
{
    const QDir here(QCoreApplication::applicationDirPath());
    // The last is where Arch has such programs.
    for (const char *place : {"seaglass-keeper", "../libexec/seaglass-keeper", "../lib/seaglass/seaglass-keeper"}) {
        const QFileInfo program(here.filePath(QLatin1StringView(place)));
        if (program.isExecutable())
            return program.canonicalFilePath();
    }
    return {};
}

} // namespace

int main(int argc, char *argv[])
{
    // Qt takes the token out of the surroundings while it starts.
    const QString token = qEnvironmentVariable("XDG_ACTIVATION_TOKEN");
    QStringList arguments;
    for (int i = 1; i < argc; ++i)
        arguments += QString::fromLocal8Bit(argv[i]);
    // All of them are ours. What Qt would take can be set in the surroundings.
    argc = std::min(argc, 1);
    const Start start = readArguments(arguments, QDir::currentPath());
    if (start.what == Start::Open || start.what == Start::Show || start.what == Start::Say)
        return askInside(argc, argv, start);
    if (start.what != Start::Window)
        return tell(argc, argv, arguments, start.what);
    QGuiApplication app(argc, argv);
    QGuiApplication::setApplicationName(QStringLiteral("seaglass"));
    QGuiApplication::setDesktopFileName(QStringLiteral("seaglass"));

    // A project may be in a folder that is only reached through a link.
    if (!start.folder.isEmpty())
        QDir::setCurrent(start.folder);
    const QString here = QDir::currentPath();
    OneWindow one(QDBusConnection::sessionBus());
    const auto handOver = [&] {
        if (!start.command.isEmpty())
            return one.handOver(here, start.command, start.title, token);
        return one.handOver(start.folder.isEmpty() && here == QDir::homePath() ? QString() : here, token);
    };
    if (!one.claim() && handOver())
        return 0;

    Inside inside(QDBusConnection::sessionBus());
    prepareInterface(app, QLocale::system());
    Workspace::folderNamed = !start.folder.isEmpty();
    Workspace::firstCommand = start.command;
    Workspace::firstTitle = start.title;
    Workspace::keeper = keeper();

    QQmlApplicationEngine engine;
    QObject::connect(&engine, &QQmlApplicationEngine::objectCreationFailed, &app,
                     [] { QCoreApplication::exit(1); }, Qt::QueuedConnection);
    engine.loadFromModule("Seaglass", "Main");
    if (!engine.rootObjects().isEmpty())
        inside.setWorkspace(engine.rootObjects().constFirst()->findChild<Workspace *>());
    const auto comeForward = [&engine](const QString &wish, const auto &open) {
        if (engine.rootObjects().isEmpty())
            return;
        auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().constFirst());
        if (auto *workspace = window->findChild<Workspace *>())
            open(workspace);
        QMetaObject::invokeMethod(window, "uncover");
        OneWindow::raise(window, wish);
    };
    QObject::connect(&one, &OneWindow::wanted, &engine, [&comeForward](const QString &folder, const QString &wish) {
        comeForward(wish, [&](Workspace *workspace) {
            if (!folder.isEmpty())
                workspace->openAt(folder);
        });
    });
    QObject::connect(&one, &OneWindow::commandWanted, &engine,
                     [&comeForward](const QString &folder, const QStringList &command, const QString &title, const QString &wish) {
                         comeForward(wish, [&](Workspace *workspace) { workspace->runAt(folder, command, title); });
                     });
    return QGuiApplication::exec();
}
