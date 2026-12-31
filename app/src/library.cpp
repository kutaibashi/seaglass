#include "library.h"

#include <QRegularExpression>
#include <QCoreApplication>
#include <QDir>
#include <QGuiApplication>

#include <algorithm>
#include <array>
#include <ranges>
#include <tuple>
#include <utility>

#include "interface.h"
#include "words.h"

namespace {

/// Of each group, when all of them are looked through.
constexpr std::size_t MostOfAGroup = 5;
/// Of each, where one begins.
constexpr std::size_t MostToBegin = 7;
/// Where nothing but conversations is wanted.
constexpr std::size_t MostTalks = 100;
constexpr int Page = 8;

struct Action
{
    Workspace::Act act;
    const char *words;
};

/// In the order in which they are offered.
constexpr std::array Actions{
    Action{Workspace::Act::NewSession, QT_TRANSLATE_NOOP("Library", "New session")},
    Action{Workspace::Act::Split, QT_TRANSLATE_NOOP("Library", "New session beside this one")},
    Action{Workspace::Act::NextWaiting, QT_TRANSLATE_NOOP("Library", "Go to the next session that waits or is done")},
    Action{Workspace::Act::AddProject, QT_TRANSLATE_NOOP("Library", "Add a project")},
    Action{Workspace::Act::Sidebar, QT_TRANSLATE_NOOP("Library", "Show or hide the sidebar")},
    Action{Workspace::Act::Rename, QT_TRANSLATE_NOOP("Library", "Rename the session")},
    Action{Workspace::Act::MakeProject, QT_TRANSLATE_NOOP("Library", "Make this folder a project")},
    Action{Workspace::Act::Write, QT_TRANSLATE_NOOP("Library", "Write a long message")},
    Action{Workspace::Act::Read, QT_TRANSLATE_NOOP("Library", "Read Claude's reply as a page")},
    Action{Workspace::Act::ReadFile, QT_TRANSLATE_NOOP("Library", "Read a Markdown file as a page")},
    Action{Workspace::Act::Changes, QT_TRANSLATE_NOOP("Library", "Show what changed in the files")},
    Action{Workspace::Act::Find, QT_TRANSLATE_NOOP("Library", "Find in this session")},
    Action{Workspace::Act::Flip, QT_TRANSLATE_NOOP("Library", "Flip the direction of the paragraph")},
    Action{Workspace::Act::Bigger, QT_TRANSLATE_NOOP("Library", "Bigger text")},
    Action{Workspace::Act::Smaller, QT_TRANSLATE_NOOP("Library", "Smaller text")},
    Action{Workspace::Act::NormalSize, QT_TRANSLATE_NOOP("Library", "Text in its usual size")},
    Action{Workspace::Act::Whole, QT_TRANSLATE_NOOP("Library", "Give this session the whole place, or show the others again")},
    Action{Workspace::Act::OwnWindow, QT_TRANSLATE_NOOP("Library", "Open this session in its own window")},
    Action{Workspace::Act::Reopen, QT_TRANSLATE_NOOP("Library", "Bring back the closed session")},
    Action{Workspace::Act::KeepCommand, QT_TRANSLATE_NOOP("Library", "Save a command to use again")},
    Action{Workspace::Act::Ask, QT_TRANSLATE_NOOP("Library", "Ask the helper")},
    Action{Workspace::Act::CopyOutput, QT_TRANSLATE_NOOP("Library", "Copy the last output or reply")},
    Action{Workspace::Act::SaveText, QT_TRANSLATE_NOOP("Library", "Save the text of this session in a file")},
    Action{Workspace::Act::EditText, QT_TRANSLATE_NOOP("Library", "Open the text of this session in the editor")},
    Action{Workspace::Act::Fold, QT_TRANSLATE_NOOP("Library", "Show the commands with their output folded")},
    Action{Workspace::Act::Hints, QT_TRANSLATE_NOOP("Library", "Put letters on paths and links")},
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
    Action{Workspace::Act::StopAll, QT_TRANSLATE_NOOP("Library", "Stop everything and close")},
};

/// What nobody looks for here, because it opens this.
constexpr std::array Openers{
    Action{Workspace::Act::Palette, QT_TRANSLATE_NOOP("Library", "Look for anything there is")},
    Action{Workspace::Act::Switch, QT_TRANSLATE_NOOP("Library", "Go to another session or project")},
};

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

} // namespace

Library::Library(QObject *parent)
    : QAbstractListModel(parent)
{
    connect(this, &Library::accentChanged, this, &Library::gather);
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
    if (open) {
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
    }
    gather();
    Q_EMIT openChanged();
    Q_EMIT wantedChanged();
}

void Library::setPlacesOnly(bool only)
{
    if (only == m_placesOnly)
        return;
    m_placesOnly = only;
    if (m_open)
        gather();
    Q_EMIT placesOnlyChanged();
}

void Library::setTalksOnly(bool only)
{
    if (only == m_talksOnly)
        return;
    m_talksOnly = only;
    if (m_open) {
        gather();
        search();
    }
    Q_EMIT talksOnlyChanged();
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

enum Role { GroupRole = Qt::UserRole, OpensRole, TitleRole, LineRole, NoteRole, PlaceRole, WhenRole, FolderRole, KeysRole, StateRole, AssistantRole, CodeRole };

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
    case OpensRole:
        return at == 0 || m_rows[at - 1].group != row.group;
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
    case CodeRole:
        return row.isCode;
    default:
        return {};
    }
}

QHash<int, QByteArray> Library::roleNames() const
{
    return {
        {GroupRole, "group"}, {OpensRole, "opens"},   {TitleRole, "title"}, {LineRole, "line"},
        {NoteRole, "note"},   {PlaceRole, "place"},   {WhenRole, "when"},   {FolderRole, "folder"},
        {KeysRole, "keys"},   {StateRole, "state_"}, {AssistantRole, "assistant"}, {CodeRole, "isCode"},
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

void Library::take(bool reads)
{
    const bool waits = !m_placesOnly && m_answered != m_wanted && m_wake;
    const bool isThere = m_current >= 0;
    // A row the person never saw must not be taken, nor one of an older search.
    if (waits && (!isThere || m_rows[static_cast<std::size_t>(m_current)].group > Group::Saved)) {
        m_hurried = true;
        m_reads = reads;
        return;
    }
    if (!isThere)
        return;
    const Row row = m_rows[static_cast<std::size_t>(m_current)];
    Q_EMIT done();
    choose(row, reads);
}

bool Library::currentReads() const
{
    return isOf(Group::Talks);
}

bool Library::isOf(Group group) const
{
    return m_current >= 0 && m_rows[static_cast<std::size_t>(m_current)].group == group;
}

void Library::forget()
{
    if (!isOf(Group::Saved))
        return;
    m_workspace->forgetText(m_rows[static_cast<std::size_t>(m_current)].id);
    gather();
}

void Library::keep()
{
    if (!isOf(Group::Commands))
        return;
    const QString line = m_rows[static_cast<std::size_t>(m_current)].key;
    Q_EMIT done();
    Q_EMIT keepingAsked(line);
}

void Library::choose(const Row &row, bool reads)
{
    switch (row.group) {
    case Group::Places:
        if (row.key.startsWith(u'p'))
            m_workspace->openIn(row.id);
        else
            m_workspace->show(row.id);
        break;
    case Group::Actions:
        Q_EMIT asked(static_cast<Workspace::Act>(row.id));
        break;
    case Group::Saved:
        if (!row.isCode)
            Q_EMIT messageAsked(row.account);
        else if (Workspace::blanks(row.account).isEmpty())
            m_workspace->putCommand(row.account);
        else
            Q_EMIT blanksAsked(row.account);
        break;
    case Group::Tasks:
        if (Workspace::blanks(row.account).isEmpty())
            m_workspace->putCommand(row.account);
        else
            Q_EMIT blanksAsked(row.account);
        break;
    case Group::Talks:
        if (reads) {
            if (row.id > 0)
                m_workspace->show(row.id);
            Q_EMIT readingAsked(row.id, row.account, row.key, row.folder);
        } else {
            m_workspace->resume(row.account, row.key, row.folder);
        }
        break;
    case Group::Commands:
        m_workspace->putCommand(row.key);
        break;
    }
}

void Library::search()
{
    if (!m_placesOnly)
        m_workspace->desk().search(toRust(m_wanted.toUtf8()), m_talksOnly ? MostTalks : m_begins ? MostToBegin : MostOfAGroup);
}

void Library::takeFound()
{
    const core::FoundData found = m_workspace->desk().take_found();
    if (!found.fresh || !m_open || toQt(found.text) != m_wanted)
        return;
    m_answered = m_wanted;
    m_learning = found.learning;
    m_talks.clear();
    m_commands.clear();
    for (const core::TalkData &talk : found.talks) {
        Row row;
        row.group = Group::Talks;
        row.key = toQt(talk.conversation);
        row.account = toQt(talk.account);
        row.folder = pathOf(talk.folder);
        row.title = marked(talk.title, false);
        row.line = marked(talk.line, false);
        if (row.line == row.title)
            row.line.clear();
        row.place = nameOf(row.folder);
        row.when = timeOf(talk.at);
        row.id = static_cast<int>(talk.session);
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
        row.place = nameOf(pathOf(command.folder));
        row.when = timeOf(command.at);
        if (command.failed)
            row.note = tr("failed");
        m_commands.push_back(row);
    }
    gather();
    if (std::exchange(m_hurried, false) && m_current >= 0)
        take(m_reads);
}

void Library::gather()
{
    const QString before = m_current >= 0 && m_moved ? m_rows[static_cast<std::size_t>(m_current)].key : QString();
    std::vector<Row> rows;
    if (m_open && m_begins) {
        rows = m_talks;
        addPlaces(rows);
    } else if (m_open && m_talksOnly) {
        rows = m_talks;
    } else if (m_open) {
        if (!m_placesOnly)
            addTasks(rows);
        addPlaces(rows);
        if (!m_placesOnly) {
            addActions(rows);
            addSaved(rows);
            rows.insert(rows.end(), m_talks.begin(), m_talks.end());
            rows.insert(rows.end(), m_commands.begin(), m_commands.end());
        }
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

void Library::addPlaces(std::vector<Row> &rows) const
{
    struct Place
    {
        Row row;
        bool exact;
        bool waits;
    };
    std::vector<Place> places;
    for (const RowsModel::Row &known : m_workspace->rows()->rows()) {
        if (known.kind == RowsModel::Kind::Other)
            continue;
        const bool isProject = known.kind == RowsModel::Kind::Project;
        if (m_begins && !isProject)
            continue;
        const QString folder = QDir(known.folder).dirName();
        // Whatever a person knows about it finds it.
        const core::Fit fits = fit(m_wanted, known.title + u' ' + known.projectName + u' ' + folder);
        if (!fits.fits)
            continue;
        Row row;
        row.key = (isProject ? u'p' : u's') + QString::number(known.id);
        row.id = known.id;
        row.title = marked(fit(m_wanted, known.title).spans, false);
        if (isProject) {
            row.note = tr("new session there");
            row.folder = known.folder;
        } else {
            row.state = known.state;
            row.assistant = known.assistant;
            row.note = known.word;
            row.place = known.projectName.isEmpty() ? folder : known.projectName;
        }
        places.push_back({row, fits.exact, known.state == static_cast<int>(Workspace::State::NeedsYou)});
    }
    // Sessions come before projects, and those that wait before all.
    std::ranges::stable_sort(places, [](const Place &one, const Place &other) {
        const auto order = [](const Place &place) {
            return std::tuple(!place.exact, !place.waits, place.row.state < 0);
        };
        return order(one) < order(other);
    });
    const std::size_t most = m_placesOnly ? places.size() : m_begins ? MostToBegin : MostOfAGroup;
    for (const Place &place : places | std::views::take(most))
        rows.push_back(place.row);
}

void Library::addSaved(std::vector<Row> &rows) const
{
    const auto &panes = m_workspace->panes()->rows();
    const auto focused = std::ranges::find(panes, m_workspace->focused(), &RowsModel::Row::id);
    const bool withClaude = focused != panes.end() && focused->claude;
    std::size_t many = 0;
    for (const QVariant &known : m_workspace->savedTexts(m_workspace->focused())) {
        const QVariantMap about = known.toMap();
        const QString text = about.value(QStringLiteral("text")).toString();
        const bool isCommand = about.value(QStringLiteral("isCommand")).toBool();
        // A message has nowhere to go without Claude.
        if (many >= MostOfAGroup || (!isCommand && !withClaude))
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
        const QString project = about.value(QStringLiteral("project")).toString();
        row.note = isCommand ? tr("command") : tr("message");
        row.place = project;
        rows.push_back(row);
        ++many;
    }
}

void Library::addTasks(std::vector<Row> &rows) const
{
    std::size_t many = 0;
    for (const core::TaskData &task : m_workspace->desk().tasks(toRust(m_wanted.toUtf8()), QGuiApplication::layoutDirection() == Qt::RightToLeft)) {
        if (many++ >= MostOfAGroup)
            break;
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
}

QString Library::plain(const QString &text, bool isCode)
{
    return QChar(!isCode && core::starts_right(toRust(text.toUtf8())) ? 0x200f : 0x200e) + text.toHtmlEscaped();
}

void Library::addActions(std::vector<Row> &rows) const
{
    const auto &panes = m_workspace->panes()->rows();
    const auto focused = std::ranges::find(panes, m_workspace->focused(), &RowsModel::Row::id);
    std::size_t many = 0;
    for (const auto &[act, words] : Actions) {
        if (!m_workspace->offers(act))
            continue;
        if (act == Workspace::Act::MakeProject && (focused == panes.end() || !focused->offersProject))
            continue;
        const bool isBeside = act == Workspace::Act::Whole || (act >= Workspace::Act::GoLeft && act <= Workspace::Act::GoDown);
        if ((isBeside && m_workspace->together().size() < 2) || (act == Workspace::Act::Reopen && !m_workspace->canReopen()))
            continue;
        const QString title = QCoreApplication::translate("Library", words);
        const core::Fit fits = fit(m_wanted, title);
        // Whoever knows its name in the other language finds it, too.
        if (many >= MostOfAGroup
            || (!fits.fits && !fit(m_wanted, QString::fromUtf8(words)).fits && !fit(m_wanted, inArabic("Library", words)).fits))
            continue;
        Row row;
        row.group = Group::Actions;
        row.id = static_cast<int>(act);
        row.key = u'a' + QString::number(row.id);
        row.title = marked(fits.spans, false);
        row.keys = m_workspace->keysOf(act);
        rows.push_back(row);
        ++many;
    }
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
