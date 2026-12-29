#include <QInputMethodEvent>
#include <QKeyEvent>
#include <QQuickWindow>
#include <QSet>
#include <QTemporaryDir>
#include <QTest>

#include "keyboard.h"
#include "terminal_view.h"

namespace {

// Places on the keyboard, as Linux numbers them.
constexpr quint32 KeyC = 46;
constexpr quint32 KeyX = 45;
constexpr quint32 KeyV = 47;
constexpr quint32 KeyD = 32;
constexpr quint32 KeyR = 19;
constexpr quint32 KeyB = 48;
constexpr quint32 KeyH = 35;
constexpr quint32 KeyShift = 42;
constexpr quint32 KeyAlt = 56;
constexpr quint32 KeyEqual = 13;
constexpr quint32 KeyMinus = 12;
constexpr quint32 KeyZero = 11;
constexpr quint32 KeyUp = 103;
constexpr quint32 KeyLeft = 105;
constexpr quint32 KeyRight = 106;
constexpr quint32 KeyA = 30;

QKeyEvent keyEvent(quint32 position, const QString &text = {}, Qt::KeyboardModifiers modifiers = {},
                QEvent::Type type = QEvent::KeyPress, int key = 0)
{
    return {type, key, modifiers, position + 8, 0, 0, text};
}

/// A session that writes down every byte it receives.
class Typist
{
public:
    Typist()
    {
        const QString script = QStringLiteral("stty raw -echo; printf '\\033[?1004h'; : > '%1'; exec cat > '%2'");
        view.setProperty("program", QStringList{QStringLiteral("/bin/sh"), QStringLiteral("-c"),
                                                script.arg(m_folder.filePath(QStringLiteral("ready")), path())});
        view.setSize({800, 400});
        static_cast<QQmlParserStatus &>(view).componentComplete();
    }
    bool ready() const { return QTest::qWaitFor([this] { return QFile::exists(path()); }); }

    void press(quint32 position, const QString &text = {}, Qt::KeyboardModifiers modifiers = {})
    {
        for (const QEvent::Type type : {QEvent::KeyPress, QEvent::KeyRelease}) {
            QKeyEvent key = keyEvent(position, text, modifiers, type);
            QCoreApplication::sendEvent(&view, &key);
        }
    }
    /// What has arrived, once it is as long as `expected`.
    QByteArray received(const QByteArray &expected) const
    {
        const auto read = [this] {
            QFile file(path());
            return file.open(QFile::ReadOnly) ? file.readAll() : QByteArray();
        };
        const bool enough = QTest::qWaitFor([&] { return read().size() >= expected.size(); }, 2000);
        // Give anything that is too much the time to arrive.
        if (enough)
            QTest::qWait(50);
        return read();
    }

    TerminalView view;

private:
    QString path() const { return m_folder.filePath(QStringLiteral("received")); }
    QTemporaryDir m_folder;
};

} // namespace

class KeyboardTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void shortcutsAreFoundByPlace()
    {
        const auto action = [](quint32 position, const QString &text, Qt::KeyboardModifiers modifiers) {
            return actOf(keyPress(keyEvent(position, text, modifiers)), nullptr);
        };
        constexpr auto Both = Qt::ControlModifier | Qt::ShiftModifier;
        QCOMPARE(action(KeyC, QStringLiteral("ؤ"), Both), core::ActKind::Copy);
        QCOMPARE(action(KeyC, QStringLiteral("\x03"), Both), core::ActKind::Copy);
        QCOMPARE(action(KeyV, QStringLiteral("ر"), Both), core::ActKind::Paste);
        QCOMPARE(action(KeyX, QStringLiteral("ء"), Both), core::ActKind::Flip);
        QCOMPARE(action(KeyEqual, QStringLiteral("+"), Both), core::ActKind::Bigger);
        QCOMPARE(action(KeyEqual, QStringLiteral("="), Qt::ControlModifier), core::ActKind::Bigger);
        QCOMPARE(action(KeyMinus, QStringLiteral("-"), Qt::ControlModifier), core::ActKind::Smaller);
        QCOMPARE(action(KeyZero, QStringLiteral("0"), Qt::ControlModifier), core::ActKind::NormalSize);
        // Bash undoes with this one, and stops a program with the other.
        QCOMPARE(action(KeyMinus, QStringLiteral("_"), Both), core::ActKind::None);
        QCOMPARE(action(KeyC, QStringLiteral("ؤ"), Qt::ControlModifier), core::ActKind::None);
        QCOMPARE(action(KeyC, QStringLiteral("ؤ"), Both | Qt::AltModifier), core::ActKind::None);
    }

    void aProgramReceivesTheKeysOfTheArabicLayout()
    {
        Typist typist;
        QVERIFY(typist.ready());
        typist.press(KeyC, QStringLiteral("ؤ"), Qt::ControlModifier);
        typist.press(KeyD, QStringLiteral("ي"), Qt::ControlModifier);
        typist.press(KeyR, QStringLiteral("ق"), Qt::ControlModifier);
        typist.press(KeyB, QStringLiteral("لا"));
        typist.press(KeyH, QStringLiteral("ا"));
        typist.press(KeyUp);
        const QByteArray expected = QByteArrayLiteral("\x03\x04\x12") + QStringLiteral("لاا").toUtf8() + "\x1b[A";
        QCOMPARE(typist.received(expected), expected);
    }

    void changingTheLayoutLeavesNothingHeld()
    {
        Typist typist;
        QVERIFY(typist.ready());
        // Alt and Shift change the layout; the desktop keeps their release.
        QKeyEvent alt = keyEvent(KeyAlt, {}, Qt::AltModifier, QEvent::KeyPress, Qt::Key_Alt);
        QKeyEvent shift = keyEvent(KeyShift, {}, Qt::AltModifier | Qt::ShiftModifier, QEvent::KeyPress, Qt::Key_Shift);
        QCoreApplication::sendEvent(&typist.view, &alt);
        QCoreApplication::sendEvent(&typist.view, &shift);
        typist.press(KeyC, QStringLiteral("ؤ"));
        const QByteArray expected = QStringLiteral("ؤ").toUtf8();
        QCOMPARE(typist.received(expected), expected);
    }

    void aComposedLetterArrivesOnce()
    {
        Typist typist;
        QVERIFY(typist.ready());
        // The accent, which the desktop keeps until the letter is known.
        QInputMethodEvent composing(QStringLiteral("´"), {});
        QCoreApplication::sendEvent(&typist.view, &composing);
        QInputMethodEvent composed;
        composed.setCommitString(QStringLiteral("é"));
        QCoreApplication::sendEvent(&typist.view, &composed);
        const QByteArray expected = QStringLiteral("é").toUtf8();
        QCOMPARE(typist.received(expected), expected);
        QVERIFY(typist.view.inputMethodQuery(Qt::ImEnabled).toBool());
    }

    void aKeyThatRepeatsIsSentAgain()
    {
        Typist typist;
        QVERIFY(typist.ready());
        for (int i = 0; i < 3; ++i) {
            QKeyEvent down(QEvent::KeyPress, Qt::Key_A, {}, 30 + 8, 0, 0, QStringLiteral("a"), i > 0);
            QCoreApplication::sendEvent(&typist.view, &down);
        }
        QCOMPARE(typist.received("aaa"), QByteArrayLiteral("aaa"));
    }

    void aProgramHearsWhenItsWindowComesAndGoes()
    {
        Typist typist;
        QVERIFY(typist.ready());
        QTest::qWait(100);
        QFocusEvent in(QEvent::FocusIn);
        QFocusEvent out(QEvent::FocusOut);
        QCoreApplication::sendEvent(&typist.view, &in);
        QCoreApplication::sendEvent(&typist.view, &out);
        QCOMPARE(typist.received("\x1b[I\x1b[O"), QByteArrayLiteral("\x1b[I\x1b[O"));
    }

    void theSizeOfTheTextChangesByKeys()
    {
        Typist typist;
        QVERIFY(typist.ready());
        const auto size = [&] { return typist.view.property("textSize").toDouble(); };
        const double normal = size();
        typist.press(KeyEqual, QStringLiteral("="), Qt::ControlModifier);
        typist.press(KeyEqual, QStringLiteral("="), Qt::ControlModifier);
        QCOMPARE(size(), normal + 2);
        typist.press(KeyMinus, QStringLiteral("-"), Qt::ControlModifier);
        QCOMPARE(size(), normal + 1);
        typist.press(KeyZero, QStringLiteral("0"), Qt::ControlModifier);
        QCOMPARE(size(), normal);
        // It stays readable, and letters fit in the window.
        for (int i = 0; i < 100; ++i)
            typist.press(KeyMinus, QStringLiteral("-"), Qt::ControlModifier);
        QVERIFY(size() >= 6);
        typist.press(KeyH, QStringLiteral("h"));
        QCOMPARE(typist.received("h"), QByteArrayLiteral("h"));
    }

    void aHeldArrowPassesEveryLetter()
    {
        QTemporaryDir home;
        QFile settings(home.filePath(QStringLiteral(".bashrc")));
        QVERIFY(settings.open(QFile::WriteOnly));
        settings.write("PS1='> '\n");
        settings.close();
        const QByteArray before = qgetenv("HOME");
        qputenv("HOME", home.path().toUtf8());
        qputenv("SHELL", "/bin/bash");
        TerminalView view;
        view.setProperty("folder", home.path());
        view.setSize({800, 400});
        QQuickWindow window;
        view.setParentItem(window.contentItem());
        window.resize(800, 400);
        window.show();
        static_cast<QQmlParserStatus &>(view).componentComplete();
        qputenv("HOME", before);

        const auto shown = [&view] {
            const RowLayout *row = view.rowAt(0);
            return row ? row->shownOrder().trimmed() : QString();
        };
        QVERIFY(QTest::qWaitFor([&] { return shown() == QStringLiteral(">"); }));
        const auto cursor = [&view] { return view.inputMethodQuery(Qt::ImCursorRectangle).toRectF().center().x(); };
        const QString text = QStringLiteral("اكتب Qt الآن");
        for (const QChar letter : text) {
            QKeyEvent key = keyEvent(KeyA, letter);
            QCoreApplication::sendEvent(&view, &key);
        }
        // The prompt and eleven letters.
        QVERIFY(QTest::qWaitFor([&] { return shown().remove(QLatin1Char(' ')).size() == 11; }));
        QVERIFY(view.rowAt(0)->letterOf(2).left() > view.rowAt(0)->letterOf(13).left());

        // In a right-to-left line, Right goes back to the start.
        const auto hold = [&](quint32 position) {
            QList<double> places{cursor()};
            for (int step = 0; step < text.size(); ++step) {
                QKeyEvent key = keyEvent(position);
                QCoreApplication::sendEvent(&view, &key);
                if (!QTest::qWaitFor([&] { return cursor() != places.last(); }, 1000))
                    break;
                places.append(cursor());
            }
            return places;
        };
        const QList<double> back = hold(KeyRight);
        QCOMPARE(back.size(), text.size() + 1);
        QCOMPARE(QSet<double>(back.begin(), back.end()).size(), back.size());
        QVERIFY(back.last() > back.first());
        QList<double> forth = hold(KeyLeft);
        std::reverse(forth.begin(), forth.end());
        QCOMPARE(forth, back);
    }
};

QTEST_MAIN(KeyboardTest)
#include "tst_keyboard.moc"
