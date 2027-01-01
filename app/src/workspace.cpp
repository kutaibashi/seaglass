#include "workspace.h"

#include <QDesktopServices>
#include <QDir>
#include <QFile>
#include <QFontDatabase>
#include <QGuiApplication>
#include <QQmlEngine>
#include <QRawFont>
#include <QSaveFile>
#include <QSettings>
#include <QStandardPaths>
#include <QTimerEvent>
#include <QWindow>

#include <algorithm>

#include "interface.h"
#include "opening.h"
#include "reasons.h"
#include "schemes.h"
#include "words.h"

namespace {

/// How the AI of a session is called in a sentence.
QString speakerOf(const RowsModel::Row &row)
{
    return row.claude ? QStringLiteral("Claude") : row.assistantName;
}

rust::Box<core::Desk> openDesk()
{
    const auto in = [](QStandardPaths::StandardLocation place, QStringView name) {
        return (QStandardPaths::writableLocation(place) + name).toUtf8();
    };
    const QByteArray data = in(QStandardPaths::GenericDataLocation, u"/seaglass");
    const QByteArray settings = in(QStandardPaths::GenericConfigLocation, u"/seaglass/settings.toml");
    const QByteArray keeper = Workspace::keeper.toUtf8();
    return core::open_desk(toRust(data), toRust(settings), toRust(keeper));
}

quint32 number(int id)
{
    return static_cast<quint32>(std::max(0, id));
}

/// A folder that says nothing about a session.
bool isPlain(const QString &folder, const QString &projectFolder)
{
    return folder == projectFolder || folder == QDir::homePath() || QDir(folder).isRoot();
}

/// Names, each once, with how often it is there.
QStringList counted(const rust::Vec<rust::String> &names)
{
    QStringList words;
    for (const rust::String &name : names)
        words += toQt(name);
    QStringList once = words;
    once.removeDuplicates();
    for (QString &word : once) {
        if (const auto count = words.count(word); count > 1)
            word += QStringLiteral(" ×%1").arg(count);
    }
    return once;
}

/// What a session is called when nothing gives it a name.
QString placeName(const QString &folder, const QString &projectFolder)
{
    return isPlain(folder, projectFolder) ? Workspace::tr("Commands") : QDir(folder).dirName();
}

} // namespace

Workspace::Workspace(QObject *parent)
    : QObject(parent)
    , m_desk(openDesk())
{
    static_assert(static_cast<int>(State::Failed) == static_cast<int>(core::StateKind::Failed));
    static_assert(static_cast<int>(Act::Speak) == static_cast<int>(core::ActKind::Speak));
    static_assert(static_cast<int>(Act::Go1) == static_cast<int>(core::ActKind::Go1));
    readSettings();
    // Whoever starts it in a folder wants to work there.
    const QString here = QDir::currentPath();
    if (!firstCommand.isEmpty())
        runAt(here, firstCommand, firstTitle);
    else if (m_desk->view().sessions.empty() || here != QDir::homePath() || folderNamed)
        m_desk->open_in_folder(toRust(here.toUtf8()));
    look();
    tick();
    m_second.start(1000, this);
    // What was finished out of sight is seen now.
    connect(qGuiApp, &QGuiApplication::focusWindowChanged, this, &Workspace::tick);
}

Workspace::~Workspace()
{
    quit();
}

void Workspace::timerEvent(QTimerEvent *event)
{
    if (event->timerId() == m_second.timerId())
        tick();
    else
        QObject::timerEvent(event);
}

bool Workspace::isActive()
{
    const QWindow *window = QGuiApplication::focusWindow();
    return window && window->isVisible();
}

void Workspace::tick()
{
    if (m_over)
        return;
    take(m_desk->tick(isActive()));
    for (const core::NoticeData &notice : m_desk->take_notices()) {
        const QString text = toQt(notice.text);
        switch (notice.kind) {
        case core::NoticeKind::Damaged:
            addNotice(tr("The saved projects and sessions were damaged, so this is a fresh start. The old files are in %1.")
                          .arg(::isolated(text)),
                      false);
            break;
        case core::NoticeKind::SavedElsewhere:
            addNotice(tr("Another window saves projects and sessions already. Changes in this one are lost when it closes."),
                      false);
            break;
        case core::NoticeKind::OldIsOpen:
            addNotice(tr("The window of Arabic Terminal is still open. That was the name of this program before. Close it and start "
                         "Seaglass again: your sessions and settings come along by themselves. If something still works there, "
                         "that window ends when it is done."),
                      false);
            break;
        case core::NoticeKind::Settings:
            addNotice(tr("Some lines of the settings file can't be used: %1. The file is %2.")
                          .arg(text.split(QStringLiteral(", ")).join(tr(", ", "between numbers")), ::isolated(m_settingsFile)),
                      true);
            break;
        case core::NoticeKind::SettingsNotSaved:
            addNotice(tr("The setting could not be saved: %1. The file is %2.")
                          .arg(reason(notice.number), ::isolated(m_settingsFile)),
                      true);
            break;
        default:
            addNotice(tr("Projects and sessions can't be saved: %1.").arg(reason(notice.number)), false);
            break;
        }
    }
}

QStringList Workspace::notices() const
{
    QStringList texts;
    for (const Notice &notice : m_notices)
        texts += notice.text;
    return texts;
}

void Workspace::addNotice(const QString &text, bool ofSettings)
{
    if (std::ranges::find(m_notices, text, &Notice::text) != m_notices.end())
        return;
    m_notices += {text, ofSettings};
    Q_EMIT noticesChanged();
}

void Workspace::dismissNotices()
{
    m_notices.clear();
    Q_EMIT noticesChanged();
}

void Workspace::advise(const QString &words)
{
    addNotice(words, false);
}

void Workspace::noteNews(int session)
{
    if (!m_over)
        take(m_desk->refresh(number(session), isActive()));
}

void Workspace::take(const core::News &news)
{
    if (news.settings)
        readSettings();
    if (news.changed)
        look();
    for (const core::AlertData &alert : news.alerts)
        Q_EMIT alerted(static_cast<int>(alert.session), static_cast<int>(alert.kind), alert.code, toQt(alert.text));
    for (const core::LongWay way : news.ways)
        tellShortWay(static_cast<Way>(way));
    if (isActive()) {
        for (const int session : m_shown + m_apart) {
            if (session != m_hidden)
                Q_EMIT seen(session);
        }
    }
}

void Workspace::readSettings()
{
    if (m_notices.removeIf([](const Notice &notice) { return notice.ofSettings; }) > 0)
        Q_EMIT noticesChanged();
    const core::SettingsData settings = m_desk->settings();
    m_textSize = settings.text_size;
    m_naskh = settings.naskh;
    m_editor = toQt(settings.editor);
    m_language = settings.arabic ? QStringLiteral("ar") : settings.english ? QStringLiteral("en") : QStringLiteral("system");
    m_alerts = settings.alerts;
    m_remind = settings.remind;
    m_cleanCopy = settings.clean_copy;
    m_shorterWays = settings.shorter_ways;
    m_keepOutput = settings.keep_output;
    m_stayAwake = settings.stay_awake;
    m_claudeLimits = settings.claude_limits;
    m_followsCalls = settings.calls;
    m_tellAway = settings.tell_away;
    m_checkUpdates = settings.check_updates;
    m_keepRunning = settings.keep_running;
    m_scrollback = static_cast<int>(settings.scrollback);
    m_rowLines = settings.row_lines;
    // Letters of different width would leave the grid.
    const QString font = toQt(settings.latin_font);
    const QString latin = QFontDatabase::isFixedPitch(font) ? font : QStringLiteral("IBM Plex Mono");
    const QString night = toQt(settings.night_colours);
    const QString day = toQt(settings.day_colours);
    const Tint tint = static_cast<Tint>(settings.tint);
    const bool otherStyle = latin != m_latinFont || m_lineSpace != settings.line_space || night != m_nightColours || day != m_dayColours
        || tint != m_tint;
    m_tint = tint;
    m_latinFont = latin;
    m_lineSpace = settings.line_space;
    m_nightColours = night;
    m_dayColours = day;
    if (otherStyle) {
        m_night = Scheme::of(night, static_cast<::Tint>(tint), true);
        m_day = Scheme::of(day, static_cast<::Tint>(tint), false);
    }
    m_extras.clear();
    for (const rust::String &extra : settings.extras)
        m_extras += toQt(extra);
    m_aiAddress = toQt(settings.ai_address);
    m_aiModel = toQt(settings.ai_model);
    m_voiceLanguage = settings.voice_english ? QStringLiteral("en") : settings.voice_arabic ? QStringLiteral("ar") : QStringLiteral("both");
    m_voiceWords = toQt(settings.voice_words);
    m_theme = settings.day ? Theme::Day : settings.night ? Theme::Night : Theme::Desktop;
    m_solidPanels = settings.solid_panels;
    m_arrowsFollowText = settings.arrows_follow_text;
    m_settingsFile = toQt(settings.file);
    const bool others = speak(settings.arabic    ? std::optional(QLocale::Arabic)
                              : settings.english ? std::optional(QLocale::English)
                                                 : std::nullopt);
    Q_EMIT settingsChanged();
    if (otherStyle)
        Q_EMIT styleChanged();
    if (others)
        componentComplete();
}

void Workspace::componentComplete()
{
    // What was made before the settings were read has other words.
    if (QQmlEngine *engine = qmlEngine(this)) {
        engine->retranslate();
        look();
    }
}

bool Workspace::changeKeys(Act act, const QString &keys)
{
    const bool done = m_desk->change_keys(static_cast<core::ActKind>(act), toRust(keys.toUtf8()));
    readSettings();
    look();
    return done;
}

QString Workspace::usualKeys(Act act)
{
    return toQt(core::usual_keys(static_cast<core::ActKind>(act)));
}

bool Workspace::changeSetting(const QString &name, const QString &value)
{
    const bool done = m_desk->change_setting(toRust(name.toUtf8()), toRust(value.toUtf8()));
    readSettings();
    tick();
    return done;
}

QString Workspace::settingsText() const { return toQt(m_desk->settings_text()); }

QString Workspace::usualSettings() const { return toQt(m_desk->usual_settings()); }

QString Workspace::textOfFile(const QUrl &file)
{
    constexpr qint64 Most = 256 * 1024;
    QFile from(file.toLocalFile());
    if (!from.open(QFile::ReadOnly) || from.size() > Most)
        return {};
    return QString::fromUtf8(from.read(Most));
}

Workspace::Weight Workspace::weighSettings(const QString &text) const
{
    static_assert(static_cast<int>(Weight::Forgets) == static_cast<int>(core::Weight::Forgets));
    return static_cast<Weight>(m_desk->weigh_settings(toRust(text.toUtf8())));
}

bool Workspace::replaceSettings(const QString &text)
{
    const bool done = m_desk->replace_settings(toRust(text.toUtf8()));
    readSettings();
    tick();
    return done;
}

bool Workspace::saveSettings(const QUrl &file) const
{
    const QByteArray text = settingsText().toUtf8();
    QSaveFile to(file.toLocalFile());
    return to.open(QFile::WriteOnly) && to.write(text) == text.size() && to.commit();
}

void Workspace::begin(const QString &answer)
{
    m_desk->begin(toRust(answer.toUtf8()));
    readSettings();
    tick();
}

QString Workspace::beginning() const
{
    return toQt(m_desk->beginning());
}

bool Workspace::hasClaude() const
{
    return m_desk->has_claude();
}

bool Workspace::isAtHome(int session) const
{
    return m_desk->is_at_home(number(session));
}

QString Workspace::folderNameOf(int session) const
{
    return QDir(folderOf(session)).dirName();
}

void Workspace::makeFolder(const QString &name)
{
    if (const QString folder = pathOf(m_desk->make_folder(toRust(name.toUtf8()))); !folder.isEmpty())
        addProject(QUrl::fromLocalFile(folder));
}

void Workspace::runLine(int session, const QString &line)
{
    m_desk->run_line(number(session), toRust(line.toUtf8()));
}

void Workspace::practise()
{
    const QString folder = toQt(m_desk->begin_practice(QGuiApplication::layoutDirection() == Qt::RightToLeft));
    if (folder.isEmpty())
        return;
    readSettings();
    m_desk->open_in_folder(toRust(folder.toUtf8()));
    look();
}

void Workspace::forgetLearned()
{
    m_desk->forget_learned();
    Q_EMIT settingsChanged();
}

void Workspace::openSettingsFile() const
{
    const QUrl file = QUrl::fromLocalFile(m_settingsFile);
    // This one can't run, so without an editor the desktop may open it.
    if (openingOf(file, 0, m_editor).program.isEmpty())
        QDesktopServices::openUrl(file);
    else
        openPlace(file, 0, m_editor);
}

void Workspace::countElsewhere(int but, const QString &text, bool pattern)
{
    m_desk->count_elsewhere(number(but), toRust(text.toUtf8()), pattern);
}

QVariant Workspace::countedElsewhere() const
{
    bool all = false;
    const auto counted = m_desk->counted_elsewhere(all);
    if (!all)
        return {};
    QVariantList found;
    for (const core::Elsewhere &one : counted) {
        const auto id = static_cast<int>(one.session);
        const auto row = std::ranges::find_if(m_rows.rows(), [id](const RowsModel::Row &known) { return known.kind == RowsModel::Kind::Session && known.id == id; });
        found += QVariantMap{{QStringLiteral("session"), id},
                             {QStringLiteral("name"), row != m_rows.rows().end() ? row->title : QString()},
                             {QStringLiteral("count"), one.count}};
    }
    return found;
}

bool Workspace::offers(Act act) const
{
    if (act == Act::OwnWindow)
        return m_extras.contains(QStringLiteral("more_windows"));
    if (act == Act::Ask)
        return m_extras.contains(QStringLiteral("ai"));
    return act >= Act::Rename || m_desk->offers(static_cast<core::ActKind>(act));
}

void Workspace::clearSearch()
{
    m_desk->clear_library();
}

QStringList Workspace::latinFonts()
{
    QStringList fonts;
    const QStringList all = QFontDatabase::families(QFontDatabase::Latin);
    for (const QString &font : all) {
        // Some have signs only, and say they know Latin.
        if (QFontDatabase::isFixedPitch(font) && !QFontDatabase::isPrivateFamily(font)
            && QRawFont::fromFont(QFont(font)).supportsCharacter(QLatin1Char('a')))
            fonts += font;
    }
    return fonts;
}

QVariantList Workspace::colourChoices(bool night) const
{
    const auto choice = [](const QString &value, const QString &text, const Colours &colours) {
        // The letters, and what programs mark as wrong, right and worth a look.
        const QVariantList inks{colours.text, colours.sixteen[1], colours.sixteen[2], colours.sixteen[3]};
        return QVariantMap{{QStringLiteral("value"), value}, {QStringLiteral("text"), text},
                           {QStringLiteral("ground"), colours.ground}, {QStringLiteral("inks"), inks}};
    };
    QVariantList choices{choice(QStringLiteral("glass"), tr("Glass"), Colours::of(static_cast<::Tint>(m_tint), night))};
    for (const Scheme &scheme : Scheme::all()) {
        if (scheme.night == night)
            choices += choice(scheme.value, scheme.name, scheme.colours);
    }
    return choices;
}

QFont Workspace::textFont() const
{
    QFont font = QGuiApplication::font();
    font.setFamilies(font.families().first(1) + arabicFamilies(m_naskh));
    font.setPointSizeF(m_textSize);
    return font;
}

QFont Workspace::sessionFont(double points, bool arabic) const
{
    QFont font = QGuiApplication::font();
    const QStringList latin{m_latinFont, QStringLiteral("IBM Plex Mono")};
    font.setFamilies(arabic ? arabicFamilies(m_naskh) + latin : latin + arabicFamilies(m_naskh));
    font.setPointSizeF(points);
    return font;
}

QFont Workspace::codeFont() const
{
    return sessionFont(m_textSize * 0.8, false);
}

QString Workspace::wordFor(core::StateKind state, bool reply)
{
    switch (state) {
    case core::StateKind::NeedsYou:
        return tr("needs you");
    case core::StateKind::Failed:
        return tr("failed");
    case core::StateKind::Working:
        return tr("working");
    case core::StateKind::Finished:
        return reply ? tr("reply finished") : tr("finished");
    default:
        return {};
    }
}

QString Workspace::placeOf(int session) const
{
    const auto row = std::ranges::find(m_panes.rows(), session, &RowsModel::Row::id);
    if (row == m_panes.rows().end())
        return {};
    if (!row->projectName.isEmpty())
        return row->projectName;
    // "Commands" would tell nobody where.
    return row->name.isEmpty() && !isPlain(row->folder, {}) ? QDir(row->folder).dirName() : row->name;
}

QString Workspace::folderOf(int session) const
{
    const auto row = std::ranges::find(m_panes.rows(), session, &RowsModel::Row::id);
    return row == m_panes.rows().end() ? QString() : row->folder;
}

QString Workspace::stillNeedsYou(int session) const
{
    const auto row = std::ranges::find(m_panes.rows(), session, &RowsModel::Row::id);
    const QString speaker = row == m_panes.rows().end() ? QString() : speakerOf(*row);
    const QString place = placeOf(session);
    if (speaker.isEmpty())
        return place.isEmpty() ? tr("A program still waits for you") : tr("A program still waits for you in %1").arg(::isolated(place));
    return place.isEmpty() ? tr("%1 still waits for you").arg(speaker) : tr("%1 still waits for you in %2").arg(speaker, ::isolated(place));
}

QString Workspace::needsYou(int session) const
{
    const auto row = std::ranges::find(m_panes.rows(), session, &RowsModel::Row::id);
    const QString speaker = row == m_panes.rows().end() ? QString() : speakerOf(*row);
    const QString place = placeOf(session);
    if (speaker.isEmpty())
        return place.isEmpty() ? tr("A program needs you") : tr("A program needs you in %1").arg(::isolated(place));
    return place.isEmpty() ? tr("%1 needs you").arg(speaker) : tr("%1 needs you in %2").arg(speaker, ::isolated(place));
}

QString Workspace::finishedReply(int session) const
{
    const auto row = std::ranges::find(m_panes.rows(), session, &RowsModel::Row::id);
    const QString speaker = row == m_panes.rows().end() ? QString() : speakerOf(*row);
    const QString place = placeOf(session);
    return place.isEmpty() ? tr("%1 finished its reply").arg(speaker)
                           : tr("%1 finished its reply in %2").arg(speaker, ::isolated(place));
}

bool Workspace::runsClaude(int session) const
{
    const auto row = std::ranges::find(m_panes.rows(), session, &RowsModel::Row::id);
    return row != m_panes.rows().end() && row->claude;
}

bool Workspace::talks(int session) const
{
    const auto row = std::ranges::find(m_panes.rows(), session, &RowsModel::Row::id);
    return row != m_panes.rows().end() && row->talks;
}

QString Workspace::whyNoTalk(int session) const
{
    if (runsClaude(session))
        return tr("Claude has not replied here yet.");
    return talks(session) ? tr("The conversation with %1 is known once you have sent a message.").arg(speakerIn(session))
                          : tr("This works for Claude Code, Codex and Antigravity. None of them has run in this session yet.");
}

QString Workspace::speakerIn(int session) const
{
    const auto row = std::ranges::find(m_panes.rows(), session, &RowsModel::Row::id);
    const QString speaker = row == m_panes.rows().end() ? QString() : speakerOf(*row);
    return speaker.isEmpty() ? tr("The program") : speaker;
}

QString Workspace::titleOf(int session) const
{
    const auto row = std::ranges::find(m_panes.rows(), session, &RowsModel::Row::id);
    return row == m_panes.rows().end() ? QString() : row->title;
}

int Workspace::projectNumberOf(int session) const
{
    const auto row = std::ranges::find(m_panes.rows(), session, &RowsModel::Row::id);
    return row == m_panes.rows().end() ? 0 : row->project;
}

void Workspace::setFolded(int project, bool folded)
{
    m_desk->set_folded(number(project), folded);
    look();
}

void Workspace::forgetAway(int session)
{
    m_desk->forget_away(number(session));
    look();
}

void Workspace::setSidebarWidth(int width)
{
    m_desk->set_sidebar_width(number(width));
    look();
}

void Workspace::setEarlierFolded(bool folded)
{
    m_desk->set_earlier_folded(folded);
    look();
}

QString Workspace::told(const Waiting &waiting, bool byName) const
{
    if (waiting.count == 0)
        return {};
    if (waiting.count > 1) {
        const QString all = tr("%n sessions wait for you", nullptr, waiting.count);
        return waiting.minutes > 0 ? tr("%1, the longest for %2").arg(all, sinceWords(waiting.minutes)) : all;
    }
    const auto row = std::ranges::find(m_panes.rows(), waiting.session, &RowsModel::Row::id);
    // Until a talk has a topic its name is that of the program, which tells nobody where.
    const bool named = row != m_panes.rows().end() && !row->assistantName.isEmpty() && !row->name.isEmpty()
        && row->name != row->assistantName;
    if (!byName || !named)
        return needsYou(waiting.session);
    return tr("%1 needs you in %2").arg(speakerOf(*row), ::isolated(row->name));
}

QString Workspace::sinceWords(int minutes)
{
    constexpr int Hour = 60;
    constexpr int Day = 24 * Hour;
    if (minutes < 0)
        return {};
    if (minutes == 0)
        return tr("now");
    if (minutes < Hour)
        return tr("%n min", nullptr, minutes);
    return minutes < Day ? tr("%n h", nullptr, minutes / Hour) : tr("%n d", nullptr, minutes / Day);
}

QString Workspace::wordsOf(const core::SessionData &session)
{
    const QString words = toQt(session.words);
    switch (session.words_kind) {
    case core::WordsKind::Asked:
        return tr("You: %1").arg(::isolated(words));
    case core::WordsKind::Calls: {
        const int running = words.toInt();
        return running == 1 ? tr("1 call running") : tr("%n calls running", nullptr, running);
    }
    default:
        return doing(session.words_kind, words, session.state == core::StateKind::NeedsYou);
    }
}

QString Workspace::doing(core::WordsKind kind, const QString &words, bool asks)
{
    if (words.isEmpty() && kind != core::WordsKind::Plan)
        return {};
    const QString name = ::isolated(words);
    switch (kind) {
    case core::WordsKind::Said:
    case core::WordsKind::Question:
        return fromItsSide(words);
    case core::WordsKind::Command:
        return (asks ? tr("Run %1?") : tr("Running %1")).arg(name);
    case core::WordsKind::Change:
        return (asks ? tr("May I edit %1?") : tr("Editing %1")).arg(name);
    case core::WordsKind::Read:
        return (asks ? tr("May I read %1?") : tr("Reading %1")).arg(name);
    case core::WordsKind::Look:
        return tr("Looking at %1").arg(name);
    case core::WordsKind::Draw:
        return tr("Drawing %1").arg(name);
    case core::WordsKind::Search:
        return (asks ? tr("Look for %1?") : tr("Looking for %1")).arg(name);
    case core::WordsKind::Page:
        return (asks ? tr("Open %1?") : tr("Reading %1")).arg(name);
    case core::WordsKind::LookUp:
        return (asks ? tr("Search the web for %1?") : tr("Searching the web for %1")).arg(name);
    case core::WordsKind::Helper:
        return tr("With a helper: %1").arg(name);
    case core::WordsKind::Plan:
        return asks ? tr("Shall I begin with this plan?") : tr("Making a plan");
    case core::WordsKind::Tool:
        return (asks ? tr("Use %1?") : tr("Using %1")).arg(name);
    default:
        return {};
    }
}

void Workspace::look()
{
    using Row = RowsModel::Row;
    const core::DeskView view = m_desk->view();
    std::vector<Row> rows;
    std::vector<Row> panes;
    // What a folded project says of those in it: who needs the person comes first,
    // then what failed or ended unseen, and then what works.
    const auto foldUp = [&](Row &project) {
        const auto weight = [](const core::SessionData &session) {
            if (session.state == core::StateKind::NeedsYou)
                return 3;
            if (session.unread)
                return 2;
            return session.state == core::StateKind::Working ? 1 : 0;
        };
        int most = 0;
        for (const core::SessionData &session : view.sessions) {
            if (static_cast<int>(session.project) != project.id)
                continue;
            ++project.count;
            if (project.folded && weight(session) > most) {
                most = weight(session);
                project.state = static_cast<int>(session.state);
                project.word = wordFor(session.state, session.reply);
                project.unread = session.unread;
            }
        }
    };
    // A branch belongs to a folder, so it is told once, by the first session there.
    const auto branchOf = [&](const Row &project) {
        QString branch;
        for (const core::SessionData &session : view.sessions) {
            if (static_cast<int>(session.project) != project.id || session.branch.empty())
                continue;
            if (pathOf(session.folder) == project.folder)
                return toQt(session.branch);
            if (branch.isEmpty())
                branch = toQt(session.branch);
        }
        return branch;
    };
    const auto addSessions = [&](const Row &project) {
        for (const core::SessionData &session : view.sessions) {
            if (static_cast<int>(session.project) != project.id)
                continue;
            Row row;
            row.id = static_cast<int>(session.id);
            row.project = project.id;
            row.projectName = project.title;
            row.colour = project.colour;
            row.folder = pathOf(session.folder);
            row.name = toQt(session.name);
            row.claude = session.claude;
            row.talks = session.talks;
            row.assistant = toQt(session.assistant);
            row.assistantName = toQt(session.assistant_name);
            if (session.has_profile)
                row.profile = session.profile.empty() ? tr("default") : toQt(session.profile);
            // What failed or is done is about the command that ran.
            const bool ended = session.state == core::StateKind::Failed || session.state == core::StateKind::Finished;
            row.last = toQt(session.last);
            row.title = !row.name.isEmpty()        ? row.name
                : !row.assistantName.isEmpty()     ? row.assistantName
                : ended && !row.last.isEmpty()     ? row.last
                                                   : placeName(row.folder, project.folder);
            if (row.last == row.title)
                row.last.clear();
            row.state = static_cast<int>(session.state);
            row.word = wordFor(session.state, session.reply);
            row.unread = session.unread;
            row.done = session.done;
            row.away = session.away;
            // How far it is says more than that it works.
            if (session.state == core::StateKind::Working && session.progress >= 0) {
                row.progress = session.progress;
                row.progressFailed = session.progress_failed;
                row.word = tr("%1%").arg(row.progress);
            }
            row.account = accountName(toQt(session.account), toQt(session.assistant));
            row.full = session.full;
            row.offersProject = session.offers_project;
            row.branch = toQt(session.branch);
            if (row.branch == project.branch)
                row.branch.clear();
            if (session.on_server) {
                row.onServer = true;
                // The name often says it already.
                row.branch = toQt(session.server);
                if (row.title.contains(row.branch))
                    row.branch.clear();
            }
            row.words = wordsOf(session);
            row.calls = callCountsOf(session.calls);
            row.address = toQt(session.address);
            row.line = toQt(session.line);
            row.since = sinceWords(session.minutes);
            const auto place = std::distance(view.sessions.data(), &session) + 1;
            row.number = place <= 9 ? static_cast<int>(place) : 0;
            if (!project.folded)
                rows.push_back(row);
            panes.push_back(row);
        }
    };
    for (const core::ProjectData &project : view.projects) {
        Row row;
        row.kind = RowsModel::Kind::Project;
        row.id = static_cast<int>(project.id);
        row.project = row.id;
        row.title = toQt(project.name);
        row.folder = pathOf(project.folder);
        row.keeps = project.keeps;
        row.colour = project.colour;
        row.account = toQt(project.account);
        row.folded = project.folded;
        row.branch = branchOf(row);
        foldUp(row);
        rows.push_back(row);
        addSessions(row);
    }
    const bool others = std::ranges::any_of(view.sessions, [](const auto &session) { return session.project == 0; });
    if (others) {
        Row row;
        row.kind = RowsModel::Kind::Other;
        const auto isAtHome = [](const auto &session) { return session.project != 0 || pathOf(session.folder) == QDir::homePath(); };
        row.title = std::ranges::all_of(view.sessions, isAtHome) ? tr("Home") : tr("Other");
        row.folded = view.others_folded;
        foldUp(row);
        rows.push_back(row);
        row.title.clear();
        addSessions(row);
    }
    // A panel keeps its place in the list, whatever the order in the sidebar.
    std::ranges::sort(panes, {}, &Row::id);

    m_shown = QList<int>(view.shown.begin(), view.shown.end());
    m_together = QList<int>(view.together.begin(), view.together.end());
    m_whole = view.whole;
    m_across = view.across;
    m_down = view.down;
    m_canReopen = view.can_reopen;
    m_limits = limitsOf(view.limits);
    m_earlierFolded = view.earlier_folded;
    QList<Earlier> earlier;
    for (const core::EarlierData &talk : view.earlier) {
        const auto project = std::ranges::find(view.projects, talk.project, &core::ProjectData::id);
        earlier += {Talk::of(talk.name, talk.folder), fromItsSide(toQt(talk.title)), sinceWords(talk.minutes),
                    project == view.projects.end() ? 0 : project->colour, callCountsOf(talk.calls)};
    }
    if (earlier != m_earlier) {
        m_earlier = std::move(earlier);
        Q_EMIT earlierChanged();
    }
    m_focused = static_cast<int>(view.focused);
    m_visited.removeAll(m_focused);
    m_visited.removeIf([&](int session) { return std::ranges::find(panes, session, &Row::id) == panes.end(); });
    if (m_focused > 0)
        m_visited.prepend(m_focused);
    m_sidebarHidden = view.sidebar_hidden;
    m_sidebarWidth = static_cast<int>(view.sidebar_width);
    m_rows.become(rows);
    m_panes.become(panes);
    const auto waiting = [](const core::WaitingData &data) {
        return Waiting{static_cast<int>(data.count), static_cast<int>(data.longest), static_cast<int>(data.minutes)};
    };
    m_waiting = waiting(view.waiting);
    m_elsewhere = waiting(view.elsewhere);
    Q_EMIT changed();
    if (const QList<int> apart(view.apart.begin(), view.apart.end()); apart != m_apart || static_cast<int>(view.dropped) != m_dropped) {
        m_apart = apart;
        m_dropped = static_cast<int>(view.dropped);
        Q_EMIT apartChanged();
    }
}

QSize Workspace::windowSize() const
{
    const core::WindowData window = m_desk->window();
    return {static_cast<int>(window.width), static_cast<int>(window.height)};
}

bool Workspace::windowMaximised() const
{
    return m_desk->window().maximised;
}

void Workspace::keepWindow(int width, int height, bool maximised)
{
    m_desk->set_window({number(width), number(height), maximised});
}

bool Workspace::act(Act act)
{
    switch (act) {
    case Act::NewSession:
        m_desk->open_session();
        break;
    case Act::Split:
        m_desk->split();
        break;
    case Act::NextWaiting:
        if (const auto next = static_cast<int>(m_desk->show_next_waiting()); m_apart.contains(next))
            Q_EMIT apartWanted(next);
        break;
    case Act::Next:
        m_desk->step(1);
        break;
    case Act::Previous:
        m_desk->step(-1);
        break;
    case Act::Whole:
        m_desk->toggle_whole();
        break;
    case Act::Reopen:
        if (m_desk->reopen() == 0)
            advise(tr("No session was closed since the window opened."));
        break;
    case Act::Bigger:
        changeTextSize(1);
        break;
    case Act::Smaller:
        changeTextSize(-1);
        break;
    case Act::NormalSize:
        changeTextSize(0);
        break;
    default:
        if (act < Act::Go1 || act > Act::Go9)
            return false;
        if (const auto session = static_cast<int>(m_desk->session_at(static_cast<std::size_t>(act) - static_cast<std::size_t>(Act::Go1) + 1)))
            show(session);
        return true;
    }
    look();
    tick();
    return true;
}

QString Workspace::isolated(const QString &text) const
{
    return ::isolated(text);
}

void Workspace::wentLong(Way way)
{
    if (m_desk->went_long(static_cast<core::LongWay>(way)))
        tellShortWay(way);
}

void Workspace::wentShort(Act act)
{
    m_desk->went_short(static_cast<core::ActKind>(act));
}

void Workspace::tellShortWay(Way way)
{
    const auto tell = [&](Act act, const QString &words) {
        // Somebody may have taken its keys away.
        if (const QString keys = keysOf(act); !keys.isEmpty())
            Q_EMIT tipped(words.arg(::isolated(keys)));
    };
    switch (way) {
    case Way::Copy:
        return tell(Act::Copy, tr("%1 copies, too."));
    case Way::Paste:
        return tell(Act::Paste, tr("%1 pastes, too."));
    case Way::Sessions:
        return tell(Act::Switch, tr("%1 goes to any session by its name."));
    case Way::Scroll:
        return tell(Act::CommandBefore, tr("%1 goes up to the command before."));
    case Way::Resume:
        return tell(Act::Palette, tr("%1 finds your earlier conversations, too."));
    case Way::Changes:
        return tell(Act::Changes, tr("%1 shows what changed, beside the session."));
    case Way::Saved:
        return tell(Act::Palette, tr("You run this often. %1 finds it, and Ctrl+S saves it there."));
    case Way::None:
        break;
    }
}

QString Workspace::keysOf(Act act) const
{
    return act < Act::Rename ? toQt(m_desk->keys_of(static_cast<core::ActKind>(act))) : QString();
}

bool Workspace::fits(const QString &wanted, const QString &text)
{
    const QByteArray what = wanted.toUtf8();
    const QByteArray in = text.toUtf8();
    return core::fit(toRust(what), toRust(in)).fits;
}

bool Workspace::animates()
{
    const QString file = QStandardPaths::locate(QStandardPaths::GenericConfigLocation, QStringLiteral("kdeglobals"));
    const QSettings desktop(file, QSettings::IniFormat);
    return file.isEmpty() || desktop.value(QStringLiteral("KDE/AnimationDurationFactor"), 1.0).toDouble() > 0;
}

void Workspace::resume(const Talk &talk)
{
    const QByteArray where = talk.folder.toUtf8();
    m_desk->resume(talk.name(), toRust(where));
    look();
}

bool Workspace::goOn(const core::TalkName &call, const QString &folder, const QString &instead)
{
    const quint32 session = m_desk->go_on(call, toRust(folder.toUtf8()), toRust(instead.toUtf8()));
    look();
    return session != 0;
}

void Workspace::putCommand(const QString &line, int session)
{
    const auto there = static_cast<int>(m_desk->put_command(number(session), toRust(line.toUtf8())));
    look();
    if (session != 0)
        show(there);
}

void Workspace::guess(int session, const QString &line)
{
    if (const int wake = m_desk->guess_fd(); !m_guessWake && wake >= 0) {
        m_guessWake = std::make_unique<QSocketNotifier>(wake, QSocketNotifier::Read);
        connect(m_guessWake.get(), &QSocketNotifier::activated, this, [this] {
            const core::GuessesData found = m_desk->take_guesses();
            if (!found.fresh)
                return;
            QVariantList guesses;
            for (const core::GuessData &guess : found.guesses)
                guesses += QVariantMap{{QStringLiteral("line"), toQt(guess.line)},
                                       {QStringLiteral("shown"), toQt(guess.shown)},
                                       {QStringLiteral("isFile"), guess.is_file}};
            Q_EMIT guessed(static_cast<int>(found.session), toQt(found.line), guesses);
        });
    }
    m_desk->guess(number(session), toRust(line.toUtf8()));
}

void Workspace::setLines(double across, double down)
{
    m_desk->set_lines(across, down);
    look();
}

void Workspace::changeTextSize(double points)
{
    m_desk->change_text_size(points);
    readSettings();
}

void Workspace::setSidebarHidden(bool hidden)
{
    m_desk->set_sidebar_hidden(hidden);
    look();
}

void Workspace::openIn(int project)
{
    if (project > 0)
        m_desk->open_in_project(number(project));
    else
        m_desk->open_in_folder(toRust(QDir::homePath().toUtf8()));
    look();
}

void Workspace::openAt(const QString &folder)
{
    m_desk->open_in_folder(toRust(folder.toUtf8()));
    look();
}

int Workspace::startClaude(const QString &words)
{
    const auto session = static_cast<int>(m_desk->start_claude(toRust(words.toUtf8())));
    m_withWords += session;
    look();
    return session;
}

bool Workspace::beganWithWords(int session)
{
    return m_withWords.removeAll(session) > 0;
}

void Workspace::runAt(const QString &folder, const QStringList &command, const QString &title)
{
    rust::Vec<rust::String> words;
    for (const QString &word : command) {
        const QByteArray plain = word.toUtf8();
        words.push_back(rust::String(plain.constData(), static_cast<std::size_t>(plain.size())));
    }
    const QByteArray where = folder.toUtf8();
    const QByteArray called = title.toUtf8();
    m_desk->run_in_folder(toRust(where), {words.data(), words.size()}, toRust(called));
    look();
}

void Workspace::show(int session)
{
    if (m_apart.contains(session)) {
        Q_EMIT apartWanted(session);
        return;
    }
    if (session == m_focused)
        return;
    m_desk->show(number(session));
    look();
    tick();
}

void Workspace::showBeside(int session, int other)
{
    m_desk->show_beside(number(session), number(other));
    look();
}

void Workspace::dropDown()
{
    m_desk->drop_down();
    look();
    tick();
}

void Workspace::setHidden(int session)
{
    m_hidden = session;
    m_desk->set_hidden(number(session));
    tick();
}

void Workspace::setApart(int session, bool apart)
{
    m_desk->set_apart(number(session), apart);
    look();
    tick();
}

QVariantList Workspace::savedTexts(int session) const
{
    QVariantList found;
    for (const core::TextData &text : m_desk->saved_texts(number(session))) {
        const auto of = [&](const RowsModel::Row &row) {
            return row.kind == RowsModel::Kind::Project && row.id == static_cast<int>(text.project);
        };
        const auto project = std::ranges::find_if(m_rows.rows(), of);
        found += QVariantMap{{QStringLiteral("id"), static_cast<int>(text.id)},
                             {QStringLiteral("isCommand"), text.command},
                             {QStringLiteral("text"), toQt(text.text)},
                             {QStringLiteral("project"), project == m_rows.rows().end() ? QString() : project->title}};
    }
    return found;
}

void Workspace::keepText(const QString &text, bool isCommand, int session)
{
    if (m_desk->keep_text(toRust(text.toUtf8()), isCommand, number(session)))
        Q_EMIT textsChanged();
    else if (!text.trimmed().isEmpty())
        advise(tr("This text is too long to be saved."));
}

void Workspace::forgetText(int id)
{
    m_desk->forget_text(number(id));
    Q_EMIT textsChanged();
}

QString Workspace::projectOf(int session) const
{
    const auto pane = std::ranges::find(m_panes.rows(), session, &RowsModel::Row::id);
    return pane == m_panes.rows().end() ? QString() : pane->projectName;
}

QString Workspace::lastCommand(int session) const
{
    return toQt(m_desk->last_command(number(session)));
}

Inside::Answer Workspace::askedFromInside(uint process, Inside::Wish wish, const QString &text, const QString &line)
{
    using Answer = Inside::Answer;
    if (!has(QLatin1StringView("sessions_from_inside")))
        return Answer::Off;
    const quint32 session = m_desk->session_of(process);
    if (session == 0)
        return Answer::Outside;
    const int id = static_cast<int>(session);
    switch (wish) {
    case Inside::Wish::Open: {
        if (!QDir::isAbsolutePath(text) || !QFileInfo(text).isDir())
            return Answer::Wrong;
        const bool opened = m_desk->open_behind(session, toRust(text.toUtf8()), toRust(line.toUtf8())) != 0;
        look();
        return opened ? Answer::Done : Answer::Many;
    }
    case Inside::Wish::Show: {
        const QUrl file = QUrl::fromLocalFile(text);
        if (!QDir::isAbsolutePath(text) || !isPage(file, 0))
            return Answer::Wrong;
        const QString name = toQt(m_desk->offer_page(toRust(text.toUtf8())));
        if (name.isEmpty())
            return Answer::Many;
        Q_EMIT pageWanted(id, file, name);
        return Answer::Done;
    }
    case Inside::Wish::Say: {
        if (text.trimmed().isEmpty())
            return Answer::Wrong;
        const QString words = toQt(m_desk->hear(session, toRust(text.toUtf8())));
        if (words.isEmpty())
            return Answer::Many;
        const bool isSeen = isActive() && id != m_hidden && (m_shown.contains(id) || m_apart.contains(id));
        if (isSeen || !m_alerts)
            Q_EMIT said(id, words);
        else
            Q_EMIT alerted(id, static_cast<int>(core::AlertKind::Message), 0, words);
        return Answer::Done;
    }
    }
    return Answer::Wrong;
}

QStringList Workspace::blanks(const QString &command)
{
    QStringList names;
    for (const rust::String &name : core::blanks(toRust(command.toUtf8())))
        names += toQt(name);
    return names;
}

QString Workspace::filled(const QString &command, const QStringList &values)
{
    rust::Vec<rust::String> all;
    for (const QString &value : values) {
        const QByteArray bytes = value.toUtf8();
        all.push_back(rust::String(bytes.constData(), static_cast<std::size_t>(bytes.size())));
    }
    return toQt(core::filled(toRust(command.toUtf8()), {all.data(), all.size()}));
}

void Workspace::showAlone(int session)
{
    m_desk->show_alone(number(session));
    look();
}

void Workspace::rename(int session, const QString &name)
{
    m_desk->rename(number(session), toRust(name.toUtf8()));
    look();
}

void Workspace::moveSession(int session, int before)
{
    m_desk->move_session(number(session), number(before));
    look();
}

void Workspace::addProject(const QUrl &folder)
{
    if (!folder.isLocalFile())
        return;
    const QString path = QDir::cleanPath(folder.toLocalFile());
    m_desk->open_in_project(m_desk->add_project(toRust(path.toUtf8())));
    look();
}

void Workspace::makeProject(int session)
{
    m_desk->make_project(number(session));
    look();
}

void Workspace::removeProject(int project)
{
    m_desk->remove_project(number(project));
    look();
}

void Workspace::moveProject(int project, int before)
{
    m_desk->move_project(number(project), number(before));
    look();
}

void Workspace::setColour(int project, int colour)
{
    m_desk->set_colour(number(project), static_cast<quint8>(colour));
    look();
}

void Workspace::setKeeps(int project, bool keeps)
{
    m_desk->set_keeps(number(project), keeps);
    look();
}

QString Workspace::workFolder(int session) const
{
    const auto &panes = m_panes.rows();
    const auto pane = std::ranges::find(panes, session, &RowsModel::Row::id);
    if (pane == panes.end())
        return {};
    const core::ConversationData talk = m_desk->conversation(number(session));
    return pane->talks && !talk.folder.empty() ? pathOf(talk.folder) : pane->folder;
}

QStringList Workspace::accounts()
{
    QStringList accounts;
    for (const rust::String &account : m_desk->accounts())
        accounts += toQt(account);
    return accounts;
}

QString Workspace::accountName(const QString &account, const QString &assistant)
{
    if (account.isEmpty())
        return {};
    const QByteArray folder = account.toUtf8();
    const QByteArray program = assistant.toUtf8();
    const QString name = toQt(core::account_name(toRust(program), toRust(folder)));
    return name.isEmpty() ? tr("default") : name;
}

void Workspace::setAccount(int project, const QString &account)
{
    const QByteArray folder = account.toUtf8();
    m_desk->set_account(number(project), toRust(folder));
    look();
}

bool Workspace::hasDraft(int session)
{
    Q_EMIT draftsWanted();
    return !m_desk->draft(number(session)).empty() || !m_desk->pictures(number(session)).empty()
        || !m_desk->notes(number(session)).empty();
}

QStringList Workspace::stops(int session) const
{
    return counted(session > 0 ? m_desk->stops(number(session)) : m_desk->stops_all());
}

QStringList Workspace::stopsEverything() const
{
    return counted(m_desk->stops_everything());
}

void Workspace::close(int session)
{
    m_desk->close(number(session));
    look();
}

void Workspace::noteEnd(int session)
{
    if (!m_over && m_desk->is_through(number(session)))
        close(session);
}

void Workspace::quit(bool stop)
{
    if (!m_over)
        Q_EMIT ending();
    m_over = true;
    m_second.stop();
    m_desk->quit(stop);
}
