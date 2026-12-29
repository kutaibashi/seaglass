// Measures the real window: how long a letter takes to be on a finished frame,
// and the longest pause between frames while a program floods one terminal and
// somebody types in another. Prints one line of JSON.
//
// Run it on the real screen: figures <file with much text> [folder...]
//
//   folder  one like ~/.claude, whose conversations are learned meanwhile

#include <QGuiApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QQmlApplicationEngine>
#include <QTemporaryDir>

#include <cstdio>
#include <utility>

#include "desk.h"
#include "measure.h"

int main(int argc, char *argv[])
{
    // Never the person's own projects and sessions.
    const QTemporaryDir own;
    // Its shells must not read somebody's conversations either.
    qputenv("HOME", own.path().toUtf8());
    qputenv("XDG_DATA_HOME", own.filePath(QStringLiteral("data")).toUtf8());
    qputenv("XDG_CONFIG_HOME", own.filePath(QStringLiteral("config")).toUtf8());
    QGuiApplication app(argc, argv);
    QDir::setCurrent(QDir::homePath());
    const QString flood = app.arguments().value(1);
    // Only what was said, and only to read it.
    for (const QString &account : app.arguments().mid(2)) {
        const QString folder = own.filePath(QStringLiteral(".") + QDir(account).dirName().remove(u'.'));
        QDir().mkpath(folder);
        QFile::link(account + QStringLiteral("/projects"), folder + QStringLiteral("/projects"));
    }
    const Desk desk;
    if (!desk.view)
        return 1;
    QQuickWindow *window = desk.window;
    TerminalView *view = desk.view;
    live(700);

    Stopwatch watch(window);
    watch.watch(view);
    const QString letters = QStringLiteral("سلام hello ");
    for (int i = 0; i < 200; ++i) {
        watch.press(view, letters.mid(i % letters.size(), 1));
        live(15 + i % 7);
    }
    const std::vector<double> typing = std::exchange(watch.shown, {});

    // The flood in one session, typing in the one beside it.
    Workspace &workspace = *desk.workspace;
    workspace.act(Workspace::Act::Split);
    live(1000);
    TerminalView *second = desk.viewOf(workspace.focused());
    if (!second || second == view || workspace.shown().size() != 2)
        return 1;
    type(second, QStringLiteral("exec cat"));
    pressKey(second, 28, Qt::Key_Return, Qt::NoModifier, QStringLiteral("\r"));
    watch.watch(second);
    live(200);
    const QTemporaryDir folder;
    const QString over = folder.filePath(QStringLiteral("over"));
    const QString end = folder.filePath(QStringLiteral("end"));
    // Ctrl+U clears the letters typed before.
    pressKey(view, 22, Qt::Key_U, Qt::ControlModifier, QStringLiteral("\x15"));
    // The first time tells how long it takes. Nine more make hundreds of letters
    // beside it, because among forty a single slow one decides.
    type(view, QStringLiteral("cat '%1' && touch '%2' && for i in 1 2 3 4 5 6 7 8 9; do cat '%1'; done; touch '%3'").arg(flood, over, end));
    pressKey(view, 28, Qt::Key_Return, Qt::NoModifier, QStringLiteral("\r"));
    const qint64 begin = watch.now();
    double through = -1;
    while (!QFile::exists(end) && watch.now() - begin < 60'000'000'000) {
        watch.press(second, QStringLiteral("م"));
        if (through < 0 && QFile::exists(over))
            through = static_cast<double>(watch.now() - begin) / 1e6;
    }
    const std::vector<double> besides = std::exchange(watch.shown, {});
    std::vector<double> gaps;
    for (std::size_t i = 1; i < watch.frames.size(); ++i) {
        if (watch.frames[i - 1] >= begin)
            gaps.push_back(static_cast<double>(watch.frames[i] - watch.frames[i - 1]) / 1e6);
    }

    // Six sessions, one of them with all its output behind it.
    while (workspace.panes()->rowCount() < 6) {
        workspace.act(Workspace::Act::NewSession);
        live(300);
    }
    live(1000);
    const double memory = megabytes();

    QQmlEngine engine;
    QQmlComponent component(&engine);
    component.setData("import Seaglass\nTerminalView { width: 400; height: 300; program: [\"/bin/cat\"] }", QUrl());
    // Opening and closing many sessions must leave nothing behind.
    const int before = processes();
    for (int i = 0; i < 200; ++i) {
        const std::unique_ptr<QObject> object(component.create());
        qobject_cast<QQuickItem *>(object.get())->setParentItem(window->contentItem());
        QCoreApplication::processEvents();
    }
    live(500);

    const QJsonObject result{
        {QStringLiteral("keys"), static_cast<int>(typing.size())},
        {QStringLiteral("keys_never_shown"), watch.missed},
        {QStringLiteral("key_median_ms"), percentile(typing, 0.5)},
        {QStringLiteral("key_95_ms"), percentile(typing, 0.95)},
        {QStringLiteral("key_worst_ms"), percentile(typing, 1)},
        {QStringLiteral("flood_ms"), through},
        {QStringLiteral("flood_frames"), static_cast<int>(gaps.size())},
        {QStringLiteral("flood_longest_gap_ms"), percentile(gaps, 1)},
        {QStringLiteral("flood_keys_besides"), static_cast<int>(besides.size())},
        {QStringLiteral("flood_keys_besides_95_ms"), percentile(besides, 0.95)},
        {QStringLiteral("six_sessions_mb"), memory},
        {QStringLiteral("programs_left_behind"), processes() - before},
    };
    std::printf("%s\n", QJsonDocument(result).toJson(QJsonDocument::Compact).constData());
    return 0;
}
