#include <QClipboard>
#include <QDateTime>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QQmlContext>
#include <QQmlProperty>
#include <QQuickTextDocument>
#include <QRegularExpression>
#include <QTest>
#include <QTextDocument>

#include "bash.h"

namespace {

constexpr quint32 KeyA = 30;
constexpr quint32 KeyEnd = 107;
constexpr quint32 KeyDown = 108;

QString idOf(int number) { return QStringLiteral("0199c001-0000-7000-8000-%1").arg(number, 12, 10, QLatin1Char('0')); }

QByteArray lineOf(const QJsonObject &object) { return QJsonDocument(object).toJson(QJsonDocument::Compact) + '\n'; }

QString timeAt(qint64 seconds) { return QDateTime::fromSecsSinceEpoch(seconds, QTimeZone::UTC).toString(Qt::ISODateWithMs); }

/// What a Codex writes down, piece by piece.
class Record
{
public:
    explicit Record(qint64 begin)
        : m_now(begin)
    {
    }
    Record &asked(const QString &text)
    {
        event({{"type", "task_started"}});
        return item({{"type", "UserMessage"}, {"content", words(text)}});
    }
    Record &said(const QString &text) { return item({{"type", "AgentMessage"}, {"content", words(text)}}); }
    Record &ran(const QString &command, bool works = true)
    {
        return item({{"type", "CommandExecution"},
                     {"command", QJsonArray{"bash", "-lc", command}},
                     {"status", works ? "completed" : "failed"}});
    }
    Record &over(qint64 after = 1)
    {
        m_now += after;
        event({{"type", "task_complete"}, {"last_agent_message", "x"}});
        return *this;
    }
    QByteArray text() const { return m_text; }

private:
    static QJsonArray words(const QString &text) { return {QJsonObject{{"type", "text"}, {"text", text}}}; }
    Record &item(const QJsonObject &item)
    {
        event({{"type", "item_completed"}, {"item", item}});
        return *this;
    }
    void event(const QJsonObject &payload)
    {
        m_text += lineOf({{"timestamp", timeAt(m_now)}, {"type", "event_msg"}, {"payload", payload}});
    }

    qint64 m_now;
    QByteArray m_text;
};

/// A home in which Claude Code called others before.
struct Room
{
    Room() { prepare(home); }

    /// What the person wrote to Claude Code.
    void wrote(qint64 at, const QString &text, const char *id = Id) const
    {
        append(QStringLiteral("home/.claude/projects/x/") + QLatin1StringView(id) + QStringLiteral(".jsonl"),
               lineOf({{"type", "user"},
                       {"timestamp", timeAt(at)},
                       {"cwd", home.path("home")},
                       {"message", QJsonObject{{"content", text}}}}));
    }
    QString file(int number) const { return QStringLiteral("home/.codex/sessions/2027/01/01/rollout-2027-01-01T10-00-00-%1.jsonl").arg(idOf(number)); }
    /// A call to Codex, of the conversation or of another call.
    void called(int number, qint64 began, const QByteArray &talk, const char *state = "answered", int by = 0,
                const QString &folder = {}) const
    {
        append(file(number), talk);
        const QJsonArray chat{"claude", home.path("home/.claude"), Id};
        const QJsonArray other{"codex", home.path("home/.codex"), idOf(by)};
        add({{"by", by == 0 ? chat : other},
             {"to", QJsonArray{"codex", home.path("home/.codex"), idOf(number)}},
             {"file", home.path(file(number).toUtf8())},
             {"folder", folder.isEmpty() ? home.path("home") : folder},
             {"began", began},
             {"ended", began + 5},
             {"state", state}});
    }
    /// One to an AI that has deleted its conversation since.
    void calledAnother(int number, qint64 began, const char *assistant = "agy") const
    {
        const QString folder = home.path("home/elsewhere");
        add({{"by", QJsonArray{"claude", home.path("home/.claude"), Id}},
             {"to", QJsonArray{assistant, folder, idOf(number)}},
             {"file", folder + u'/' + idOf(number)},
             {"began", began},
             {"ended", began + 5},
             {"state", "answered"}});
    }
    void append(const QString &name, const QByteArray &text) const
    {
        const QString path = home.path(name.toUtf8());
        QDir().mkpath(QFileInfo(path).path());
        QFile opened(path);
        QVERIFY(opened.open(QFile::Append));
        opened.write(text);
    }
    void add(const QJsonObject &call) const { append(QStringLiteral("data/seaglass/calls"), lineOf({{"call", call}})); }

    Home home;
    const qint64 now = QDateTime::currentSecsSinceEpoch();
};

QQuickItem *panel(const Desk &desk)
{
    QQuickItem *found = desk.item("calls");
    return found && found->isVisible() ? found : nullptr;
}

/// Those in sight, from top to bottom.
QList<QQuickItem *> parts(const Desk &desk, const char *name)
{
    QList<QQuickItem *> found;
    for (QQuickItem *item : panel(desk) ? desk.all(name) : QList<QQuickItem *>()) {
        if (item->isVisible())
            found += item;
    }
    std::ranges::sort(found, {}, [](const QQuickItem *item) { return item->mapToScene(QPointF()).y(); });
    return found;
}

QQuickItem *part(const Desk &desk, const char *name)
{
    const QList<QQuickItem *> found = parts(desk, name);
    return found.isEmpty() ? nullptr : found.constFirst();
}

QString plain(QString text)
{
    static const QRegularExpression marks(QStringLiteral("[\u2066-\u2069\u200e\u200f]"));
    return text.remove(marks).trimmed();
}

QStringList texts(const Desk &desk, const char *name)
{
    QStringList texts;
    for (const QQuickItem *item : parts(desk, name))
        texts += plain(item->property("text").toString());
    return texts;
}

QString text(const Desk &desk, const char *name) { return texts(desk, name).value(0); }

/// Those beside the marks of the AIs.
QStringList numbers(const QQuickItem *called)
{
    QStringList numbers;
    const auto look = [&](const auto &self, const QQuickItem *item) -> void {
        if (item->objectName() == QLatin1StringView("callMarkNumber"))
            numbers += item->property("text").toString();
        for (const QQuickItem *child : item->childItems())
            self(self, child);
    };
    look(look, called);
    return numbers;
}

/// The words of a text that is written as a page.
QString page(QQuickItem *part)
{
    QQuickItem *field = part ? Desk::in(part, "passageText") : nullptr;
    return field ? plain(field->property("textDocument").value<QQuickTextDocument *>()->textDocument()->toPlainText()) : QString();
}

void escape(const Desk &desk) { desk.press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b")); }
void enter(const Desk &desk) { desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r")); }
void down(const Desk &desk) { desk.press(KeyDown, {}, Qt::Key_Down); }

void runClaude(const Desk &desk)
{
    QVERIFY(ready(desk));
    type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
    const int session = desk.workspace->focused();
    QVERIFY(Desk::shows(desk.viewOf(session), QStringLiteral("status idle")));
    QTRY_VERIFY(desk.workspace->desk().conversation(static_cast<quint32>(session)).known);
}

/// Opens the list with its keys.
void open(const Desk &desk)
{
    runClaude(desk);
    desk.press(KeyA, Both);
    QVERIFY(panel(desk));
}

/// Four calls at two messages: three to Codex and one to Antigravity.
void fill(const Room &room)
{
    const qint64 first = room.now - 3600;
    room.wrote(first, QStringLiteral("صمّم الغلاف"));
    room.called(1, first + 10,
                Record(first + 10).asked(QStringLiteral("Look at the cover. Is it clear?")).said(QStringLiteral("**Yes**, it is.")).over(85).text());
    room.calledAnother(2, first + 20);
    const qint64 second = room.now - 600;
    room.wrote(second, QStringLiteral("Now the background"));
    room.called(3, second + 10,
                Record(second + 10)
                    .asked(QStringLiteral("Which colour?"))
                    .said(QStringLiteral("I will look."))
                    .ran(QStringLiteral("ls covers"))
                    .ran(QStringLiteral("magick a.png"), false)
                    .said(QStringLiteral("## Blue\n\nIt is **calm**."))
                    .over(24)
                    .text());
    room.called(4, second + 20, Record(second + 20).asked(QStringLiteral("And the title?")).text(), "failed");
}

double placeOf(const Desk &desk) { return part(desk, "callTalk")->property("contentY").toDouble(); }

bool isAtEnd(const Desk &desk) { return part(desk, "callTalk")->property("atYEnd").toBool(); }

} // namespace

class CallsTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void cleanup() { QGuiApplication::setLayoutDirection(Qt::LeftToRight); }

    void theListOpensBesideItsSession()
    {
        const Room room;
        const Desk desk;
        QVERIFY(ready(desk));
        desk.press(KeyA, Both);
        QVERIFY(!panel(desk));
        QTRY_VERIFY(desk.item("advice")->isVisible());
        desk.click(desk.item("adviceSeen"));
        runClaude(desk);
        const int session = desk.workspace->focused();
        const double width = desk.panel(session)->width();
        // Without a call there is no button, and the list says so.
        QVERIFY(!Desk::in(desk.panel(session), "pageCalls")->isVisible());
        desk.press(KeyA, Both);
        QVERIFY(panel(desk));
        QTRY_VERIFY(text(desk, "callsNote").startsWith(QStringLiteral("Nobody was called")));
        const QRectF area = panel(desk)->mapRectToScene(panel(desk)->boundingRect());
        const QQuickItem *beside = desk.panel(session);
        QVERIFY(area.left() >= beside->mapRectToScene(beside->boundingRect()).right());
        QVERIFY(beside->width() < width - 200);
        escape(desk);
        QVERIFY(!panel(desk));
        QVERIFY(desk.viewOf(session)->hasActiveFocus());
        QCOMPARE(desk.panel(session)->width(), width);
        // The same keys open it, take the keyboard there, and close it.
        desk.press(KeyA, Both);
        QVERIFY(part(desk, "callsList")->hasActiveFocus());
        desk.click(desk.viewOf(session));
        QVERIFY(desk.viewOf(session)->hasActiveFocus() && panel(desk));
        desk.press(KeyA, Both);
        QVERIFY(part(desk, "callsList")->hasActiveFocus());
        desk.press(KeyA, Both);
        QVERIFY(!panel(desk));
        // There is never more than one beside a session.
        desk.press(KeyA, Both);
        desk.press(34, Both);
        QVERIFY(!panel(desk) && desk.item("changes")->isVisible());
        desk.press(KeyA, Both);
        QVERIFY(panel(desk) && !desk.item("changes")->isVisible());
    }

    void callsStandUnderTheirMessage()
    {
        const Room room;
        fill(room);
        const Desk desk;
        open(desk);
        // The newest is open, the other one is a line.
        QTRY_COMPARE(texts(desk, "callGroupTitle"), (QStringList{QStringLiteral("Now the background"), QStringLiteral("صمّم الغلاف")}));
        QCOMPARE(texts(desk, "callTitle"), (QStringList{QStringLiteral("And the title?"), QStringLiteral("Which colour?")}));
        QCOMPARE(texts(desk, "callGroupCount"), (QStringList{QString(), QStringLiteral("2 calls")}));
        QCOMPARE(texts(desk, "callText"), (QStringList{QStringLiteral("It ended without an answer."), QStringLiteral("It is calm.")}));
        QCOMPARE(texts(desk, "callTime").value(1), QStringLiteral("24 s"));
        // Nothing runs, so the marks are grey.
        for (const QQuickItem *icon : parts(desk, "callIcon"))
            QVERIFY(icon->property("rests").toBool());
        desk.click(parts(desk, "callGroup")[1]);
        QTRY_COMPARE(parts(desk, "callRow").size(), 4);
        // Without its conversation there is only its name.
        QCOMPARE(texts(desk, "callTitle").mid(2), (QStringList{QStringLiteral("Antigravity"), QStringLiteral("Look at the cover. Is it clear?").left(17)}));
        QCOMPARE(texts(desk, "callTime").value(3), QStringLiteral("1 min 25 s"));
        desk.click(parts(desk, "callGroup")[0]);
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        QCOMPARE(texts(desk, "callGroupCount"), (QStringList{QStringLiteral("2 calls"), QString()}));
        // With the keys, too.
        desk.press(102, {}, Qt::Key_Home);
        enter(desk);
        QTRY_COMPARE(parts(desk, "callRow").size(), 4);
    }

    void onlyOneOfThemCanBeListed()
    {
        const Room room;
        fill(room);
        room.calledAnother(5, room.now - 3500, "claude");
        const Desk desk;
        desk.window->resize(1600, 800);
        open(desk);
        QTRY_COMPARE(texts(desk, "callsHeading"), QStringList{QStringLiteral("Calls")});
        QTRY_COMPARE(parts(desk, "callsPick").size(), 4);
        const auto pick = [&](const char *words) -> QQuickItem * {
            for (QQuickItem *item : parts(desk, "callsPick")) {
                if (item->property("text").toString() == QLatin1StringView(words))
                    return item;
            }
            return nullptr;
        };
        QVERIFY(pick("All 5") && pick("All 5")->property("chosen").toBool());
        QVERIFY(pick("Codex 3") && pick("Antigravity 1") && pick("Claude 1"));
        desk.click(pick("Antigravity 1"));
        QTRY_COMPARE(texts(desk, "callTitle"), QStringList{QStringLiteral("Antigravity")});
        QCOMPARE(parts(desk, "callGroup").size(), 1);
        desk.click(pick("All 5"));
        QTRY_COMPARE(parts(desk, "callGroup").size(), 2);
        // With less room, the marks stand for the names.
        desk.window->resize(900, 800);
        QTRY_VERIFY(pick("1") && pick("3"));
        const QQuickItem *last = parts(desk, "closeCalls").constFirst();
        desk.settle(last);
        QVERIFY(last->mapToItem(panel(desk), QPointF(last->width(), 0)).x() <= panel(desk)->width());
    }

    void aCallOpensAndLeadsBack()
    {
        const Room room;
        fill(room);
        const Desk desk;
        open(desk);
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        // The message, the newest call, and the one before.
        down(desk);
        down(desk);
        enter(desk);
        QTRY_COMPARE(text(desk, "callHeading"), QStringLiteral("Which colour?"));
        QVERIFY(part(desk, "callTalk")->hasActiveFocus());
        QTRY_COMPARE(page(part(desk, "callQuestion")), QStringLiteral("Which colour?"));
        QCOMPARE(texts(desk, "callSpeakerWords"),
                 (QStringList{QStringLiteral("Claude asked"), QStringLiteral("Codex"), QStringLiteral("Its answer to Claude")}));
        QCOMPARE(page(part(desk, "callSaid")), QStringLiteral("I will look."));
        // Markdown is a page here, not signs.
        QCOMPARE(page(part(desk, "callAnswer")), QStringLiteral("Blue\nIt is calm."));
        QCOMPARE(texts(desk, "callStepsWords"), QStringList{QStringLiteral("Ran 2 commands")});
        QCOMPARE(texts(desk, "callStepsFailed"), QStringList{QStringLiteral("1 failed")});
        QVERIFY(!part(desk, "callDetails"));
        desk.click(part(desk, "callSteps"));
        QTRY_COMPARE(text(desk, "callDetails"), QStringLiteral("ls covers\nmagick a.png"));
        desk.click(part(desk, "callSteps"));
        QTRY_VERIFY(!part(desk, "callDetails"));
        QCOMPARE(text(desk, "callFoot"), QStringLiteral("Claude got this answer."));
        QCOMPARE(text(desk, "callLength"), QStringLiteral("24 s"));
        // One step back, and then away.
        escape(desk);
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        QVERIFY(part(desk, "callsList")->hasActiveFocus());
        QCOMPARE(part(desk, "callsList")->property("currentIndex").toInt(), 2);
        desk.click(parts(desk, "callRow")[1]);
        QTRY_VERIFY(part(desk, "callsBack"));
        desk.click(part(desk, "callsBack"));
        QTRY_VERIFY(!part(desk, "callsBack"));
        escape(desk);
        QVERIFY(!panel(desk));

        // The same from a button in the head.
        desk.press(KeyA, Both);
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        desk.click(parts(desk, "callRow")[1]);
        QTRY_VERIFY(part(desk, "callsBack"));
        part(desk, "callsBack")->forceActiveFocus(Qt::TabFocusReason);
        escape(desk);
        QTRY_COMPARE(parts(desk, "callsPick").size(), 3);
        QVERIFY(part(desk, "callsList")->hasActiveFocus());
        parts(desk, "callsPick")[1]->forceActiveFocus(Qt::TabFocusReason);
        escape(desk);
        QVERIFY(!panel(desk));
    }

    void whatThePersonAskedIsTheirs()
    {
        const Room room;
        const qint64 first = room.now - 900;
        const qint64 later = room.now - 300;
        room.wrote(first, QStringLiteral("Ask somebody"));
        room.called(1, first + 10,
                    Record(first + 10).asked(QStringLiteral("Which colour?")).said(QStringLiteral("Blue.")).over(5).text()
                        + Record(later).asked(QStringLiteral("And why?")).said(QStringLiteral("It is calm.")).over(5).text());
        const QJsonArray name{"codex", room.home.path("home/.codex"), idOf(1)};
        room.append(QStringLiteral("data/seaglass/calls"), lineOf({{"turns", QJsonArray{name, QJsonArray{QJsonArray{later - 10, true}}}}}));
        const Desk desk;
        open(desk);
        // The list tells what Claude got.
        QTRY_COMPARE(texts(desk, "callText"), QStringList{QStringLiteral("Blue.")});
        desk.click(part(desk, "callRow"));
        QTRY_COMPARE(texts(desk, "callSpeakerWords"),
                     (QStringList{QStringLiteral("Claude asked"), QStringLiteral("Its answer to Claude"), QStringLiteral("You asked"),
                                  QStringLiteral("Its answer to you")}));
        QCOMPARE(text(desk, "callFoot"), QStringLiteral("You went on with this conversation yourself."));
    }

    void aFailureStandsWhereItHappened()
    {
        const Room room;
        const qint64 first = room.now - 900;
        const qint64 later = room.now - 300;
        room.wrote(first, QStringLiteral("Ask somebody"));
        room.called(1, first + 10,
                    Record(first + 10).asked(QStringLiteral("Which colour?")).said(QStringLiteral("I will look.")).text()
                        + Record(later).asked(QStringLiteral("And now?")).said(QStringLiteral("Blue.")).over(5).text(),
                    "failed");
        const QJsonArray name{"codex", room.home.path("home/.codex"), idOf(1)};
        room.append(QStringLiteral("data/seaglass/calls"), lineOf({{"turns", QJsonArray{name, QJsonArray{QJsonArray{later - 10, true}}}}}));
        const Desk desk;
        open(desk);
        QTRY_COMPARE(texts(desk, "callText"), QStringList{QStringLiteral("It ended without an answer.")});
        desk.click(part(desk, "callRow"));
        QTRY_VERIFY(part(desk, "callAnswer"));
        QTRY_COMPARE(texts(desk, "callEnded").size(), 1);
        QTRY_COMPARE(parts(desk, "callQuestion").size(), 2);
        QTRY_COMPARE(parts(desk, "callSaid").size(), 1);
        const auto top = [](const QQuickItem *item) { return item->mapToScene(QPointF()).y(); };
        const qreal ended = top(part(desk, "callEnded"));
        QVERIFY(ended > top(part(desk, "callSaid")));
        QVERIFY(ended < top(part(desk, "callAnswer")));
        QVERIFY(ended < qMax(top(parts(desk, "callQuestion")[0]), top(parts(desk, "callQuestion")[1])));
        QCOMPARE(page(part(desk, "callAnswer")), QStringLiteral("Blue."));
    }

    void theySwitchToTheSessionThatIsAsked()
    {
        const Room room;
        fill(room);
        const Desk desk;
        desk.window->resize(2600, 800);
        open(desk);
        const int first = desk.workspace->focused();
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        desk.workspace->act(Workspace::Act::NewSession);
        QTRY_VERIFY(desk.workspace->focused() != first);
        const int second = desk.workspace->focused();
        runClaude(desk);
        type(desk, QStringLiteral("anew 3f2b8c1e-0000-4000-8000-00000000000a"));
        desk.workspace->showBeside(first, second);
        QTRY_COMPARE(desk.workspace->shown().size(), 2);
        desk.click(desk.viewOf(second));
        QTRY_COMPARE(desk.workspace->focused(), second);
        // Those of the other one are in sight. The keys ask for these.
        QTRY_VERIFY(panel(desk));
        desk.press(KeyA, Both);
        QTRY_VERIFY(text(desk, "callsNote").startsWith(QStringLiteral("Nobody was called")));
        QTRY_VERIFY(panel(desk) && parts(desk, "callRow").isEmpty());
        QVERIFY(part(desk, "callsList")->hasActiveFocus());
        // So does the button of the first one.
        QQuickItem *button = Desk::in(desk.panel(first), "pageCalls");
        QTRY_VERIFY(button && button->isVisible());
        desk.click(button);
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        desk.press(KeyA, Both);
        QVERIFY(!panel(desk));
    }

    void thoseOfAWindowOfItsOwnStandInThisOne()
    {
        const Room room;
        fill(room);
        room.home.write("config/seaglass/settings.toml", "beginning = \"known\"\nmore_windows = true\n");
        const Desk desk;
        runClaude(desk);
        const int first = desk.workspace->focused();
        desk.workspace->act(Workspace::Act::NewSession);
        QTRY_VERIFY(desk.workspace->focused() != first);
        const int second = desk.workspace->focused();
        desk.workspace->setApart(first, true);
        QTRY_COMPARE(desk.workspace->shown(), QList<int>{second});
        QTRY_VERIFY(QGuiApplication::focusWindow() && QGuiApplication::focusWindow() != desk.window);
        desk.window->requestActivate();
        QVERIFY(QTest::qWaitForWindowActive(desk.window));
        QQuickItem *called = Desk::in(desk.row(first), "rowCalls");
        QTRY_VERIFY(called->isVisible());
        desk.click(called);
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        QVERIFY(part(desk, "callsList")->hasActiveFocus());
        QCOMPARE(desk.workspace->shown(), QList<int>{second});
        QCOMPARE(desk.workspace->apart(), QList<int>{first});
    }

    void withoutAnAnswerItSaysSo()
    {
        const Room room;
        fill(room);
        const Desk desk;
        open(desk);
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        desk.click(parts(desk, "callRow")[0]);
        QTRY_COMPARE(text(desk, "callEnded"), QStringLiteral("It ended without an answer."));
        QCOMPARE(text(desk, "callFoot"), QStringLiteral("Claude got no answer."));
        escape(desk);
        // Of this one nothing is left.
        desk.click(parts(desk, "callGroup")[1]);
        QTRY_COMPARE(parts(desk, "callRow").size(), 4);
        desk.click(parts(desk, "callRow")[2]);
        QTRY_VERIFY(text(desk, "callsNote").startsWith(QStringLiteral("There is nothing to read here. Antigravity")));
        QVERIFY(!part(desk, "callEnd"));
    }

    void aLongQuestionIsShortUntilItIsPressed()
    {
        const Room room;
        QString question;
        for (int line = 0; line < 30; ++line)
            question += QStringLiteral("Look at part %1 of the page and say what is wrong there.\n\n").arg(line);
        room.wrote(room.now - 100, QStringLiteral("Ask somebody"));
        room.called(1, room.now - 90, Record(room.now - 90).asked(question).said(QStringLiteral("Nothing.")).over().text());
        const Desk desk;
        open(desk);
        QTRY_COMPARE(parts(desk, "callRow").size(), 1);
        desk.click(part(desk, "callRow"));
        QTRY_COMPARE(text(desk, "callQuestionAll"), QStringLiteral("Show all of it"));
        QTRY_VERIFY(part(desk, "callQuestion")->height() < 200);
        QVERIFY(part(desk, "callQuestion")->height() > 60);
        QCOMPARE(page(part(desk, "callAnswer")), QStringLiteral("Nothing."));
        desk.click(part(desk, "callQuestionAll"));
        QTRY_VERIFY(part(desk, "callQuestion")->height() > 600);
        desk.press(102, {}, Qt::Key_Home);
        // The answer is far away now, and one press leads there.
        QTRY_COMPARE(text(desk, "callEnd"), QStringLiteral("To the answer"));
        desk.click(part(desk, "callEnd"));
        QTRY_VERIFY(part(desk, "callAnswer"));
        QTRY_VERIFY(!part(desk, "callEnd"));
    }

    void onePersonCanReadAlong()
    {
        const Room room;
        QVERIFY(QFile::copy(QStringLiteral(STAND_IN_CODEX), room.home.folder("home/bin") + QStringLiteral("/codex")));
        QFile::setPermissions(room.home.path("home/bin/codex"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        room.wrote(room.now - 100, QStringLiteral("Ask somebody"));
        const Desk desk;
        runClaude(desk);
        const int session = desk.workspace->focused();
        type(desk, QStringLiteral("calls ") + idOf(1));
        // The button is there as soon as there is a call.
        QQuickItem *button = Desk::in(desk.panel(session), "pageCalls");
        QTRY_VERIFY_WITH_TIMEOUT(button->isVisible(), 10000);
        QVERIFY(Desk::in(button, "pageCallsSign")->isVisible());
        QVERIFY(!Desk::in(button, "callMarkIcon")->property("rests").toBool());
        desk.click(button);
        QTRY_COMPARE(texts(desk, "callTitle"), QStringList{QStringLiteral("Which one is the best?")});
        QVERIFY(!part(desk, "callIcon")->property("rests").toBool());
        QCOMPARE(text(desk, "callText"), QStringLiteral("Working"));
        desk.click(part(desk, "callRow"));
        QTRY_COMPARE(text(desk, "callNowWords"), QStringLiteral("Working"));
        QCOMPARE(text(desk, "callFoot"), QStringLiteral("You are reading along. Claude gets the answer."));
        QVERIFY(!part(desk, "callGoOn"));
        // It stays at the end while more comes.
        const QString name = QDir(room.home.path("home/.codex/sessions/2027/01/01")).entryList({QStringLiteral("rollout-*")}).value(0);
        QVERIFY(!name.isEmpty());
        const auto more = [&](int from, int count) {
            Record talk(QDateTime::currentSecsSinceEpoch());
            for (int line = from; line < from + count; ++line) {
                talk.said(QStringLiteral("Thought %1.\n\nIt goes on.\n\nAnd on.").arg(line));
                talk.ran(QStringLiteral("look %1").arg(line));
            }
            room.append(QStringLiteral("home/.codex/sessions/2027/01/01/") + name, talk.text());
        };
        more(0, 20);
        QTRY_COMPARE(text(desk, "callNowWords"), QStringLiteral("Running look 19"));
        QTRY_VERIFY(placeOf(desk) > 500 && isAtEnd(desk));
        more(20, 10);
        QTRY_COMPARE(text(desk, "callNowWords"), QStringLiteral("Running look 29"));
        QTRY_VERIFY(isAtEnd(desk));
        QVERIFY(!part(desk, "callEnd"));
        // Somebody who scrolled up stays there.
        const QPoint middle = Desk::centre(part(desk, "callTalk"));
        QTest::wheelEvent(desk.window, middle, QPoint(0, 600));
        QTRY_VERIFY(!isAtEnd(desk));
        QTRY_COMPARE(text(desk, "callEnd"), QStringLiteral("To the end"));
        const QString seen = texts(desk, "callStepsWords").value(0);
        more(30, 10);
        QTest::qWait(1500);
        QVERIFY(!isAtEnd(desk));
        desk.click(part(desk, "callEnd"));
        QTRY_VERIFY(isAtEnd(desk));
        QCOMPARE(text(desk, "callNowWords"), QStringLiteral("Running look 39"));
        // And then it has its answer.
        room.home.write((QByteArray("home/go-") + idOf(1).toUtf8()).constData(), "go\n");
        QTRY_COMPARE_WITH_TIMEOUT(text(desk, "callFoot"), QStringLiteral("Claude got this answer."), 10000);
        QTRY_VERIFY(part(desk, "callGoOn"));
        QVERIFY(!part(desk, "callNow"));
        QTRY_VERIFY_WITH_TIMEOUT(!Desk::in(button, "pageCallsSign")->isVisible(), 10000);
        QTRY_VERIFY(Desk::in(button, "callMarkIcon")->property("rests").toBool());
        QCOMPARE(Desk::in(button, "pageCallsNumber")->property("text").toString(), QStringLiteral("1"));
    }

    void anotherConversationHasItsOwnCalls()
    {
        const Room room;
        fill(room);
        const Desk desk;
        open(desk);
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        desk.click(desk.viewOf(desk.workspace->focused()));
        type(desk, QStringLiteral("anew 3f2b8c1e-0000-4000-8000-00000000000a"));
        QTRY_VERIFY(text(desk, "callsNote").startsWith(QStringLiteral("Nobody was called")));
        QTRY_VERIFY(parts(desk, "callRow").isEmpty());
        QVERIFY(desk.viewOf(desk.workspace->focused())->hasActiveFocus());
    }

    void goingOnPutsTheLineAtThePrompt()
    {
        const Room room;
        const QString folder = room.home.folder("home/site");
        room.wrote(room.now - 100, QStringLiteral("Ask somebody"));
        const QByteArray talk = Record(room.now - 90).asked(QStringLiteral("One?")).said(QStringLiteral("Yes.")).over().text();
        room.called(1, room.now - 90, talk, "answered", 0, folder);
        room.called(2, room.now - 95, talk, "answered", 0, room.home.path("home/gone"));
        const Desk desk;
        open(desk);
        const int session = desk.workspace->focused();
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        desk.click(parts(desk, "callRow")[0]);
        QTRY_COMPARE(text(desk, "callGoOn"), QStringLiteral("Go on with Codex yourself"));
        desk.click(part(desk, "callGoOn"));
        QTRY_VERIFY(desk.workspace->focused() != session);
        const int other = desk.workspace->focused();
        const QString line = QStringLiteral("codex resume ") + idOf(1);
        // It may go on in the next row.
        const auto shown = [&](int there) { return Desk::textOf(desk.viewOf(there)).remove(u'\n'); };
        QTRY_VERIFY(shown(other).endsWith(line));
        // It waits for the person, and the calls stay with their session.
        QTest::qWait(300);
        QVERIFY(shown(other).endsWith(line));
        QVERIFY(!panel(desk));
        QVERIFY(!desk.item("advice")->isVisible());
        const auto rows = desk.workspace->panes()->rows();
        QCOMPARE(std::ranges::find(rows, other, &RowsModel::Row::id)->folder, folder);

        // Where the folder is gone, it says so.
        desk.workspace->show(session);
        QTRY_VERIFY(panel(desk));
        desk.click(part(desk, "callsBack"));
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        desk.click(parts(desk, "callRow")[1]);
        QTRY_VERIFY(part(desk, "callGoOn"));
        desk.click(part(desk, "callGoOn"));
        QTRY_VERIFY(desk.item("advice")->isVisible());
        QVERIFY(plain(desk.item("adviceText")->property("text").toString()).contains(QStringLiteral("home/gone is gone")));
        QTRY_VERIFY(shown(desk.workspace->focused()).endsWith(QStringLiteral("codex resume ") + idOf(2)));
    }

    void oneThatCallsOthersLeadsToThem()
    {
        const Room room;
        const qint64 began = room.now - 90;
        room.wrote(room.now - 100, QStringLiteral("Ask somebody"));
        room.called(1, began, Record(began).asked(QStringLiteral("One?")).said(QStringLiteral("I ask.")).over(30).text());
        room.called(2, began + 5, Record(began + 5).asked(QStringLiteral("Two?")).said(QStringLiteral("Yes.")).over().text(), "answered", 1);
        const Desk desk;
        open(desk);
        // It counts only for the one that made it.
        QTRY_COMPARE(texts(desk, "callTitle"), QStringList{QStringLiteral("One?")});
        desk.click(part(desk, "callRow"));
        QTRY_COMPARE(texts(desk, "callTitle"), QStringList{QStringLiteral("Two?")});
        desk.click(part(desk, "callRow"));
        QTRY_COMPARE(text(desk, "callHeading"), QStringLiteral("Two?"));
        QTRY_COMPARE(text(desk, "callFoot"), QStringLiteral("Codex got this answer."));
        QCOMPARE(text(desk, "callsBack"), QStringLiteral("Codex"));
        escape(desk);
        QTRY_COMPARE(text(desk, "callHeading"), QStringLiteral("One?"));
        QCOMPARE(text(desk, "callsBack"), QStringLiteral("Calls"));
        escape(desk);
        QTRY_VERIFY(!part(desk, "callHeading"));
    }

    void nothingInItActs()
    {
        const Room room;
        room.wrote(room.now - 100, QStringLiteral("Ask somebody"));
        const QString said = QStringLiteral("<b>x</b> [https://good.example](https://evil.example/x) \u202e\u001b]2;y\u0007z ") + QString(20000, u'w');
        room.called(1, room.now - 90, Record(room.now - 90).asked(QStringLiteral("<img src='/x.png'> Look?")).said(said).over().text());
        const Desk desk;
        open(desk);
        QTRY_COMPARE(texts(desk, "callTitle"), QStringList{QStringLiteral("Look?")});
        desk.click(part(desk, "callRow"));
        QTRY_VERIFY(page(part(desk, "callAnswer")).startsWith(QStringLiteral("<b>x</b> https://good.example")));
        QVERIFY(page(part(desk, "callQuestion")).contains(QStringLiteral("<img src='/x.png'>")));
        QVERIFY(!page(part(desk, "callAnswer")).contains(QChar(0x202e)));
        // A word without an end stays inside of the panel.
        const QQuickItem *field = Desk::in(part(desk, "callAnswer"), "passageText");
        QVERIFY(field->property("contentWidth").toDouble() <= field->width() + 1);
        auto *document = field->property("textDocument").value<QQuickTextDocument *>()->textDocument();
        const QTextCursor found = document->find(QStringLiteral("good"));
        QRectF area;
        QMetaObject::invokeMethod(const_cast<QQuickItem *>(field), "positionToRectangle", Q_RETURN_ARG(QRectF, area),
                                  Q_ARG(int, found.selectionStart()));
        const QPoint link = field->mapToScene(QPointF(area.x() + 6, area.center().y())).toPoint();
        QTest::mouseMove(desk.window, link);
        QTRY_VERIFY(text(desk, "linkAddress").contains(QStringLiteral("evil.example")));
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, link);
        QTRY_VERIFY(part(desk, "linkQuestion"));
        QVERIFY(text(desk, "linkAsked").contains(QStringLiteral("https://evil.example/x")));
        QVERIFY(Desktop::instance().opened.isEmpty());
        escape(desk);
        QTRY_VERIFY(!part(desk, "linkQuestion"));
        QVERIFY(part(desk, "callTalk")->hasActiveFocus());
        QVERIFY(Desktop::instance().opened.isEmpty());
    }

    void whatIsChosenIsCopiedAsPlainText()
    {
        const Room room;
        fill(room);
        const Desk desk;
        open(desk);
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        desk.click(parts(desk, "callRow")[1]);
        QTRY_VERIFY(part(desk, "callAnswer"));
        QQuickItem *field = Desk::in(part(desk, "callAnswer"), "passageText");
        desk.settle(field);
        QMetaObject::invokeMethod(field, "selectAll");
        desk.press(46, Qt::ControlModifier, Qt::Key_C);
        QCOMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("Blue\n\nIt is calm."));
        // There is only one choice at a time.
        QMetaObject::invokeMethod(Desk::in(part(desk, "callSaid"), "passageText"), "selectAll");
        QCOMPARE(field->property("selectedText").toString(), QString());
        desk.press(46, Both, Qt::Key_C);
        QCOMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("I will look."));
    }

    void inANarrowWindowItCoversTheSession()
    {
        const Room room;
        fill(room);
        const Desk desk;
        desk.window->resize(700, 600);
        open(desk);
        QVERIFY(!panel(desk)->property("beside").toBool());
        QVERIFY(part(desk, "callsList")->hasActiveFocus());
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        escape(desk);
        QVERIFY(!panel(desk));
        // Without room for the button, the menu has it.
        const QQuickItem *session = desk.panel(desk.workspace->focused());
        desk.window->resize(560, 600);
        QTRY_VERIFY(!Desk::in(const_cast<QQuickItem *>(session), "pageCalls")->isVisible());
        QTRY_VERIFY(std::ranges::find(desk.workspace->panes()->rows(), desk.workspace->focused(), &RowsModel::Row::id)->calls.size() == 2);
    }

    void fromTheRightItIsMirrored()
    {
        const Room room;
        fill(room);
        QGuiApplication::setLayoutDirection(Qt::RightToLeft);
        const Desk desk;
        open(desk);
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        QQuickItem *row = parts(desk, "callRow")[1];
        const auto middle = [](QQuickItem *item) { return Desk::centre(item).x(); };
        QVERIFY(middle(Desk::in(row, "callIcon")) > middle(Desk::in(row, "callTime")));
        QVERIFY(middle(Desk::in(row, "callTime")) > middle(Desk::in(row, "callSign")));
        QVERIFY(middle(part(desk, "closeCalls")) < middle(part(desk, "callsHeading")));
        const QQuickItem *session = desk.panel(desk.workspace->focused());
        QVERIFY(middle(panel(desk)) < Desk::centre(session).x());
        desk.click(row);
        QTRY_VERIFY(part(desk, "callAnswer"));
        // The names stand at the right, English text still reads from the left.
        QVERIFY(middle(part(desk, "callSpeakerWords")) > middle(panel(desk)));
        desk.press(106, Qt::AltModifier, Qt::Key_Right);
        QTRY_VERIFY(!part(desk, "callsBack"));
    }

    void threeHundredCallsAreNoBurden()
    {
        const Room room;
        room.wrote(room.now - 7000, QStringLiteral("Ask many"));
        for (int call = 1; call <= 300; ++call) {
            const qint64 began = room.now - 6000 + call * 10;
            room.called(call, began, Record(began).asked(QStringLiteral("Question %1?").arg(call)).said(QStringLiteral("Yes.")).over().text());
        }
        const Desk desk;
        open(desk);
        QTRY_COMPARE(texts(desk, "callTitle").value(0), QStringLiteral("Question 300?"));
        QCOMPARE(part(desk, "callsList")->property("count").toInt(), 301);
        // Only those in sight are drawn.
        QVERIFY(desk.all("callRow").size() < 60);
        desk.press(KeyEnd, {}, Qt::Key_End);
        QTRY_COMPARE(texts(desk, "callTitle").last(), QStringLiteral("Question 1?"));
        enter(desk);
        QTRY_COMPARE(text(desk, "callHeading"), QStringLiteral("Question 1?"));
        escape(desk);
        // The list stands where it was.
        QTRY_COMPARE(texts(desk, "callTitle").last(), QStringLiteral("Question 1?"));
    }

    void theListOfChatsSaysWhoWasCalled()
    {
        const Room room;
        fill(room);
        const Desk desk;
        runClaude(desk);
        const int session = desk.workspace->focused();
        desk.workspace->act(Workspace::Act::NewSession);
        QTRY_VERIFY(desk.workspace->focused() != session);
        QQuickItem *row = desk.row(session);
        QQuickItem *called = Desk::in(row, "rowCalls");
        QTRY_VERIFY(called->isVisible());
        QVERIFY(!Desk::in(desk.row(desk.workspace->focused()), "rowCalls")->isVisible());
        QCOMPARE(numbers(called), (QStringList{QStringLiteral("3"), QStringLiteral("1")}));
        // Nothing runs, so they are grey.
        QVERIFY(Desk::in(called, "callMarkIcon")->property("rests").toBool());
        // Its place in the row. The letters of some fonts are taller than that.
        const auto area = [&](const char *name) {
            const QQuickItem *item = Desk::in(row, name);
            return item->mapRectToItem(row, QRectF(0, 0, item->width(), item->height()));
        };
        desk.settle(called);
        // On the second line, whole, and the words before them make room.
        QVERIFY(area("rowCalls").top() >= area("rowTitle").bottom());
        QVERIFY(area("rowCalls").right() <= row->width());
        QVERIFY(area("rowFacts").right() <= area("rowCalls").left() && area("rowWords").right() <= area("rowCalls").left());
        // Each has a line in the card beside the row.
        QTest::mouseMove(desk.window, Desk::centre(Desk::in(row, "rowTitle")));
        QTRY_VERIFY(desk.item("peek")->isVisible());
        QStringList lines;
        for (const QQuickItem *line : desk.all("peekCalls"))
            lines += plain(line->property("text").toString());
        QCOMPARE(lines, (QStringList{QStringLiteral("Codex: 3 calls, 1 failed"), QStringLiteral("Antigravity: 1 call")}));
        QVERIFY(plain(QQmlProperty::read(row, QStringLiteral("Accessible.name"), qmlContext(row)).toString()).contains(QStringLiteral("3 calls, 1 failed")));
        desk.click(called);
        QCOMPARE(desk.workspace->focused(), session);
        QVERIFY(panel(desk));
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
    }

    void onOneLineTheyStandBeforeTheTime()
    {
        const Room room;
        fill(room);
        room.home.write("config/seaglass/settings.toml", "beginning = \"known\"\nrow_lines = 1\n");
        const Desk desk;
        runClaude(desk);
        QQuickItem *row = desk.row(desk.workspace->focused());
        QQuickItem *called = Desk::in(row, "rowCalls");
        QTRY_VERIFY(called->isVisible());
        QCOMPARE(row->height(), 36.0);
        desk.settle(called);
        const double place = called->x();
        QVERIFY(Desk::in(row, "rowTitle")->x() + Desk::in(row, "rowTitle")->width() <= place);
        QVERIFY(called->y() + called->height() <= row->height());
        // The buttons of the row come beside them, and nothing moves away.
        QTest::mouseMove(desk.window, Desk::centre(called));
        QTRY_VERIFY(Desk::in(row, "rowClose")->isVisible());
        QCOMPARE(called->x(), place);
        QVERIFY(place + called->width() <= Desk::in(row, "rowMenu")->mapToItem(row, QPointF()).x());
        desk.click(called);
        QVERIFY(panel(desk));
    }

    void theCallsOfAClosedChatOpenWithoutIt()
    {
        const Room room;
        fill(room);
        const Desk desk;
        QVERIFY(ready(desk));
        const qsizetype sessions = desk.workspace->panes()->rows().size();
        QTRY_VERIFY(desk.item("earlierTalk"));
        QQuickItem *called = Desk::in(desk.item("earlierTalk"), "rowCalls");
        QTRY_VERIFY(called && called->isVisible());
        QCOMPARE(numbers(called), (QStringList{QStringLiteral("3"), QStringLiteral("1")}));
        desk.click(called);
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        QCOMPARE(desk.workspace->panes()->rows().size(), sessions);
        desk.click(parts(desk, "callRow")[1]);
        QTRY_COMPARE(text(desk, "callHeading"), QStringLiteral("Which colour?"));
        escape(desk);
        escape(desk);
        QVERIFY(!panel(desk));
        QVERIFY(desk.viewOf(desk.workspace->focused())->hasActiveFocus());
    }

    void withoutTheSettingItSaysWhy()
    {
        const Room room;
        fill(room);
        room.home.write("config/seaglass/settings.toml", "beginning = \"known\"\ncalls = false\n");
        const Desk desk;
        open(desk);
        const auto saysWhy = [&] { return text(desk, "callsNote").startsWith(QStringLiteral("Nobody looks for calls")); };
        QVERIFY(saysWhy());
        // Also those that were seen before.
        QTest::qWait(1500);
        QVERIFY(saysWhy() && parts(desk, "callRow").isEmpty());
        QVERIFY(!Desk::in(desk.row(desk.workspace->focused()), "rowCalls")->isVisible());
        QVERIFY(desk.workspace->changeSetting(QStringLiteral("calls"), QStringLiteral("true")));
        QTRY_COMPARE(parts(desk, "callRow").size(), 2);
        QVERIFY(text(desk, "callsNote").isEmpty());
        desk.click(parts(desk, "callRow")[1]);
        QTRY_VERIFY(part(desk, "callAnswer"));
        QVERIFY(desk.workspace->changeSetting(QStringLiteral("calls"), QStringLiteral("false")));
        QTRY_VERIFY(saysWhy());
        QTRY_VERIFY(!part(desk, "callAnswer") && parts(desk, "callRow").isEmpty());
    }
};

QTEST_MAIN(CallsTest)
#include "tst_calls.moc"
