#include <QGuiApplication>
#include <QTest>
#include <QTextDocument>

#include "bash.h"
#include "interface.h"

namespace {

constexpr const char *Settings = "config/seaglass/settings.toml";
constexpr quint32 KeyE = 18;

double middle(const QQuickItem *item)
{
    return item->mapToScene(item->boundingRect().center()).x();
}

/// The sidebar stands where reading begins.
bool sidebarOnTheRight(const Desk &desk)
{
    return middle(desk.item("sidebar")) > desk.window->width() / 2.0;
}

QStringList families(const QQuickItem *field)
{
    return field->property("font").value<QFont>().families();
}

} // namespace

/// Words, sides, letters and the editor, as the settings say.
class LanguageTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    /// Before anything else, as when the program starts.
    void initTestCase()
    {
        QLocale::setDefault(QLocale(QStringLiteral("ar_SY")));
        prepareInterface(*qGuiApp, QLocale());
        QCOMPARE(QGuiApplication::layoutDirection(), Qt::RightToLeft);
        QCOMPARE(QCoreApplication::translate("SettingsPanel", "Settings"), QStringLiteral("الإعدادات"));
        QLocale::setDefault(QLocale(QLocale::English));
    }

    void init()
    {
        prepareInterface(*qGuiApp, QLocale(QLocale::English));
    }

    void theSettingsDecideTheLanguage()
    {
        const Home home;
        home.write(Settings, "language = \"ar\"\n");
        const Desk desk;
        QVERIFY(desk.view);
        QCOMPARE(QGuiApplication::layoutDirection(), Qt::RightToLeft);
        QVERIFY(sidebarOnTheRight(desk));
        QCOMPARE(desk.item("addProject")->property("text").toString(), QStringLiteral("إضافة مشروع"));
    }

    void theSystemDecidesOtherwise()
    {
        prepareInterface(*qGuiApp, QLocale(QLocale::Arabic, QLocale::Syria));
        const Home home;
        const Desk desk;
        QVERIFY(sidebarOnTheRight(desk));
        home.write(Settings, "language = \"en\"\n");
        QTRY_COMPARE(QGuiApplication::layoutDirection(), Qt::LeftToRight);
        QTRY_VERIFY(!sidebarOnTheRight(desk));
        QTRY_COMPARE(desk.item("addProject")->property("text").toString(), QStringLiteral("Add a project"));
    }

    void wordsAndSidesAreOfOneLanguage()
    {
        for (const auto &[languages, right] : {std::pair{"en-US ar", false}, {"de en ar", false}, {"he", false}, {"", false},
                                               {"C", false}, {"fr ar", true}, {"ar-SY en-US", true}}) {
            const QStringList list = QString::fromLatin1(languages).split(u' ');
            QVERIFY2((firstKnown(list) == QLocale::Arabic) == right, languages);
        }
        for (const auto &[language, right] : {std::pair{QLocale::Hebrew, false}, {QLocale::German, false}, {QLocale::Arabic, true}}) {
            prepareInterface(*qGuiApp, QLocale(language));
            const bool arabic = QCoreApplication::translate("SettingsPanel", "Settings") == QStringLiteral("الإعدادات");
            QCOMPARE(arabic, right);
            QCOMPARE(QGuiApplication::layoutDirection() == Qt::RightToLeft, right);
        }
    }

    void anotherLanguageStopsNothing()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const int session = desk.workspace->focused();
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QVERIFY(desk.shows(desk.view, QStringLiteral("a line below")));
        QTRY_VERIFY(desk.panel(session)->property("claude").toBool());
        write(desk, QStringLiteral("typed"));
        QVERIFY(desk.shows(desk.view, QStringLiteral("typed")));
        desk.press(KeyE, Both);
        QQuickItem *field = desk.item("writingText");
        QVERIFY(field && field->hasActiveFocus());
        write(desk, QStringLiteral("draft"));
        desk.workspace->openAt(home.path("home"));
        const int other = desk.workspace->focused();
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("sleep 50"));
        QTRY_COMPARE(desk.workspace->stops(other), QStringList{QStringLiteral("sleep 50")});
        desk.press(KeyW, Both);
        QVERIFY(desk.item("question")->isVisible());

        home.write(Settings, "language = \"ar\"\n");
        QTRY_VERIFY(sidebarOnTheRight(desk));
        QCOMPARE(desk.item("questionText")->property("text").toString(),
                 QStringLiteral("إغلاق الجلسة يوقف ما يعمل فيها:"));
        QVERIFY(desk.item("keepOpen")->hasActiveFocus());
        QCOMPARE(desk.item("keepOpen")->property("text").toString(), QStringLiteral("إلغاء"));
        // Buttons in a row change places with the next picture.
        QTRY_VERIFY(middle(desk.item("sure")) < middle(desk.item("keepOpen")));
        QTest::keyClick(desk.window, Qt::Key_Escape);
        QCOMPARE(desk.workspace->stops(other), QStringList{QStringLiteral("sleep 50")});
        desk.workspace->show(session);
        QTRY_VERIFY(desk.viewOf(session)->isVisible());
        QCOMPARE(field->property("text").toString(), QStringLiteral("draft"));
        QVERIFY(Desk::textOf(desk.view).contains(QStringLiteral("typed")));

        home.write(Settings, "language = \"system\"\n");
        QTRY_VERIFY(!sidebarOnTheRight(desk));
    }

    void theArabicLettersCanBeOthers()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const QSizeF cell = desk.view->cellSize();
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QVERIFY(desk.shows(desk.view, QStringLiteral("a line below")));
        QTRY_VERIFY(desk.panel(desk.workspace->focused())->property("claude").toBool());
        desk.press(KeyE, Both);
        const QQuickItem *field = desk.item("writingText");
        const QString plex = QStringLiteral("IBM Plex Sans Arabic");
        const QString naskh = QStringLiteral("Noto Naskh Arabic");
        const auto first = [](const QStringList &names) { return names.value(1); };
        QCOMPARE(first(families(field)), plex);
        QCOMPARE(desk.view->arabicFont().families().first(), plex);
        home.write(Settings, "arabic_font = \"naskh\"\n");
        QTRY_COMPARE(desk.view->arabicFont().families().first(), naskh);
        QCOMPARE(first(families(field)), naskh);
        QCOMPARE(first(families(desk.item("readingText"))), naskh);
        // One that is not installed is made up for by the usual one.
        QVERIFY(desk.view->arabicFont().families().contains(plex));
        QCOMPARE(desk.view->cellSize(), cell);
    }

    void theEditorIsTheOneInTheSettings()
    {
        const Home home;
        prepare(home);
        home.write("bin/mine", "#!/bin/sh\nprintf '%s|' \"$@\" > '" + home.path("edited").toUtf8() + "'\n");
        QFile::setPermissions(home.path("bin/mine"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        home.write("home/a b.txt", "text\n");
        home.write(Settings, "editor = \"mine -n +{line} \\\"{file}\\\"\"\n");
        const Desk desk;
        QVERIFY(ready(desk));
        const QUrl file = QUrl::fromLocalFile(home.path("home/a b.txt"));
        desk.view->open(file, 7);
        QTRY_COMPARE(home.read("edited"), "-n|+7|" + file.toLocalFile().toUtf8() + '|');
        // Without one, the desktop's program for text opens it.
        home.write(Settings, "editor = \"\"\n");
        QTRY_VERIFY(desk.workspace->editor().isEmpty());
        desk.view->open(file, 7);
        QCOMPARE(Desktop::instance().opened, QList<QUrl>{file});
    }
};

QTEST_MAIN(LanguageTest)
#include "tst_language.moc"
