// A trial of Seaglass on Windows: one plain window with one session.
//
//   seaglass-trial                    PowerShell, or Bash on Linux
//   seaglass-trial --check FOLDER [SHELL]
//                                     drives itself, keeps pictures in FOLDER and
//                                     says what works
//
// The letters come from the folder `fonts` beside the program.

#include <QClipboard>
#include <QCoreApplication>
#include <QDir>
#include <QElapsedTimer>
#include <QEventLoop>
#include <QFontDatabase>
#include <QFontInfo>
#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickWindow>
#include <QStandardPaths>
#include <QTimer>

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <functional>
#include <memory>
#include <optional>
#include <unordered_map>
#include <vector>

#include "bridge/src/lib.rs.h"
#include "interface.h"
#include "row_layout.h"
#include "row_painter.h"

namespace {

/// The place of a key as Linux numbers it, which is what the core knows.
quint32 placeOf(const QKeyEvent &event)
{
    const quint32 code = event.nativeScanCode();
#ifdef Q_OS_WIN
    // The keys of the first keyboards have the same numbers. The others came later.
    if (code > 0 && code < 0x59)
        return code;
    constexpr std::pair<quint32, quint32> Later[] = {
        {0x11C, 96},  {0x11D, 97},  {0x135, 98},  {0x138, 100}, {0x147, 102}, {0x148, 103},
        {0x149, 104}, {0x14B, 105}, {0x14D, 106}, {0x14F, 107}, {0x150, 108}, {0x151, 109},
        {0x152, 110}, {0x153, 111}, {0x15B, 125}, {0x15C, 126}};
    for (const auto &[theirs, ours] : Later) {
        if (code == theirs)
            return ours;
    }
#else
    if (code > 8)
        return code - 8;
#endif
    switch (event.key()) {
    case Qt::Key_Escape:
        return 1;
    case Qt::Key_Backspace:
        return 14;
    case Qt::Key_Tab:
        return 15;
    case Qt::Key_Return:
    case Qt::Key_Enter:
        return 28;
    default:
        return 0;
    }
}

core::KeyPress keyPress(const QKeyEvent &event)
{
    core::KeyPress press{};
    press.position = placeOf(event);
    const Qt::KeyboardModifiers held = event.modifiers();
    press.shift = held.testFlag(Qt::ShiftModifier);
    press.ctrl = held.testFlag(Qt::ControlModifier);
    press.alt = held.testFlag(Qt::AltModifier);
    press.meta = held.testFlag(Qt::MetaModifier);
    press.repeat = event.isAutoRepeat();
    press.release = event.type() == QEvent::KeyRelease;
    const QString text = event.text();
    // Windows says Ctrl and Alt for AltGr, which writes signs such as @.
    if (press.ctrl && press.alt && !text.isEmpty() && text[0].isPrint())
        press.ctrl = press.alt = false;
    const QByteArray bytes = text.toUtf8();
    press.text = rust::String(bytes.constData(), static_cast<std::size_t>(bytes.size()));
    return press;
}

class View : public QQuickItem
{
public:
    explicit View(QQuickItem *parent)
        : QQuickItem(parent)
        , m_style(Style::make(13))
    {
        setFlag(ItemHasContents);
        setFlag(ItemAcceptsInputMethod);
        setFocus(true);
        connect(&m_listening, &QTimer::timeout, this, [this] { listen(); });
    }

    void start(const QStringList &program)
    {
        rust::Vec<rust::String> words;
        for (const QString &word : program)
            words.push_back(rust::String(word.toStdString()));
        const auto [cols, rows] = cells();
        m_session.emplace(core::start(words, cols, rows));
        (*m_session)->resize(cols, rows, pixels(m_style.cell), pixels(m_style.line));
        m_listening.start(8);
    }

    void type(const QString &text) { (*m_session)->send(rust::String(text.toStdString())); }
    QString letters() const
    {
        const rust::String letters = (*m_session)->letters();
        return QString::fromUtf8(letters.data(), static_cast<qsizetype>(letters.size()));
    }
    std::pair<quint16, quint16> cells() const
    {
        const auto fit = [](double room, double one) { return static_cast<quint16>(std::clamp(std::floor(room / one), 2.0, 1000.0)); };
        return {fit(width(), m_style.cell), fit(height(), m_style.line)};
    }
    /// The letters of the row that is exactly this text, from left to right.
    QString shown(const QString &text) const
    {
        for (const std::uint64_t row : m_rows) {
            const auto layout = m_layouts.find(row);
            if (layout != m_layouts.end() && layout->second->reading().text.trimmed() == text)
                return layout->second->shownOrder();
        }
        return {};
    }
    /// Where the text of the row begins that is exactly this.
    bool startsRight(const QString &text) const
    {
        for (const std::uint64_t row : m_rows) {
            const auto layout = m_layouts.find(row);
            if (layout != m_layouts.end() && layout->second->reading().text.trimmed() == text)
                return layout->second->startsRight();
        }
        return false;
    }
    const Style &style() const { return m_style; }

protected:
    void keyPressEvent(QKeyEvent *event) override
    {
        const core::KeyPress press = keyPress(*event);
        constexpr quint32 PlaceOfV = 47;
        if (press.ctrl && press.shift && press.position == PlaceOfV) {
            type(QGuiApplication::clipboard()->text());
            return;
        }
        (*m_session)->press(press);
    }
    void keyReleaseEvent(QKeyEvent *event) override { (*m_session)->press(keyPress(*event)); }
    void inputMethodEvent(QInputMethodEvent *event) override
    {
        if (!event->commitString().isEmpty())
            type(event->commitString());
        event->accept();
    }
    QVariant inputMethodQuery(Qt::InputMethodQuery query) const override
    {
        return query == Qt::ImEnabled ? QVariant(true) : QQuickItem::inputMethodQuery(query);
    }
    void wheelEvent(QWheelEvent *event) override
    {
        (*m_session)->scroll(event->angleDelta().y() > 0 ? -3 : 3);
        draw();
    }
    void geometryChange(const QRectF &now, const QRectF &before) override
    {
        QQuickItem::geometryChange(now, before);
        if (!m_session)
            return;
        const auto [cols, rows] = cells();
        (*m_session)->resize(cols, rows, pixels(m_style.cell), pixels(m_style.line));
        draw();
    }
    QSGNode *updatePaintNode(QSGNode *old, UpdatePaintNodeData *) override
    {
        auto *screen = static_cast<ScreenNode *>(old);
        if (!screen)
            screen = new ScreenNode;
        const RowPainter painter(*window(), m_style);
        screen->begin();
        for (std::size_t row = 0; row < m_rows.size(); ++row) {
            if (const auto layout = m_layouts.find(m_rows[row]); layout != m_layouts.end())
                screen->place(m_rows[row], *layout->second, painter, static_cast<double>(row) * m_style.line);
        }
        screen->end();
        screen->setCursor(cursorArea(), m_style.colours.cursor);
        return screen;
    }

private:
    static quint32 pixels(double size) { return static_cast<quint32>(std::lround(size)); }

    void listen()
    {
        if ((*m_session)->listen())
            draw();
        if ((*m_session)->ended())
            QCoreApplication::quit();
    }

    void draw()
    {
        m_frame = (*m_session)->frame();
        std::unordered_map<std::uint64_t, std::unique_ptr<RowLayout>> layouts;
        m_rows.clear();
        for (const core::RowData &row : m_frame.rows) {
            m_rows.push_back(row.serial);
            if (row.fresh)
                layouts[row.serial] = std::make_unique<RowLayout>(row, m_style);
            else if (const auto known = m_layouts.find(row.serial); known != m_layouts.end())
                layouts[row.serial] = std::move(known->second);
        }
        m_layouts = std::move(layouts);
        update();
    }

    QRectF cursorArea() const
    {
        if (!m_frame.cursor_visible || m_frame.cursor_row >= m_rows.size())
            return {};
        const auto layout = m_layouts.find(m_rows[m_frame.cursor_row]);
        if (layout == m_layouts.end())
            return {};
        return {layout->second->cursorX(m_frame.cursor_cell) - 1, m_frame.cursor_row * m_style.line, 2, m_style.line};
    }

    Style m_style;
    std::optional<rust::Box<core::Session>> m_session;
    core::Frame m_frame;
    std::vector<std::uint64_t> m_rows;
    std::unordered_map<std::uint64_t, std::unique_ptr<RowLayout>> m_layouts;
    QTimer m_listening;
};

QStringList usualShell()
{
#ifdef Q_OS_WIN
    const QString newer = QStandardPaths::findExecutable(QStringLiteral("pwsh.exe"));
    return {newer.isEmpty() ? QStringLiteral("powershell.exe") : newer, QStringLiteral("-NoLogo")};
#else
    return {QStringLiteral("/bin/bash"), QStringLiteral("--norc")};
#endif
}

/// Goes through what the trial is for.
int check(QQuickWindow &window, View &view, const QDir &out)
{
    bool failed = false;
    const auto say = [&](bool good, const char *what) {
        std::printf("%s %s\n", good ? "ok    " : "FAILED", what);
        if (!good)
            std::printf("%s\n", qPrintable(view.letters()));
        std::fflush(stdout);
        failed |= !good;
    };
    const auto rest = [](int time) {
        QEventLoop loop;
        QTimer::singleShot(time, &loop, &QEventLoop::quit);
        loop.exec();
    };
    const auto until = [&](const std::function<bool()> &done) {
        QElapsedTimer clock;
        clock.start();
        while (!done() && clock.elapsed() < 20'000)
            rest(30);
        return done();
    };
    const auto keep = [&](const char *name) {
        rest(400);
        window.grabWindow().save(out.filePath(QString::fromLatin1(name)));
    };
    const auto has = [&](const QString &text) { return until([&] { return view.letters().contains(text); }); };
    const auto line = [&](const QString &text) {
        return until([&] { return view.letters().split(u'\n').contains(text); });
    };
    /// As the keyboard of this system says it.
    const auto key = [&](int key, quint32 theirs, quint32 linux, const QString &text = {}, Qt::KeyboardModifiers held = {}) {
#ifdef Q_OS_WIN
        const quint32 code = theirs;
        Q_UNUSED(linux)
#else
        const quint32 code = linux + 8;
        Q_UNUSED(theirs)
#endif
        for (const QEvent::Type type : {QEvent::KeyPress, QEvent::KeyRelease}) {
            QKeyEvent event(type, key, held, code, 0, 0, text);
            QCoreApplication::sendEvent(&view, &event);
        }
    };
    const auto enter = [&] { key(Qt::Key_Return, 0x1C, 28, QStringLiteral("\r")); };
#ifdef Q_OS_WIN
    const QString prompt = QStringLiteral("PS ");
    const QString say_ = QStringLiteral("Write-Output ");
#else
    const QString prompt = QStringLiteral("bash");
    const QString say_ = QStringLiteral("echo ");
#endif
    say(QFontInfo(view.style().arabic).family() == QStringLiteral("IBM Plex Sans Arabic")
            && QFontInfo(view.style().latin).family() == QStringLiteral("IBM Plex Mono"),
        "both fonts are there");
    say(has(prompt), "the shell starts and shows its prompt");

    const QString sentence = QStringLiteral("السلام عليكم، هذه Seaglass على Windows 11.");
    view.type(say_ + u'\'' + sentence + u'\'');
    say(has(sentence), "an Arabic sentence arrives at the prompt");
    keep("1-typed.png");
    enter();
    say(line(sentence), "the shell prints it, letter for letter");
    say(until([&] { return view.startsRight(sentence); }), "it begins on the right");
    // From the left: the full stop, the number and the English in their own order.
    const QString shown = view.shown(sentence);
    say(shown.trimmed().startsWith(QStringLiteral(".Windows 11")), "the full stop stands at its left end");
    keep("2-printed.png");

    // Keys as a person presses them: a wrong letter, Backspace, Left, and Home.
    for (const char letter : QByteArray("abx"))
        key(0, 0, 0, QString(QLatin1Char(letter)));
    key(Qt::Key_Backspace, 0x0E, 14, QStringLiteral("\b"));
    key(Qt::Key_Left, 0x14B, 105);
    key(0, 0, 0, QStringLiteral("1"));
    key(Qt::Key_Home, 0x147, 102);
    view.type(say_);
    enter();
    say(line(QStringLiteral("a1b")), "Backspace, the arrows and Home work");
    key(Qt::Key_Up, 0x148, 103);
    say(until([&] { return view.letters().trimmed().endsWith(say_ + QStringLiteral("a1b")); }), "the arrow up brings the last command back");
    // Ctrl+C in an Arabic layout, where that place writes a letter of its own.
    key(Qt::Key_C, 0x2E, 46, QStringLiteral("ؤ"), Qt::ControlModifier);
    // What is typed before the shell is ready again would be lost.
    say(until([&] {
            const QString last = view.letters().trimmed().section(u'\n', -1);
            return last.startsWith(prompt) && !last.contains(QStringLiteral("a1b"));
        }), "Ctrl+C gives a new prompt");
    view.type(say_ + QStringLiteral("free") + QStringLiteral("dom"));
    enter();
    say(line(QStringLiteral("freedom")), "Ctrl+C takes the line away, also in the Arabic layout");

    const QString sample = QCoreApplication::applicationDirPath() + QStringLiteral("/arabic-sample.txt");
#ifdef Q_OS_WIN
    view.type(QStringLiteral("Clear-Host; Get-Content -Encoding utf8 '%1'").arg(QDir::toNativeSeparators(sample)));
#else
    view.type(QStringLiteral("clear; cat '%1'").arg(sample));
#endif
    enter();
    QFile file(sample);
    const QString first = file.open(QFile::ReadOnly) ? QString::fromUtf8(file.readAll()).section(u'\n', 0, 0).trimmed() : QStringLiteral("?");
    say(has(first.left(12)), "a file with Arabic text is shown");
    keep("3-sample.png");
    window.resize(720, 460);
    rest(1500);
    keep("4-narrow.png");
    view.type(say_ + QStringLiteral("still") + QStringLiteral("here"));
    enter();
    say(line(QStringLiteral("stillhere")), "after a change of its size the session goes on");
    window.resize(1000, 640);
    rest(1000);
#ifdef Q_OS_WIN
    view.type(QStringLiteral("Clear-Host; Get-ChildItem C:\\ ; Write-Host 'أخضر وأحمر' -ForegroundColor Green; $PSVersionTable.PSVersion"));
#else
    view.type(QStringLiteral("clear; ls --color=always -l /; printf '\\e[32mأخضر وأحمر\\e[0m\\n'"));
#endif
    enter();
    say(line(QStringLiteral("أخضر وأحمر")), "colours come through");
    keep("5-colours.png");
    return failed ? 1 : 0;
}

} // namespace

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    const QDir fonts(QCoreApplication::applicationDirPath() + QStringLiteral("/fonts"));
    for (const QString &font : fonts.entryList({QStringLiteral("*.ttf"), QStringLiteral("*.otf")}))
        QFontDatabase::addApplicationFont(fonts.filePath(font));

    QQuickWindow window;
    window.setTitle(QStringLiteral("Seaglass, a trial for Windows"));
    window.resize(1000, 640);
    View view(window.contentItem());
    window.setColor(view.style().colours.ground);
    constexpr double Edge = 12;
    const auto fill = [&] {
        view.setPosition({Edge, Edge});
        view.setSize({window.width() - 2 * Edge, window.height() - 2 * Edge});
    };
    QObject::connect(&window, &QWindow::widthChanged, &view, fill);
    QObject::connect(&window, &QWindow::heightChanged, &view, fill);
    fill();
    window.show();
    try {
        const QStringList words = QCoreApplication::arguments();
        const qsizetype at = words.indexOf(QStringLiteral("--check"));
        QStringList shell = usualShell();
        if (at > 0 && words.size() > at + 2)
            shell[0] = words[at + 2];
        view.start(shell);
        if (at > 0) {
            const QDir out(words.value(at + 1));
            return out.exists() ? check(window, view, out) : 2;
        }
        return QGuiApplication::exec();
    } catch (const std::exception &error) {
        std::fprintf(stderr, "%s\n", error.what());
        return 1;
    }
}
