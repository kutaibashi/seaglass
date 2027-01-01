#include "bash.h"
#include "account_limits.h"
#include "interface.h"

/// How much of the limits is used, and how full a conversation is.
class LimitsTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void theTimeOfANewBeginningIsShort_data()
    {
        QTest::addColumn<QString>("told");
        QTest::addColumn<QString>("words");
        QTest::newRow("today") << QStringLiteral("Dec 29, 4:20pm (Asia/Damascus)") << QStringLiteral("16:20");
        QTest::newRow("full hour") << QStringLiteral("Dec 29, 8pm (Asia/Damascus)") << QStringLiteral("20:00");
        QTest::newRow("midnight") << QStringLiteral("Dec 30, 12am (Asia/Damascus)") << QStringLiteral("Wednesday 00:00");
        QTest::newRow("next year") << QStringLiteral("Jan 2, 9:05am (Asia/Damascus)") << QStringLiteral("Saturday 09:05");
        QTest::newRow("only a time") << QStringLiteral("4pm (Asia/Damascus)") << QStringLiteral("16:00");
        QTest::newRow("another way") << QStringLiteral("tomorrow") << QStringLiteral("tomorrow");
        QTest::newRow("nothing") << QString() << QString();
    }
    void theTimeOfANewBeginningIsShort()
    {
        QFETCH(const QString, told);
        QFETCH(const QString, words);
        QCOMPARE(resetWords(told, QDate(2026, 12, 29)), words);
    }

    void aMomentIsNamedByItsDay_data()
    {
        QTest::addColumn<QDate>("date");
        QTest::addColumn<QString>("words");
        QTest::newRow("today") << QDate(2026, 12, 29) << QStringLiteral("09:05");
        QTest::newRow("tomorrow") << QDate(2026, 12, 30) << QStringLiteral("Wednesday 09:05");
        QTest::newRow("before") << QDate(2026, 12, 27) << QStringLiteral("Sunday 09:05");
        QTest::newRow("in a week") << QDate(2027, 1, 5) << QStringLiteral("5 January 09:05");
    }
    void aMomentIsNamedByItsDay()
    {
        QFETCH(const QDate, date);
        QFETCH(const QString, words);
        QCOMPARE(momentWords(QDateTime(date, QTime(9, 5)), QDate(2026, 12, 29)), words);
    }

    void eachProgramHasItsOwnRow()
    {
        const Home home;
        prepare(home);
        // Codex ran somewhere else, two hours ago.
        const QDateTime now = QDateTime::currentDateTimeUtc();
        const auto limit = [&](int used, int minutes) {
            return QStringLiteral("{\"used_percent\":%1,\"window_minutes\":%2,\"resets_at\":%3}")
                .arg(used)
                .arg(minutes)
                .arg(now.toSecsSinceEpoch() + 3600);
        };
        const QString line = QStringLiteral("{\"timestamp\":\"%1\",\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":null,\"rate_limits\":{"
                                            "\"limit_id\":\"codex\",\"primary\":%2,\"secondary\":%3}}}\n")
                                 .arg(now.addSecs(-7200).toString(Qt::ISODateWithMs), limit(7, 300), limit(81, 10080));
        home.folder("home/.codex/sessions/2027/01/01");
        home.write("home/.codex/sessions/2027/01/01/rollout-2027-01-01T10-00-00-0199c001-0000-7000-8000-000000000009.jsonl", line.toUtf8());
        QVERIFY(QFile::copy(QStringLiteral(STAND_IN_CHAT), home.path("home/bin/codex")));
        QFile::setPermissions(home.path("home/bin/codex"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        const Desk desk;
        QVERIFY(ready(desk));
        const auto names = [&] {
            QStringList names;
            for (QQuickItem *name : desk.all("limitsAccount")) {
                if (name->isVisible())
                    names += name->property("text").toString();
            }
            return names;
        };
        const auto marks = [&] {
            QStringList marks;
            for (const QQuickItem *icon : desk.all("limitsIcon"))
                marks += icon->property("assistant").toString();
            return marks;
        };
        // It says whose they are, even alone.
        QTRY_COMPARE(names(), QStringList{QStringLiteral("Codex")});
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        const QStringList both{QStringLiteral("Claude"), QStringLiteral("Codex")};
        QTRY_COMPARE(names(), both);
        QCOMPARE(marks(), (QStringList{QStringLiteral("claude"), QStringLiteral("codex")}));
        QQuickItem *codex = desk.all("limits").value(1);
        QCOMPARE(Desk::in(codex, "sessionLimit")->property("used").toInt(), 7);
        QCOMPARE(Desk::in(codex, "weekLimit")->property("used").toInt(), 81);
        const QStringList lines = desk.workspace->limits()[1].words.split(u'\n');
        QCOMPARE(lines.size(), 3);
        QVERIFY2(lines[0].contains(QStringLiteral("7%")) && lines[1].contains(QStringLiteral("81%")), qPrintable(lines.join(u'|')));
        QVERIFY2(lines[2].startsWith(QStringLiteral("As of ")) && lines[2].contains(QStringLiteral("Codex")), qPrintable(lines[2]));
        // Claude Code was asked just now.
        QVERIFY(!desk.workspace->limits()[0].words.contains(QStringLiteral("As of")));
        // The page of a session tells those of its own program.
        desk.press(KeyB, Both);
        const auto told = [&](const char *name) {
            const QQuickItem *page = desk.item("pageLimits");
            return page && page->isVisible() ? desk.item(name)->property("used").toInt() : -1;
        };
        QTRY_COMPARE(told("pageWeekLimit"), 48);
        type(desk, QStringLiteral("quit"));
        QTRY_COMPARE(told("pageWeekLimit"), -1);
        type(desk, QStringLiteral("codex"));
        QTRY_COMPARE(told("pageWeekLimit"), 81);
    }

    void theLimitsStandBelowTheProjects()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        // Too narrow for them to stand on the page.
        desk.window->resize(1110, 700);
        QTRY_COMPARE(desk.window->width(), 1110);
        const auto shown = [&](const char *name) -> QQuickItem * {
            QQuickItem *item = desk.item(name);
            return item && item->isVisible() ? item : nullptr;
        };
        QVERIFY(!shown("limits"));
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QTRY_VERIFY(shown("limits"));
        QCOMPARE(shown("sessionLimit")->property("used").toInt(), 12);
        QCOMPARE(shown("weekLimit")->property("used").toInt(), 48);
        // With one account, its name says nothing.
        QVERIFY(!shown("limitsAccount"));
        // The rest is told when the mouse is there.
        QVERIFY(!shown("limitsTip"));
        desk.settle(shown("limits"));
        QTest::mouseMove(desk.window, desk.centre(shown("limits")));
        QTRY_VERIFY(shown("limitsTip"));
        const QString words = shown("limitsTip")->property("text").toString();
        QVERIFY2(words.contains(QStringLiteral("12%")) && words.contains(QStringLiteral("48%")), qPrintable(words));
        // A click asks again.
        const auto times = [&] { return home.read("home/asked").count("/usage"); };
        QCOMPARE(times(), 1);
        desk.click(shown("limits"));
        QTRY_COMPARE(times(), 2);
        QVERIFY(desk.workspace->changeSetting(QStringLiteral("claude_limits"), QStringLiteral("false")));
        QTRY_VERIFY(!shown("limits"));
    }

    void eachOfTwoAccountsIsNamed_data()
    {
        QTest::addColumn<QString>("language");
        QTest::newRow("English") << QStringLiteral("en");
        QTest::newRow("Arabic") << QStringLiteral("ar");
    }
    void eachOfTwoAccountsIsNamed()
    {
        QFETCH(const QString, language);
        prepareInterface(*qGuiApp, QLocale(QLocale::English));
        const Home home;
        prepare(home);
        home.folder("home/.claude/projects");
        home.folder("home/.claude-work/projects");
        const Desk desk;
        QVERIFY(ready(desk));
        desk.window->resize(1110, 700);
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QTRY_COMPARE(desk.workspace->limits().size(), 1);
        desk.press(KeyT, Both);
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude-work claude"));
        QTRY_COMPARE(desk.workspace->limits().size(), 2);
        const auto turnTo = [&](const QString &other, Qt::LayoutDirection way) {
            home.write("config/seaglass/settings.toml", "language = \"" + other.toUtf8() + "\"\n");
            QTRY_COMPARE(QGuiApplication::layoutDirection(), way);
        };
        turnTo(language, language == QStringLiteral("ar") ? Qt::RightToLeft : Qt::LeftToRight);
        for (int place = 0; place < 2; ++place) {
            QQuickItem *name = desk.all("limitsAccount").value(place);
            QQuickItem *icon = desk.all("limitsIcon").value(place);
            QVERIFY(name && icon);
            // The icon stands before the name, on the side where one begins to read.
            const auto isRight = [&] { return desk.centre(icon).x() > desk.centre(name).x(); };
            QTRY_COMPARE(isRight(), language == QStringLiteral("ar"));
            QTRY_VERIFY(name->isVisible() && name->width() > 40);
        }
        turnTo(QStringLiteral("en"), Qt::LeftToRight);
    }

    void aWidePageTellsTheLimitsOfItsAccount()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const auto shown = [&](const char *name) -> QQuickItem * {
            QQuickItem *item = desk.item(name);
            return item && item->isVisible() ? item : nullptr;
        };
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        // The sidebar has them.
        QTRY_VERIFY(shown("limits"));
        QVERIFY(!shown("pageLimits"));
        desk.press(KeyB, Both);
        QTRY_VERIFY(shown("pageLimits"));
        QCOMPARE(shown("pageSessionLimit")->property("used").toInt(), 12);
        QCOMPARE(shown("pageWeekLimit")->property("used").toInt(), 48);
        desk.settle(shown("pageLimits"));
        QTest::mouseMove(desk.window, desk.centre(shown("pageLimits")));
        QTRY_VERIFY(shown("pageLimitsTip"));
        QVERIFY(shown("pageLimitsTip")->property("text").toString().contains(QStringLiteral("48%")));
        desk.window->resize(800, 700);
        QTRY_VERIFY(!shown("pageLimits"));
        desk.window->resize(1200, 780);
        QTRY_VERIFY(shown("pageLimits"));
        desk.press(KeyB, Both);
        QTRY_VERIFY(!shown("pageLimits"));
        type(desk, QStringLiteral("quit"));
        QTRY_VERIFY(!shown("pageLimits"));
    }

    void limitsThatAreNearComeToThePage()
    {
        const Home home;
        prepare(home);
        home.write("home/bin/claude", home.read("home/bin/claude").replace("48% used", "76% used"));
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        const auto told = [&] {
            const QQuickItem *item = desk.item("pageLimits");
            return item && item->isVisible();
        };
        QTRY_VERIFY(told());
        QCOMPARE(desk.item("pageWeekLimit")->property("used").toInt(), 76);
    }

    void aNearlyFullConversationSaysSo()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("status idle")));
        const auto full = [&]() -> QQuickItem * {
            QQuickItem *item = desk.item("full");
            return item && item->isVisible() ? item : nullptr;
        };
        type(desk, QStringLiteral("full 290"));
        QTRY_COMPARE(desk.workspace->panes()->rows()[0].full, 79);
        const auto number = [&] { return Desk::in(full(), "meterNumber")->property("text").toString(); };
        QTRY_VERIFY(full());
        QCOMPARE(number(), QStringLiteral("79%"));
        type(desk, QStringLiteral("full 330"));
        QTRY_COMPARE(number(), QStringLiteral("89%"));
        desk.settle(full());
        QTest::mouseMove(desk.window, desk.centre(full()));
        QTRY_VERIFY(desk.item("fullTip") && desk.item("fullTip")->isVisible());
        type(desk, QStringLiteral("quit"));
        QTRY_VERIFY(!full());
    }
};

QTEST_MAIN(LimitsTest)
#include "tst_limits.moc"
