#include <QTest>

#include "bash.h"

namespace {

/// Asks as Claude Code does, and says which keys came.
constexpr const char *Asks = R"sh(#!/bin/bash
[[ $1 = -p ]] && exit
account=${CLAUDE_CONFIG_DIR:?}
mkdir -p "$account/sessions"
read -r stat < /proc/$$/stat
set -- $stat
began=${22}
tell() {
    printf '{"sessionId":"3f2b8c1e-0000-4000-8000-123456789abc","cwd":"%s","procStart":"%s","status":"%s"}' \
        "$PWD" "$began" "$1" > "$account/sessions/$$.json"
}
ask() {
    printf '\n %s\r\n \e[38;2;177;185;249m❯ \e[4G\e[38;2;168;168;168m1. \e[38;2;177;185;249m%s\e[m\r\n' "$1" "$2"
    printf '   \e[38;2;168;168;168m2. \e[m%s\r\n      %s\r\n   \e[38;2;168;168;168m3. \e[m%s\r\n\r\n esc to cancel\r\n' "$3" "$4" "$5"
    tell waiting
}
ask "$ASKED" "${ONE:-Yes}" "${TWO:-Yes, and always allow access to}" "${MORE:-this project}" "${THREE:-No}"
while IFS= read -rsn1 key; do
    printf 'key <%s>\r\n' "$key"
    [[ $key = w ]] && tell busy
done
)sh";

void prepareAsking(const Home &home, bool on = true)
{
    prepare(home);
    home.write("home/bin/claude", Asks);
    QFile::setPermissions(home.path("home/bin/claude"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
    home.write("config/seaglass/settings.toml", on ? "press_answers = true\n" : "");
}

QList<QQuickItem *> rows(const Desk &desk)
{
    QList<QQuickItem *> found;
    for (QQuickItem *item : desk.view->childItems()) {
        if (item->objectName() == QLatin1StringView("answer"))
            found += item;
    }
    return found;
}

QPoint middle(const Desk &desk, int row)
{
    const QQuickItem *item = rows(desk)[row];
    return item->mapToScene(QPointF(item->width() / 2, item->height() / 2)).toPoint();
}

void ask(const Desk &desk, const QString &with = {})
{
    QVERIFY(ready(desk));
    type(desk, QStringLiteral("clear; ASKED='Do you want to proceed?' %1 CLAUDE_CONFIG_DIR=~/.claude claude").arg(with));
    QVERIFY(Desk::shows(desk.view, QStringLiteral("esc to cancel")));
}

} // namespace

class AnswersTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void aPressTypesTheNumberAndNothingMore()
    {
        const Home home;
        prepareAsking(home);
        const Desk desk;
        ask(desk);
        QTRY_COMPARE(rows(desk).size(), 3);
        // The second one has two lines, and all are equally wide.
        const double line = desk.view->property("cellSize").toSizeF().height();
        QCOMPARE(qRound(rows(desk)[1]->height() + 2), qRound(2 * line));
        QCOMPARE(rows(desk)[0]->width(), rows(desk)[2]->width());
        QTest::qWait(600);
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, middle(desk, 1));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("key <2>")));
        // Another press at once is the same one.
        if (!rows(desk).isEmpty())
            QTest::mouseClick(desk.window, Qt::LeftButton, {}, middle(desk, 1));
        QTest::qWait(300);
        QCOMPARE(Desk::textOf(desk.view).count(QStringLiteral("key <")), 1);
    }

    void aPressMeantForSomethingElseCountsForNothing()
    {
        const Home home;
        prepareAsking(home);
        const Desk desk;
        // The moment they appear.
        bool tried = false;
        bool taken = false;
        connect(desk.view, &TerminalView::answersChanged, desk.view, [&] {
            if (desk.view->answers().isEmpty())
                return;
            tried = true;
            taken = taken || desk.view->choose(1);
        });
        ask(desk);
        QTRY_VERIFY(tried);
        QVERIFY(!taken);
        QTest::qWait(600);
        // A number that is not there.
        QVERIFY(!desk.view->choose(4));
        QVERIFY(desk.view->choose(3));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("key <3>")));
    }

    void codexAndAntigravityAreAnsweredToo_data()
    {
        QTest::addColumn<QByteArray>("program");
        QTest::addColumn<QByteArray>("asks");
        QTest::newRow("Codex") << QByteArray("codex")
                               << QByteArray("  Would you like to run the following command?\\r\\n\\r\\n  $ rm -rf notes\\r\\n\\r\\n"
                                             "› 1. Yes, proceed (y)\\r\\n  2. No, and tell Codex what to do (esc)\\r\\n\\r\\n  Press enter to confirm\\r\\n"
                                             "\\e]7501;state=blocked:app=codex\\e\\\\");
        QTest::newRow("Antigravity") << QByteArray("agy")
                                     << QByteArray("Command\\r\\n────────────\\r\\n\\r\\nRequesting permission for:\\r\\n   rm -rf notes\\r\\n\\r\\nRun this command?\\r\\n"
                                                   "> 1. Yes, run command\\r\\n  2. No, cancel\\r\\n\\r\\nesc to cancel\\r\\n"
                                                   "\\e]7501;state=blocked:app=antigravity\\e\\\\");
    }

    void codexAndAntigravityAreAnsweredToo()
    {
        QFETCH(const QByteArray, program);
        QFETCH(const QByteArray, asks);
        const Home home;
        prepareAsking(home);
        const QByteArray file = "home/bin/" + program;
        home.write(file.constData(), "#!/bin/bash\n[[ $1 = usage ]] && exit\nprintf '\\e[?25l" + asks + "'\nwhile IFS= read -rsn1 key; do printf 'key <%s>\\r\\n' \"$key\"; done\n");
        QFile::setPermissions(home.path(file), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        home.write("config/seaglass/settings.toml", "press_answers = true\nguide = true\n");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("clear; ") + QString::fromUtf8(program));
        QTRY_COMPARE(rows(desk).size(), 2);
        // What it would do stands below it, and who asks.
        const QString name = program == "agy" ? QStringLiteral("Antigravity") : QStringLiteral("Codex");
        const auto words = [&] { return desk.item("guideWords")->property("text").toString(); };
        QTRY_VERIFY2(words().startsWith(name + QStringLiteral(" asks you: ")), qPrintable(words()));
        QTest::qWait(600);
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, middle(desk, 1));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("key <2>")));
        QVERIFY(!Desk::textOf(desk.view).contains(QStringLiteral("key <2>\nkey")));
    }

    void onlyWhileClaudeWaits()
    {
        const Home home;
        prepareAsking(home);
        const Desk desk;
        ask(desk);
        QTRY_COMPARE(rows(desk).size(), 3);
        desk.press(17, {}, Qt::Key_W, QStringLiteral("w"));
        QTRY_COMPARE(rows(desk).size(), 0);
    }

    void withoutTheSettingTheyAreText()
    {
        const Home home;
        prepareAsking(home, false);
        const Desk desk;
        ask(desk);
        QTRY_COMPARE(desk.panel(desk.workspace->focused())->property("state_").toInt(), static_cast<int>(Workspace::State::NeedsYou));
        QTest::qWait(300);
        QCOMPARE(rows(desk).size(), 0);
    }

    void inArabicTheNumberIsOnTheRight()
    {
        const Home home;
        prepareAsking(home);
        const Desk desk;
        ask(desk, QStringLiteral("ONE='نعم، تابع العمل الآن' TWO='نعم، ولا تسألني مرة أخرى' MORE='في هذا المشروع' THREE='لا، توقّف هنا من فضلك'"));
        QTRY_COMPARE(rows(desk).size(), 3);
        for (const QVariant &one : desk.view->answers()) {
            const QVariantMap answer = one.toMap();
            const QRectF area = answer.value(QStringLiteral("area")).toRectF();
            const QRectF key = answer.value(QStringLiteral("key")).toRectF();
            QVERIFY(area.contains(key.center()));
            QVERIFY2(key.left() > area.center().x(), qPrintable(answer.value(QStringLiteral("words")).toString()));
        }
        QCOMPARE(desk.view->answers()[1].toMap().value(QStringLiteral("words")).toString(), QStringLiteral("نعم، ولا تسألني مرة أخرى في هذا المشروع"));
    }
};

QTEST_MAIN(AnswersTest)
#include "tst_answers.moc"
