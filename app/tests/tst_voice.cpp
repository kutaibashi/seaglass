#include <QClipboard>
#include <QGuiApplication>
#include <QTest>

#include "bash.h"
#include "recording.h"

// Typing by voice, with recordings in place of the microphone. The microphone
// of this computer is never opened.

namespace {

constexpr quint32 KeySpace = 57;
constexpr quint32 KeyEscape = 1;

/// A microphone that gives nothing, or only zeros.
class Silent : public Sound
{
public:
    explicit Silent(Fault fault)
        : m_fault(fault)
    {
    }
    std::vector<float> take() override { return m_fault == Fault::None ? std::vector<float>(640) : std::vector<float>(); }
    Fault fault() const override { return m_fault; }

private:
    Fault m_fault;
};

void play(const char *name)
{
    Voice::source = [sound = recorded(name)] { return std::make_unique<Recording>(sound); };
}

void turnOn(const Home &home, const QByteArray &more = {})
{
    home.write("config/seaglass/settings.toml", "beginning = \"known\"\nvoice = true\n" + more);
}

void speakKey(const Desk &desk, QEvent::Type type)
{
#ifdef Q_OS_WIN
    const quint32 code = KeySpace;
#else
    const quint32 code = KeySpace + 8;
#endif
    QKeyEvent event(type, Qt::Key_Space, Both, code, 0, 0, QStringLiteral(" "));
    QCoreApplication::sendEvent(desk.window, &event);
}
void hold(const Desk &desk) { speakKey(desk, QEvent::KeyPress); }
void letGo(const Desk &desk) { speakKey(desk, QEvent::KeyRelease); }
void tap(const Desk &desk)
{
    hold(desk);
    letGo(desk);
}
void enter(const Desk &desk) { desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r")); }

QString words(const Desk &desk, const char *name) { return desk.item(name)->property("text").toString(); }
Voice *voiceOf(const Desk &desk) { return desk.window->findChild<Voice *>(); }
bool listens(const Desk &desk) { return voiceOf(desk)->state() == Voice::State::Listening; }
bool heardAll() { return QTest::qWaitFor([] { return Recording::played; }, 10000); }
bool isOver(const Desk &desk)
{
    return QTest::qWaitFor([&] { return voiceOf(desk)->state() == Voice::State::Off; }, 15000);
}
bool notes(const Desk &desk, const QString &note)
{
    return QTest::qWaitFor([&] { return desk.item("speakCard")->isVisible() && words(desk, "speakNote").contains(note); }, 6000);
}
/// The text of a session as it is read, without spaces, for its rows end
/// anywhere.
QString all(const TerminalView *view)
{
    QString text;
    for (int row = 0; const RowLayout *line = view->rowAt(row); ++row)
        text += line->reading().text;
    return text.remove(u' ');
}
QString joined(QString text) { return text.remove(u' '); }

const QString English = QStringLiteral("The internet combines elements of both mass and interpersonal communication.");

} // namespace

class VoiceTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void init()
    {
        Voice::folder.clear();
        Recording::begun = 0;
        Recording::played = false;
        play("english.wav");
    }
    void cleanup() { QCOMPARE(Recording::open, 0); }

    void itHearsNothingUntilItIsTurnedOn()
    {
        const Home home;
        const Desk desk;
        QVERIFY(!desk.item("pageSpeak")->isVisible());
        tap(desk);
        QTest::qWait(100);
        QCOMPARE(Recording::begun, 0);
        QVERIFY(!desk.item("speakCard")->isVisible());
    }

    void whatIsSaidWhileTheKeysAreHeldIsTypedAndNotSent()
    {
        const Home home;
        prepare(home);
        turnOn(home);
        const Desk desk;
        QVERIFY(ready(desk));
        hold(desk);
        QVERIFY(listens(desk));
        QVERIFY(desk.item("speakCard")->isVisible());
        QTRY_VERIFY_WITH_TIMEOUT(words(desk, "speakWords").contains(QStringLiteral("internet")), 10000);
        QCOMPARE(words(desk, "speakLanguage"), QStringLiteral("English"));
        QVERIFY(words(desk, "speakFoot").startsWith(QStringLiteral("Let go to end it")));
        // The words are not there before they are whole.
        QCOMPARE(textRows(desk.view).last(), QStringLiteral("me>"));
        QVERIFY(heardAll());
        letGo(desk);
        QVERIFY(isOver(desk));
        // At the prompt of a shell it is a command, without a capital and full stop.
        QTRY_COMPARE(all(desk.view), joined(QStringLiteral("me>the internet combines elements of both mass and interpersonal communication")));
        QTRY_VERIFY(!desk.item("speakCard")->isVisible());
    }

    void pressedOnceItGoesOnUntilTheKeysArePressedAgain()
    {
        const Home home;
        turnOn(home);
        play("arabic.wav");
        const Desk desk;
        tap(desk);
        QVERIFY(listens(desk));
        QVERIFY(words(desk, "speakFoot").contains(QStringLiteral("Ctrl+Shift+Space")));
        QVERIFY(heardAll());
        QTRY_COMPARE(words(desk, "speakLanguage"), QStringLiteral("Arabic"));
        QCOMPARE(desk.item("speakWords")->property("horizontalAlignment").toInt(), static_cast<int>(Qt::AlignRight));
        QVERIFY(listens(desk));
        tap(desk);
        QVERIFY(isOver(desk));
        QTRY_VERIFY2(all(desk.view).startsWith(joined(QStringLiteral("قبل وصول القوات"))), qPrintable(all(desk.view)));
    }

    void aButtonDoesTheSameAsTheKeys()
    {
        const Home home;
        turnOn(home);
        const Desk desk;
        QQuickItem *button = desk.item("pageSpeak");
        QVERIFY(button->isVisible());
        // Pressed once, and once more.
        desk.click(button);
        QVERIFY(listens(desk));
        QVERIFY(voiceOf(desk)->isHandsFree());
        QVERIFY(button->property("listens").toBool());
        QVERIFY(heardAll());
        desk.click(button);
        QVERIFY(isOver(desk));
        QTRY_COMPARE(all(desk.view), joined(English));
        QVERIFY(!button->property("listens").toBool());

        // Held down.
        QTest::mousePress(desk.window, Qt::LeftButton, {}, Desk::centre(button));
        QTRY_VERIFY(Recording::begun == 2 && Recording::played);
        QTest::qWait(400);
        QVERIFY(!voiceOf(desk)->isHandsFree());
        QTest::mouseRelease(desk.window, Qt::LeftButton, {}, Desk::centre(button));
        QVERIFY(isOver(desk));
        QTRY_COMPARE(all(desk.view), joined(English + English));

        // The panel ends it, too, or throws it away.
        desk.click(button);
        QVERIFY(QTest::qWaitFor([&] { return Recording::begun == 3 && Recording::played; }, 10000));
        desk.click(desk.item("speakDone"));
        QVERIFY(isOver(desk));
        QTRY_COMPARE(all(desk.view), joined(English + English + English));
        desk.click(button);
        QVERIFY(listens(desk));
        desk.click(desk.item("speakDrop"));
        QCOMPARE(voiceOf(desk)->state(), Voice::State::Off);
        QTest::qWait(200);
        QCOMPARE(all(desk.view), joined(English + English + English));
    }

    void theBoxForCommandsHasItsOwnButton()
    {
        const Home home;
        prepare(home);
        turnOn(home, "command_box = true\n");
        const Desk desk;
        QTRY_VERIFY_WITH_TIMEOUT(desk.item("commandText") && desk.item("commandText")->hasActiveFocus(), 5000);
        QVERIFY(!desk.item("pageSpeak")->isVisible());
        desk.click(desk.item("commandSpeak"));
        QVERIFY(heardAll());
        desk.click(desk.item("commandSpeak"));
        QVERIFY(isOver(desk));
        QTRY_COMPARE(words(desk, "commandText"), QStringLiteral("the internet combines elements of both mass and interpersonal communication"));
    }

    void escapeThrowsItAwayAndEnterEndsIt()
    {
        const Home home;
        turnOn(home);
        const Desk desk;
        tap(desk);
        QVERIFY(heardAll());
        desk.press(KeyEscape, {}, Qt::Key_Escape, QStringLiteral("\x1b"));
        QCOMPARE(voiceOf(desk)->state(), Voice::State::Off);
        QTest::qWait(300);
        QCOMPARE(all(desk.view), QString());

        // Also while it is written down.
        tap(desk);
        QVERIFY(QTest::qWaitFor([&] { return Recording::begun == 2 && Recording::played; }, 10000));
        tap(desk);
        QCOMPARE(voiceOf(desk)->state(), Voice::State::Finishing);
        desk.press(KeyEscape, {}, Qt::Key_Escape, QStringLiteral("\x1b"));
        QCOMPARE(voiceOf(desk)->state(), Voice::State::Off);
        QTest::qWait(300);
        QCOMPARE(all(desk.view), QString());

        tap(desk);
        QVERIFY(QTest::qWaitFor([&] { return Recording::begun == 3 && Recording::played; }, 10000));
        enter(desk);
        QVERIFY(isOver(desk));
        // Had Enter gone on to the session, there would be one more line.
        QTRY_COMPARE(all(desk.view), joined(English));
        QTest::qWait(100);
        QCOMPARE(all(desk.view), joined(English));
    }

    void itGoesIntoTheFieldWhereOneWrites()
    {
        const Home home;
        turnOn(home);
        const Desk desk;
        desk.press(KeyK, Both);
        QQuickItem *field = desk.item("wanted");
        QTRY_VERIFY(field->hasActiveFocus());
        field->setProperty("text", QStringLiteral("find"));
        field->setProperty("cursorPosition", 4);
        tap(desk);
        QVERIFY(heardAll());
        tap(desk);
        QVERIFY(isOver(desk));
        QTRY_COMPARE(field->property("text").toString(), QStringLiteral("find ") + English);
        QCOMPARE(all(desk.view), QString());
    }

    void withoutItsPlaceTheTextIsCopied()
    {
        const Home home;
        turnOn(home);
        const Desk desk;
        desk.press(KeyT, Both);
        QTRY_COMPARE(desk.all("panel").size(), 2);
        const int first = desk.workspace->focused();
        QTRY_VERIFY(desk.viewOf(first) && desk.viewOf(first)->hasActiveFocus());
        tap(desk);
        QVERIFY(heardAll());
        desk.workspace->close(first);
        QTRY_VERIFY(!desk.panel(first));
        tap(desk);
        QVERIFY(isOver(desk));
        QVERIFY(notes(desk, QStringLiteral("the text is copied")));
        QCOMPARE(QGuiApplication::clipboard()->text(), English);
    }

    void itSaysWhyItHearsNothing_data()
    {
        QTest::addColumn<int>("fault");
        QTest::addColumn<QString>("note");
        QTest::newRow("missing") << static_cast<int>(Sound::Fault::Missing) << QStringLiteral("no microphone");
        QTest::newRow("forbidden") << static_cast<int>(Sound::Fault::Forbidden) << QStringLiteral("privacy settings");
        QTest::newRow("lost") << static_cast<int>(Sound::Fault::Lost) << QStringLiteral("is gone");
        QTest::newRow("muted") << static_cast<int>(Sound::Fault::None) << QStringLiteral("may be muted");
    }
    void itSaysWhyItHearsNothing()
    {
        QFETCH(const int, fault);
        QFETCH(const QString, note);
        const Home home;
        turnOn(home);
        const Desk desk;
        Voice::source = [fault] { return std::make_unique<Silent>(static_cast<Sound::Fault>(fault)); };
        tap(desk);
        QVERIFY(notes(desk, note));
        QCOMPARE(voiceOf(desk)->state(), Voice::State::Off);
    }

    void withoutItsModelsItSaysSo()
    {
        const Home home;
        turnOn(home);
        Voice::folder = home.path("nothing");
        const Desk desk;
        tap(desk);
        QVERIFY(notes(desk, QStringLiteral("is missing")));
        QCOMPARE(voiceOf(desk)->state(), Voice::State::Off);
    }

    void itsSettingsAreThereWhenItIsOn()
    {
        const Home home;
        home.write("config/seaglass/settings.toml", "beginning = \"known\"\n");
        const Desk desk;
        desk.click(desk.item("openSettings"));
        QTRY_VERIFY(desk.item("settings")->isVisible());
        desk.toSetting("voice");
        QVERIFY(!Desk::in(desk.item("settings"), "voiceLanguage")->isVisible());
        // The keyboard brings it into sight.
        Desk::in(desk.item("settings"), "voice")->forceActiveFocus(Qt::TabFocusReason);
        desk.press(KeySpace, {}, Qt::Key_Space, QStringLiteral(" "));
        QTRY_VERIFY(Desk::in(desk.item("settings"), "voiceLanguage")->isVisible());
        QQuickItem *field = Desk::in(desk.item("settings"), "voiceWords");
        field->forceActiveFocus();
        field->setProperty("text", QStringLiteral("Itqan, red me = README"));
        desk.press(KeyTab, {}, Qt::Key_Tab, QStringLiteral("\t"));
        QTRY_COMPARE(desk.workspace->voiceWords(), QStringLiteral("Itqan, red me = README"));
        const QByteArray saved = home.read("config/seaglass/settings.toml");
        QVERIFY(saved.contains("voice = true"));
        QVERIFY(saved.contains("voice_words = \"Itqan, red me = README\""));
    }
};

QTEST_MAIN(VoiceTest)
#include "tst_voice.moc"
