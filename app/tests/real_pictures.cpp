// The real Claude Code with a picture, for looking at. Run by hand on a hidden
// screen. It sends one short question to the cheapest model and approves nothing.
//
//   tools/hidden-screen.sh -s 75 -p "FOLDER OUT" -x build/app/real_pictures PICTURE.png
//
//   FOLDER  one that Claude Code trusts already
//   OUT     a folder for the pictures of each step

#include <QClipboard>
#include <QDir>
#include <QGuiApplication>
#include <QPainter>
#include <QTemporaryDir>

#include <cstdio>

#include "desk.h"
#include "interface.h"

namespace {

void compose(const Desk &desk, const QString &text)
{
    for (const QChar letter : text)
        desk.press(0, {}, Qt::Key_unknown, letter);
}

void enter(const Desk &desk) { desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r")); }

/// The cell in which a text begins, the lowest there is.
QPoint cellOf(const TerminalView *view, const QString &text)
{
    QPoint found(-1, -1);
    for (int row = 0; const RowLayout *line = view->rowAt(row); ++row) {
        if (const qsizetype at = line->shownOrder().indexOf(text); at >= 0)
            found = {static_cast<int>(at), row};
    }
    return found;
}

void wheel(const Desk &desk, const TerminalView *view, int turned)
{
    const QPointF at = view->mapToScene({view->width() / 2, view->height() / 3});
    QWheelEvent event(at, desk.window->mapToGlobal(at), {}, {0, turned}, Qt::NoButton, {}, Qt::NoScrollPhase, false);
    QCoreApplication::sendEvent(desk.window, &event);
}

} // namespace

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    const QString folder = app.arguments().value(1);
    const QDir out(app.arguments().value(2));
    if (!QDir(folder).exists() || !out.exists())
        return 2;
    // As in real_claude.cpp: only the window sees made-up folders.
    const QTemporaryDir own;
    const QString shell = own.filePath(QStringLiteral("bash"));
    QFile script(shell);
    if (!script.open(QFile::WriteOnly)
        || script.write("#!/bin/sh\nunset XDG_DATA_HOME XDG_CONFIG_HOME\nHOME=$(getent passwd \"$(id -u)\" | cut -d: -f6)\nexport HOME DISABLE_AUTOUPDATER=1\n"
                        "exec /bin/bash \"$@\"\n") < 0)
        return 2;
    script.close();
    script.setPermissions(QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
    qputenv("SHELL", shell.toUtf8());
    prepareInterface(app, QLocale::system());

    Desk desk;
    desk.window->resize(1100, 760);
    desk.workspace->addProject(QUrl::fromLocalFile(folder));
    TerminalView *view = desk.viewOf(desk.workspace->focused());
    const auto keep = [&](const char *name) {
        QTest::qWait(700);
        desk.window->grabWindow().save(out.filePath(QString::fromLatin1(name) + QStringLiteral(".png")));
        std::printf("%s: %lld pictures\n", name, static_cast<long long>(view->pictures().size()));
        std::fflush(stdout);
    };
    const auto shows = [&](const QString &text, int seconds) {
        return QTest::qWaitFor([&] { return Desk::textOf(view).contains(text); }, seconds * 1000);
    };
    QTest::qWait(1500);
    compose(desk, QStringLiteral("CLAUDE_CODE_NO_FLICKER=1 claude --model haiku --strict-mcp-config --permission-mode default"
                                 " --settings '{\"disableAllHooks\":true}'"));
    enter(desk);
    if (!shows(QStringLiteral("❯"), 20))
        return 1;
    QTest::qWait(3000);
    // A picture whose sides can be told apart.
    QImage picture(480, 300, QImage::Format_RGB32);
    picture.fill(QColor(0x1f, 0x6f, 0xb5));
    QPainter painter(&picture);
    painter.fillRect(0, 0, 480, 60, QColor(0xe8, 0xa3, 0x3d));
    painter.setBrush(Qt::white);
    painter.drawEllipse(300, 120, 120, 120);
    painter.end();
    QGuiApplication::clipboard()->setImage(picture);
    desk.press(47, Both);
    keep(shows(QStringLiteral("[Image #1]"), 6) ? "1-put-in" : "1-FAILED");
    desk.press(105, {}, Qt::Key_Left);
    keep("2-cursor-on-it");
    desk.press(106, {}, Qt::Key_Right);
    compose(desk, QStringLiteral(" ما الشكل الأبيض في هذه الصورة؟ أجب بكلمتين فقط."));
    keep("3-arabic-beside-it");
    enter(desk);
    keep(QTest::qWaitFor([&] { return view->pictures().size() > 0; }, 15000) ? "4-sent" : "4-FAILED");
    QTest::qWait(9000);
    keep("5-answered");
    if (view->pictures().size() > 0) {
        const QPoint cell = cellOf(view, QStringLiteral("[Image #1]"));
        const QSizeF size = view->cellSize();
        const auto click = [&](QPointF at) { QTest::mouseClick(desk.window, Qt::LeftButton, {}, view->mapToScene(at).toPoint()); };
        click({(cell.x() + 3) * size.width() + 12, (cell.y() + 3.5) * size.height() + 12});
        QTest::qWait(1200);
        keep("6-clicked");
        desk.press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b"));
        QTest::qWait(500);
        keep("7-escape");
        click({(cell.x() + 3) * size.width() + 12, (cell.y() + 3.5) * size.height() + 12});
        QTest::qWait(1200);
        keep("7-clicked-again");
    }
    desk.window->resize(760, 420);
    QTest::qWait(1500);
    keep("8-smaller");
    for (int step = 0; step < 4; ++step) {
        wheel(desk, view, 120);
        QTest::qWait(300);
        keep(qPrintable(QStringLiteral("9-scrolled-%1").arg(step)));
    }
    desk.window->resize(1300, 800);
    QTest::qWait(1500);
    keep("10-larger");
    std::printf("done\n");
    std::fflush(stdout);
    QTest::qWait(500);
    desk.press(46, Qt::ControlModifier, Qt::Key_C, QStringLiteral("\x03"));
    QTest::qWait(300);
    desk.press(46, Qt::ControlModifier, Qt::Key_C, QStringLiteral("\x03"));
    QTest::qWait(1500);
    desk.window->close();
    return 0;
}
