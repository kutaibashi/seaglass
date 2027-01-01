#pragma once

#include <QBasicTimer>
#include <QColor>
#include <QFont>
#include <QList>
#include <QObject>
#include <QSize>
#include <QSocketNotifier>
#include <QStringList>
#include <QUrl>
#include <QVariantList>
#include <QtQml/qqmlparserstatus.h>
#include <QtQml/qqmlregistration.h>

#include <memory>

#include "bridge/src/lib.rs.h"
#include "account_limits.h"
#include "earlier.h"
#include "colours.h"
#include "inside.h"
#include "rows_model.h"
#include "rust/cxx.h"

/// All projects and sessions, for the window. What they are and how they stand
/// is known in the core; this passes it on.
class Workspace : public QObject, public QQmlParserStatus
{
    Q_OBJECT
    Q_INTERFACES(QQmlParserStatus)
    QML_ELEMENT
    /// Projects and their sessions, as in the sidebar.
    Q_PROPERTY(RowsModel *rows READ rows CONSTANT)
    /// Every session, for the panels.
    Q_PROPERTY(RowsModel *panes READ panes CONSTANT)
    /// The sessions side by side now, in their order.
    Q_PROPERTY(QList<int> shown READ shown NOTIFY changed)
    /// Those that belong side by side, even while one of them hides the others.
    Q_PROPERTY(QList<int> together READ together NOTIFY changed)
    /// The session with the keyboard hides those beside it.
    Q_PROPERTY(bool whole READ whole NOTIFY changed)
    /// What the first column and the upper row have of the place.
    Q_PROPERTY(double across READ across NOTIFY changed)
    Q_PROPERTY(double down READ down NOTIFY changed)
    /// Those in windows of their own.
    Q_PROPERTY(QList<int> apart READ apart NOTIFY apartChanged)
    /// The one that comes down from the upper edge, or 0.
    Q_PROPERTY(int dropped READ dropped NOTIFY apartChanged)
    /// The session that has the keyboard, or 0.
    Q_PROPERTY(int focused READ focused NOTIFY changed)
    /// The last conversations that are not open, and whether they are folded away.
    Q_PROPERTY(QList<Earlier> earlier READ earlier NOTIFY earlierChanged)
    Q_PROPERTY(bool earlierFolded READ earlierFolded WRITE setEarlierFolded NOTIFY changed)
    /// How many lines a session has in the sidebar, from 1 to 3.
    Q_PROPERTY(int rowLines READ rowLines NOTIFY settingsChanged)
    /// The limits of the accounts in use.
    Q_PROPERTY(QList<AccountLimits> limits READ limits NOTIFY changed)
    /// How many sessions need the person.
    Q_PROPERTY(int waitingCount READ waitingCount NOTIFY changed)
    /// The one that waits longest, where that is if it is known, and since when.
    Q_PROPERTY(int waitingSession READ waitingSession NOTIFY changed)
    /// The same in words, or empty.
    Q_PROPERTY(QString waitingWords READ waitingWords NOTIFY changed)
    /// The same for those among them that are not before the eyes of the person.
    Q_PROPERTY(int waitingElsewhere READ waitingElsewhere NOTIFY changed)
    Q_PROPERTY(int elsewhereSession READ elsewhereSession NOTIFY changed)
    Q_PROPERTY(QString elsewhereWords READ elsewhereWords NOTIFY changed)
    Q_PROPERTY(bool sidebarHidden READ sidebarHidden WRITE setSidebarHidden NOTIFY changed)
    /// How wide the person made it, or 0.
    Q_PROPERTY(int sidebarWidth READ sidebarWidth WRITE setSidebarWidth NOTIFY changed)
    Q_PROPERTY(double textSize READ textSize NOTIFY settingsChanged)
    /// For text that is read or written outside of the grid.
    Q_PROPERTY(QFont textFont READ textFont NOTIFY settingsChanged)
    /// For code outside of the grid, where there is less room.
    Q_PROPERTY(QFont codeFont READ codeFont NOTIFY settingsChanged)
    /// Arabic letters as in books.
    Q_PROPERTY(bool naskh READ naskh NOTIFY settingsChanged)
    Q_PROPERTY(Workspace::Theme theme READ theme NOTIFY settingsChanged)
    Q_PROPERTY(Workspace::Tint tint READ tint NOTIFY settingsChanged)
    Q_PROPERTY(bool solidPanels READ solidPanels NOTIFY settingsChanged)
    /// As in the settings file.
    Q_PROPERTY(QString language READ language NOTIFY settingsChanged)
    Q_PROPERTY(bool alerts READ alerts NOTIFY settingsChanged)
    Q_PROPERTY(bool keepOutput READ keepOutput NOTIFY settingsChanged)
    Q_PROPERTY(bool remind READ remind NOTIFY settingsChanged)
    Q_PROPERTY(bool cleanCopy READ cleanCopy NOTIFY settingsChanged)
    Q_PROPERTY(bool shorterWays READ shorterWays NOTIFY settingsChanged)
    Q_PROPERTY(bool stayAwake READ stayAwake NOTIFY settingsChanged)
    Q_PROPERTY(bool claudeLimits READ claudeLimits NOTIFY settingsChanged)
    /// Somebody looks for the AIs that are called in the conversations.
    Q_PROPERTY(bool followsCalls READ followsCalls NOTIFY settingsChanged)
    Q_PROPERTY(bool tellAway READ tellAway NOTIFY settingsChanged)
    Q_PROPERTY(bool checkUpdates READ checkUpdates NOTIFY settingsChanged)
    Q_PROPERTY(bool keepRunning READ keepRunning NOTIFY settingsChanged)
    /// The letters of everything but Arabic in sessions, and the height of a
    /// line as a share of their size.
    Q_PROPERTY(QString latinFont READ latinFont NOTIFY settingsChanged)
    Q_PROPERTY(double lineSpace READ lineSpace NOTIFY settingsChanged)
    /// The colours of sessions as the settings file calls them, and their grounds.
    Q_PROPERTY(QString nightColours READ nightColours NOTIFY settingsChanged)
    Q_PROPERTY(QString dayColours READ dayColours NOTIFY settingsChanged)
    Q_PROPERTY(QColor nightGround READ nightGround NOTIFY settingsChanged)
    Q_PROPERTY(QColor dayGround READ dayGround NOTIFY settingsChanged)
    /// About how many lines of output a session keeps.
    Q_PROPERTY(int scrollback READ scrollback NOTIFY settingsChanged)
    /// The advanced features that are on, as the settings file calls them.
    Q_PROPERTY(QStringList extras READ extras NOTIFY settingsChanged)
    /// Nobody has said yet how well they know terminals, on the first day.
    Q_PROPERTY(bool first READ first NOTIFY settingsChanged)
    /// What was answered then: "claude", "learn", "known" or nothing.
    Q_PROPERTY(QString beginning READ beginning NOTIFY settingsChanged)
    /// Where the helper asks, and which model.
    Q_PROPERTY(QString aiAddress READ aiAddress NOTIFY settingsChanged)
    /// "both", "en" or "ar", and words that voice typing should know.
    Q_PROPERTY(QString voiceLanguage READ voiceLanguage NOTIFY settingsChanged)
    Q_PROPERTY(QString voiceWords READ voiceWords NOTIFY settingsChanged)
    Q_PROPERTY(QString aiModel READ aiModel NOTIFY settingsChanged)
    Q_PROPERTY(bool arrowsFollowText READ arrowsFollowText NOTIFY settingsChanged)
    Q_PROPERTY(QString settingsFile READ settingsFile NOTIFY settingsChanged)
    /// What the person should know about saved data and settings, in words.
    Q_PROPERTY(QStringList notices READ notices NOTIFY noticesChanged)

public:
    /// How a session stands. The numbers are those of `core::StateKind`.
    enum class State { Idle, Working, NeedsYou, Finished, Failed };
    Q_ENUM(State)
    enum class Theme { Desktop, Day, Night };
    Q_ENUM(Theme)
    /// The colour of the window. The numbers are those of `core::Tint`.
    enum class Tint { Smoke, Blue, Teal };
    Q_ENUM(Tint)
    /// What a key does. The numbers are those of `core::ActKind`.
    enum class Act {
        None,
        NewSession,
        Split,
        Close,
        NextWaiting,
        Sidebar,
        Switch,
        Next,
        Previous,
        Copy,
        Paste,
        Flip,
        Bigger,
        Smaller,
        NormalSize,
        Palette,
        Find,
        Write,
        Read,
        Settings,
        GoLeft,
        GoRight,
        GoUp,
        GoDown,
        Whole,
        Reopen,
        CommandBefore,
        CommandAfter,
        CopyOutput,
        Changes,
        Calls,
        Fold,
        Hints,
        Messages,
        Speak,
        /// To a session, by its place in the sidebar. The first stands for all.
        Go1,
        Go9 = Go1 + 8,
        // Without keys, only in the palette.
        Rename = 100,
        AddProject,
        MakeProject,
        Projects,
        ReadFile,
        StopAll,
        SaveText,
        EditText,
        OwnWindow,
        KeepCommand,
        Ask,
    };
    Q_ENUM(Act)
    /// What can be done the long way, as in `core::LongWay`.
    enum class Way { None, Copy, Paste, Sessions, Scroll, Resume, Changes, Saved };
    Q_ENUM(Way)

    /// Whether the person named the folder to start in.
    inline static bool folderNamed = false;
    /// What it was started to run, if anything, and what that is called.
    inline static QStringList firstCommand;
    inline static QString firstTitle;
    /// The program with which sessions go on without the window. Without one,
    /// they end with it.
    inline static QString keeper;

    /// Whether the person has turned on what this belongs to.
    bool offers(Act act) const;
    explicit Workspace(QObject *parent = nullptr);
    ~Workspace() override;

    void classBegin() override {}
    void componentComplete() override;

    RowsModel *rows() { return &m_rows; }
    RowsModel *panes() { return &m_panes; }
    QList<int> shown() const { return m_shown; }
    QList<int> apart() const { return m_apart; }
    int dropped() const { return m_dropped; }
    QList<int> together() const { return m_together; }
    bool whole() const { return m_whole; }
    double across() const { return m_across; }
    double down() const { return m_down; }
    bool canReopen() const { return m_canReopen; }
    int focused() const { return m_focused; }
    /// Where the person was, the last one first.
    QList<int> visited() const { return m_visited; }
    QList<AccountLimits> limits() const { return m_limits; }
    QList<Earlier> earlier() const { return m_earlier; }
    bool earlierFolded() const { return m_earlierFolded; }
    void setEarlierFolded(bool folded);
    int rowLines() const { return m_rowLines; }
    /// Where a session works now. Claude Code may have gone to another folder
    /// than the one it was started in.
    QString workFolder(int session) const;
    Q_INVOKABLE void refreshLimits() { m_desk->refresh_limits(); }
    bool claudeLimits() const { return m_claudeLimits; }
    bool followsCalls() const { return m_followsCalls; }
    bool tellAway() const { return m_tellAway; }
    bool checkUpdates() const { return m_checkUpdates; }
    bool keepRunning() const { return m_keepRunning; }
    QString latinFont() const { return m_latinFont; }
    double lineSpace() const { return m_lineSpace; }
    QString nightColours() const { return m_nightColours; }
    QString dayColours() const { return m_dayColours; }
    QColor nightGround() const { return m_night.ground; }
    QColor dayGround() const { return m_day.ground; }
    const Colours &colours(bool night) const { return night ? m_night : m_day; }
    /// The fonts whose letters are all equally wide.
    Q_INVOKABLE static QStringList latinFonts();
    /// What colours there are for the night or the day: `value`, `text`, `ground`, and
    /// some of them as `inks`.
    Q_INVOKABLE QVariantList colourChoices(bool night) const;
    int scrollback() const { return m_scrollback; }
    QStringList extras() const { return m_extras; }
    bool first() const { return m_desk->is_first(); }
    QString beginning() const;
    QString aiAddress() const { return m_aiAddress; }
    QString voiceLanguage() const { return m_voiceLanguage; }
    QString voiceWords() const { return m_voiceWords; }
    QString aiModel() const { return m_aiModel; }
    bool has(QLatin1StringView extra) const { return m_extras.contains(extra); }
    /// Asks the other sessions how often a text is in them.
    Q_INVOKABLE void countElsewhere(int but, const QString &text, bool pattern);
    /// Those that have it so far: `session`, `name` and `count`. Nothing at all
    /// until every one has answered.
    Q_INVOKABLE QVariant countedElsewhere() const;
    /// Whether something works that goes on without the window.
    Q_INVOKABLE bool works() const { return m_desk->works(); }
    int waitingCount() const { return m_waiting.count; }
    int waitingSession() const { return m_waiting.session; }
    QString waitingWords() const { return told(m_waiting, false); }
    QString elsewhereWords() const { return told(m_elsewhere, true); }
    int waitingElsewhere() const { return m_elsewhere.count; }
    int elsewhereSession() const { return m_elsewhere.session; }
    bool sidebarHidden() const { return m_sidebarHidden; }
    void setSidebarHidden(bool hidden);
    int sidebarWidth() const { return m_sidebarWidth; }
    void setSidebarWidth(int width);
    double textSize() const { return m_textSize; }
    QFont textFont() const;
    QFont codeFont() const;
    /// The letters of sessions in a size, for text beside them. An Arabic line has the
    /// blanks of its own font.
    Q_INVOKABLE QFont sessionFont(double points, bool arabic) const;
    bool naskh() const { return m_naskh; }
    /// The command that opens a file.
    QString editor() const { return m_editor; }
    Theme theme() const { return m_theme; }
    Tint tint() const { return m_tint; }
    bool solidPanels() const { return m_solidPanels; }
    QString language() const { return m_language; }
    bool alerts() const { return m_alerts; }
    bool keepOutput() const { return m_keepOutput; }
    bool stayAwake() const { return m_stayAwake; }
    bool remind() const { return m_remind; }
    bool cleanCopy() const { return m_cleanCopy; }
    bool shorterWays() const { return m_shorterWays; }
    bool arrowsFollowText() const { return m_arrowsFollowText; }
    QString settingsFile() const { return m_settingsFile; }
    QStringList notices() const;

    /// Changes a setting, with a value as it stands in the file. Returns whether
    /// that worked. If not, a notice says why.
    /// Gives an act other keys as people write them, or none.
    Q_INVOKABLE bool changeKeys(Workspace::Act act, const QString &keys);
    Q_INVOKABLE static QString usualKeys(Workspace::Act act);
    Q_INVOKABLE bool changeSetting(const QString &name, const QString &value);
    /// What it means to take another settings file over, see `core::Weight`.
    enum class Weight { Wrong, Fine, Forgets };
    Q_ENUM(Weight)
    /// The settings as text, and those of the first day.
    Q_INVOKABLE QString settingsText() const;
    Q_INVOKABLE QString usualSettings() const;
    /// The text of a file that may be one of settings.
    Q_INVOKABLE static QString textOfFile(const QUrl &file);
    Q_INVOKABLE Workspace::Weight weighSettings(const QString &text) const;
    Q_INVOKABLE bool replaceSettings(const QString &text);
    /// Writes a copy of the settings.
    Q_INVOKABLE bool saveSettings(const QUrl &file) const;
    /// Takes the answer to the first question: "claude", "learn" or "known".
    Q_INVOKABLE void begin(const QString &answer);
    /// Claude Code is on this computer.
    Q_INVOKABLE bool hasClaude() const;
    /// The name of the folder a session is in.
    Q_INVOKABLE QString folderNameOf(int session) const;
    /// Whether a session is in the home folder, which is no place to work.
    Q_INVOKABLE bool isAtHome(int session) const;
    /// Makes a folder in the home folder, and begins a project there.
    Q_INVOKABLE void makeFolder(const QString &name);
    /// Runs a line in a session that waits for one, or puts it there.
    Q_INVOKABLE void runLine(int session, const QString &line);
    /// Opens a session in the practice folder, with the first lesson.
    Q_INVOKABLE void practise();
    /// Explains everything to a beginner again.
    Q_INVOKABLE void forgetLearned();
    Q_INVOKABLE void openSettingsFile() const;
    /// The search forgets what it knows.
    Q_INVOKABLE void clearSearch();
    /// The size of the window the last time. Empty the first time.
    Q_INVOKABLE QSize windowSize() const;
    Q_INVOKABLE bool windowMaximised() const;
    Q_INVOKABLE void keepWindow(int width, int height, bool maximised);

    /// Does what a key asks for, as far as no question comes first. Returns
    /// whether that was all.
    Q_INVOKABLE bool act(Workspace::Act act);
    /// Whether a text has all the words that a person looks for.
    Q_INVOKABLE static bool fits(const QString &wanted, const QString &text);
    /// A name or path inside a sentence, so that neither turns the other around.
    Q_INVOKABLE QString isolated(const QString &text) const;
    /// Whether things may move, as the desktop is set.
    Q_INVOKABLE static bool animates();
    /// The keys of an act, as people write them.
    Q_INVOKABLE QString keysOf(Workspace::Act act) const;
    /// The person did something the long way, or with its keys.
    Q_INVOKABLE void wentLong(Workspace::Way way);
    void wentShort(Act act);
    /// Goes on with a conversation, or shows it where it runs.
    Q_INVOKABLE void resume(const Talk &talk);
    /// Puts a command at a prompt. The person runs it, or not.
    /// At the prompt of a session, or of the focused one, which is then shown.
    Q_INVOKABLE void putCommand(const QString &line, int session = 0);
    /// Asks what a person may want who typed this in a session.
    void guess(int session, const QString &line);
    Q_INVOKABLE void openIn(int project);
    Q_INVOKABLE void openAt(const QString &folder);
    /// Opens a session with Claude Code where the focused one is. The words wait
    /// in its writing box, which opens as soon as Claude is there.
    Q_INVOKABLE int startClaude(const QString &words);
    /// Whether a session was opened that way. It is told once.
    Q_INVOKABLE bool beganWithWords(int session);
    /// Opens a session that runs a command, and goes when that went well.
    void runAt(const QString &folder, const QStringList &command, const QString &title);
    /// Where a session is.
    Q_INVOKABLE QString folderOf(int session) const;
    Q_INVOKABLE void show(int session);
    Q_INVOKABLE void showBeside(int session, int other);
    Q_INVOKABLE void showAlone(int session);
    /// What was saved for the project of a session and for all projects: `id`,
    /// `isCommand`, `text` and `project`, which is empty for all.
    Q_INVOKABLE QVariantList savedTexts(int session) const;
    /// Saves a text for the project of a session, or for all with 0. Says when it
    /// can't.
    Q_INVOKABLE void keepText(const QString &text, bool isCommand, int session);
    Q_INVOKABLE void forgetText(int id);
    /// The project of a session in words, or empty.
    Q_INVOKABLE QString projectOf(int session) const;
    /// What a session ran last, or empty.
    Q_INVOKABLE QString lastCommand(int session) const;
    /// The names of the blanks in a command, and the command with these in them.
    /// A program in one of our sessions asks for something.
    Inside::Answer askedFromInside(uint process, Inside::Wish wish, const QString &text, const QString &line);
    Q_INVOKABLE static QStringList blanks(const QString &command);
    Q_INVOKABLE static QString filled(const QString &command, const QStringList &values);
    /// Gives a session a window of its own, or takes it back among the others.
    Q_INVOKABLE void setApart(int session, bool apart);
    /// Takes the session that comes down from the upper edge out of the window.
    Q_INVOKABLE void dropDown();
    /// Which of those apart is out of sight, or 0.
    Q_INVOKABLE void setHidden(int session);
    /// Moves the lines between the sessions side by side.
    Q_INVOKABLE void setLines(double across, double down);
    Q_INVOKABLE void rename(int session, const QString &name);
    /// Moves a session before another one of its project, or to its end with 0.
    Q_INVOKABLE void moveSession(int session, int before);
    /// Adds a folder and opens a session in it.
    Q_INVOKABLE void addProject(const QUrl &folder);
    Q_INVOKABLE void makeProject(int session);
    Q_INVOKABLE void removeProject(int project);
    Q_INVOKABLE void moveProject(int project, int before);
    Q_INVOKABLE void setKeeps(int project, bool keeps);
    /// Lists the sessions of a project, or not. 0 stands for those without one.
    Q_INVOKABLE void setFolded(int project, bool folded);
    /// The number of a session's project, or 0.
    Q_INVOKABLE int projectNumberOf(int session) const;
    /// What a session is called.
    Q_INVOKABLE QString titleOf(int session) const;
    /// The person knows what happened there while they were away.
    Q_INVOKABLE void forgetAway(int session);
    /// See `Look.ofProject`. 0 takes it away.
    Q_INVOKABLE void setColour(int project, int colour);
    /// The folders of the accounts of Claude Code there are now.
    Q_INVOKABLE QStringList accounts();
    /// What such a folder is called in the window.
    Q_INVOKABLE static QString accountName(const QString &account, const QString &assistant = QStringLiteral("claude"));
    /// Without an account, it is up to the shell.
    Q_INVOKABLE void setAccount(int project, const QString &account);
    /// Whether a message was written in a session and not sent.
    Q_INVOKABLE bool hasDraft(int session);
    /// What closing a session would stop, or closing the window with 0.
    Q_INVOKABLE QStringList stops(int session) const;
    /// What ending all sessions would stop.
    Q_INVOKABLE QStringList stopsEverything() const;
    Q_INVOKABLE void close(int session);
    /// Saves everything and leaves the sessions. Those that can't go on alone
    /// end, or all of them if `stop` is set. The window closes after it.
    Q_INVOKABLE void quit(bool stop = false);
    Q_INVOKABLE void dismissNotices();
    /// Tells the person something in a sentence.
    Q_INVOKABLE void advise(const QString &words);
    /// Where a session is, for a sentence about it. Empty when it says nothing.
    void tellShortWay(Way way);
    QString placeOf(int session) const;
    /// That a session waits for the person, in words.
    QString needsYou(int session) const;
    /// The same for one that nobody has looked at.
    QString stillNeedsYou(int session) const;
    QString finishedReply(int session) const;
    bool runsClaude(int session) const;
    /// An AI is in it whose conversations can be read.
    bool talks(int session) const;
    /// Why there is nothing to read of a conversation there, in words.
    Q_INVOKABLE QString whyNoTalk(int session) const;
    /// How the AI of a session is called in a sentence.
    QString speakerIn(int session) const;
    /// The word for a state, or empty for an idle session.
    static QString wordFor(core::StateKind state, bool reply);
    /// How long something is so, or empty with less than nothing.
    static QString sinceWords(int minutes);
    /// The last thing in a conversation, as a sentence.
    static QString wordsOf(const core::SessionData &session);
    /// What an AI does, or asks whether it may. Empty when that is not known.
    static QString doing(core::WordsKind kind, const QString &words, bool asks);
    /// Opens a conversation that was called in a session of its own and puts the
    /// command for it at the prompt: in its folder, or in another one if that is
    /// gone. Returns whether it could.
    bool goOn(const core::TalkName &call, const QString &folder, const QString &instead);

    // For the views.
    core::Desk &desk() { return *m_desk; }
    void noteNews(int session);
    /// The program of a session has ended.
    void noteEnd(int session);
    void changeTextSize(double points);

Q_SIGNALS:
    void changed();
    void apartChanged();
    void earlierChanged();
    /// A program in a session wants a page shown beside it, or says something
    /// while the person has that session before them.
    void pageWanted(int session, const QUrl &file, const QString &name);
    void said(int session, const QString &words);
    /// Something was saved to use again, or deleted.
    /// What could go on like a line: `line`, `shown` and `isFile` of each.
    void guessed(int session, const QString &line, const QVariantList &guesses);
    void textsChanged();
    /// The person wants to see a session that has a window of its own.
    void apartWanted(int session);
    void settingsChanged();
    /// The letters or colours of sessions are others now.
    void styleChanged();
    void noticesChanged();
    /// Somebody asks about drafts. What is not saved must be.
    void draftsWanted();
    /// Everything ends now. What is not saved must be.
    void ending();
    /// The person should hear about a session that is out of sight.
    /// A shorter way, told once.
    void tipped(const QString &words);
    void alerted(int session, int kind, int code, const QString &text);
    /// The person has the session before them.
    void seen(int session);

protected:
    void timerEvent(QTimerEvent *event) override;

private:
    /// Whether the person looks at our window.
    static bool isActive();
    void tick();
    void take(const core::News &news);
    void look();
    void readSettings();
    void addNotice(const QString &text, bool ofSettings);

    rust::Box<core::Desk> m_desk;
    RowsModel m_rows;
    RowsModel m_panes;
    QList<int> m_shown;
    QList<int> m_apart;
    int m_dropped = 0;
    /// It is out of sight in spite of its own window.
    int m_hidden = 0;
    QList<int> m_together;
    bool m_whole = false;
    double m_across = 0.5;
    double m_down = 0.5;
    bool m_canReopen = false;
    int m_focused = 0;
    QList<int> m_visited;
    QList<int> m_withWords;
    struct Waiting
    {
        int count = 0;
        int session = 0;
        int minutes = 0;

        bool operator==(const Waiting &) const = default;
    };
    /// Who waits, in a sentence, by its own name or by where it is.
    QString told(const Waiting &waiting, bool byName) const;
    Waiting m_waiting;
    Waiting m_elsewhere;
    bool m_sidebarHidden = false;
    std::unique_ptr<QSocketNotifier> m_guessWake;
    double m_textSize = 0;
    bool m_naskh = false;
    QString m_language;
    bool m_alerts = true;
    bool m_keepOutput = true;
    bool m_stayAwake = true;
    bool m_claudeLimits = true;
    bool m_followsCalls = true;
    bool m_tellAway = true;
    bool m_checkUpdates = false;
    int m_sidebarWidth = 0;
    bool m_keepRunning = true;
    QString m_latinFont;
    double m_lineSpace = 1.45;
    QString m_nightColours;
    QString m_dayColours;
    Colours m_night = Colours::of(::Tint::Smoke, true);
    Colours m_day = Colours::of(::Tint::Smoke, false);
    int m_scrollback = 0;
    int m_rowLines = 2;
    QList<Earlier> m_earlier;
    bool m_earlierFolded = false;
    bool m_remind = true;
    bool m_cleanCopy = true;
    bool m_shorterWays = true;
    QStringList m_extras;
    QString m_aiAddress;
    QString m_voiceLanguage;
    QString m_voiceWords;
    QString m_aiModel;
    QList<AccountLimits> m_limits;
    QString m_editor;
    Theme m_theme = Theme::Desktop;
    Tint m_tint = Tint::Smoke;
    bool m_solidPanels = false;
    bool m_arrowsFollowText = true;
    QString m_settingsFile;
    struct Notice
    {
        QString text;
        /// About the settings, so the next change of them ends it.
        bool ofSettings;
    };
    QList<Notice> m_notices;
    QBasicTimer m_second;
    bool m_over = false;
};
