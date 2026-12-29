#include <QClipboard>
#include <QGuiApplication>
#include <QProcess>
#include <QQuickTextDocument>
#include <QRegularExpression>
#include <QTest>
#include <QTextBlock>
#include <QTextDocument>

#include "bash.h"
#include "changes_model.h"

namespace {

constexpr quint32 KeyG = 34;
constexpr quint32 KeyL = 38;
constexpr quint32 KeyC = 46;

void escape(const Desk &desk) { desk.press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b")); }

/// Asks Git for something in the home.
void git(const Home &home, const QStringList &words)
{
    QProcess git;
    git.setWorkingDirectory(home.path("home"));
    git.start(QStringLiteral("git"),
              QStringList{QStringLiteral("-c"), QStringLiteral("user.name=me"), QStringLiteral("-c"),
                          QStringLiteral("user.email=me@example.org")}
                  + words);
    QVERIFY(git.waitForFinished());
    QCOMPARE(git.exitCode(), 0);
}

void commit(const Home &home)
{
    git(home, {QStringLiteral("add"), QStringLiteral("-A")});
    git(home, {QStringLiteral("commit"), QStringLiteral("-qm"), QStringLiteral("x")});
}

/// A project with one commit, where only what the test writes is told.
void keep(const Home &home)
{
    git(home, {QStringLiteral("init"), QStringLiteral("-q")});
    home.write("home/.gitignore", "/*\n!/src\n!/.gitignore\n");
    QByteArray text;
    for (int number = 1; number <= 40; ++number)
        text += "const line" + QByteArray::number(number) + " = 1;\n";
    home.write("home/src/app.ts", text);
    commit(home);
}

QQuickItem *panel(const Desk &desk)
{
    QQuickItem *found = desk.item("changes");
    return found && found->isVisible() ? found : nullptr;
}

QQuickItem *part(const Desk &desk, const char *name)
{
    QQuickItem *found = panel(desk) ? Desk::in(panel(desk), name) : nullptr;
    return found && found->isVisible() ? found : nullptr;
}

QString note(const Desk &desk)
{
    return part(desk, "changesNote") ? part(desk, "changesNote")->property("text").toString() : QString();
}

ChangesModel *model(const Desk &desk)
{
    return desk.item("changesList")->property("model").value<ChangesModel *>();
}

/// The rows, each as a word: files with their numbers, lines with their sign.
QStringList rows(const Desk &desk)
{
    QStringList told;
    for (const ChangesModel::Row &row : model(desk)->rows()) {
        const QString number = QString::number(row.number);
        switch (row.kind) {
        case ChangesModel::Kind::File:
            told += QStringLiteral("%1 +%2 -%3 %4").arg(row.path).arg(row.added).arg(row.removed).arg(row.text).trimmed();
            break;
        case ChangesModel::Kind::Added:
            told += u'+' + number + u' ' + row.text;
            break;
        case ChangesModel::Kind::Removed:
            told += u'-' + number + u' ' + row.text;
            break;
        case ChangesModel::Kind::Note:
            told += QStringLiteral("note ") + row.text;
            break;
        case ChangesModel::Kind::Cut:
            told += row.text;
            break;
        default:
            break;
        }
    }
    return told;
}

/// The first or the second of the two views.
QQuickItem *choice(const Desk &desk, qsizetype which)
{
    QList<QQuickItem *> choices = desk.all("choice");
    choices.removeIf([](const QQuickItem *one) { return !one->isVisible(); });
    return choices.value(which);
}

QQuickItem *lineWith(const Desk &desk, const QString &text)
{
    for (QQuickItem *line : desk.all("changedLine")) {
        if (line->isVisible() && line->property("line").toString() == text)
            return line;
    }
    return nullptr;
}

} // namespace

/// What changed in the files, beside the session.
class ChangesTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void thePageOfClaudeCountsWhatChanged()
    {
        const Home home;
        prepare(home);
        keep(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const auto counts = [&]() -> QQuickItem * {
            QQuickItem *item = desk.item("pageChanges");
            return item && item->isVisible() ? item : nullptr;
        };
        const auto numbers = [&] {
            QStringList told;
            if (counts()) {
                const QList<QQuickItem *> texts = counts()->findChildren<QQuickItem *>();
                for (const QQuickItem *text : texts) {
                    if (text->isVisible() && !text->property("text").toString().isEmpty())
                        told += text->property("text").toString().remove(QChar(0x200e));
                }
            }
            return told;
        };
        home.write("home/src/new.ts", "one\ntwo\n");
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QTRY_COMPARE(numbers(), QStringList({QStringLiteral("Files: 1"), QStringLiteral("+2")}));
        // While it works, it counts again and again.
        type(desk, QStringLiteral("busy"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("status busy")));
        home.write("home/src/app.ts", "all is gone\n");
        QTRY_COMPARE_WITH_TIMEOUT(numbers(), QStringList({QStringLiteral("Files: 2"), QStringLiteral("+3"), QStringLiteral("\u221240")}), 9000);
        // A press shows them. Beside them, the page is too narrow for the numbers.
        QVERIFY(!panel(desk));
        desk.settle(counts());
        desk.click(counts());
        QTRY_VERIFY(panel(desk));
        QTRY_VERIFY(!counts());
        desk.press(KeyG, Both);
        QTRY_VERIFY(!panel(desk));
        QTRY_VERIFY(counts());
        // Without Claude, it is a session like any other.
        type(desk, QStringLiteral("quit"));
        QTRY_VERIFY(!counts());
    }

    void theChangesStandBesideTheSession()
    {
        const Home home;
        prepare(home);
        keep(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const double whole = desk.panel(desk.workspace->focused())->width();
        desk.press(KeyG, Both);
        QVERIFY(panel(desk));
        QVERIFY(part(desk, "changesList")->hasActiveFocus());
        QTRY_VERIFY(desk.panel(desk.workspace->focused())->width() < whole * 0.7);
        QTRY_COMPARE(note(desk), QStringLiteral("Nothing has changed since the last commit."));
        // Without Claude there is no other view.
        QVERIFY(!part(desk, "changesSince"));
        // It follows what happens in the folder.
        QByteArray text = home.read("home/src/app.ts");
        text.replace("const line3 = 1;", "const line3 = 'مرحبا';");
        home.write("home/src/app.ts", text);
        home.write("home/src/ملف.md", "# عنوان\n");
        QTRY_COMPARE(rows(desk),
                     QStringList({QStringLiteral("src/app.ts +1 -1"), QStringLiteral("-3 const line3 = 1;"),
                                  QStringLiteral("+3 const line3 = 'مرحبا';"), QStringLiteral("src/ملف.md +1 -0 new"),
                                  QStringLiteral("+1 # عنوان")}));
        QCOMPARE(note(desk), QString());
        // Code starts on the left, whatever it holds.
        QTRY_VERIFY(lineWith(desk, QStringLiteral("# عنوان")));
        QQuickItem *arabic = Desk::in(lineWith(desk, QStringLiteral("# عنوان")), "lineText");
        QVERIFY(arabic->property("text").toString().startsWith(QChar(0x200e)));
        QCOMPARE(arabic->property("horizontalAlignment").toInt(), int(Qt::AlignLeft));
        QCOMPARE(arabic->property("font").value<QFont>().families().constFirst(), QStringLiteral("IBM Plex Mono"));
        // A file can be closed and opened, with the mouse and with the keys.
        const auto file = [&] { return desk.all("changedFile").constFirst(); };
        desk.click(file());
        QTRY_COMPARE(rows(desk).size(), 3);
        desk.press(57, {}, Qt::Key_Space, QStringLiteral(" "));
        QTRY_COMPARE(rows(desk).size(), 5);
        desk.press(108, {}, Qt::Key_Down);
        desk.press(KeyC, Qt::ControlModifier, Qt::Key_C);
        QCOMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("const line1 = 1;"));
        escape(desk);
        QVERIFY(!panel(desk));
        QVERIFY(desk.view->hasActiveFocus());
        desk.press(KeyG, Both);
        QVERIFY(panel(desk));
        desk.click(part(desk, "closeChanges"));
        QVERIFY(!panel(desk));
    }

    void codeHasColoursWhereItChanged()
    {
        const Home home;
        prepare(home);
        keep(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const QString changed = QStringLiteral("  const  c = '<'; // 3");
        QByteArray text = home.read("home/src/app.ts");
        text.replace("const line3 = 1;", changed.toUtf8());
        home.write("home/src/app.ts", text);
        desk.press(KeyG, Both);
        QTRY_VERIFY(lineWith(desk, changed));
        const QQuickItem *line = Desk::in(lineWith(desk, changed), "lineText");
        static const QRegularExpression part(QStringLiteral("<font color=\"(#[0-9a-f]{6})\">(.*?)</font>"));
        QStringList parts;
        QSet<QString> colours{line->property("color").value<QColor>().name()};
        for (const QRegularExpressionMatch &match : part.globalMatch(line->property("text").toString())) {
            parts += match.captured(2);
            colours += match.captured(1);
        }
        QCOMPARE(parts, QStringList({QStringLiteral("const"), QStringLiteral("'&lt;'"), QStringLiteral("// 3")}));
        QCOMPARE(colours.size(), 4);
        // What stayed is quiet.
        const QString stayed = QStringLiteral("const line2 = 1;");
        QTRY_VERIFY(lineWith(desk, stayed));
        const QQuickItem *quiet = Desk::in(lineWith(desk, stayed), "lineText");
        QVERIFY(!quiet->property("text").toString().contains(u'<'));
        // No blank is lost: all letters are as wide as each other.
        const auto each = [](const QQuickItem *item, const QString &letters) {
            return item->property("contentWidth").toDouble() / static_cast<double>(letters.size());
        };
        QVERIFY2(std::abs(each(line, changed) - each(quiet, stayed)) < 0.1,
                 qPrintable(QStringLiteral("%1 %2").arg(each(line, changed)).arg(each(quiet, stayed))));
    }

    void itLooksBackToTheBeginningOfTheConversation()
    {
        const Home home;
        prepare(home);
        keep(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("status idle")));
        QTRY_VERIFY(desk.workspace->desk().conversation(static_cast<quint32>(desk.workspace->focused())).known);
        desk.press(KeyG, Both);
        QTRY_VERIFY(part(desk, "changesSince"));
        desk.click(choice(desk, 1));
        QTRY_VERIFY(note(desk).contains(QStringLiteral("has not saved")));
        // Everything in its head has room.
        for (const char *name : {"changesSince", "closeChanges"}) {
            const QRectF area = part(desk, name)->mapRectToItem(panel(desk), part(desk, name)->boundingRect());
            QVERIFY2(panel(desk)->boundingRect().contains(area), name);
        }
        // It began now. What was committed since then still counts.
        QTest::qWait(1100);
        const QString now = QDateTime::currentDateTimeUtc().toString(QStringLiteral("yyyy-MM-ddTHH:mm:ss.zzz")) + u'Z';
        home.write(QByteArray("home/.claude/projects/x/") + Id + ".jsonl",
                   "{\"type\":\"user\",\"timestamp\":\"" + now.toUtf8() + "\",\"message\":{\"content\":\"x\"}}\n");
        QTRY_COMPARE(note(desk), QStringLiteral("Nothing has changed since the conversation began."));
        QTest::qWait(1100);
        home.write("home/src/new.ts", "one\n");
        commit(home);
        QTRY_COMPARE(rows(desk), QStringList({QStringLiteral("src/new.ts +1 -0 new"), QStringLiteral("+1 one")}));
        desk.click(choice(desk, 0));
        QTRY_COMPARE(note(desk), QStringLiteral("Nothing has changed since the last commit."));
        // Only one page stands there.
        desk.press(KeyL, Both);
        QVERIFY(!panel(desk));
        QVERIFY(desk.item("reading")->isVisible());
        desk.press(KeyG, Both);
        QVERIFY(panel(desk));
        QVERIFY(!desk.item("reading")->isVisible());
    }

    void notesOnLinesGoIntoTheMessage()
    {
        const Home home;
        prepare(home);
        keep(home);
        QByteArray text = home.read("home/src/app.ts");
        text.replace("const line3 = 1;\nconst line4 = 1;", "const line3 = 3;\nconst line4 = 4;");
        home.write("home/src/app.ts", text);
        const Desk desk;
        QVERIFY(ready(desk));
        desk.press(KeyG, Both);
        QTRY_VERIFY(lineWith(desk, QStringLiteral("const line3 = 3;")));
        // Without Claude, nobody would read a note.
        desk.click(lineWith(desk, QStringLiteral("const line3 = 3;")));
        QVERIFY(!part(desk, "noteText"));
        desk.click(desk.view);
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("status idle")));
        QTRY_VERIFY(part(desk, "changesSince"));

        // Over two lines, from below.
        desk.settle(lineWith(desk, QStringLiteral("const line4 = 4;")));
        const QPoint last = Desk::centre(lineWith(desk, QStringLiteral("const line4 = 4;")));
        const QPoint first = Desk::centre(lineWith(desk, QStringLiteral("const line3 = 3;")));
        desk.drag(last, first);
        QTRY_VERIFY(part(desk, "noteText"));
        QVERIFY(part(desk, "noteText")->hasActiveFocus());
        QCOMPARE(part(desk, "notePlace")->property("text").toString().remove(QChar(0x200e)), QStringLiteral("src/app.ts:3-4"));
        for (const QChar one : QStringLiteral("server أفضل اسمًا"))
            desk.press(0, {}, Qt::Key_unknown, one);
        // It begins in English and is Arabic all the same.
        auto *field = part(desk, "noteText")->property("textDocument").value<QQuickTextDocument *>();
        QTRY_COMPARE(field->textDocument()->firstBlock().blockFormat().layoutDirection(), Qt::RightToLeft);
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY(!part(desk, "noteText"));
        QTRY_VERIFY(rows(desk).contains(QStringLiteral("note server أفضل اسمًا")));
        QCOMPARE(rows(desk).indexOf(QStringLiteral("note server أفضل اسمًا")),
                 rows(desk).indexOf(QStringLiteral("+4 const line4 = 4;")) + 1);

        // One with the keys. Going away keeps what was written.
        desk.press(108, {}, Qt::Key_Down);
        desk.click(lineWith(desk, QStringLiteral("const line4 = 1;")));
        QTRY_VERIFY(part(desk, "noteText"));
        desk.press(0, {}, Qt::Key_X, QStringLiteral("x"));
        escape(desk);
        QTRY_VERIFY(!part(desk, "noteText"));
        QVERIFY(panel(desk));
        QTRY_VERIFY(rows(desk).contains(QStringLiteral("note x")));
        // It can be written anew, and thrown away.
        const auto note = [&](const QString &words) -> QQuickItem * {
            for (QQuickItem *row : desk.all("changeNote")) {
                if (row->isVisible() && row->property("line").toString() == words)
                    return row;
            }
            return nullptr;
        };
        QTRY_VERIFY(note(QStringLiteral("x")));
        desk.click(note(QStringLiteral("x")));
        QTRY_VERIFY(part(desk, "noteText"));
        desk.press(0, {}, Qt::Key_Y, QStringLiteral("y"));
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY(note(QStringLiteral("xy")));
        desk.click(Desk::in(note(QStringLiteral("xy")), "removeNote"));
        QTRY_VERIFY(!rows(desk).contains(QStringLiteral("note xy")));
        QVERIFY(desk.workspace->hasDraft(desk.workspace->focused()));

        // They wait, whatever happens to the panel and the file.
        escape(desk);
        QVERIFY(!panel(desk));
        text.replace("const line3 = 3;\n", "");
        home.write("home/src/app.ts", text);
        desk.press(KeyG, Both);
        QTRY_VERIFY(note(QStringLiteral("server أفضل اسمًا")));

        // The person reads them before they are sent.
        QTRY_VERIFY(part(desk, "useNotes"));
        desk.click(part(desk, "useNotes"));
        const auto *writing = desk.item("writingText");
        QTRY_VERIFY(writing->isVisible());
        QCOMPARE(writing->property("text").toString(),
                 QStringLiteral("src/app.ts:3-4\n+ const line3 = 3;\n+ const line4 = 4;\nserver أفضل اسمًا\n"));
        QTRY_VERIFY(writing->hasActiveFocus());
        QTRY_VERIFY(!rows(desk).contains(QStringLiteral("note server أفضل اسمًا")));
        QVERIFY(!part(desk, "useNotes"));
        QVERIFY(!QFile::exists(home.path("home/entered")) || !home.read("home/entered").contains("server"));
    }

    void inANarrowWindowTheNotesGoTooAndComeOnce()
    {
        const Home home;
        prepare(home);
        keep(home);
        home.write("home/src/new.ts", "one\ntwo\n");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("status idle")));
        desk.window->resize(800, 700);
        desk.press(KeyG, Both);
        QTRY_VERIFY(part(desk, "changesSince") && lineWith(desk, QStringLiteral("two")));
        // With the keys alone: down to the lines, both of them.
        desk.press(108, {}, Qt::Key_Down);
        desk.press(108, Qt::ShiftModifier, Qt::Key_Down);
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY(part(desk, "noteText"));
        QVERIFY(part(desk, "notePlace")->property("text").toString().endsWith(QStringLiteral("new.ts:1-2")));
        desk.press(0, {}, Qt::Key_A, QStringLiteral("a"));
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY(part(desk, "useNotes"));
        desk.click(part(desk, "useNotes"));
        QTRY_VERIFY(!panel(desk));
        const auto *writing = desk.item("writingText");
        QTRY_VERIFY(writing->isVisible() && writing->hasActiveFocus());
        QCOMPARE(writing->property("text").toString(), QStringLiteral("src/new.ts:1-2\n+ one\n+ two\na\n"));
        desk.press(KeyG, Both);
        QTRY_VERIFY(rows(desk).contains(QStringLiteral("+2 two")));
        QVERIFY(!rows(desk).contains(QStringLiteral("note a")));
    }

    void withoutGitItSaysSo()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        desk.press(KeyG, Both);
        QTRY_VERIFY(note(desk).contains(QStringLiteral("not kept by Git")));
        // It follows the session into another folder.
        QVERIFY(QDir().mkpath(home.path("home/project")));
        QProcess::execute(QStringLiteral("git"), {QStringLiteral("init"), QStringLiteral("-q"), home.path("home/project")});
        desk.click(desk.view);
        type(desk, QStringLiteral("cd project"));
        QTRY_VERIFY(note(desk).contains(QStringLiteral("Nothing has changed")));
        // A session elsewhere has nothing to do with it.
        desk.press(KeyT, Both);
        QTRY_VERIFY(!panel(desk));
    }
};

QTEST_MAIN(ChangesTest)
#include "tst_changes.moc"
