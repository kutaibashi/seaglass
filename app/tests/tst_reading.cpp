#include <QClipboard>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMimeData>
#include <QQuickTextDocument>
#include <QTest>
#include <QTextBlock>
#include <QTextDocument>
#include <QTextTable>

#include "bash.h"

namespace {

constexpr quint32 KeyL = 38;
constexpr quint32 KeyP = 25;
constexpr quint32 KeyM = 50;
constexpr quint32 KeyC = 46;

/// Says something in the conversation of the made-up Claude Code.
void say(const Home &home, const char *who, const QString &text, const char *id = Id)
{
    const QString path = home.path("home/.claude/projects/x/") + QLatin1StringView(id) + QStringLiteral(".jsonl");
    QDir().mkpath(QFileInfo(path).path());
    QFile file(path);
    QVERIFY(file.open(QFile::Append));
    const QJsonObject words{{QStringLiteral("type"), QStringLiteral("text")}, {QStringLiteral("text"), text}};
    const QJsonObject line{
        {QStringLiteral("type"), QLatin1StringView(who)},
        {QStringLiteral("timestamp"), QStringLiteral("2026-12-20T10:00:00.000Z")},
        {QStringLiteral("cwd"), home.path("home")},
        {QStringLiteral("message"), QJsonObject{{QStringLiteral("content"), QJsonArray{words}}}},
    };
    file.write(QJsonDocument(line).toJson(QJsonDocument::Compact) + '\n');
}

void answer(const Home &home, const QString &question, const QString &reply, const char *id = Id)
{
    say(home, "user", question, id);
    say(home, "assistant", reply, id);
}

QQuickItem *reading(const Desk &desk)
{
    QQuickItem *found = desk.item("reading");
    return found && found->isVisible() ? found : nullptr;
}

QQuickItem *part(const Desk &desk, const char *name)
{
    QQuickItem *found = reading(desk) ? Desk::in(reading(desk), name) : nullptr;
    return found && found->isVisible() ? found : nullptr;
}

QQuickItem *field(const Desk &desk) { return part(desk, "readingText"); }

QTextDocument *document(const Desk &desk)
{
    auto *held = field(desk)->property("textDocument").value<QQuickTextDocument *>();
    return held->textDocument();
}

/// The words on the page, without the marks that keep them in order.
QString words(const Desk &desk)
{
    if (!field(desk))
        return {};
    static const QRegularExpression marks(QStringLiteral("[\u2066-\u2069\u200e]"));
    return document(desk)->toPlainText().remove(marks).trimmed();
}

QString textOf(const Desk &desk, const char *name)
{
    return part(desk, name) ? part(desk, name)->property("text").toString().remove(QChar(0x200e)) : QString();
}

double place(const Desk &desk) { return part(desk, "readingPage")->property("contentY").toDouble(); }

QRectF at(const Desk &desk, const QString &text)
{
    const QTextCursor found = document(desk)->find(text);
    QRectF area;
    QMetaObject::invokeMethod(field(desk), "positionToRectangle", Q_RETURN_ARG(QRectF, area),
                              Q_ARG(int, found.selectionStart()));
    return area;
}

QPoint inWindow(const Desk &desk, const QString &text)
{
    const QRectF area = at(desk, text);
    // The place before a letter is at its side, so this is a little inside.
    return field(desk)->mapToScene(QPointF(area.x() + 6, area.center().y())).toPoint();
}

void escape(const Desk &desk) { desk.press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b")); }

void runClaude(const Desk &desk)
{
    QVERIFY(ready(desk));
    type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
    const int session = desk.workspace->focused();
    QVERIFY(Desk::shows(desk.viewOf(session), QStringLiteral("status idle")));
    QTRY_VERIFY(desk.workspace->desk().conversation(static_cast<quint32>(session)).known);
}

/// A window whose Claude Code has said something, with the page open.
struct Open
{
    explicit Open(const QString &reply)
    {
        prepare(home);
        answer(home, QStringLiteral("a question"), reply);
        desk = std::make_unique<Desk>();
        runClaude(*desk);
        desk->press(KeyL, Both);
        ready = QTest::qWaitFor([&] { return !words(*desk).isEmpty(); }, 5000);
    }
    Home home;
    std::unique_ptr<Desk> desk;
    bool ready = false;
};

QString manyLines(const QString &name)
{
    QString text;
    for (int line = 0; line < 120; ++line)
        text += name + u' ' + QString::number(line) + QStringLiteral("\n\n");
    return text;
}

} // namespace

class ReadingTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void init() { QGuiApplication::clipboard()->clear(); }

    void itOpensBesideTheSession()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        desk.press(KeyL, Both);
        QVERIFY(!reading(desk));
        QTRY_VERIFY(desk.item("advice")->isVisible());
        QVERIFY(desk.item("adviceText")->property("text").toString().contains(QStringLiteral("Claude Code")));
        desk.click(desk.item("adviceSeen"));
        runClaude(desk);
        const int session = desk.workspace->focused();
        const double width = desk.panel(session)->width();
        desk.press(KeyL, Both);
        QVERIFY(reading(desk));
        // Nothing was saved yet, and it says so.
        QTRY_VERIFY(textOf(desk, "readingNote").contains(QStringLiteral("saved")));
        QVERIFY(words(desk).isEmpty());
        const QRectF area = reading(desk)->mapRectToScene(reading(desk)->boundingRect());
        const QQuickItem *panel = desk.panel(session);
        QVERIFY(area.left() >= panel->mapRectToScene(panel->boundingRect()).right());
        QVERIFY(area.right() <= desk.window->width());
        QVERIFY(panel->width() < width - 200);
        // It comes by itself.
        answer(home, QStringLiteral("ما الحال؟"), QStringLiteral("كل شيء **يعمل**."));
        QTRY_COMPARE(words(desk), QStringLiteral("كل شيء يعمل."));
        QVERIFY(textOf(desk, "readingQuestion").contains(QStringLiteral("ما الحال؟")));
        QCOMPARE(textOf(desk, "readingNote"), QString());
        escape(desk);
        QVERIFY(!reading(desk));
        QVERIFY(desk.viewOf(session)->hasActiveFocus());
        QCOMPARE(desk.panel(session)->width(), width);
        // The same keys open it, take the keyboard there, and close it.
        desk.press(KeyL, Both);
        QVERIFY(field(desk)->hasActiveFocus());
        desk.click(desk.viewOf(session));
        QVERIFY(desk.viewOf(session)->hasActiveFocus() && reading(desk));
        desk.press(KeyL, Both);
        QVERIFY(field(desk)->hasActiveFocus());
        desk.press(KeyL, Both);
        QVERIFY(!reading(desk));
    }

    void earlierRepliesAreOneStepBack()
    {
        const Open open(QStringLiteral("first"));
        QVERIFY(open.ready);
        const Desk &desk = *open.desk;
        QTRY_VERIFY(!part(desk, "olderReply")->isEnabled());
        QVERIFY(!part(desk, "newerReply")->isEnabled());
        answer(open.home, QStringLiteral("two"), QStringLiteral("second"));
        answer(open.home, QStringLiteral("three"), QStringLiteral("third"));
        QTRY_COMPARE(words(desk), QStringLiteral("third"));
        desk.click(part(desk, "olderReply"));
        QTRY_COMPARE(words(desk), QStringLiteral("second"));
        QVERIFY(textOf(desk, "readingQuestion").contains(QStringLiteral("two")));
        QTRY_VERIFY(part(desk, "olderReply")->isEnabled());
        // The keys of a browser do it, too.
        desk.press(105, Qt::AltModifier, Qt::Key_Left);
        QTRY_COMPARE(words(desk), QStringLiteral("first"));
        QTRY_VERIFY(!part(desk, "olderReply")->isEnabled());
        // Somebody who went back stays there.
        answer(open.home, QStringLiteral("four"), QStringLiteral("fourth"));
        QTest::qWait(1500);
        QCOMPARE(words(desk), QStringLiteral("first"));
        desk.press(106, Qt::AltModifier, Qt::Key_Right);
        QTRY_COMPARE(words(desk), QStringLiteral("second"));
        desk.click(part(desk, "newerReply"));
        desk.click(part(desk, "newerReply"));
        QTRY_COMPARE(words(desk), QStringLiteral("fourth"));
        QVERIFY(!part(desk, "newerReply")->isEnabled());
    }

    void itStaysWhereThePersonReads()
    {
        const Open open(manyLines(QStringLiteral("line")));
        QVERIFY(open.ready);
        const Desk &desk = *open.desk;
        QCOMPARE(place(desk), 0.0);
        desk.press(109, {}, Qt::Key_PageDown);
        const double before = place(desk);
        QVERIFY(before > 100);
        // More of the same reply.
        say(open.home, "assistant", QStringLiteral("and the end"));
        QTRY_VERIFY(words(desk).endsWith(QStringLiteral("and the end")));
        QCOMPARE(place(desk), before);
        QVERIFY(!part(desk, "newestReply"));
        // Another one.
        answer(open.home, QStringLiteral("two"), QStringLiteral("second"));
        QTRY_VERIFY(part(desk, "newestReply"));
        QVERIFY(words(desk).startsWith(QStringLiteral("line 0")));
        QCOMPARE(place(desk), before);
        desk.click(part(desk, "newestReply"));
        QCOMPARE(words(desk), QStringLiteral("second"));
        QCOMPARE(place(desk), 0.0);
        QVERIFY(!part(desk, "newestReply"));
        // The keys reach both ends of a page.
        desk.press(105, Qt::AltModifier, Qt::Key_Left);
        QTRY_VERIFY(words(desk).startsWith(QStringLiteral("line 0")));
        desk.press(107, {}, Qt::Key_End);
        QVERIFY(place(desk) > before);
        desk.press(102, {}, Qt::Key_Home);
        QCOMPARE(place(desk), 0.0);
    }

    void aSelectionIsNotLost()
    {
        const Open open(QStringLiteral("one two"));
        QVERIFY(open.ready);
        const Desk &desk = *open.desk;
        QMetaObject::invokeMethod(field(desk), "select", Q_ARG(int, 0), Q_ARG(int, 3));
        answer(open.home, QStringLiteral("two"), QStringLiteral("second"));
        QTest::qWait(1500);
        QCOMPARE(field(desk)->property("selectedText").toString(), QStringLiteral("one"));
        QMetaObject::invokeMethod(field(desk), "deselect");
        QTRY_COMPARE(words(desk), QStringLiteral("second"));
    }

    void everyParagraphHasItsSide()
    {
        const Open open(QStringLiteral("أصلحت الملف `src/a.ts` وشغّلت الاختبارات.\n\nAll of them pass.\n\n"
                                       "```sh\nnpm test\n```\n\n- أول الأمر\n- `npm run build`\n"));
        QVERIFY(open.ready);
        const Desk &desk = *open.desk;
        const double middle = field(desk)->width() / 2;
        QVERIFY(at(desk, QStringLiteral("أصلحت")).x() > middle);
        QVERIFY(at(desk, QStringLiteral("All")).x() < middle);
        QVERIFY(at(desk, QStringLiteral("npm test")).x() < middle);
        QVERIFY(at(desk, QStringLiteral("أول")).x() > middle);
        // An item that is only code stands with its list.
        QVERIFY(at(desk, QStringLiteral("npm run")).x() > middle);
        const QList<QQuickItem *> signs = desk.all("itemSign");
        QCOMPARE(signs.size(), 2);
        for (const QQuickItem *sign : signs)
            QVERIFY(sign->mapToItem(field(desk), QPointF()).x() > at(desk, QStringLiteral("أول")).right());
    }

    void aTableIsRealAndCopiesAsPlainText()
    {
        const Open open(QStringLiteral("## النتيجة\n\n| الملف | الحال |\n|---|---|\n| `a.ts` | تم إصلاحه |\n| b.ts | بقي كما هو |\n\n"
                                       "- أصلحت **ملفين**\n- شغّلت `npm test`\n\n<b>x</b> ![صورة](https://a.b/x.png)\n"));
        QVERIFY(open.ready);
        const Desk &desk = *open.desk;
        QList<QTextTable *> tables;
        for (QTextFrame *frame : document(desk)->rootFrame()->childFrames()) {
            if (auto *table = qobject_cast<QTextTable *>(frame))
                tables += table;
        }
        QCOMPARE(tables.size(), 1);
        QCOMPARE(tables[0]->rows(), 3);
        QCOMPARE(tables[0]->columns(), 2);
        // Its first column is the one on the right.
        QVERIFY(at(desk, QStringLiteral("الملف")).x() > at(desk, QStringLiteral("الحال")).x());
        // No picture is loaded and no HTML acts.
        for (QTextBlock block = document(desk)->begin(); block.isValid(); block = block.next()) {
            for (auto piece = block.begin(); !piece.atEnd(); ++piece)
                QVERIFY(!piece.fragment().charFormat().isImageFormat());
        }
        const QString plain = QStringLiteral("النتيجة\n\nالملف\tالحال\na.ts\tتم إصلاحه\nb.ts\tبقي كما هو\n\n"
                                             "• أصلحت ملفين\n• شغّلت npm test\n\n<b>x</b> صورة");
        for (const Qt::KeyboardModifiers held : {Qt::KeyboardModifiers(Qt::ControlModifier), Both}) {
            QGuiApplication::clipboard()->clear();
            desk.press(30, Qt::ControlModifier, Qt::Key_A);
            desk.press(KeyC, held, Qt::Key_C);
            QCOMPARE(QGuiApplication::clipboard()->text(), plain);
            QVERIFY(!QGuiApplication::clipboard()->mimeData()->hasHtml());
        }
        // A part is a part.
        QTextCursor found = document(desk)->find(QStringLiteral("ملفين"));
        QMetaObject::invokeMethod(field(desk), "select", Q_ARG(int, found.selectionStart()), Q_ARG(int, found.selectionEnd()));
        desk.press(KeyC, Qt::ControlModifier, Qt::Key_C);
        QCOMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("ملفين"));
    }

    void codeHasACopyButton()
    {
        const Open open(QStringLiteral("One:\n\n```sh\ncd a\n\tnpm test\n```\n\nTwo:\n\n```\nمرحبا()\n```\n"));
        QVERIFY(open.ready);
        const Desk &desk = *open.desk;
        QTRY_COMPARE(desk.all("copyCode").size(), 2);
        desk.click(desk.all("copyCode")[0]);
        QCOMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("cd a\n\tnpm test"));
        desk.click(desk.all("copyCode")[1]);
        QCOMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("مرحبا()"));
        // It stands in the upper corner of its code.
        const QQuickItem *button = desk.all("copyCode")[0];
        const double top = button->mapToItem(field(desk), QPointF()).y();
        const QRectF code = at(desk, QStringLiteral("cd a"));
        QVERIFY(std::abs(top - code.top()) < 24);
    }

    void aLinkIsShownBeforeItOpens()
    {
        const Open open(QStringLiteral("Docs: [here](https://example.com/docs)\n\nBank: [https://bank.com](https://evil.example/x)\n\n"
                                       "File: [it](a.txt:3)\n\nGone: [none](b.txt)\n"));
        QVERIFY(open.ready);
        const Desk &desk = *open.desk;
        QTest::mouseMove(desk.window, inWindow(desk, QStringLiteral("here")));
        QTRY_VERIFY(textOf(desk, "linkAddress").contains(QStringLiteral("https://example.com/docs")));
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, inWindow(desk, QStringLiteral("here")));
        QTRY_COMPARE(Desktop::instance().opened, QList<QUrl>{QUrl(QStringLiteral("https://example.com/docs"))});
        // This one says another address than its own.
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, inWindow(desk, QStringLiteral("https://bank")));
        QTRY_VERIFY(part(desk, "linkQuestion"));
        QVERIFY(textOf(desk, "linkAsked").contains(QStringLiteral("https://evil.example/x")));
        QCOMPARE(Desktop::instance().opened.size(), 1);
        escape(desk);
        QVERIFY(!part(desk, "linkQuestion") && reading(desk));
        QCOMPARE(Desktop::instance().opened.size(), 1);
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, inWindow(desk, QStringLiteral("https://bank")));
        QTRY_VERIFY(part(desk, "openLink"));
        desk.click(part(desk, "openLink"));
        QCOMPARE(Desktop::instance().opened.size(), 2);
        QVERIFY(field(desk)->hasActiveFocus());
        // Files are looked for where the conversation is.
        open.home.write("home/a.txt", "x");
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, inWindow(desk, QStringLiteral("it")));
        QTRY_VERIFY(open.home.read("edited").endsWith("home/a.txt:3"));
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, inWindow(desk, QStringLiteral("none")));
        QTRY_VERIFY(desk.item("advice")->isVisible());
        QVERIFY(desk.item("adviceText")->property("text").toString().contains(QStringLiteral("b.txt")));
    }

    void itBelongsToItsSession()
    {
        const Open open(QStringLiteral("first"));
        QVERIFY(open.ready);
        const Desk &desk = *open.desk;
        const int session = desk.workspace->focused();
        desk.press(KeyT, Both);
        QVERIFY(ready(desk));
        QVERIFY(!reading(desk));
        desk.workspace->show(session);
        QTRY_VERIFY(reading(desk));
        QCOMPARE(words(desk), QStringLiteral("first"));
        // It can be read after Claude Code has ended.
        type(desk, QStringLiteral("quit"));
        QVERIFY(ready(desk));
        escape(desk);
        desk.click(part(desk, "closeReading"));
        QVERIFY(!reading(desk));
        desk.press(KeyL, Both);
        QTRY_COMPARE(words(desk), QStringLiteral("first"));
        desk.workspace->close(session);
        QTRY_VERIFY(!reading(desk));
    }

    void thePaletteOpensAConversationInIt()
    {
        const Home home;
        prepare(home);
        const char *other = "00000000-0000-4000-8000-000000000001";
        answer(home, QStringLiteral("أصلح الخادم"), QStringLiteral("عاد الخادم إلى العمل"), other);
        const Desk desk;
        QVERIFY(ready(desk));
        const int session = desk.workspace->focused();
        desk.press(KeyP, Both);
        write(desk, QStringLiteral("الخادم"));
        QTRY_COMPARE(desk.all("found").size(), 1);
        QTRY_COMPARE(desk.all("deed").size(), 2);
        QCOMPARE(desk.all("deed").last()->property("text").toString(), QStringLiteral("Only read it"));
        desk.press(KeyEnter, Qt::ControlModifier, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_COMPARE(words(desk), QStringLiteral("عاد الخادم إلى العمل"));
        QVERIFY(field(desk)->hasActiveFocus());
        // No session was opened for it, and nothing was typed.
        QCOMPARE(desk.workspace->focused(), session);
        QCOMPARE(desk.workspace->shown().size(), 1);
        // The session became narrower, so Bash writes its prompt again.
        QTRY_COMPARE(textRows(desk.view).last(), QStringLiteral("me>"));
        escape(desk);
        QVERIFY(!reading(desk));
    }

    void whatOneAskedIsListedAndOpensItsReply()
    {
        const Home home;
        prepare(home);
        answer(home, QStringLiteral("أصلح الخادم"), QStringLiteral("عاد الخادم إلى العمل"));
        answer(home, QStringLiteral("and the header"), QStringLiteral("The header is fixed"));
        say(home, "user", QStringLiteral("now the footer"));
        const Desk desk;
        QVERIFY(ready(desk));
        const auto list = [&]() -> QQuickItem * {
            QQuickItem *found = desk.item("messages");
            return found && found->isVisible() ? found : nullptr;
        };
        // Without Claude there is nothing to list.
        desk.press(KeyM, Both);
        QVERIFY(!list());
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("status idle")));
        QTRY_VERIFY(desk.workspace->runsClaude(desk.workspace->focused()));
        const double wide = desk.view->width();
        desk.press(KeyM, Both);
        QVERIFY(list() && list()->hasActiveFocus());
        const auto said = [&] {
            QStringList told;
            for (const QQuickItem *text : desk.all("messageText"))
                told += text->property("text").toString().remove(QChar(0x200e)).remove(QChar(0x200f));
            return told;
        };
        QTRY_COMPARE(said(), QStringList({QStringLiteral("now the footer"), QStringLiteral("and the header"), QStringLiteral("أصلح الخادم")}));
        // The text makes room for it.
        QTRY_VERIFY(desk.view->width() < wide - 300);
        const auto left = [&](const QQuickItem *item) { return item->mapToScene({0, 0}).x(); };
        QVERIFY(left(list()) > left(desk.view) + desk.view->width());
        desk.press(108, {}, Qt::Key_Down);
        desk.press(108, {}, Qt::Key_Down);
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_COMPARE(words(desk), QStringLiteral("عاد الخادم إلى العمل"));
        // One that has no reply yet shows the newest there is.
        QQuickItem *newest = desk.all("messageText").constFirst();
        desk.settle(newest);
        desk.click(newest);
        QTRY_COMPARE(words(desk), QStringLiteral("The header is fixed"));
        desk.press(KeyM, Both);
        QTRY_VERIFY(!list());
        escape(desk);
        QTRY_VERIFY(!reading(desk));
        QTRY_COMPARE(desk.view->width(), wide);
        QVERIFY(desk.view->hasActiveFocus());
        // The head has a button for it.
        desk.settle(desk.item("pageMessages"));
        desk.click(desk.item("pageMessages"));
        QVERIFY(list());
        desk.press(1, {}, Qt::Key_Escape);
        QVERIFY(!list());
        QVERIFY(desk.view->hasActiveFocus());
    }

    void aMarkdownFileOpensAsAPage()
    {
        const Home home;
        prepare(home);
        home.write("home/docs/plan.md", "# الخطة\n\n- [ ] first\n\nSee [more](more.md) and [code](a.txt).\n\n"
                                            + manyLines(QStringLiteral("line")).toUtf8());
        home.write("home/docs/more.md", "The rest");
        home.write("home/docs/a.txt", "x");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo docs/plan.md docs/a.txt docs/plan.md:3"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\ndocs/plan.md")));
        QVERIFY(ready(desk));
        const auto click = [&](int cell) {
            const QPointF inRow = desk.view->rowAt(1)->letterOf(cell).center();
            const QPointF place = desk.view->mapToScene(inRow + QPointF(0, desk.view->cellSize().height()));
            QTest::mouseClick(desk.window, Qt::LeftButton, Qt::ControlModifier, place.toPoint());
        };
        click(3);
        QTRY_VERIFY(words(desk).startsWith(QStringLiteral("الخطة")));
        QVERIFY(field(desk)->hasActiveFocus());
        QCOMPARE(textOf(desk, "readingQuestion"), QStringLiteral("plan.md"));
        QVERIFY(!part(desk, "newerReply") && !part(desk, "olderReply")->isEnabled());
        QCOMPARE(home.read("edited"), QByteArray());
        // A change of the file shows where the person is.
        desk.press(109, {}, Qt::Key_PageDown);
        const double before = place(desk);
        QVERIFY(before > 100);
        home.write("home/docs/plan.md", "# خطة أخرى\n\nSee [more](more.md) and [code](a.txt).\n\n"
                                            + manyLines(QStringLiteral("other")).toUtf8());
        QTRY_VERIFY(words(desk).startsWith(QStringLiteral("خطة أخرى")));
        QCOMPARE(place(desk), before);
        QVERIFY(!part(desk, "newestReply"));
        // From one page to the next, and back to the same place.
        desk.press(102, {}, Qt::Key_Home);
        desk.press(108, {}, Qt::Key_Down);
        const double here = place(desk);
        QVERIFY(here > 0);
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, inWindow(desk, QStringLiteral("more")));
        QTRY_COMPARE(words(desk), QStringLiteral("The rest"));
        QCOMPARE(place(desk), 0.0);
        desk.click(part(desk, "olderReply"));
        QTRY_VERIFY(words(desk).startsWith(QStringLiteral("خطة أخرى")));
        QTRY_COMPARE(place(desk), here);
        QVERIFY(!part(desk, "olderReply")->isEnabled());
        // Other files are for the editor, and so is this one on wish.
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, inWindow(desk, QStringLiteral("code")));
        QTRY_VERIFY(home.read("edited").endsWith("docs/a.txt"));
        desk.click(part(desk, "editFile"));
        QTRY_VERIFY(home.read("edited").endsWith("docs/plan.md"));
        // Who names a line wants to change it.
        escape(desk);
        QTRY_COMPARE(textRows(desk.view).value(1), QStringLiteral("docs/plan.md docs/a.txt docs/plan.md:3"));
        click(30);
        QTRY_VERIFY(home.read("edited").endsWith("docs/plan.md:3"));
        QVERIFY(!reading(desk));
    }

    void theLookOfCodeEndsWithIt()
    {
        const Open open(QStringLiteral("- run `npm test`\n\n> a quote\n"));
        QVERIFY(open.ready);
        const QTextBlock quote = document(*open.desk)->find(QStringLiteral("quote")).block();
        QCOMPARE(quote.charFormat().background().style(), Qt::NoBrush);
    }

    void aReplyLeadsToAFileAndBack()
    {
        const Open open(QStringLiteral("The plan is in [plan](plan.md)."));
        QVERIFY(open.ready);
        const Desk &desk = *open.desk;
        QVERIFY(!part(desk, "editFile"));
        open.home.write("home/plan.md", "Do it");
        answer(open.home, QStringLiteral("two"), QStringLiteral("second [plan](plan.md)"));
        QTRY_VERIFY(words(desk).startsWith(QStringLiteral("second")));
        desk.click(part(desk, "olderReply"));
        QTRY_VERIFY(words(desk).startsWith(QStringLiteral("The plan")));
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, inWindow(desk, QStringLiteral("plan.")));
        QTRY_COMPARE(words(desk), QStringLiteral("Do it"));
        // Back to the reply it came from, not to the newest.
        desk.press(105, Qt::AltModifier, Qt::Key_Left);
        QTRY_VERIFY(words(desk).startsWith(QStringLiteral("The plan")));
        desk.press(106, Qt::AltModifier, Qt::Key_Right);
        QTRY_VERIFY(words(desk).startsWith(QStringLiteral("second")));
    }

    void aFileThatIsNoMoreIsTold()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        QMetaObject::invokeMethod(desk.item("reading"), "showFile", Q_ARG(QUrl, QUrl::fromLocalFile(home.path("home/none.md"))));
        QTRY_VERIFY(textOf(desk, "readingNote").contains(QStringLiteral("none.md")));
        home.write("home/none.md", "Here now");
        QTRY_COMPARE(words(desk), QStringLiteral("Here now"));
        QCOMPARE(textOf(desk, "readingNote"), QString());
    }

    void inANarrowWindowItLiesOverTheSession()
    {
        const Open open(QStringLiteral("first"));
        QVERIFY(open.ready);
        const Desk &desk = *open.desk;
        desk.window->resize(700, 600);
        QTRY_COMPARE(desk.window->width(), 700);
        const QQuickItem *panel = desk.panel(desk.workspace->focused());
        QTRY_COMPARE(reading(desk)->width(), panel->width());
        QCOMPARE(reading(desk)->mapToScene(QPointF()), panel->mapToScene(QPointF()));
        // The text under it must not shine through.
        QCOMPARE(reading(desk)->property("color").value<QColor>().alpha(), 255);
    }

    void inAnArabicWindowItIsOnTheLeft()
    {
        QGuiApplication::setLayoutDirection(Qt::RightToLeft);
        {
            const Open open(QStringLiteral("first"));
            QVERIFY(open.ready);
            const Desk &desk = *open.desk;
            const QQuickItem *panel = desk.panel(desk.workspace->focused());
            QTRY_VERIFY(reading(desk)->mapToScene({reading(desk)->width(), 0}).x() <= panel->mapToScene(QPointF()).x());
            // Older replies are on the right there.
            answer(open.home, QStringLiteral("two"), QStringLiteral("second"));
            QTRY_COMPARE(words(desk), QStringLiteral("second"));
            QVERIFY(part(desk, "olderReply")->mapToScene(QPointF()).x() > part(desk, "newerReply")->mapToScene(QPointF()).x());
            desk.press(106, Qt::AltModifier, Qt::Key_Right);
            QTRY_COMPARE(words(desk), QStringLiteral("first"));
        }
        QGuiApplication::setLayoutDirection(Qt::LeftToRight);
    }
};

QTEST_MAIN(ReadingTest)
#include "tst_reading.moc"
