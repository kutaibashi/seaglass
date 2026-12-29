#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QProcess>
#include <QTemporaryDir>
#include <QTest>

#include "arguments.h"
#include "interface.h"

/// What is written behind the program's name.
class ArgumentsTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void init() { prepareInterface(*qGuiApp, QLocale(QLocale::English)); }

    void aFolderIsWhereItStarts()
    {
        QTemporaryDir here;
        QVERIFY(QDir(here.path()).mkpath(QStringLiteral("مشروعي الأول")));
        const Start none = readArguments({}, here.path());
        QVERIFY(none.what == Start::Window && none.folder.isEmpty());
        const QString whole = here.path() + QStringLiteral("/مشروعي الأول");
        for (const QString &way : {QStringLiteral("مشروعي الأول"), QStringLiteral("./مشروعي الأول/"), whole,
                                   QUrl::fromLocalFile(whole).toString(QUrl::FullyEncoded)}) {
            const Start start = readArguments({way}, here.path());
            QVERIFY(start.what == Start::Window);
            QCOMPARE(start.folder, whole);
        }
        QVERIFY(QDir(here.path()).mkpath(QStringLiteral("-odd")));
        QCOMPARE(readArguments({QStringLiteral("--"), QStringLiteral("-odd")}, here.path()).folder, here.path() + QStringLiteral("/-odd"));
    }

    void whatItDoesNotKnowIsSaid()
    {
        QTemporaryDir here;
        QFile file(here.filePath(QStringLiteral("letter.txt")));
        QVERIFY(file.open(QFile::WriteOnly));
        for (const char *wrong : {"letter.txt", "nowhere", "--colour", "-e", ""}) {
            const Start start = readArguments({QString::fromUtf8(wrong)}, here.path());
            QVERIFY2(start.what == Start::Wrong, wrong);
            QVERIFY2(start.words.contains(QString::fromUtf8(wrong)), wrong);
        }
        QVERIFY(readArguments({QStringLiteral("."), QStringLiteral(".")}, here.path()).what == Start::Wrong);
    }

    /// As a desktop starts programs that need a terminal.
    void aCommandTakesAllThatFollows()
    {
        QTemporaryDir here;
        const Start start = readArguments({QStringLiteral("-e"), QStringLiteral("htop"), QStringLiteral("--help"), QStringLiteral("-e")}, here.path());
        QVERIFY(start.what == Start::Window && start.folder.isEmpty() && start.title.isEmpty());
        QCOMPARE(start.command, QStringList({QStringLiteral("htop"), QStringLiteral("--help"), QStringLiteral("-e")}));
        const Start whole = readArguments({here.path(), QStringLiteral("-T"), QStringLiteral("My list"), QStringLiteral("-e"), QStringLiteral("ls -l")}, {});
        QVERIFY(whole.what == Start::Window);
        QCOMPARE(whole.folder, here.path());
        QCOMPARE(whole.title, QStringLiteral("My list"));
        QCOMPARE(whole.command, QStringList(QStringLiteral("ls -l")));
        for (const QStringList &wrong : {QStringList{QStringLiteral("-e")}, QStringList{QStringLiteral("-e"), QString()}, QStringList{QStringLiteral("-T")}})
            QVERIFY(readArguments(wrong, here.path()).what == Start::Wrong);
    }

    void itTellsAboutItself()
    {
        QVERIFY(readArguments({QStringLiteral("--version")}, {}).what == Start::Tell);
        QCOMPARE(readArguments({QStringLiteral("-v")}, {}).words, QStringLiteral("seaglass " APP_VERSION));
        const Start help = readArguments({QStringLiteral("--help")}, {});
        QVERIFY(help.what == Start::Tell);
        QVERIFY(help.words.contains(QStringLiteral("[FOLDER]")));
        QCOMPARE(readArguments({QStringLiteral("-h")}, {}).words, help.words);
        prepareInterface(*qGuiApp, QLocale(QLocale::Arabic));
        QVERIFY(readArguments({QStringLiteral("--help")}, {}).words.contains(QStringLiteral("[المجلد]")));
    }

    /// The program itself, where there is no screen at all.
    void thatNeedsNoScreen()
    {
        const auto run = [](const QStringList &arguments, int code, const char *language = "C.UTF-8", const char *list = "") {
            QProcess program;
            QProcessEnvironment nothing;
            nothing.insert(QStringLiteral("LANG"), QString::fromLatin1(language));
            nothing.insert(QStringLiteral("LANGUAGE"), QString::fromLatin1(list));
            program.setProcessEnvironment(nothing);
            program.start(QStringLiteral(APP), arguments);
            const bool ended = program.waitForFinished(5000);
            return ended && program.exitStatus() == QProcess::NormalExit && program.exitCode() == code
                ? QString::fromUtf8(code ? program.readAllStandardError() : program.readAllStandardOutput())
                : QStringLiteral("no");
        };
        QCOMPARE(run({QStringLiteral("--version")}, 0), QStringLiteral("seaglass " APP_VERSION "\n"));
        QVERIFY(run({QStringLiteral("--help")}, 0).contains(QStringLiteral("[FOLDER]")));
        QVERIFY(run({QStringLiteral("--help")}, 0, "ar_SY.UTF-8").contains(QStringLiteral("[المجلد]")));
        // The first of the person's languages that it knows.
        for (const char *english : {"en_US:ar", "en_US:en:ar", "de:en:ar", "fr"})
            QVERIFY2(run({QStringLiteral("--help")}, 0, "en_US.UTF-8", english).contains(QStringLiteral("[FOLDER]")), english);
        for (const char *arabic : {"ar:en", "ar_SY:en_US", "de:ar:en"})
            QVERIFY2(run({QStringLiteral("--help")}, 0, "en_US.UTF-8", arabic).contains(QStringLiteral("[المجلد]")), arabic);
        QVERIFY(run({QStringLiteral("/no/such/folder")}, 2).contains(QStringLiteral("/no/such/folder")));
    }
};

QTEST_MAIN(ArgumentsTest)
#include "tst_arguments.moc"
