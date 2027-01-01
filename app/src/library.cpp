#include "library.h"

#include <QRegularExpression>
#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>

#include <algorithm>
#include <array>
#include <iterator>
#include <ranges>
#include <tuple>
#include <utility>

#include "interface.h"
#include "opening.h"
#include "recent.h"
#include "words.h"

namespace {

/// Of each group, when all of them are looked through.
constexpr std::size_t MostOfAGroup = 4;
/// So many are asked for then, because some of them are left out.
constexpr quint32 MostAsked = 12;
/// Of each, where one begins.
constexpr quint32 MostToBegin = 7;
/// Where nothing but one kind is wanted.
constexpr quint32 MostOfAKind = 100;
constexpr int Page = 8;

struct Action
{
    Workspace::Act act;
    const char *words;
    /// What it does, where the words don't say all of it.
    const char *say = nullptr;

    QString translated() const { return QCoreApplication::translate("Library", words); }
};

/// In the order in which they are offered.
constexpr std::array Actions{
    Action{Workspace::Act::NewSession, QT_TRANSLATE_NOOP("Library", "New session"),
           QT_TRANSLATE_NOOP("Library", "Opens in the folder of this session.")},
    Action{Workspace::Act::Split, QT_TRANSLATE_NOOP("Library", "New session beside this one"),
           QT_TRANSLATE_NOOP("Library", "Up to four stand side by side.")},
    Action{Workspace::Act::NextWaiting, QT_TRANSLATE_NOOP("Library", "Go to the next session that waits or is done")},
    Action{Workspace::Act::AddProject, QT_TRANSLATE_NOOP("Library", "Add a project"),
           QT_TRANSLATE_NOOP("Library", "You choose a folder. Its sessions stand together in the sidebar.")},
    Action{Workspace::Act::Sidebar, QT_TRANSLATE_NOOP("Library", "Show or hide the sidebar")},
    Action{Workspace::Act::Rename, QT_TRANSLATE_NOOP("Library", "Rename the session")},
    Action{Workspace::Act::MakeProject, QT_TRANSLATE_NOOP("Library", "Make this folder a project"),
           QT_TRANSLATE_NOOP("Library", "Its sessions stand together in the sidebar then.")},
    Action{Workspace::Act::Write, QT_TRANSLATE_NOOP("Library", "Write a long message"),
           QT_TRANSLATE_NOOP("Library", "A box with room for many lines and for pictures. You send it when it is ready.")},
    Action{Workspace::Act::Speak, QT_TRANSLATE_NOOP("Library", "Type by speaking"),
           QT_TRANSLATE_NOOP("Library", "English or Arabic. Press its keys again when you are done.")},
    Action{Workspace::Act::Read, QT_TRANSLATE_NOOP("Library", "Read the last reply as a page"),
           QT_TRANSLATE_NOOP("Library", "Opens the newest reply beside the session, with real tables and code you can copy.")},
    Action{Workspace::Act::ReadFile, QT_TRANSLATE_NOOP("Library", "Read a Markdown file as a page"),
           QT_TRANSLATE_NOOP("Library", "You choose the file. It opens beside the session.")},
    Action{Workspace::Act::Changes, QT_TRANSLATE_NOOP("Library", "Show what changed in the files"),
           QT_TRANSLATE_NOOP("Library", "Everything since the last commit. You can write notes on lines and give them to Claude.")},
    Action{Workspace::Act::Calls, QT_TRANSLATE_NOOP("Library", "Show the calls to other AIs"),
           QT_TRANSLATE_NOOP("Library", "Who was asked in this conversation, and what they said to each other.")},
    Action{Workspace::Act::Messages, QT_TRANSLATE_NOOP("Library", "Your messages in this conversation"),
           QT_TRANSLATE_NOOP("Library", "Everything you asked here. A press opens that place in the reading page.")},
    Action{Workspace::Act::Find, QT_TRANSLATE_NOOP("Library", "Find in this session")},
    Action{Workspace::Act::Flip, QT_TRANSLATE_NOOP("Library", "Flip the direction of the paragraph"),
           QT_TRANSLATE_NOOP("Library", "For a paragraph that reads from the wrong side.")},
    Action{Workspace::Act::Bigger, QT_TRANSLATE_NOOP("Library", "Bigger text")},
    Action{Workspace::Act::Smaller, QT_TRANSLATE_NOOP("Library", "Smaller text")},
    Action{Workspace::Act::NormalSize, QT_TRANSLATE_NOOP("Library", "Text in its usual size")},
    Action{Workspace::Act::Whole, QT_TRANSLATE_NOOP("Library", "Give this session the whole place, or show the others again")},
    Action{Workspace::Act::OwnWindow, QT_TRANSLATE_NOOP("Library", "Open this session in its own window")},
    Action{Workspace::Act::Reopen, QT_TRANSLATE_NOOP("Library", "Bring back the closed session")},
    Action{Workspace::Act::KeepCommand, QT_TRANSLATE_NOOP("Library", "Save a command to use again"),
           QT_TRANSLATE_NOOP("Library", "It offers the last one. A command can have blanks to fill in later.")},
    Action{Workspace::Act::Ask, QT_TRANSLATE_NOOP("Library", "Ask the helper")},
    Action{Workspace::Act::CopyOutput, QT_TRANSLATE_NOOP("Library", "Copy the last output or reply"),
           QT_TRANSLATE_NOOP("Library", "With an AI, its last reply. Otherwise what the last command printed.")},
    Action{Workspace::Act::SaveText, QT_TRANSLATE_NOOP("Library", "Save the text of this session in a file")},
    Action{Workspace::Act::EditText, QT_TRANSLATE_NOOP("Library", "Open the text of this session in the editor")},
    Action{Workspace::Act::Fold, QT_TRANSLATE_NOOP("Library", "Show the commands with their output folded"),
           QT_TRANSLATE_NOOP("Library", "One line for each command. A press opens its output.")},
    Action{Workspace::Act::Hints, QT_TRANSLATE_NOOP("Library", "Put letters on paths and links"),
           QT_TRANSLATE_NOOP("Library", "A letter copies what it stands on, and with Shift it opens.")},
    Action{Workspace::Act::CommandBefore, QT_TRANSLATE_NOOP("Library", "Go up to the command before")},
    Action{Workspace::Act::CommandAfter, QT_TRANSLATE_NOOP("Library", "Go down to the next command")},
    Action{Workspace::Act::GoLeft, QT_TRANSLATE_NOOP("Library", "Go to the session on the left")},
    Action{Workspace::Act::GoRight, QT_TRANSLATE_NOOP("Library", "Go to the session on the right")},
    Action{Workspace::Act::GoUp, QT_TRANSLATE_NOOP("Library", "Go to the session above")},
    Action{Workspace::Act::GoDown, QT_TRANSLATE_NOOP("Library", "Go to the session below")},
    Action{Workspace::Act::Go1, QT_TRANSLATE_NOOP("Library", "Go to the first session, and to the others with 2 to 9")},
    Action{Workspace::Act::Copy, QT_TRANSLATE_NOOP("Library", "Copy the selection")},
    Action{Workspace::Act::Paste, QT_TRANSLATE_NOOP("Library", "Paste")},
    Action{Workspace::Act::Next, QT_TRANSLATE_NOOP("Library", "Next session")},
    Action{Workspace::Act::Previous, QT_TRANSLATE_NOOP("Library", "Previous session")},
    Action{Workspace::Act::Settings, QT_TRANSLATE_NOOP("Library", "Settings")},
    Action{Workspace::Act::Projects, QT_TRANSLATE_NOOP("Library", "Go to the sidebar")},
    Action{Workspace::Act::Close, QT_TRANSLATE_NOOP("Library", "Close the session")},
    Action{Workspace::Act::StopAll, QT_TRANSLATE_NOOP("Library", "Stop everything and close"),
           QT_TRANSLATE_NOOP("Library", "Ends what runs in all sessions. If something does, it asks first.")},
};

/// What nobody looks for here, because it opens this.
constexpr std::array Openers{
    Action{Workspace::Act::Palette, QT_TRANSLATE_NOOP("Library", "Look for anything there is")},
    Action{Workspace::Act::Switch, QT_TRANSLATE_NOOP("Library", "Go to another session or project")},
};

const Action *actionOf(Workspace::Act act)
{
    const auto found = std::ranges::find(Actions, act, &Action::act);
    return found == Actions.end() ? nullptr : &*found;
}

core::Fit fit(const QString &wanted, const QString &text)
{
    const QByteArray what = wanted.toUtf8();
    const QByteArray in = text.toUtf8();
    return core::fit(toRust(what), toRust(in));
}

QString nameOf(const QString &folder)
{
    return folder == QDir::homePath() ? QStringLiteral("~") : folder.isEmpty() ? QString() : QDir(folder).dirName();
}

/// A path from the home folder on.
QString shortened(const QString &folder)
{
    const QString home = QDir::homePath();
    return QDir::toNativeSeparators(folder == home || folder.startsWith(home + u'/') ? u'~' + folder.sliced(home.size()) : folder);
}

/// The beginning of a file, or nothing if it is no text.
QString beginningOf(const QString &path)
{
    constexpr qint64 Most = 6000;
    QFile file(path);
    // Whatever is no file could wait for ever.
    if (!QFileInfo(path).isFile() || !file.open(QFile::ReadOnly))
        return {};
    QByteArray text = file.read(Most);
    if (text.contains('\0'))
        return {};
    if (text.size() == Most)
        text.truncate(std::max<qsizetype>(0, text.lastIndexOf('\n')));
    return toQt(core::safe_copy(toRust(QString::fromUtf8(text).toUtf8())));
}

/// By what a choice is remembered. Nothing for what goes by time.
QString nameFor(Library::Group group, const QString &key, const QString &folder)
{
    switch (group) {
    case Library::Group::Actions: {
        const Action *const action = actionOf(static_cast<Workspace::Act>(key.sliced(1).toInt()));
        return action ? QStringLiteral("a:") + QString::fromUtf8(action->words) : QString();
    }
    case Library::Group::Settings:
        return QStringLiteral("s:") + key.sliced(1);
    case Library::Group::Saved:
    case Library::Group::Servers:
        return key;
    case Library::Group::Places:
        return folder.isEmpty() ? QString() : QStringLiteral("p:") + folder;
    case Library::Group::Files:
        return QStringLiteral("f:") + folder + u'/' + key;
    default:
        return {};
    }
}

} // namespace

Library::Library(QObject *parent)
    : QAbstractListModel(parent)
{
    connect(this, &Library::accentChanged, this, &Library::gather);
    connect(this, &Library::currentChanged, this, &Library::previewChanged);
}

QVariantList Library::shortcuts() const
{
    QVariantList found;
    const auto add = [&](const Action &action) {
        const auto kind = static_cast<core::ActKind>(action.act);
        if (m_workspace && core::can_have_keys(kind) && m_workspace->offers(action.act))
            found += QVariantMap{{QStringLiteral("act"), QVariant::fromValue(action.act)},
                                 {QStringLiteral("text"), QCoreApplication::translate("Library", action.words)},
                                 {QStringLiteral("keys"), toQt(m_workspace->desk().keys_of(kind))}};
    };
    std::ranges::for_each(Actions, add);
    std::ranges::for_each(Openers, add);
    return found;
}

void Library::setOpen(bool open)
{
    if (open == m_open || !m_workspace)
        return;
    m_open = open;
    m_wanted.clear();
    m_moved = false;
    m_hurried = false;
    m_answered.reset();
    if (open) {
        m_often.clear();
        for (const core::ChosenData &one : m_workspace->desk().often_chosen())
            m_often.insert(toQt(one.name), one.weight);
        const int wake = m_workspace->desk().found_fd();
        if (!m_wake && wake >= 0) {
            m_wake = std::make_unique<QSocketNotifier>(wake, QSocketNotifier::Read);
            connect(m_wake.get(), &QSocketNotifier::activated, this, &Library::takeFound);
        }
        search();
    } else {
        m_workspace->desk().end_search();
        // Another one may search next. This may be in the middle of its answer.
        if (m_wake) {
            m_wake->setEnabled(false);
            m_wake.release()->deleteLater();
        }
        m_talks.clear();
        m_commands.clear();
        m_files.clear();
        m_talksMany = m_commandsMany = m_filesMany = 0;
    }
    gather();
    Q_EMIT openChanged();
    Q_EMIT wantedChanged();
}

void Library::setKind(Kind kind)
{
    if (kind == m_kind)
        return;
    m_kind = kind;
    m_moved = false;
    if (m_open) {
        gather();
        // Of one kind there is room for more.
        search();
    }
    Q_EMIT kindChanged();
}

QVariantList Library::kinds() const
{
    const std::array names{tr("All"), tr("Sessions"), tr("Actions"), tr("Settings"), tr("Conversations"), tr("Commands"), tr("Files")};
    QVariantList kinds;
    for (std::size_t at = 0; at < names.size(); ++at)
        kinds += QVariantMap{{QStringLiteral("text"), names[at]}, {QStringLiteral("count"), m_counts[at]}};
    return kinds;
}

void Library::setSettings(const QVariantList &settings)
{
    m_settings = settings;
    if (m_open) {
        gather();
        Q_EMIT previewChanged();
    }
    Q_EMIT settingsChanged();
}

void Library::setWanted(const QString &wanted)
{
    if (wanted == m_wanted)
        return;
    m_wanted = wanted;
    m_moved = false;
    m_hurried = false;
    if (m_open) {
        search();
        gather();
    }
    Q_EMIT wantedChanged();
}

void Library::setCurrent(int row)
{
    if (row == m_current || row < 0 || row >= count())
        return;
    m_current = row;
    m_moved = true;
    Q_EMIT currentChanged();
}

int Library::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : count();
}

namespace {

enum Role {
    GroupRole = Qt::UserRole,
    HeadingRole,
    TitleRole,
    LineRole,
    NoteRole,
    PlaceRole,
    WhenRole,
    FolderRole,
    KeysRole,
    StateRole,
    AssistantRole,
    ServerRole,
    CodeRole,
    FailedRole,
};

} // namespace

QVariant Library::data(const QModelIndex &index, int role) const
{
    if (!checkIndex(index, CheckIndexOption::IndexIsValid))
        return {};
    const auto at = static_cast<std::size_t>(index.row());
    const Row &row = m_rows[at];
    switch (role) {
    case GroupRole:
        return QVariant::fromValue(row.group);
    case HeadingRole:
        return at == 0 || m_rows[at - 1].heading != row.heading ? row.heading : QString();
    case TitleRole:
        return row.title;
    case LineRole:
        return row.line;
    case NoteRole:
        return row.note;
    case PlaceRole:
        return row.place;
    case WhenRole:
        return row.when;
    case FolderRole:
        return shortened(row.folder);
    case KeysRole:
        return row.keys;
    case StateRole:
        return row.state;
    case AssistantRole:
        return row.assistant;
    case ServerRole:
        return row.onServer;
    case CodeRole:
        return row.isCode;
    case FailedRole:
        return row.failed;
    default:
        return {};
    }
}

QHash<int, QByteArray> Library::roleNames() const
{
    return {
        {GroupRole, "group"}, {HeadingRole, "heading"}, {TitleRole, "title"},         {LineRole, "line"},   {NoteRole, "note"},
        {PlaceRole, "place"}, {WhenRole, "when"},       {FolderRole, "folder"},       {KeysRole, "keys"},   {StateRole, "state_"},
        {CodeRole, "isCode"}, {FailedRole, "failed"},   {AssistantRole, "assistant"}, {ServerRole, "onServer"},
    };
}

void Library::step(int rows)
{
    if (m_rows.empty())
        return;
    const int last = count() - 1;
    if (std::abs(rows) > 1)
        setCurrent(std::clamp(m_current + rows * Page / std::abs(rows), 0, last));
    else
        setCurrent(m_current + rows > last ? 0 : m_current + rows < 0 ? last : m_current + rows);
}

void Library::turn(int kinds)
{
    constexpr int Many = static_cast<int>(Kind::Files) + 1;
    setKind(static_cast<Kind>((static_cast<int>(m_kind) + kinds % Many + Many) % Many));
}

const Library::Row *Library::now() const
{
    return m_current >= 0 ? &m_rows[static_cast<std::size_t>(m_current)] : nullptr;
}

void Library::take(bool other)
{
    const bool waits = m_answered != m_wanted && m_wake;
    // A row the person never saw must not be taken, nor one of an older search.
    if (waits && (!now() || now()->group >= Group::Talks)) {
        m_hurried = true;
        m_other = other;
        return;
    }
    if (now())
        choose(Row(*now()), other);
}

bool Library::forget()
{
    if (!isOf(Group::Saved))
        return false;
    m_workspace->forgetText(now()->id);
    gather();
    return true;
}

bool Library::keep()
{
    if (!isOf(Group::Commands))
        return false;
    const QString line = now()->key;
    Q_EMIT done();
    Q_EMIT keepingAsked(line);
    return true;
}

void Library::act(Deed deed)
{
    switch (deed) {
    case Deed::Take:
        return take();
    case Deed::Other:
        return take(true);
    case Deed::Keep:
        keep();
        return;
    case Deed::Forget:
        forget();
        return;
    }
}

void Library::note(const Row &row)
{
    if (const QString name = nameFor(row.group, row.key, row.folder); !name.isEmpty())
        m_workspace->desk().chose(toRust(name.toUtf8()));
}

double Library::weightOf(const Row &row) const
{
    return m_often.isEmpty() ? 0 : m_often.value(nameFor(row.group, row.key, row.folder));
}

void Library::choose(const Row &row, bool other)
{
    if (row.group == Group::Settings) {
        const QString key = row.key.sliced(1);
        const QString type = settingOf(key).value(QStringLiteral("type")).toString();
        const bool changesHere = type == QStringLiteral("switch") || type == QStringLiteral("picker");
        note(row);
        // Whoever changes it here wants to see it changed.
        if (!other && changesHere) {
            m_moved = true;
            Q_EMIT settingPressed(key);
            return;
        }
        Q_EMIT done();
        Q_EMIT settingAsked(key);
        return;
    }
    const bool withClaude = isWithClaude();
    const auto put = [&](const QString &line) {
        if (Workspace::blanks(line).isEmpty())
            m_workspace->putCommand(line);
        else
            Q_EMIT blanksAsked(line);
    };
    const auto read = [&](int session, const core::ConversationData &talk) {
        Q_EMIT readingAsked(session, Talk::of(talk.name, talk.folder));
    };
    Q_EMIT done();
    note(row);
    switch (row.group) {
    case Group::Places:
        if (row.state < 0) {
            m_workspace->openIn(row.id);
        } else {
            m_workspace->show(row.id);
            const core::ConversationData talk = m_workspace->desk().conversation(static_cast<quint32>(row.id));
            if (other && talk.known)
                read(row.id, talk);
        }
        break;
    case Group::Actions:
        Q_EMIT asked(static_cast<Workspace::Act>(row.id));
        break;
    case Group::Saved:
        if (row.isCode)
            put(row.account);
        else
            Q_EMIT messageAsked(row.account);
        break;
    case Group::Tasks:
        put(row.account);
        break;
    case Group::Talks:
        // Nobody who finds a call wants to go on with it first.
        if (other != row.isCall) {
            if (row.id > 0)
                m_workspace->show(row.id);
            Q_EMIT readingAsked(row.id, row.talk());
        } else if (row.isCall) {
            m_workspace->goOn(row.talk().name(), row.folder, m_workspace->workFolder(m_workspace->focused()));
        } else {
            m_workspace->resume(row.talk());
        }
        break;
    case Group::Commands:
        m_workspace->putCommand(row.key);
        break;
    case Group::Files: {
        const QString file = QDir(row.folder).filePath(row.key);
        if (!other) {
            openPlace(QUrl::fromLocalFile(file), 0, m_workspace->editor());
            break;
        }
        const QString from = m_workspace->workFolder(m_workspace->focused());
        const QString path = from.isEmpty() ? file : QDir(from).relativeFilePath(file);
        if (withClaude)
            Q_EMIT messageAsked((path.contains(u' ') ? QStringLiteral("@\"%1\" ") : QStringLiteral("@%1 ")).arg(path));
        else
            m_workspace->putCommand(asWord(QDir::toNativeSeparators(path)));
        break;
    }
    case Group::Start:
        Q_EMIT startAsked(row.key);
        break;
    case Group::Servers:
        m_workspace->putCommand(row.account);
        break;
    case Group::Settings:
        break;
    }
}

void Library::search()
{
    const quint32 most = m_begins ? MostToBegin : m_kind == Kind::All ? MostAsked : MostOfAKind;
    const QString folder = m_begins ? QString() : m_workspace->workFolder(m_workspace->focused());
    m_workspace->desk().search(toRust(m_wanted.toUtf8()), most, toRust(folder.toUtf8()));
}

void Library::takeFound()
{
    const core::FoundData found = m_workspace->desk().take_found();
    if (!found.fresh || !m_open || toQt(found.text) != m_wanted)
        return;
    m_answered = m_wanted;
    m_learning = found.learning;
    m_talksMany = static_cast<int>(found.talks_many);
    m_commandsMany = static_cast<int>(found.commands_many);
    m_filesMany = static_cast<int>(found.files_many);
    m_talks.clear();
    m_commands.clear();
    m_files.clear();
    for (const core::TalkData &talk : found.talks) {
        Row row;
        row.group = Group::Talks;
        row.key = toQt(talk.name.id);
        row.account = toQt(talk.name.home);
        row.folder = pathOf(talk.folder);
        row.title = marked(talk.title, false);
        row.line = marked(talk.line, false);
        if (row.line == row.title)
            row.line.clear();
        row.place = nameOf(row.folder);
        row.when = timeOf(talk.at);
        row.id = static_cast<int>(talk.session);
        row.assistant = toQt(talk.name.assistant);
        row.isCall = talk.is_call;
        if (row.isCall)
            row.note = tr("call");
        if (talk.session > 0)
            row.note = tr("open here");
        m_talks.push_back(row);
    }
    for (const core::RanData &command : found.commands) {
        Row row;
        row.group = Group::Commands;
        row.key = toQt(command.line);
        row.title = marked(command.spans, true);
        row.isCode = true;
        row.folder = pathOf(command.folder);
        row.when = timeOf(command.at);
        row.failed = command.failed;
        row.code = command.ended ? command.code : -1;
        row.took = command.ended ? static_cast<int>(command.took) : -1;
        if (command.failed)
            row.note = tr("failed");
        m_commands.push_back(row);
    }
    const QString root = pathOf(found.root);
    for (const core::FileData &file : found.files) {
        Row row;
        row.group = Group::Files;
        row.key = pathOf(file.path);
        row.folder = root;
        row.title = marked(fit(m_wanted, row.key.section(u'/', -1)).spans, true);
        row.place = row.key.section(u'/', 0, -2);
        // All of the path, for those who look closer.
        row.line = marked(file.spans, true);
        row.isCode = true;
        m_files.push_back(row);
    }
    gather();
    // Nobody hurried to something that only stands there because nothing fits.
    if (std::exchange(m_hurried, false) && now() && !isOf(Group::Start))
        take(m_other);
}

void Library::gather()
{
    const Row *const was = now();
    const QString before = was && m_moved ? was->key : QString();
    Rows rows;
    m_counts = {};
    if (m_open && m_begins) {
        rows = m_talks;
        std::ranges::copy(projects() | std::views::take(MostToBegin), std::back_inserter(rows));
    } else if (m_open) {
        rows = fitting();
    }
    // Rows that stay as they are must not go away under a click.
    const bool changes = rows != m_rows;
    if (changes) {
        beginResetModel();
        m_rows = std::move(rows);
    }
    const auto same = std::ranges::find_if(m_rows, [&](const Row &row) { return !before.isNull() && row.key == before; });
    m_moved = same != m_rows.end();
    m_current = m_rows.empty() ? -1 : m_moved ? static_cast<int>(same - m_rows.begin()) : 0;
    if (changes)
        endResetModel();
    Q_EMIT foundChanged();
    Q_EMIT currentChanged();
}

Library::Rows Library::first() const
{
    Rows rows;
    const auto add = [&](const Rows &some, const QString &heading, std::size_t most) {
        for (Row row : some | std::views::take(most)) {
            row.heading = heading;
            rows.push_back(std::move(row));
        }
    };
    add(tasks(), headingOf(Group::Tasks), MostOfAGroup);
    Rows waiting;
    Rows others;
    for (const Row &row : sessions()) {
        if (row.id != m_workspace->focused())
            (row.state == static_cast<int>(Workspace::State::NeedsYou) ? waiting : others).push_back(row);
    }
    const bool isOnly = m_kind == Kind::Sessions;
    add(waiting, tr("Needs you"), waiting.size());
    add(others, tr("Go back to"), isOnly ? others.size() : MostOfAGroup + 1);
    if (isOnly) {
        add(projects(), tr("Projects"), MostOfAKind);
        add(servers(), headingOf(Group::Servers), MostOfAKind);
        return rows;
    }
    if (isInTalk()) {
        Rows here;
        for (const Workspace::Act act : {Workspace::Act::Read, Workspace::Act::Changes, Workspace::Act::Calls, Workspace::Act::Messages})
            here.push_back(actionRow(act, plain(actionOf(act)->translated())));
        add(here, tr("In this session"), here.size());
    }
    Rows earlier;
    std::ranges::copy_if(m_talks, std::back_inserter(earlier), [](const Row &row) { return row.id == 0 && !row.isCall; });
    add(earlier, tr("Earlier conversations"), MostOfAGroup + 1);
    // On the first day there is little to go back to.
    if (rows.size() < 5)
        add(actions(), headingOf(Group::Actions), MostOfAGroup);
    return rows;
}

Library::Rows Library::fitting()
{
    const bool isTyped = !m_wanted.trimmed().isEmpty();
    if (!isTyped && (m_kind == Kind::All || m_kind == Kind::Sessions))
        return first();
    Rows places = sessions();
    std::ranges::copy(projects(), std::back_inserter(places));
    // What is typed exactly like that comes first, whether it is a session or not.
    const std::array groups{tasks(), places, actions(), changeable(), saved(), talks(places), m_commands, files(), Rows(), servers()};
    constexpr std::array Of{Kind::Commands, Kind::Sessions, Kind::Actions, Kind::Settings, Kind::Commands, Kind::Talks, Kind::Commands, Kind::Files, Kind::All, Kind::Sessions};
    if (isTyped) {
        const auto count = [&](Kind kind) -> int & { return m_counts[static_cast<std::size_t>(kind)]; };
        for (const std::size_t at : {0U, 1U, 2U, 3U, 4U, 9U})
            count(Of[at]) += static_cast<int>(groups[at].size());
        count(Kind::Talks) = m_talksMany;
        count(Kind::Commands) += m_commandsMany;
        count(Kind::Files) = m_filesMany;
    }
    Rows rows;
    const bool isAll = m_kind == Kind::All;
    // The session before the person is often named after the command they look for.
    const int here = m_workspace->focused();
    const auto isHere = [&](const Row &row) { return row.group == Group::Places && row.state >= 0 && row.id == here; };
    const bool isAlone = std::ranges::all_of(groups, [&](const Rows &group) { return std::ranges::all_of(group, isHere); });
    const auto helps = [&](const Row &row) { return !isAll || isAlone || !isHere(row); };
    for (const std::size_t at : {0U, 1U, 9U, 2U, 3U, 4U, 5U, 6U, 7U}) {
        if (!isAll && Of[at] != m_kind)
            continue;
        for (Row row : groups[at] | std::views::filter(helps) | std::views::take(isAll ? MostOfAGroup : MostOfAKind)) {
            row.heading = headingOf(static_cast<Group>(at));
            rows.push_back(std::move(row));
        }
    }
    // One kind needs no name twice.
    if (!isAll && std::ranges::all_of(rows, [&](const Row &row) { return row.heading == rows.front().heading; }))
        std::ranges::for_each(rows, [](Row &row) { row.heading.clear(); });
    if (rows.empty() && isTyped && (m_answered == m_wanted || !m_wake) && m_workspace->hasClaude()) {
        Row row;
        row.group = Group::Start;
        row.heading = tr("Nothing fits. You can still");
        row.key = m_wanted.trimmed();
        row.title = plain(tr("Start Claude with “%1”").arg(::isolated(row.key)));
        row.assistant = QStringLiteral("claude");
        rows.push_back(row);
    }
    return rows;
}

Library::Rows Library::sessions() const
{
    struct Place
    {
        Row row;
        std::tuple<bool, bool, bool, qsizetype> order;
    };
    std::vector<Place> places;
    const QList<int> visited = m_workspace->visited();
    for (const RowsModel::Row &known : m_workspace->panes()->rows()) {
        const QString folder = QDir(known.folder).dirName();
        // Whatever a person knows about it finds it.
        const core::Fit fits = fit(m_wanted, known.title + u' ' + known.projectName + u' ' + folder);
        if (!fits.fits)
            continue;
        const auto state = static_cast<Workspace::State>(known.state);
        const bool waits = state == Workspace::State::NeedsYou;
        Row row;
        row.key = u's' + QString::number(known.id);
        row.id = known.id;
        row.title = marked(fit(m_wanted, known.title).spans, false);
        row.state = known.state;
        row.assistant = known.assistant;
        row.onServer = known.onServer;
        row.place = known.projectName.isEmpty() ? folder : known.projectName;
        row.failed = state == Workspace::State::Failed;
        // One that works shows it.
        if (state != Workspace::State::Working || known.progress >= 0)
            row.note = known.word;
        if (row.note.isEmpty() && state != Workspace::State::Working)
            row.when = known.since;
        const qsizetype turn = visited.indexOf(known.id);
        places.push_back({row, {!fits.exact, !waits, known.id == m_workspace->focused(), turn < 0 ? visited.size() : turn}});
    }
    std::ranges::stable_sort(places, {}, &Place::order);
    Rows rows;
    std::ranges::transform(places, std::back_inserter(rows), &Place::row);
    return rows;
}

Library::Rows Library::projects() const
{
    Rows rows;
    for (const RowsModel::Row &known : m_workspace->rows()->rows()) {
        if (known.kind != RowsModel::Kind::Project || !fit(m_wanted, known.title + u' ' + QDir(known.folder).dirName()).fits)
            continue;
        Row row;
        row.key = u'p' + QString::number(known.id);
        row.id = known.id;
        row.title = marked(fit(m_wanted, known.title).spans, false);
        row.note = tr("new session there");
        row.folder = known.folder;
        rows.push_back(row);
    }
    prefer(rows, [](const Row &) { return 0; });
    return rows;
}

template <typename Alike>
void Library::prefer(Rows &rows, Alike alike) const
{
    std::ranges::stable_sort(rows, {}, [&](const Row &row) { return std::tuple(alike(row), -weightOf(row)); });
}

Library::Rows Library::saved() const
{
    Rows rows;
    const bool withClaude = isWithClaude();
    for (const QVariant &known : m_workspace->savedTexts(m_workspace->focused())) {
        const QVariantMap about = known.toMap();
        const QString text = about.value(QStringLiteral("text")).toString();
        const bool isCommand = about.value(QStringLiteral("isCommand")).toBool();
        // A message has nowhere to go without Claude.
        if (!isCommand && !withClaude)
            continue;
        const core::Fit fits = fit(m_wanted, text.simplified().left(300));
        if (!fits.fits)
            continue;
        Row row;
        row.group = Group::Saved;
        row.id = about.value(QStringLiteral("id")).toInt();
        row.key = u't' + QString::number(row.id);
        row.title = marked(fits.spans, isCommand);
        row.isCode = isCommand;
        // What is put there is all of it.
        row.account = text;
        row.note = isCommand ? tr("command") : tr("message");
        row.place = about.value(QStringLiteral("project")).toString();
        rows.push_back(row);
    }
    prefer(rows, [](const Row &) { return 0; });
    return rows;
}

Library::Rows Library::tasks() const
{
    Rows rows;
    for (const core::TaskData &task : m_workspace->desk().tasks(toRust(m_wanted.toUtf8()), QGuiApplication::layoutDirection() == Qt::RightToLeft)) {
        Row row;
        row.group = Group::Tasks;
        row.title = plain(toQt(task.title));
        row.account = toQt(task.line);
        row.key = u'k' + row.account;
        // The names of the blanks, without their signs.
        static const QRegularExpression blank(QStringLiteral("'?\\{\\{([^}]*)\\}\\}'?"));
        row.line = plain(QString(row.account).replace(blank, QStringLiteral("‹\\1›")), true);
        rows.push_back(row);
    }
    return rows;
}

Library::Rows Library::servers() const
{
    Rows rows;
    for (const core::ServerData &server : m_workspace->desk().servers()) {
        const QString name = toQt(server.name);
        const QString place = toQt(server.place);
        const core::Fit fits = fit(m_wanted, name);
        if (!fits.fits && !fit(m_wanted, name + u' ' + place).fits)
            continue;
        Row row;
        row.group = Group::Servers;
        row.key = u'h' + name;
        row.title = fits.fits ? marked(fits.spans, true) : plain(name, true);
        row.onServer = true;
        row.isCode = true;
        row.place = place;
        // What is put at the prompt.
        row.account = QStringLiteral("ssh ") + name;
        rows.push_back(row);
    }
    prefer(rows, [](const Row &) { return 0; });
    return rows;
}

Library::Rows Library::talks(const Rows &places) const
{
    Rows rows;
    // One that is open and listed as a session needs no second row.
    std::ranges::copy_if(m_talks, std::back_inserter(rows), [&](const Row &talk) {
        return m_kind != Kind::All || talk.id == 0
            || std::ranges::none_of(places | std::views::take(MostOfAGroup), [&](const Row &place) { return place.state >= 0 && place.id == talk.id; });
    });
    return rows;
}

Library::Rows Library::files() const
{
    Rows rows = m_files;
    const QString begins = m_wanted.trimmed();
    prefer(rows, [&](const Row &row) {
        const QString name = row.key.section(u'/', -1);
        const core::Fit fits = fit(m_wanted, name);
        return std::tuple(!fits.fits, !name.startsWith(begins, Qt::CaseInsensitive), !fits.exact);
    });
    return rows;
}

QString Library::plain(const QString &text, bool isCode)
{
    return QChar(!isCode && core::starts_right(toRust(text.toUtf8())) ? 0x200f : 0x200e) + text.toHtmlEscaped();
}

QString Library::headingOf(Group group)
{
    switch (group) {
    case Group::Tasks:
        return tr("What do you want to do?");
    case Group::Places:
        return tr("Sessions and projects");
    case Group::Actions:
        return tr("Actions");
    case Group::Settings:
        return tr("Settings");
    case Group::Saved:
        return tr("Saved");
    case Group::Talks:
        return tr("Conversations");
    case Group::Commands:
        return tr("Commands from before");
    case Group::Files:
        return tr("Files of the project");
    case Group::Servers:
        return tr("Servers");
    case Group::Start:
        break;
    }
    return {};
}

bool Library::isWithClaude() const
{
    return m_workspace->runsClaude(m_workspace->focused());
}

bool Library::isInTalk() const
{
    return m_workspace->talks(m_workspace->focused());
}

Library::Row Library::actionRow(Workspace::Act act, const QString &title) const
{
    Row row;
    row.group = Group::Actions;
    row.id = static_cast<int>(act);
    row.key = u'a' + QString::number(row.id);
    row.title = title;
    row.keys = m_workspace->keysOf(act);
    return row;
}

Library::Rows Library::actions() const
{
    const auto &panes = m_workspace->panes()->rows();
    const auto focused = std::ranges::find(panes, m_workspace->focused(), &RowsModel::Row::id);
    Rows rows;
    for (const Action &action : Actions) {
        const Workspace::Act act = action.act;
        if (!m_workspace->offers(act))
            continue;
        if (act == Workspace::Act::MakeProject && (focused == panes.end() || !focused->offersProject))
            continue;
        if (act == Workspace::Act::Messages && !isInTalk())
            continue;
        const bool isBeside = act == Workspace::Act::Whole || (act >= Workspace::Act::GoLeft && act <= Workspace::Act::GoDown);
        if ((isBeside && m_workspace->together().size() < 2) || (act == Workspace::Act::Reopen && !m_workspace->canReopen()))
            continue;
        const core::Fit fits = fit(m_wanted, action.translated());
        // Whoever knows its name in the other language finds it, too.
        if (fits.fits || fit(m_wanted, QString::fromUtf8(action.words)).fits || fit(m_wanted, inArabic("Library", action.words)).fits)
            rows.push_back(actionRow(act, marked(fits.spans, false)));
    }
    prefer(rows, [](const Row &) { return 0; });
    return rows;
}

Library::Rows Library::changeable() const
{
    Rows rows;
    QHash<QString, int> order;
    // A few letters are in every sentence, so they count in names only.
    const bool alsoNotes = m_wanted.trimmed().size() >= 4;
    for (const QVariant &known : m_settings) {
        const QVariantMap about = known.toMap();
        const auto word = [&](const char *name) { return about.value(QString::fromLatin1(name)).toString(); };
        const QString title = word("text");
        const core::Fit fits = fit(m_wanted, title);
        const bool byName = fits.fits || fit(m_wanted, word("also")).fits;
        if (!byName && !(alsoNotes && fit(m_wanted, title + u' ' + word("note") + u' ' + word("also")).fits))
            continue;
        Row row;
        row.group = Group::Settings;
        row.key = u'=' + word("key");
        row.title = marked(fits.spans, false);
        row.note = word("type") == QStringLiteral("switch") ? (about.value(QStringLiteral("on")).toBool() ? tr("on") : tr("off")) : word("shown");
        order.insert(row.key, !byName);
        rows.push_back(row);
    }
    prefer(rows, [&](const Row &row) { return order.value(row.key); });
    return rows;
}

QVariantMap Library::settingOf(const QString &key) const
{
    for (const QVariant &known : m_settings) {
        const QVariantMap about = known.toMap();
        if (about.value(QStringLiteral("key")).toString() == key)
            return about;
    }
    return {};
}

int Library::colourOf(const QString &folder) const
{
    int colour = 0;
    qsizetype longest = 0;
    for (const RowsModel::Row &known : m_workspace->rows()->rows()) {
        const bool isInside = folder == known.folder || folder.startsWith(known.folder + u'/');
        if (known.kind == RowsModel::Kind::Project && isInside && known.folder.size() > longest) {
            longest = known.folder.size();
            colour = known.colour;
        }
    }
    return colour;
}

QVariantMap Library::preview() const
{
    const Row *const row = now();
    if (!row)
        return {};
    QVariantList facts;
    const auto fact = [&](const QString &name, const QString &value, bool isCode = false) {
        if (!value.isEmpty())
            facts += QVariantMap{{QStringLiteral("name"), name}, {QStringLiteral("value"), value}, {QStringLiteral("isCode"), isCode}};
    };
    QVariantList deeds;
    const auto deed = [&](Deed which, const QString &text) {
        const char *const keys = which == Deed::Take ? "Enter" : which == Deed::Other ? "Ctrl+Enter" : which == Deed::Keep ? "Ctrl+S" : "Shift+Delete";
        deeds += QVariantMap{{QStringLiteral("deed"), QVariant::fromValue(which)}, {QStringLiteral("text"), text}, {QStringLiteral("keys"), QString::fromLatin1(keys)}};
    };
    QVariantMap all{
        {QStringLiteral("key"), row->key},         {QStringLiteral("group"), QVariant::fromValue(row->group)},
        {QStringLiteral("title"), row->title},     {QStringLiteral("isCode"), row->isCode},
        {QStringLiteral("place"), row->place},     {QStringLiteral("state"), row->state},
        {QStringLiteral("when"), row->when},       {QStringLiteral("note"), row->note},
        {QStringLiteral("failed"), row->failed},
    };
    switch (row->group) {
    case Group::Places: {
        if (row->state < 0) {
            all[QStringLiteral("place")] = shortened(row->folder);
            all[QStringLiteral("note")] = QString();
            all[QStringLiteral("colour")] = colourOf(row->folder);
            deed(Deed::Take, tr("New session there"));
            break;
        }
        const auto &panes = m_workspace->panes()->rows();
        const auto known = std::ranges::find(panes, row->id, &RowsModel::Row::id);
        if (known == panes.end())
            break;
        all[QStringLiteral("session")] = row->id;
        all[QStringLiteral("talks")] = known->talks;
        all[QStringLiteral("colour")] = known->colour;
        all[QStringLiteral("note")] = known->word;
        if (known->state == static_cast<int>(Workspace::State::Working))
            fact(tr("Working for"), known->since);
        if (known->full > 0)
            fact(tr("Context"), QString::number(known->full) + u'%');
        fact(tr("Account"), known->profile);
        fact(tr("Folder"), shortened(known->folder), true);
        deed(Deed::Take, tr("Go there"));
        if (known->talks)
            deed(Deed::Other, tr("Read the reply"));
        break;
    }
    case Group::Actions: {
        const Action *const action = actionOf(static_cast<Workspace::Act>(row->id));
        if (action && action->say)
            all[QStringLiteral("say")] = QCoreApplication::translate("Library", action->say);
        deed(Deed::Take, tr("Do it"));
        break;
    }
    case Group::Settings: {
        const QVariantMap about = settingOf(row->key.sliced(1));
        const QString type = about.value(QStringLiteral("type")).toString();
        all[QStringLiteral("setting")] = about;
        all[QStringLiteral("say")] = about.value(QStringLiteral("note"));
        all[QStringLiteral("note")] = QString();
        if (type == QStringLiteral("switch"))
            deed(Deed::Take, about.value(QStringLiteral("on")).toBool() ? tr("Turn off") : tr("Turn on"));
        else if (type == QStringLiteral("picker"))
            deed(Deed::Take, tr("Change"));
        else
            deed(Deed::Take, tr("Show in the settings"));
        if (deeds.size() == 1 && type != QStringLiteral("open") && type != QStringLiteral("stepper"))
            deed(Deed::Other, tr("Show in the settings"));
        break;
    }
    case Group::Saved:
        all[QStringLiteral("title")] = plain(row->account, row->isCode).replace(u'\n', QStringLiteral("<br>"));
        deed(Deed::Take, row->isCode ? tr("Put it at the prompt") : tr("Put it into the message"));
        deed(Deed::Forget, tr("Delete it"));
        break;
    case Group::Tasks:
        all[QStringLiteral("code")] = row->line;
        deed(Deed::Take, tr("Put it at the prompt"));
        break;
    case Group::Talks:
        all[QStringLiteral("talk")] = QVariant::fromValue(row->talk());
        all[QStringLiteral("line")] = row->line;
        all[QStringLiteral("colour")] = colourOf(row->folder);
        if (row->assistant == QStringLiteral("claude"))
            fact(tr("Account"), Workspace::accountName(row->account));
        else
            fact(tr("Program"), row->talk().speaker());
        fact(tr("Folder"), shortened(row->folder), true);
        if (row->isCall) {
            deed(Deed::Take, tr("Read it"));
            deed(Deed::Other, tr("Go on with it"));
        } else {
            deed(Deed::Take, row->id > 0 ? tr("Go there") : tr("Go on with it"));
            deed(Deed::Other, tr("Only read it"));
        }
        break;
    case Group::Commands:
        fact(tr("Folder"), shortened(row->folder), true);
        if (row->took >= 0) {
            fact(tr("Took"), row->took < 60 ? tr("%1 s").arg(row->took) : Recent::lasting(row->took / 60));
            fact(tr("Ended"), !row->failed ? tr("well") : row->code > 0 ? tr("failed, code %1").arg(row->code) : tr("failed"));
        }
        all[QStringLiteral("note")] = QString();
        all[QStringLiteral("place")] = QString();
        deed(Deed::Take, tr("Put it at the prompt"));
        deed(Deed::Keep, tr("Save it"));
        break;
    case Group::Files: {
        const QString file = QDir(row->folder).filePath(row->key);
        all[QStringLiteral("title")] = row->line;
        all[QStringLiteral("place")] = nameOf(row->folder);
        all[QStringLiteral("colour")] = colourOf(row->folder);
        all[QStringLiteral("when")] = timeOf(QFileInfo(file).lastModified().toSecsSinceEpoch());
        all[QStringLiteral("text")] = beginningOf(file);
        deed(Deed::Take, tr("Open"));
        deed(Deed::Other, isWithClaude() ? tr("Put it into the message") : tr("Put it at the prompt"));
        break;
    }
    case Group::Servers:
        all[QStringLiteral("code")] = plain(row->account, true);
        all[QStringLiteral("say")] = tr("The command waits at the prompt. You run it with Enter.");
        deed(Deed::Take, tr("Put it at the prompt"));
        break;
    case Group::Start:
        all[QStringLiteral("say")] = tr("A new session in this folder. Your words stand in its box, and you send them.");
        deed(Deed::Take, tr("Start"));
        break;
    }
    all[QStringLiteral("facts")] = facts;
    all[QStringLiteral("deeds")] = deeds;
    return all;
}

QString Library::marked(const rust::Vec<core::Span> &spans, bool isCode) const
{
    QString text;
    QString all;
    for (const core::Span &span : spans) {
        const QString piece = toQt(span.text);
        all += piece;
        text += span.marked ? QStringLiteral("<b><font color=\"%1\">%2</font></b>").arg(m_accent.name(), piece.toHtmlEscaped())
                            : piece.toHtmlEscaped();
    }
    // The first letter must not decide on which side it begins.
    return QChar(!isCode && core::starts_right(toRust(all.toUtf8())) ? 0x200f : 0x200e) + text;
}
