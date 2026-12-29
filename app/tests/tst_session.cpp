#include <QGuiApplication>
#include <QRegularExpression>
#include <QTest>

#include <cerrno>

#include "bridge/src/lib.rs.h"
#include "interface.h"
#include "reasons.h"
#include "rust/cxx.h"
#include "words.h"

/// The joint between C++ and the Rust core.
class SessionTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    /// A C++ main has the system's SIGPIPE rule, unlike Rust's own tests, so a
    /// late wake-up from a closed session could end the whole program.
    void closingManySessionsLeavesTheProgramAlive()
    {
        core::TroubleData why{};
        for (int i = 0; i < 100; ++i) {
            rust::Vec<rust::String> program;
            program.push_back("/usr/bin/yes");
            const auto session = core::start_session(std::move(program), "/tmp", 80, 24, why);
            QVERIFY(session->wake_fd() >= 0);
        }
    }

    void whyItDidNotStartIsKnown()
    {
        core::TroubleData why{};
        QVERIFY_THROWS_EXCEPTION(rust::Error, core::start_session({}, "/no/such/folder", 80, 24, why));
        QVERIFY(why.kind == core::TroubleKind::NoFolder);
        QCOMPARE(toQt(why.what), QStringLiteral("/no/such/folder"));
        rust::Vec<rust::String> program;
        program.push_back("/etc/passwd");
        QVERIFY_THROWS_EXCEPTION(rust::Error, core::start_session(std::move(program), "/tmp", 80, 24, why));
        QVERIFY(why.kind == core::TroubleKind::NotStarted);
        QCOMPARE(toQt(why.what), QStringLiteral("/etc/passwd"));
        QCOMPARE(why.number, EACCES);
    }

    void itIsSaidInTheLanguageOfTheWindow()
    {
        const core::TroubleData folder{core::TroubleKind::NoFolder, "/no", 0};
        const core::TroubleData program{core::TroubleKind::NotStarted, "fish", ENOENT};
        QCOMPARE(inWords(folder), QStringLiteral("The folder %1 is not there.").arg(isolated(QStringLiteral("/no"))));
        QCOMPARE(inWords(program), QStringLiteral("%1 could not start: it was not found.").arg(isolated(QStringLiteral("fish"))));
        prepareInterface(*qGuiApp, QLocale(QLocale::Arabic));
        QCOMPARE(inWords(folder), QStringLiteral("المجلد %1 غير موجود.").arg(isolated(QStringLiteral("/no"))));
        QCOMPARE(inWords(program), QStringLiteral("تعذّر تشغيل %1: غير موجود.").arg(isolated(QStringLiteral("fish"))));
        // Each trouble the system may have, also one we have no words for.
        for (const int number : {EPERM, ENOENT, EIO, ENOMEM, EACCES, ENOTDIR, EISDIR, EMFILE, ENOSPC, EROFS, ENOEXEC, EILSEQ, 0, 113}) {
            const QString words = reason(number);
            QVERIFY(!words.isEmpty());
            QVERIFY2(!words.contains(QRegularExpression(QStringLiteral("[a-zA-Z]"))), qPrintable(words));
        }
    }
};

QTEST_MAIN(SessionTest)
#include "tst_session.moc"
