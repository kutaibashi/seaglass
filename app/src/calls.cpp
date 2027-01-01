#include "calls.h"

#include <QDateTime>
#include <QStandardPaths>
#include <QTimerEvent>

#include <algorithm>
#include <ranges>
#include <utility>

#include "opening.h"
#include "words.h"

namespace {

constexpr int PollMs = 1000;
/// Words that are gone again at once would only flicker.
constexpr int PatienceMs = 400;
constexpr qint64 Minute = 60;
constexpr qint64 Hour = 60 * Minute;

CallLine lineOf(CallLines::Kind kind, const QString &key)
{
    CallLine line;
    line.kind = static_cast<int>(kind);
    line.key = key;
    return line;
}

bool isOf(const CallLine &line, CallLines::Kind kind) { return line.kind == static_cast<int>(kind); }

/// A clock that runs: "0:31".
QString clockOf(qint64 seconds)
{
    const auto two = [](qint64 number) { return QStringLiteral("%1").arg(number, 2, 10, QLatin1Char('0')); };
    const qint64 minutes = seconds / Minute;
    const QString end = u':' + two(seconds % Minute);
    return seconds < Hour ? QString::number(minutes) + end : QString::number(seconds / Hour) + u':' + two(minutes % 60) + end;
}

/// How long something took that is over.
QString lengthOf(qint64 seconds)
{
    if (seconds < Minute)
        return Calls::tr("%1 s").arg(seconds);
    if (seconds < Hour)
        return Calls::tr("%1 min %2 s").arg(seconds / Minute).arg(seconds % Minute);
    return Calls::tr("%1 h %2 min").arg(seconds / Hour).arg(seconds % Hour / Minute);
}

/// What a call does at the moment.
QString nowOf(const core::CallData &call)
{
    const QString words = Workspace::doing(call.step_kind, toQt(call.step), false);
    return words.isEmpty() ? Calls::tr("Working") : words;
}

Workspace::State stateOf(core::CallState state)
{
    switch (state) {
    case core::CallState::Runs:
        return Workspace::State::Working;
    case core::CallState::Failed:
        return Workspace::State::Failed;
    default:
        return Workspace::State::Finished;
    }
}

CallLine lineOf(const core::CallData &call)
{
    CallLine line = lineOf(CallLines::Kind::Call, u'c' + toQt(call.name.assistant) + u'/' + toQt(call.name.id));
    const bool runs = call.state == core::CallState::Runs;
    line.call = call.name;
    line.assistant = toQt(call.name.assistant);
    line.name = shortName(line.assistant, toQt(call.assistant_name));
    // Until its question is written down, there is only its name.
    line.title = call.title.empty() ? line.name : fromItsSide(toQt(call.title));
    line.state = static_cast<int>(stateOf(call.state));
    const qint64 end = runs ? QDateTime::currentSecsSinceEpoch() : call.ended;
    const qint64 length = std::max<qint64>(0, end - call.asked);
    line.time = runs ? clockOf(length) : lengthOf(length);
    line.text = runs ? nowOf(call) : fromItsSide(toQt(call.text));
    if (line.text.isEmpty() && call.state == core::CallState::Failed)
        line.text = Calls::tr("It ended without an answer.");
    return line;
}

/// Steps of one kind: "Ran 2 commands".
QString stepsOf(core::WordsKind deed, int count)
{
    const bool isOne = count == 1;
    switch (deed) {
    case core::WordsKind::Command:
        return isOne ? Calls::tr("Ran a command") : Calls::tr("Ran %n commands", nullptr, count);
    case core::WordsKind::Change:
        return isOne ? Calls::tr("Changed a file") : Calls::tr("Changed files %n times", nullptr, count);
    case core::WordsKind::Read:
        return isOne ? Calls::tr("Read a file") : Calls::tr("Read %n files", nullptr, count);
    case core::WordsKind::Look:
        return isOne ? Calls::tr("Looked at a picture") : Calls::tr("Looked at %n pictures", nullptr, count);
    case core::WordsKind::Draw:
        return isOne ? Calls::tr("Drew a picture") : Calls::tr("Drew %n pictures", nullptr, count);
    case core::WordsKind::Search:
        return isOne ? Calls::tr("Searched the files") : Calls::tr("Searched the files %n times", nullptr, count);
    case core::WordsKind::Page:
        return isOne ? Calls::tr("Read a web page") : Calls::tr("Read %n web pages", nullptr, count);
    case core::WordsKind::LookUp:
        return isOne ? Calls::tr("Searched the web") : Calls::tr("Searched the web %n times", nullptr, count);
    case core::WordsKind::Helper:
        return isOne ? Calls::tr("Asked a helper") : Calls::tr("Asked %n helpers", nullptr, count);
    case core::WordsKind::Question:
        return isOne ? Calls::tr("Asked a question") : Calls::tr("Asked %n questions", nullptr, count);
    case core::WordsKind::Plan:
        return Calls::tr("Made a plan");
    default:
        return isOne ? Calls::tr("Used a tool") : Calls::tr("Used tools %n times", nullptr, count);
    }
}

} // namespace

Calls::Calls(QObject *parent)
    : QObject(parent)
{
}

void Calls::setWorkspace(Workspace *workspace)
{
    if (workspace == m_workspace)
        return;
    m_workspace = workspace;
    if (workspace) {
        // It goes with its session.
        connect(workspace, &Workspace::changed, this, [this] {
            const auto &panes = m_workspace->panes()->rows();
            if (m_open && m_host > 0 && std::ranges::none_of(panes, [&](const auto &row) { return row.id == m_host; }))
                close();
        });
        connect(workspace, &Workspace::settingsChanged, this, &Calls::heed);
        m_follows = workspace->followsCalls();
    }
    Q_EMIT workspaceChanged();
}

void Calls::setWatched(bool watched)
{
    if (watched == isWatched())
        return;
    if (watched) {
        m_poll.start(PollMs, this);
        look();
    } else {
        m_poll.stop();
    }
    Q_EMIT watchedChanged();
}

void Calls::timerEvent(QTimerEvent *event)
{
    if (event->timerId() == m_poll.timerId()) {
        look();
    } else if (event->timerId() == m_patience.timerId()) {
        m_patience.stop();
        m_isLate = true;
        Q_EMIT changed();
    } else {
        QObject::timerEvent(event);
    }
}

bool Calls::openFor(int session, int host)
{
    if (!m_workspace || session <= 0)
        return false;
    const core::ConversationData talk = m_workspace->desk().conversation(static_cast<quint32>(session));
    if (!talk.known)
        return false;
    begin(host, session, toQt(talk.account), toQt(talk.conversation));
    return true;
}

void Calls::openTalk(int host, const QString &account, const QString &conversation)
{
    begin(host, 0, account, conversation);
}

void Calls::begin(int host, int session, const QString &account, const QString &conversation)
{
    if (!m_called) {
        const QString data = QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + QStringLiteral("/seaglass");
        try {
            m_called = core::open_called(toRust(data.toUtf8()));
            m_wake = std::make_unique<QSocketNotifier>((*m_called)->wake_fd(), QSocketNotifier::Read);
            connect(m_wake.get(), &QSocketNotifier::activated, this, &Calls::take);
        } catch (const rust::Error &) {
            m_workspace->advise(tr("The calls can't be read at the moment. Closing some sessions may help."));
            return;
        }
    }
    if (account != m_account || conversation != m_conversation) {
        m_account = account;
        m_conversation = conversation;
        forget();
    }
    m_host = host;
    m_session = session;
    m_path.clear();
    m_open = true;
    turn();
    Q_EMIT opened();
}

void Calls::close()
{
    if (!m_open)
        return;
    m_open = false;
    m_host = 0;
    m_session = 0;
    m_path.clear();
    turn();
    Q_EMIT opened();
}

void Calls::forget()
{
    m_calls = {};
    m_counts.clear();
    m_only.clear();
    m_unfolded.clear();
    m_list.become({});
}

void Calls::turn()
{
    renew();
    Q_EMIT turned();
}

void Calls::renew()
{
    ++m_turn;
    m_read = {};
    m_shown.clear();
    m_outcome = -1;
    m_talk.become({});
    m_isLate = false;
    m_patience.start(PatienceMs, this);
    answer(false);
    ask();
    Q_EMIT changed();
}

void Calls::heed()
{
    if (m_workspace->followsCalls() == m_follows)
        return;
    m_follows = !m_follows;
    m_path.clear();
    forget();
    renew();
}

void Calls::look()
{
    if (!m_open || !m_workspace)
        return;
    if (m_session > 0 && m_path.empty()) {
        // Another conversation may have begun there.
        const core::ConversationData talk = m_workspace->desk().conversation(static_cast<quint32>(m_session));
        if (talk.known && toQt(talk.conversation) != m_conversation)
            return begin(m_host, m_session, toQt(talk.account), toQt(talk.conversation));
    }
    ask();
    // A clock runs on without news.
    const core::CalledData &data = m_path.empty() ? m_calls : m_read;
    const auto runs = [](const core::CallData &call) { return call.state == core::CallState::Runs; };
    if (std::ranges::any_of(data.calls, runs) || (data.known && !m_path.empty() && runs(data.call)))
        show();
}

void Calls::ask()
{
    if (!m_open || !m_called || !m_follows)
        return;
    if (m_path.empty())
        (*m_called)->list(m_turn, toRust(m_account.toUtf8()), toRust(m_conversation.toUtf8()));
    else
        (*m_called)->read(m_turn, m_path.back().call);
}

void Calls::take()
{
    core::CalledData data = (*m_called)->take();
    if (!data.fresh || !m_open || data.turn != m_turn)
        return;
    m_patience.stop();
    if (m_path.empty()) {
        m_counts = callCountsOf(data.counts);
        m_calls = std::move(data);
    } else {
        m_read = std::move(data);
    }
    show();
}

void Calls::show()
{
    if (m_path.empty())
        showList();
    else
        showTalk();
    Q_EMIT changed();
}

void Calls::showList()
{
    const auto isListed = [&](const core::CallData &call) { return m_only.isEmpty() || toQt(call.name.assistant) == m_only; };
    std::vector<CallLine> lines;
    const auto add = [&](const core::GroupData &message, bool isAlone) {
        const auto isHere = [&](const core::CallData &call) { return call.group == message.place && isListed(call); };
        std::vector<CallLine> calls;
        bool runs = false;
        for (const core::CallData &call : m_calls.calls) {
            if (!isHere(call))
                continue;
            calls.push_back(lineOf(call));
            runs = runs || call.state == core::CallState::Runs;
        }
        if (calls.empty())
            return;
        // What was open once stays open, also when something newer comes.
        if (!m_unfolded.contains(message.place) && (lines.empty() || runs))
            m_unfolded.insert(message.place, true);
        const bool isOpen = isAlone || m_unfolded.value(message.place);
        if (!isAlone) {
            CallLine line = lineOf(CallLines::Kind::Group, u'g' + QString::number(message.place));
            line.place = message.place;
            line.title = message.place == 0         ? tr("Other calls")
                : message.question.empty()          ? tr("A message without words")
                                                    : fromItsSide(toQt(message.question));
            line.text = callsInWords(static_cast<int>(calls.size()));
            line.time = timeOf(message.at);
            line.open = isOpen;
            lines.push_back(std::move(line));
        }
        if (isOpen)
            std::ranges::move(calls, std::back_inserter(lines));
    };
    for (const core::GroupData &message : m_calls.groups)
        add(message, false);
    // Nobody knows any more what the person wrote before these.
    add({}, m_calls.groups.empty());
    m_list.become(std::move(lines));
}

void Calls::showTalk()
{
    if (!m_read.known) {
        m_outcome = -1;
        return m_talk.become({});
    }
    CallLine &call = m_path.back();
    call = lineOf(m_read.call);
    const QString callerName = shortName(toQt(m_read.caller), toQt(m_read.caller_name));
    std::vector<CallLine> lines;
    // Calls of its own may still come between the others, which keep their numbers.
    int number = 0;
    // Nothing was said yet since the last question.
    bool isFirst = true;
    m_outcome = -1;
    const bool isFailed = m_read.call.state == core::CallState::Failed;
    const auto fails = [&] {
        CallLine end = lineOf(CallLines::Kind::Ended, QStringLiteral("end"));
        end.title = tr("It ended without an answer.");
        end.text = fromItsSide(toQt(m_read.call.text));
        m_outcome = static_cast<int>(lines.size());
        lines.push_back(std::move(end));
    };
    // The person may have gone on after that.
    const core::PieceData *last = nullptr;
    for (const core::PieceData &piece : m_read.pieces) {
        if (!piece.own)
            last = &piece;
    }
    for (const core::PieceData &piece : m_read.pieces) {
        if (piece.kind == core::PieceKind::Call) {
            if (piece.call < m_read.calls.size())
                lines.push_back(lineOf(m_read.calls[piece.call]));
            if (isFailed && &piece == last)
                fails();
            continue;
        }
        const QString key = QString::number(number++);
        if (isFirst && (piece.kind == core::PieceKind::Said || piece.kind == core::PieceKind::Steps)) {
            CallLine who = lineOf(CallLines::Kind::Who, u'w' + key);
            who.assistant = call.assistant;
            who.name = call.name;
            lines.push_back(std::move(who));
        }
        isFirst = piece.kind == core::PieceKind::Asked;
        CallLine line = lineOf(CallLines::Kind::Said, u'p' + key);
        line.assistant = call.assistant;
        line.name = call.name;
        line.text = toQt(piece.text);
        line.open = m_shown.contains(line.key);
        switch (piece.kind) {
        case core::PieceKind::Asked:
            line.kind = static_cast<int>(CallLines::Kind::Asked);
            line.assistant = piece.own ? QString() : toQt(m_read.caller);
            line.name = piece.own ? QString() : callerName;
            line.title = piece.own ? tr("You asked") : tr("%1 asked").arg(callerName);
            break;
        case core::PieceKind::Answer:
            line.kind = static_cast<int>(CallLines::Kind::Answer);
            line.title = piece.own ? tr("Its answer to you") : tr("Its answer to %1").arg(callerName);
            m_outcome = static_cast<int>(lines.size());
            break;
        case core::PieceKind::Steps:
            line.kind = static_cast<int>(CallLines::Kind::Steps);
            line.title = stepsOf(piece.deed, static_cast<int>(piece.details.size()));
            line.text = piece.failed > 0 ? tr("%n failed", nullptr, static_cast<int>(piece.failed)) : QString();
            for (const rust::String &detail : piece.details) {
                if (!detail.empty())
                    line.details += toQt(detail);
            }
            break;
        default:
            break;
        }
        lines.push_back(std::move(line));
        if (isFailed && &piece == last)
            fails();
    }
    if (m_read.call.state == core::CallState::Runs && !m_read.own) {
        CallLine now = lineOf(CallLines::Kind::Now, QStringLiteral("now"));
        now.title = nowOf(m_read.call);
        now.state = call.state;
        m_outcome = static_cast<int>(lines.size());
        lines.push_back(std::move(now));
    }
    m_talk.become(std::move(lines));
}

void Calls::setOnly(const QString &assistant)
{
    if (assistant == m_only)
        return;
    m_only = assistant;
    showList();
    Q_EMIT changed();
}

QString Calls::before() const
{
    return m_path.size() > 1 ? m_path[m_path.size() - 2].name : tr("Calls");
}

QString Calls::note() const
{
    if (!m_open)
        return {};
    if (!m_follows)
        return tr("Nobody looks for calls at the moment. You can turn that on in the settings, under Claude.");
    if (!m_path.empty()) {
        if (!m_read.fresh)
            return m_isLate ? tr("Reading the conversation…") : QString();
        return m_talk.rowCount() == 0 ? tr("There is nothing to read here. %1 may have deleted this conversation.").arg(m_path.back().name)
                                      : QString();
    }
    if (!m_calls.fresh)
        return m_isLate ? tr("Reading the calls…") : QString();
    return m_calls.calls.empty() ? tr("Nobody was called in this conversation yet.") : QString();
}

QString Calls::foot() const
{
    if (m_path.empty() || !m_read.known)
        return {};
    if (m_read.own)
        return tr("You went on with this conversation yourself.");
    const QString caller = shortName(toQt(m_read.caller), toQt(m_read.caller_name));
    switch (m_read.call.state) {
    case core::CallState::Runs:
        return tr("You are reading along. %1 gets the answer.").arg(caller);
    case core::CallState::Failed:
        return tr("%1 got no answer.").arg(caller);
    default:
        return tr("%1 got this answer.").arg(caller);
    }
}

QString Calls::goesOn() const
{
    const bool isOver = !m_path.empty() && m_read.known && m_read.call.state != core::CallState::Runs;
    return isOver ? tr("Go on with %1 yourself").arg(m_path.back().name) : QString();
}

void Calls::press(int line)
{
    const CallLine *found = (m_path.empty() ? m_list : m_talk).at(line);
    if (!found)
        return;
    if (isOf(*found, CallLines::Kind::Call)) {
        // It goes when the lines change.
        const CallLine call = *found;
        return enter(call);
    }
    if (isOf(*found, CallLines::Kind::Group))
        m_unfolded.insert(found->place, !found->open);
    else if (!m_shown.remove(found->key))
        m_shown.insert(found->key);
    show();
}

void Calls::enter(const CallLine &call)
{
    m_path.push_back(call);
    turn();
}

bool Calls::back()
{
    if (m_path.empty())
        return false;
    m_path.pop_back();
    turn();
    return true;
}

QString Calls::placeOfHost() const
{
    const auto &panes = m_workspace->panes()->rows();
    const auto host = std::ranges::find(panes, m_host, &RowsModel::Row::id);
    if (host == panes.end())
        return {};
    const auto &rows = m_workspace->rows()->rows();
    const auto project = std::ranges::find_if(rows, [&](const RowsModel::Row &row) {
        return row.kind == RowsModel::Kind::Project && row.id == host->project;
    });
    return project == rows.end() ? host->folder : project->folder;
}

void Calls::goOn()
{
    if (!m_workspace || goesOn().isEmpty())
        return;
    const QString folder = pathOf(m_read.folder);
    const bool isThere = m_read.folder_is_there;
    const QString place = placeOfHost();
    if (!m_workspace->goOn(m_path.back().call, folder, place))
        m_workspace->advise(tr("This conversation can't be opened from here."));
    else if (!isThere && !folder.isEmpty())
        m_workspace->advise(tr("The folder %1 is gone, so this opened in the folder of the project.").arg(isolated(folder)));
}

void Calls::follow(const QString &address, const QString &text)
{
    if (!m_workspace)
        return;
    const core::Link found = core::follow(toRust(address.toUtf8()), toRust(text.toUtf8()), toRust(pathOf(m_read.folder).toUtf8()));
    if (found.kind == core::LinkKind::None) {
        const QString shown = toQt(core::safe_copy(toRust(address.toUtf8())));
        m_workspace->advise(tr("There is nothing to open at %1.").arg(isolated(shown.left(300))));
        return;
    }
    const QUrl place = urlOf(found);
    if (!found.text_differs)
        return openPlaceOf(place, static_cast<int>(found.line));
    m_askedUrl = place;
    m_asked = toQt(core::safe_copy(found.address));
    Q_EMIT askedChanged();
}

void Calls::openPlaceOf(const QUrl &address, int line)
{
    if (isPage(address, line))
        Q_EMIT pageWanted(address);
    else
        openPlace(address, line, m_workspace->editor());
}

void Calls::answer(bool opens)
{
    if (m_asked.isEmpty())
        return;
    const QUrl address = std::exchange(m_askedUrl, {});
    m_asked.clear();
    Q_EMIT askedChanged();
    if (opens)
        openPlaceOf(address, 0);
}
