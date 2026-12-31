// An hour with the program on Windows, for the machine that builds it: the real
// window with the real PowerShell, and a picture of every station.
//
//   seaglass-check PICTURES [what Qt's tests take]
//
// It begins with the folders of somebody new and leaves its own there, so it
// refuses to run where the person already has a Seaglass.

#include <QDir>
#include <QGuiApplication>
#include <QLocale>
#include <QPixmap>
#include <QProcess>
#include <QScreen>
#include <QStandardPaths>
#include <QTest>

#include <memory>

#include "desk.h"
#include "interface.h"
#include "rows_model.h"
#include "starting.h"
#include "wallet.h"

namespace {

constexpr quint32 KeyP = 25;
constexpr quint32 KeyComma = 51;
constexpr int Long = 20'000;

QString dataFolder()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + QStringLiteral("/seaglass");
}

QString settingsFile()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + QStringLiteral("/seaglass/settings.toml");
}

bool writeFile(const QString &path, const QByteArray &text)
{
    QDir().mkpath(QFileInfo(path).path());
    QFile file(path);
    return file.open(QFile::WriteOnly) && file.write(text) == text.size();
}

} // namespace

class WindowsCheck : public QObject
{
    Q_OBJECT

public:
    explicit WindowsCheck(const QString &pictures) : m_pictures(pictures) { }

private:
    QString place(const QString &name) const { return m_home + u'/' + name; }
    /// Whether a row says this, in the order it is read.
    bool reads(const QString &words) const
    {
        for (int row = 0; const RowLayout *line = view()->rowAt(row); ++row) {
            if (line->reading().text.contains(words))
                return true;
        }
        return false;
    }
    TerminalView *view() const { return m_desk->viewOf(m_desk->workspace->focused()); }
    void keep(const char *name) const
    {
        QTest::qWait(500);
        QVERIFY(m_desk->window->grabWindow().save(m_pictures.filePath(QString::fromLatin1(name) + QStringLiteral(".png"))));
    }
    bool ready() const
    {
        return QTest::qWaitFor([&] { return view() && view()->prompt() >= 0; }, Long);
    }
    bool shows(const QString &words) const
    {
        return QTest::qWaitFor([&] { return Desk::textOf(view()).contains(words); }, Long);
    }
    void write(const QString &text) const
    {
        view()->forceActiveFocus();
        for (const QChar letter : text)
            m_desk->press(0, {}, Qt::Key_unknown, letter);
    }
    void enter() const { m_desk->press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r")); }
    void escape() const { m_desk->press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b")); }
    void run(const QString &line) const
    {
        write(line);
        enter();
    }
    bool isSeen(const char *name) const
    {
        const QQuickItem *item = m_desk->item(name);
        return item && item->isVisible();
    }
    QString guide() const
    {
        const QQuickItem *words = m_desk->item("guideWords");
        return words && words->isVisible() ? words->property("text").toString() : QString();
    }
    const RowsModel::Row *rowOf(int session) const
    {
        for (const RowsModel::Row &row : m_desk->workspace->rows()->rows()) {
            if (row.kind == RowsModel::Kind::Session && row.id == session)
                return &row;
        }
        return nullptr;
    }

    QDir m_pictures;
    QString m_home;
    std::unique_ptr<Desk> m_desk;

private Q_SLOTS:
    void initTestCase()
    {
        QVERIFY2(!QFileInfo::exists(dataFolder()) && !QFileInfo::exists(settingsFile()), "somebody uses Seaglass here");
        m_home = QDir::homePath();
        QVERIFY(QDir().mkpath(place(QStringLiteral("مشروع"))));
        QVERIFY(writeFile(place(QStringLiteral("مشروع/ملاحظة.txt")), "x\n"));
        QVERIFY(writeFile(settingsFile(), "beginning = \"learn\"\nguide = true\ncareful = true\neasy_copy = true\ntasks = true\n"));
        QDir::setCurrent(m_home);
        const QString keeper = QCoreApplication::applicationDirPath() + QStringLiteral("/seaglass-keeper.exe");
        QVERIFY(QFileInfo::exists(keeper));
        Workspace::keeper = keeper;
        m_desk = std::make_unique<Desk>();
        QVERIFY(m_desk->view);
        m_desk->window->resize(1200, 740);
    }
    void init()
    {
        QVERIFY(m_desk || QByteArray(QTest::currentTestFunction()) == "theProgramItself");
    }
    void cleanup()
    {
        if (QTest::currentTestFailed() && m_desk && view()) {
            qInfo().noquote() << Desk::textOf(view());
            m_desk->window->grabWindow().save(m_pictures.filePath(QStringLiteral("failed-%1.png").arg(QLatin1StringView(QTest::currentTestFunction()))));
        }
        if (!m_desk)
            return;
        // No session may have stopped by itself.
        const auto views = m_desk->window->contentItem()->findChildren<TerminalView *>();
        for (const TerminalView *each : views)
            QVERIFY2(each->ending().isEmpty(), qPrintable(each->ending()));
    }

    void powerShellStarts()
    {
        QVERIFY(ready());
        QVERIFY(shows(QStringLiteral("PS ")));
        keep("01-start");
    }
    void arabicIsWrittenAndStandsOnTheRight()
    {
        const QString sentence = QStringLiteral("السلام عليكم، هذه Seaglass على Windows.");
        run(QStringLiteral("Write-Output '%1'").arg(sentence));
        QTRY_VERIFY_WITH_TIMEOUT(([&] {
            for (int row = 0; const RowLayout *line = view()->rowAt(row); ++row) {
                if (line->startsRight() && line->shownOrder().trimmed().startsWith(QStringLiteral(".Windows")))
                    return true;
            }
            return false;
        }()), Long);
        keep("02-arabic");
    }
    void theFolderIsFollowed()
    {
        QVERIFY(ready());
        run(QStringLiteral("cd مشروع; dir"));
        const int session = m_desk->workspace->focused();
        QTRY_VERIFY_WITH_TIMEOUT(m_desk->workspace->folderOf(session).endsWith(QStringLiteral("مشروع")), Long);
        keep("03-folder");
    }
    void theGuideExplainsPowerShell()
    {
        QVERIFY(ready());
        write(QStringLiteral("Get-ChildItem -Recurse"));
        QTRY_VERIFY_WITH_TIMEOUT(!guide().isEmpty(), Long);
        keep("04-guide");
        qInfo().noquote() << "guide:" << guide();
        escape();
    }
    void aLineThatDeletesIsHeldBack()
    {
        QVERIFY(ready());
        QTest::qWait(300);
        run(QStringLiteral("Remove-Item -Recurse -Force ~/مشروع"));
        QTest::qWait(1500);
        keep("05-careful");
        QVERIFY(QFileInfo::exists(place(QStringLiteral("مشروع/ملاحظة.txt"))));
        escape();
        QTest::qWait(300);
        escape();
        QVERIFY(QFileInfo::exists(place(QStringLiteral("مشروع/ملاحظة.txt"))));
    }
    void aCommandThatFailedIsExplained()
    {
        QTest::qWait(500);
        run(QStringLiteral("nosuchprogram"));
        QVERIFY(ready());
        QTRY_VERIFY_WITH_TIMEOUT(!guide().isEmpty(), Long);
        qInfo().noquote() << "guide:" << guide();
        keep("06-failed");
    }
    void sessionsStandBesideEachOther()
    {
        const int before = m_desk->workspace->focused();
        QVERIFY(m_desk->workspace->act(Workspace::Act::Split));
        QTRY_VERIFY(m_desk->workspace->focused() != before);
        QVERIFY(ready());
        run(QStringLiteral("$PSVersionTable.PSVersion.ToString()"));
        QTest::qWait(5000);
        keep("07-beside");
    }
    void claudeCodeIsKnown()
    {
        QVERIFY(m_desk->workspace->act(Workspace::Act::NewSession));
        QVERIFY(ready());
        const int session = m_desk->workspace->focused();
        run(QStringLiteral("claude"));
        QVERIFY(shows(QStringLiteral("status idle")));
        QTRY_VERIFY_WITH_TIMEOUT(rowOf(session) && rowOf(session)->claude, Long);
        // It turns Arabic around, and here it is read as it was meant.
        run(QStringLiteral("write"));
        QVERIFY(shows(QStringLiteral("status write")));
        QTRY_VERIFY_WITH_TIMEOUT(reads(QStringLiteral("هذا اختبار اللغة العربية")), Long);
        QTRY_VERIFY_WITH_TIMEOUT(reads(QStringLiteral("العربية تعمل في Seaglass على Windows.")), Long);
        QTRY_COMPARE_WITH_TIMEOUT(view()->pictures().size(), 2, Long);
        keep("08a-arabic-and-picture");
        run(QStringLiteral("waiting"));
        QTRY_COMPARE_WITH_TIMEOUT(static_cast<core::StateKind>(rowOf(session)->state), core::StateKind::NeedsYou, Long);
        keep("08-claude");
        run(QStringLiteral("quit"));
        QTRY_VERIFY_WITH_TIMEOUT(rowOf(session) && !rowOf(session)->claude, Long);
    }
    void theRealClaudeCodeIsKnown()
    {
        // Nobody is signed in there, so it only asks for that.
        const QString program = place(QStringLiteral(".local/bin/claude.exe"));
        if (!QFileInfo::exists(program))
            QSKIP("Claude Code is not here");
        QVERIFY(m_desk->workspace->act(Workspace::Act::NewSession));
        QVERIFY(ready());
        const int session = m_desk->workspace->focused();
        run(QStringLiteral("& '%1'").arg(QDir::toNativeSeparators(program)));
        QTRY_VERIFY_WITH_TIMEOUT(rowOf(session) && rowOf(session)->claude, Long);
        QTest::qWait(12000);
        keep("08b-real-claude");
        qInfo().noquote() << Desk::textOf(view());
        m_desk->workspace->close(session);
        QTest::qWait(1000);
    }
    void searchAndSettingsOpen()
    {
        m_desk->press(KeyP, Both);
        QTRY_VERIFY(isSeen("palette"));
        keep("09-search");
        escape();
        QTRY_VERIFY(!isSeen("palette"));
        m_desk->press(KeyComma, Both);
        QTRY_VERIFY(isSeen("settings"));
        keep("10-settings");
        escape();
        QTRY_VERIFY(!isSeen("settings"));
    }
    void theWindowSpeaksArabic()
    {
        QVERIFY(m_desk->workspace->changeSetting(QStringLiteral("language"), QStringLiteral("\"ar\"")));
        QTRY_COMPARE(QGuiApplication::layoutDirection(), Qt::RightToLeft);
        keep("11-arabic-window");
        QVERIFY(m_desk->workspace->changeSetting(QStringLiteral("language"), QStringLiteral("\"en\"")));
        QVERIFY(m_desk->workspace->changeSetting(QStringLiteral("theme"), QStringLiteral("\"night\"")));
        keep("12-night");
    }
    void aSecretIsKept()
    {
        Wallet wallet;
        const QString entry = QStringLiteral("https://made-up.example");
        QString read;
        bool wrote = false;
        wallet.write(entry, QStringLiteral("سر made up"), [&](bool good) { wrote = good; });
        QTRY_VERIFY(wrote);
        wallet.read(entry, [&](const QString &secret) { read = secret; });
        QTRY_COMPARE(read, QStringLiteral("سر made up"));
        bool answered = false;
        wallet.forget(entry);
        wallet.read(entry, [&](const QString &secret) { read = secret, answered = true; });
        QTRY_VERIFY(answered);
        QVERIFY(read.isEmpty());
    }
    void sessionsGoOnWithoutTheWindow()
    {
        QVERIFY(ready());
        run(QStringLiteral("$kept = 6 * 7"));
        QTest::qWait(1000);
        m_desk.reset();
        QTest::qWait(1000);
        m_desk = std::make_unique<Desk>();
        QVERIFY(m_desk->view);
        QVERIFY(QTest::qWaitFor([&] { return view() != nullptr; }, Long));
        QVERIFY(ready());
        run(QStringLiteral("Write-Output \"it is $kept\""));
        QVERIFY(shows(QStringLiteral("it is 42")));
        keep("13-again");
        const auto rows = m_desk->workspace->rows()->rows();
        for (const RowsModel::Row &row : rows) {
            if (row.kind == RowsModel::Kind::Session)
                m_desk->workspace->close(row.id);
        }
        QTest::qWait(1000);
        m_desk.reset();
    }
    void theProgramItself()
    {
        QVERIFY(writeFile(settingsFile(), "beginning = \"known\"\n"));
        const QString program = QCoreApplication::applicationDirPath() + QStringLiteral("/seaglass.exe");
        QProcess asked;
        asked.start(program, {QStringLiteral("--version")});
        QVERIFY(asked.waitForFinished(Long));
        const QByteArray version = asked.readAllStandardOutput();
        qInfo() << version;
        QCOMPARE(asked.exitCode(), 0);
        QVERIFY(version.contains(APP_VERSION));

        QProcess first;
        first.start(program, QStringList());
        QVERIFY(first.waitForStarted(Long));
        QTest::qWait(8000);
        QCOMPARE(first.state(), QProcess::Running);
        QVERIFY(QGuiApplication::primaryScreen()->grabWindow(0).save(m_pictures.filePath(QStringLiteral("14-desktop.png"))));
        // The second gives its folder to the first.
        QProcess second;
        second.start(program, {place(QStringLiteral("مشروع"))});
        QVERIFY(second.waitForFinished(Long));
        QCOMPARE(second.exitCode(), 0);
        QTest::qWait(3000);
        QCOMPARE(first.state(), QProcess::Running);
        QVERIFY(QGuiApplication::primaryScreen()->grabWindow(0).save(m_pictures.filePath(QStringLiteral("15-desktop.png"))));
        first.kill();
        QVERIFY(first.waitForFinished(Long));
        qInfo().noquote() << first.readAllStandardError();
    }
};

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    Starting::prepare(app);
    prepareInterface(app, QLocale(QLocale::English));
    QStringList words = QCoreApplication::arguments();
    if (words.size() < 2)
        return 2;
    WindowsCheck check(words.takeAt(1));
    return QTest::qExec(&check, words);
}

#include "check.moc"
