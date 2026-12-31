#pragma once

#include <QBasicTimer>
#include <QDeadlineTimer>
#include <QElapsedTimer>
#include <QMimeData>
#include <QQuickItem>
#include <QSet>
#include <QSocketNotifier>
#include <QStringList>
#include <QTimer>
#include <QUrl>

#include <functional>
#include <memory>
#include <optional>
#include <unordered_map>
#include <vector>

#include "bridge/src/lib.rs.h"
#include "keyboard.h"
#include "pictures.h"
#include "row_layout.h"
#include "rust/cxx.h"
#include "spoken.h"
#include "workspace.h"

/// Shows one session and passes the keyboard to it.
class TerminalView : public QQuickItem
{
    Q_OBJECT
    QML_ELEMENT
    /// The session of the workspace to show. Without one, the program below runs.
    Q_PROPERTY(Workspace *workspace MEMBER m_workspace NOTIFY workspaceChanged)
    Q_PROPERTY(int session MEMBER m_id NOTIFY workspaceChanged)
    /// Claude Code runs here.
    Q_PROPERTY(bool claude READ claude WRITE setClaude NOTIFY claudeChanged)
    /// What to run. Empty means the person's own shell.
    Q_PROPERTY(QStringList program MEMBER m_program)
    Q_PROPERTY(QString folder MEMBER m_folder)
    /// Why nothing runs here, in words. Empty while a program runs.
    Q_PROPERTY(QString ending READ ending NOTIFY endingChanged)
    /// What the program calls itself.
    Q_PROPERTY(QString title READ title NOTIFY titleChanged)
    /// The program that waits for the person, or empty.
    Q_PROPERTY(QString waiting READ waiting NOTIFY waitingChanged)
    /// Left and Right follow the text on the screen.
    Q_PROPERTY(bool arrowsFollowText READ arrowsFollowText WRITE setArrowsFollowText NOTIFY arrowsFollowTextChanged)
    /// What ran here the last time and could go on, and what it was.
    Q_PROPERTY(TerminalView::Offer offer READ offer NOTIFY offerChanged)
    /// It is something that could help after a mistake.
    Q_PROPERTY(bool offersFix READ offersFix NOTIFY offerChanged)
    Q_PROPERTY(QString offerText READ offerText NOTIFY offerChanged)
    /// Which prompt it is that waits for a command, with nothing typed there, or
    /// -1.
    Q_PROPERTY(int prompt READ prompt NOTIFY promptChanged)
    Q_PROPERTY(bool night READ night WRITE setNight NOTIFY nightChanged)
    /// Arabic letters as in books.
    Q_PROPERTY(bool naskh READ naskh WRITE setNaskh NOTIFY naskhChanged)
    /// In points.
    Q_PROPERTY(double textSize READ textSize WRITE setTextSize NOTIFY textSizeChanged)
    /// What a screen reader calls it.
    Q_PROPERTY(QString spokenName MEMBER m_spokenName NOTIFY spokenNameChanged)
    /// What the person should look at, and the text it is about.
    Q_PROPERTY(TerminalView::Ask ask READ ask NOTIFY askChanged)
    Q_PROPERTY(QString askText READ askText NOTIFY askChanged)
    /// What a command that can't be undone would do, what is worth knowing, and
    /// whether the bin could take it.
    Q_PROPERTY(QString askTitle READ askTitle NOTIFY askChanged)
    Q_PROPERTY(QString askAbout READ askAbout NOTIFY askChanged)
    Q_PROPERTY(bool askHasBin READ askHasBin NOTIFY askChanged)
    /// What to say to a beginner now: about what, in words, or the parts of the
    /// command being typed, each with its `text` and `words`.
    Q_PROPERTY(TerminalView::Guide guide READ guide NOTIFY guideChanged)
    Q_PROPERTY(QString guideWords READ guideWords NOTIFY guideChanged)
    Q_PROPERTY(QVariantList guideParts READ guideParts NOTIFY guideChanged)
    /// What a button beside it leads to.
    Q_PROPERTY(TerminalView::Way guideWay READ guideWay NOTIFY guideChanged)
    /// Whether the text looked for was counted, how often it is there, and
    /// which of the places is the current one, from 1.
    Q_PROPERTY(bool findKnown READ findKnown NOTIFY findChanged)
    /// No pattern can be made of the text.
    Q_PROPERTY(bool findWrong READ findWrong NOTIFY findChanged)
    Q_PROPERTY(int findCount READ findCount NOTIFY findChanged)
    Q_PROPERTY(int findCurrent READ findCurrent NOTIFY findChanged)
    Q_PROPERTY(QRectF currentArea READ currentArea NOTIFY currentAreaChanged)
    /// Where the last row with anything on it ends.
    Q_PROPERTY(double filled READ filled NOTIFY filledChanged)
    /// Where the prompt begins at which something is typed, or -1.
    Q_PROPERTY(double typedFrom READ typedFrom NOTIFY filledChanged)
    /// All rows of the output, how many are above the visible ones, and how many
    /// are visible.
    Q_PROPERTY(int rowsTotal READ rowsTotal NOTIFY placeChanged)
    Q_PROPERTY(QVariantList hints READ hints NOTIFY hintsChanged)
    /// Claude waits for an answer, and the person wants to press it.
    Q_PROPERTY(bool takesAnswers READ takesAnswers WRITE setTakesAnswers NOTIFY takesAnswersChanged)
    /// The answers that can be pressed: `number`, `words`, whether it is `chosen`,
    /// its `area` and the `key` in it, where its number is.
    Q_PROPERTY(QVariantList answers READ answers NOTIFY answersChanged)
    /// The commands that failed: `row` in all of the output, and `words` about it.
    Q_PROPERTY(QVariantList failed READ failed NOTIFY failedChanged)
    /// The command stays above its output when it leaves at the top.
    Q_PROPERTY(bool keepsOnTop READ keepsOnTop WRITE setKeepsOnTop NOTIFY keepsOnTopChanged)
    /// That command, or empty, and its row in all of the output.
    Q_PROPERTY(QString onTop READ onTop NOTIFY onTopChanged)
    Q_PROPERTY(int onTopRow READ onTopRow NOTIFY onTopChanged)
    /// What a command is written with, and its Arabic words.
    Q_PROPERTY(QFont letters READ letters NOTIFY placeChanged)
    Q_PROPERTY(QSizeF cellSize READ cellSize NOTIFY placeChanged)
    Q_PROPERTY(int rowsAbove READ rowsAbove NOTIFY placeChanged)
    Q_PROPERTY(int rowsShown READ rowsShown NOTIFY placeChanged)
    /// Where the link under the mouse leads, or empty, and how high that is.
    Q_PROPERTY(QString pointedAddress READ pointedAddress NOTIFY pointedChanged)
    /// The number in `[Image #1]` under the mouse, where Claude Code runs, or 0,
    /// and where these words are.
    Q_PROPERTY(int pointedPicture READ pointedPicture NOTIFY pointedPictureChanged)
    Q_PROPERTY(QRectF pictureWords READ pictureWords NOTIFY pointedPictureChanged)
    Q_PROPERTY(double pointedY READ pointedY NOTIFY pointedChanged)

public:
    enum class Ask {
        Nothing,
        /// A shell would run the lines of a paste at once.
        SeveralLines,
        /// Hidden signs change the order of the letters in a paste.
        HiddenInPaste,
        /// A paste would run something that can't be read in it.
        RunsUnseen,
        /// The same, in a text that is on the clipboard already.
        HiddenInCopy,
        /// A link names another address than the one it leads to.
        OtherAddress,
        /// A command at the prompt can't be undone.
        CannotUndo,
    };
    Q_ENUM(Ask)
    enum class Answer { Yes, Safe, No };
    Q_ENUM(Answer)
    /// As in the core.
    enum class Guide { Nothing, Idle, Typing, More, Password, Leave, Text, Running, Done, Failed, Asks, AsksGrave, Claude, Lesson };
    Q_ENUM(Guide)
    enum class Way { Nowhere, ToClaude, ToPractice };
    Q_ENUM(Way)
    /// The last four are what could help after a mistake.
    enum class Offer { Nothing, Conversation, Command, Meant, Upstream, Port, Package };
    Q_ENUM(Offer)

    explicit TerminalView(QQuickItem *parent = nullptr);
    ~TerminalView() override;

    QString ending() const { return m_ending ? m_ending() : QString(); }
    QString title() const { return m_title; }
    QString waiting() const { return m_waiting; }
    bool night() const { return m_night; }
    void setNight(bool night);
    bool claude() const { return m_claude; }
    void setClaude(bool claude);
    bool naskh() const { return m_naskh; }
    void setNaskh(bool naskh);
    QFont letters() const
    {
        QFont both = m_style.latin;
        both.setFamilies(both.families() + m_style.arabic.families());
        return both;
    }
    QFont arabicFont() const { return m_style.arabic; }
    /// Writes all of the text into a file.
    Q_INVOKABLE void saveText(const QUrl &file);
    /// Opens all of the text in the editor of the settings.
    Q_INVOKABLE void editText();
    QSizeF cellSize() const { return {m_style.cell, m_style.line}; }
    double textSize() const { return m_textSize; }
    void setTextSize(double points);
    bool arrowsFollowText() const { return m_arrowsFollowText; }
    void setArrowsFollowText(bool follow);
    Offer offer() const { return m_offer; }
    bool offersFix() const { return m_offer > Offer::Command; }
    int prompt() const { return m_prompt; }
    /// Letters stand on the links, and the next keys choose one.
    bool isHinting() const { return !m_hints.empty(); }
    QString offerText() const { return m_offerText; }
    /// Lets what ran here go on, or puts it away.
    Q_INVOKABLE void takeOffer(bool accept);
    /// Starts the program again after it could not run.
    Q_INVOKABLE void retry();
    Ask ask() const { return m_ask; }
    QString askText() const { return m_askText; }
    QString askTitle() const { return m_heldBack.title; }
    QString askAbout() const { return m_heldBack.about; }
    bool askHasBin() const { return !m_heldBack.safer.isEmpty(); }
    Guide guide() const { return m_guide; }
    QString guideWords() const { return m_guideWords; }
    QVariantList guideParts() const { return m_guideParts; }
    Way guideWay() const { return m_guideWay; }
    Q_INVOKABLE void answer(TerminalView::Answer answer);
    /// Whether a line that is to run here waits for a second word. The answer comes
    /// with `lineAnswered`.
    Q_INVOKABLE bool holdsLine(const QString &line);
    /// Does an act of a session. Returns whether it is one.
    Q_INVOKABLE bool perform(int act);
    /// A shell is at its prompt, so what comes is a command.
    Q_INVOKABLE bool waitsForCommand() const;
    /// Puts there what the person said, as if it was pasted.
    Q_INVOKABLE void putSpoken(const QString &text);
    /// Opens a file in the editor, and anything else as the desktop does.
    Q_INVOKABLE void open(const QUrl &address, int line) const;
    /// Whether it is a text to read as a page.
    Q_INVOKABLE static bool isPage(const QUrl &address, int line);
    /// Marks a text wherever it is, and goes on by some places. Up is negative.
    Q_INVOKABLE void find(const QString &text, int step, bool pattern = false);
    Q_INVOKABLE void endFind();
    int rowsTotal() const { return m_place.total; }
    QVariantList failed() const;
    /// The letters on paths and links: `letters`, `x` and `y`.
    QVariantList hints() const;
    bool takesAnswers() const { return m_takesAnswers; }
    void setTakesAnswers(bool takes);
    QVariantList answers() const { return m_answers; }
    /// Types the number of an answer. Not when it has only just appeared or was
    /// pressed a moment ago: then the press was meant for something else.
    Q_INVOKABLE bool choose(int number);
    void askOutline();
    bool keepsOnTop() const { return m_keepsOnTop; }
    void setKeepsOnTop(bool keep);
    QString onTop() const { return m_onTop; }
    int onTopRow() const { return m_onTopRow; }
    int rowsAbove() const { return m_place.above; }
    int rowsShown() const { return static_cast<int>(m_rows.size()); }
    /// Shows the output from a row on.
    Q_INVOKABLE void scrollTo(int row);
    QString pointedAddress() const { return m_pointedAddress; }
    int pointedPicture() const { return m_pointedPicture; }
    QRectF pictureWords() const { return m_pictureWords; }
    double pointedY() const { return m_mouse.y(); }
    /// What the menu was opened at.
    /// The wheel was turned beside the text.
    Q_INVOKABLE void turn(int delta);
    Q_INVOKABLE void followLink();
    Q_INVOKABLE void copyAddress();
    bool findKnown() const { return m_matches.known; }
    bool findWrong() const { return m_matches.wrong; }
    int findCount() const { return static_cast<int>(m_matches.count); }
    int findCurrent() const { return static_cast<int>(m_matches.current); }
    QList<QRectF> selectedAreas() const;
    /// Behind what the person said to Claude, one for each message.
    QList<QRectF> ownAreas() const;
    /// What is marked, without the current one.
    QList<QRectF> foundAreas() const { return foundAreas(false); }
    /// The current one, or empty when it is out of sight.
    QRectF currentArea() const;
    double filled() const { return m_filled; }
    double typedFrom() const { return m_typedRow < 0 ? -1 : m_typedRow * m_style.line; }
    /// The pictures of the program, as far as they are inside the text.
    QList<ShownPicture> pictures() const;
    /// Where text on its way to the program is shown. Empty without any.
    QRectF composingArea() const;
    /// Null when there is no such row.
    const RowLayout *rowAt(int row) const;
    QVariant inputMethodQuery(Qt::InputMethodQuery query) const override;

    QString spokenName() const { return m_spokenName; }
    /// What a screen reader knows of the text.
    const Spoken &spoken();
    /// Where one of its letters is drawn. Null without such a letter.
    QRectF spokenArea(int at) const;
    /// The letter at a place, or -1.
    int spokenAt(const QPointF &place) const;

Q_SIGNALS:
    void spokenNameChanged();
    void workspaceChanged();
    void claudeChanged();
    void placeChanged();
    void pointedChanged();
    void pointedPictureChanged();
    /// The person typed something here.
    void typed();
    /// The person should hear a few words about what they just did.
    void told(const QString &words);
    /// The person wants a menu here. `address` is that of a link, or empty.
    void menuRequested(QPointF at, const QString &address, bool selected);
    void arrowsFollowTextChanged();
    void offerChanged();
    void promptChanged();
    void endingChanged();
    void titleChanged();
    void waitingChanged();
    void nightChanged();
    void naskhChanged();
    void textSizeChanged();
    void askChanged();
    /// What to do with the line of `holdsLine`. `safer` is the same with the bin.
    void lineAnswered(TerminalView::Answer answer, const QString &safer);
    void guideChanged();
    void findChanged();
    void currentAreaChanged();
    void failedChanged();
    void hintsChanged();
    void takesAnswersChanged();
    void answersChanged();
    /// The person wants to see the output folded.
    void foldRequested();
    /// What was asked for with `askOutline`.
    void outlineCame(const core::OutlineData &outline);
    void keepsOnTopChanged();
    void onTopChanged();
    void filledChanged();
    /// The person wants to look for a text.
    void findRequested();
    /// The person wants to write a long message.
    void writeRequested();
    /// The person wants to open a link. The line is 0 when none is known.
    void openRequested(const QUrl &address, int line);
    /// A new screen will be in the next frame.
    void screenTaken();

protected:
    void componentComplete() override;
    void itemChange(ItemChange change, const ItemChangeData &data) override;
    void geometryChange(const QRectF &now, const QRectF &before) override;
    void updatePolish() override;
    QSGNode *updatePaintNode(QSGNode *old, UpdatePaintNodeData *data) override;
    void keyPressEvent(QKeyEvent *event) override;
    void keyReleaseEvent(QKeyEvent *event) override;
    void inputMethodEvent(QInputMethodEvent *event) override;
    void focusInEvent(QFocusEvent *event) override;
    void focusOutEvent(QFocusEvent *event) override;
    void hoverMoveEvent(QHoverEvent *event) override;
    void hoverLeaveEvent(QHoverEvent *event) override;
    void dragEnterEvent(QDragEnterEvent *event) override;
    void dragMoveEvent(QDragMoveEvent *event) override;
    void dropEvent(QDropEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;
    void mouseDoubleClickEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void mouseReleaseEvent(QMouseEvent *event) override;
    void mouseUngrabEvent() override;
    void wheelEvent(QWheelEvent *event) override;
    void timerEvent(QTimerEvent *event) override;

private:
    void start();
    void fit();
    void show(const core::Frame &frame);
    /// Whether an act is one of a session, which is done then.
    bool act(core::ActKind act, const core::KeyPress &press);
    void takeNews();
    void lookForPrompt();
    void lookForOffer();
    void takeCopied();
    void writeText(const QString &text);
    void takeQuestion();
    void takeLink();
    void takeAsked();
    /// Copies what Claude replied last. It comes with `takeReply`.
    void askForReply();
    void takeReply();
    void follow(const core::Link &link);
    /// Puts a text on the clipboard, and says so if signs are hidden in it.
    void putOnClipboard(const QString &text);
    /// Pastes a text as if the person had copied it.
    void pasteText(const QString &text);
    /// Gives Claude the pictures that were copied. Returns whether there were any.
    bool pastePictures();
    /// Gives Claude the pictures in this. Returns whether there were any.
    bool givePictures(const QMimeData &data);
    /// Whether the session has a use for this when it is dropped.
    bool takes(const QMimeData &data) const;
    /// Asks where the link under the mouse leads.
    void noteTurn(int lines);
    void lookForLink();
    void setPointed(const QString &address);
    void takeMatches();
    QList<QRectF> foundAreas(bool current) const;
    /// Where some cells of a row are drawn.
    QList<QRectF> areasOf(int row, int from, int to) const;
    void setAsk(Ask ask, const QString &shown = {}, const QString &text = {});
    /// Whether the command at the prompt waits for a second word now.
    bool holdsBack(const core::KeyPress &press);
    void askAgain(const core::HeldCommand &held);
    void lookForGuide();
    bool has(QLatin1StringView extra) const;
    /// The mouse at a point of this item.
    core::MouseEvent mouseAt(QPointF at, core::MouseKind kind, core::MouseButton button,
                             Qt::KeyboardModifiers modifiers) const;
    void moveTo(QPointF at, core::MouseButton button, Qt::KeyboardModifiers modifiers);
    /// The words are asked for each time, so they follow the language.
    void setEnding(std::function<QString()> words);
    /// Draws all of it again, with other letters or colours.
    void restyle();
    void sendColours();
    Colours colours() const;
    /// Where the cursor stands, whether it shows or not.
    QRectF cursorArea() const;
    /// The row that draws the letter at the cursor, and its cell there.
    std::pair<int, int> cursorPlace() const;

    Workspace *m_workspace = nullptr;
    /// Where all of the text goes when it comes, and whether the editor opens it.
    QString m_textTo;
    bool m_textIsRead = false;
    QMetaObject::Connection m_styles;
    int m_id = 0;
    bool m_claude = false;
    bool m_arrowsFollowText = true;
    Offer m_offer = Offer::Nothing;
    QString m_offerText;
    QStringList m_program;
    QString m_folder;
    std::function<QString()> m_ending;
    QString m_title;
    QString m_waiting;
    bool m_night = true;
    bool m_naskh = false;
    Ask m_ask = Ask::Nothing;
    QString m_askText;
    /// What the question is about, unchanged.
    QString m_asked;
    /// The command that waits, and the key that would run it.
    struct
    {
        QString title;
        QString about;
        QString safer;
        core::KeyPress press = {};
        /// It was written outside of the session, and whoever asked runs it.
        bool isElsewhere = false;
    } m_heldBack;
    Guide m_guide = Guide::Nothing;
    QString m_guideWords;
    QVariantList m_guideParts;
    Way m_guideWay = Way::Nowhere;
    /// What stands at the prompt, and whether the shell asks for the rest of it.
    QString m_typed;
    bool m_typingMore = false;
    /// What Claude asks permission for.
    core::WishData m_asksFor{};
    /// Since the last key went to the program.
    QElapsedTimer m_sinceKey;
    QTimer m_guideAgain;
    std::optional<rust::Box<core::Session>> m_session;
    std::unique_ptr<QSocketNotifier> m_wake;
    static constexpr double NormalSize = 17;
    double m_textSize = NormalSize;
    Style m_style = Style::make(NormalSize);
    /// Letters still being put together, such as an accent waiting for its letter.
    QString m_composing;
    /// The place of a key that did something here, so its release stays here too.
    quint32 m_kept = 0;
    /// The keys that went down here and are not up yet, by their place.
    QSet<quint32> m_down;
    /// The row under the mouse, if the mouse moved after the last key.
    std::optional<int> m_pointed;
    /// The last press, to tell two or three quick ones from single ones.
    struct
    {
        QPointF at;
        quint64 time = 0;
        Qt::MouseButton button = Qt::NoButton;
        quint8 count = 0;
    } m_click;
    /// The button held down, and where the mouse is meanwhile.
    core::MouseButton m_held = core::MouseButton::None;
    QPointF m_mouse;
    Qt::KeyboardModifiers m_modifiers;
    /// The cell the session knows the mouse to be in.
    std::pair<int, int> m_mouseCell{-1, -1};
    /// Runs while a drag is held above or below the text.
    QBasicTimer m_beyond;
    /// Runs until the mouse has rested long enough to ask about a link.
    QBasicTimer m_rest;
    /// The last question about a link was with Ctrl, so a click would open it.
    bool m_wouldOpen = false;
    QString m_pointedAddress;
    int m_pointedPicture = 0;
    QRectF m_pictureWords;
    /// The link that the menu is about.
    core::Link m_menuLink{};
    /// Where a menu opens.
    QPointF m_pressed;
    struct
    {
        int total = 0;
        int above = 0;
    } m_place;
    /// Reads Claude's replies. The number tells the answers apart.
    std::optional<rust::Box<core::Reader>> m_reader;
    std::unique_ptr<QSocketNotifier> m_readerWake;
    quint32 m_turn = 0;
    /// How far the wheel turned without filling a line.
    int m_turned = 0;
    /// How many lines it was turned up without a way down.
    int m_turnedUp = 0;
    std::vector<core::Selected> m_selected;
    std::vector<core::FoundCells> m_found;
    core::Matches m_matches{};
    std::vector<core::FailedData> m_failed;
    /// A link in sight that a letter takes.
    struct Hint
    {
        core::HintData data;
        /// The row it is on, which it goes with.
        std::uint64_t serial = 0;
        QString letters;
    };
    void takeHints();
    void clearHints();
    /// Whether the key was for the letters.
    bool takeHint(const QKeyEvent &event, const core::KeyPress &press);
    std::vector<Hint> m_hints;
    void placeAnswers();
    bool m_takesAnswers = false;
    std::vector<core::ChoiceData> m_choices;
    QVariantList m_answers;
    /// What stands above them. The same answers can follow another question.
    QString m_aboveAnswers;
    QDeadlineTimer m_answersRest;
    /// Looks for the name of a picture at a place, or nowhere.
    void pointAtPicture(std::optional<QPointF> at);
    int m_prompt = -1;
    int m_typedRow = -1;
    /// The first of two letters.
    QString m_hintBegun;
    bool m_keepsOnTop = false;
    QString m_onTop;
    int m_onTopRow = 0;
    /// The rows from top to bottom, by the number the core gave each.
    std::vector<std::uint64_t> m_rows;
    double m_filled = 0;
    int m_columns = 0;
    std::vector<core::PictureData> m_pictures;
    Images m_images;
    std::unordered_map<std::uint64_t, std::unique_ptr<RowLayout>> m_layouts;
    struct Cursor
    {
        int row = 0;
        int cell = 0;
        bool visible = false;
        bool block = false;
    } m_cursor;

    Spoken readScreen() const;
    /// Tells screen readers what is new.
    void tellNews();
    QString m_spokenName;
    Spoken m_spoken;
    /// Whoever listens knows `m_spoken`, and hears of every change to it.
    bool m_followed = false;
    /// Runs for a while after something was told.
    QBasicTimer m_told;
    bool m_untold = false;
};
