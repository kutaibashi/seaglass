#include "reading.h"

#include <QFileInfo>
#include <QGuiApplication>
#include <QMimeData>
#include <QTimerEvent>

#include <algorithm>
#include <utility>

#include "opening.h"
#include "words.h"

namespace {

constexpr int PollMs = 1000;
/// More replies than that are not looked through for one.
constexpr quint32 Most = 100'000;

} // namespace

Reading::Reading(QObject *parent)
    : QObject(parent)
{
    connect(this, &Reading::lookChanged, this, &Reading::write);
    connect(QGuiApplication::clipboard(), &QClipboard::selectionChanged, this, &Reading::cleanSelection);
}

void Reading::setWorkspace(Workspace *workspace)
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
    }
    Q_EMIT workspaceChanged();
}

QTextDocument *Reading::text() const
{
    return m_document ? m_document->textDocument() : nullptr;
}

void Reading::setDocument(QQuickTextDocument *document)
{
    if (document == m_document)
        return;
    m_document = document;
    write();
    Q_EMIT documentChanged();
}

void Reading::setWatched(bool watched)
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

void Reading::setScrolled(bool scrolled)
{
    if (scrolled == m_scrolled)
        return;
    m_scrolled = scrolled;
    Q_EMIT heldChanged();
    m_settle.start(0, this);
}

void Reading::setSelectionStart(int position)
{
    if (position == m_from)
        return;
    m_from = position;
    Q_EMIT heldChanged();
    m_settle.start(0, this);
}

void Reading::setSelectionEnd(int position)
{
    if (position == m_to)
        return;
    m_to = position;
    Q_EMIT heldChanged();
    m_settle.start(0, this);
}

bool Reading::openFor(int session)
{
    if (!m_workspace || session <= 0)
        return false;
    const core::ConversationData talk = m_workspace->desk().conversation(static_cast<quint32>(session));
    if (!talk.known)
        return false;
    m_before.clear();
    begin(session, session, talk);
    return true;
}

bool Reading::openAt(int session, double place)
{
    if (!openFor(session))
        return false;
    m_after = static_cast<quint64>(place);
    return true;
}

void Reading::openTalk(int host, int session, const QString &account, const QString &conversation, const QString &folder)
{
    m_before.clear();
    begin(host, session, {true, account.toStdString(), conversation.toStdString(), folder.toStdString()});
}

void Reading::openFile(int host, const QUrl &file)
{
    if (!m_open)
        m_before.clear();
    else if (m_file != file.toLocalFile())
        m_before.push_back({m_session,
                            {true, m_account.toStdString(), m_conversation.toStdString(), m_folder.toStdString()},
                            m_file, m_place, m_most, m_position});
    begin(host, 0, {}, file.toLocalFile());
}

void Reading::back()
{
    if (m_before.empty())
        return;
    const Before before = std::move(m_before.back());
    m_before.pop_back();
    begin(m_host, before.session, before.talk, before.file);
    // It is found again by its place once it is read.
    m_returns = before.place != 0;
    m_place = before.place;
    m_most = before.most;
    m_start = before.position;
    if (m_most > 2)
        ask();
}

void Reading::edit() const
{
    if (!m_file.isEmpty() && m_workspace)
        openPlace(QUrl::fromLocalFile(m_file), 0, m_workspace->editor());
}

void Reading::begin(int host, int session, const core::ConversationData &talk, const QString &file)
{
    if (!m_reader) {
        try {
            m_reader = core::open_reader();
            m_wake = std::make_unique<QSocketNotifier>((*m_reader)->wake_fd(), QSocketNotifier::Read);
            connect(m_wake.get(), &QSocketNotifier::activated, this, &Reading::take);
        } catch (const rust::Error &) {
            m_workspace->advise(tr("Nothing can be read at the moment. Closing some sessions may help."));
            return;
        }
    }
    m_file = file;
    forget();
    ++m_turn;
    m_host = host;
    m_session = session;
    m_account = toQt(talk.account);
    m_conversation = toQt(talk.conversation);
    m_folder = file.isEmpty() ? pathOf(talk.folder) : QFileInfo(file).absolutePath();
    m_file = file;
    m_open = true;
    ask();
    Q_EMIT opened();
}

void Reading::forget()
{
    m_replies.clear();
    m_all = false;
    m_most = 2;
    m_follows = true;
    m_index = 0;
    m_place = 0;
    m_returns = false;
    m_after.reset();
    m_start = 0;
    m_shown.clear();
    m_question = m_file.isEmpty() ? QString() : QFileInfo(m_file).fileName();
    m_time.clear();
    m_state = State::Looking;
    m_newWaits = false;
    answer(false);
    write();
    Q_EMIT changed();
    Q_EMIT turned();
}

void Reading::close()
{
    if (!m_open)
        return;
    m_open = false;
    m_host = 0;
    m_session = 0;
    m_file.clear();
    m_before.clear();
    forget();
    Q_EMIT opened();
}

void Reading::look()
{
    if (!m_open || !m_workspace)
        return;
    if (m_session > 0) {
        // Another conversation may have begun there.
        const core::ConversationData talk = m_workspace->desk().conversation(static_cast<quint32>(m_session));
        if (talk.known && toQt(talk.conversation) != m_conversation)
            return begin(m_host, m_session, talk);
    }
    ask();
}

void Reading::ask()
{
    if (!m_open || !m_reader)
        return;
    if (m_file.isEmpty())
        (*m_reader)->read(m_turn, toRust(m_account.toUtf8()), toRust(m_conversation.toUtf8()), m_most);
    else
        (*m_reader)->read_file(m_turn, toRust(m_file.toUtf8()));
}

void Reading::take()
{
    const core::ReadData read = (*m_reader)->take();
    if (!read.fresh || !m_open || read.turn != m_turn)
        return;
    m_replies.clear();
    for (const core::ReplyData &reply : read.replies)
        m_replies.push_back({reply.place, toQt(reply.question), reply.at, toQt(reply.text)});
    m_all = read.all;
    if (m_replies.empty() && m_state != State::Shown)
        m_state = read.saved ? State::NoReply : State::Unsaved;
    settle();
    Q_EMIT changed();
}

void Reading::settle()
{
    if (m_replies.empty())
        return;
    if (m_after) {
        const quint64 after = *m_after;
        if (m_replies.back().place > after && !m_all && m_most < Most) {
            m_most *= 2;
            return ask();
        }
        m_after.reset();
        // The newest stands first, and one that waits for its reply shows that.
        const auto later = std::ranges::find_if(m_replies, [&](const Reply &reply) { return reply.place < after; });
        return turnTo(later == m_replies.begin() ? 0 : static_cast<std::size_t>(later - m_replies.begin()) - 1);
    }
    const auto shown = std::ranges::find(m_replies, m_place, &Reply::place);
    // The person came back to it, or it is on the page.
    const bool isWanted = m_returns || m_state == State::Shown;
    const bool isKnown = isWanted && shown != m_replies.end();
    if (isWanted && !isKnown && !m_all && m_most < Most) {
        // Newer ones came before it. It is further back.
        m_most *= 2;
        return ask();
    }
    m_index = isKnown ? static_cast<std::size_t>(shown - m_replies.begin()) : 0;
    if (!isKnown || m_state != State::Shown)
        return turnTo(m_index);
    const Reply &wanted = m_follows ? m_replies.front() : *shown;
    const bool isSame = wanted.place == m_place;
    // A file changes where it is read.
    const bool goesOn = isSame && (!m_file.isEmpty() || wanted.text.startsWith(m_shown));
    const bool isHeld = holdsSelection() || (m_scrolled && !goesOn);
    m_newWaits = isHeld && !goesOn;
    if (isHeld || (isSame && wanted.text == m_shown)) {
        Q_EMIT changed();
        return;
    }
    if (isSame) {
        show(wanted);
        Q_EMIT changed();
    } else {
        turnTo(0);
    }
}

void Reading::turnTo(std::size_t index)
{
    if (index >= m_replies.size())
        return;
    m_index = index;
    m_returns = false;
    m_follows = index == 0;
    m_newWaits = false;
    // The one before it should be there when it is asked for.
    m_most = std::max(m_most, static_cast<quint32>(index) + 2);
    show(m_replies[index]);
    Q_EMIT changed();
    Q_EMIT turned();
    m_start = 0;
    ask();
}

void Reading::show(const Reply &reply)
{
    m_state = State::Shown;
    m_place = reply.place;
    m_shown = reply.text;
    m_question = reply.question;
    m_time = timeOf(reply.at);
    answer(false);
    write();
}

void Reading::older()
{
    if (!m_file.isEmpty())
        back();
    else if (hasOlder())
        turnTo(m_index + 1);
}

void Reading::newer()
{
    if (hasNewer())
        turnTo(m_index - 1);
}

void Reading::toNewest()
{
    turnTo(0);
}

void Reading::write()
{
    if (QTextDocument *document = text()) {
        Q_EMIT writing();
        if (m_shown.isEmpty())
            m_page.clear(*document);
        else
            m_page.fill(*document, m_shown, {m_dim, m_link, m_code, m_textSize, m_naskh});
        measure();
        Q_EMIT written();
    }
}

void Reading::measure()
{
    if (const QTextDocument *document = text()) {
        m_marks = m_page.marks(*document);
        Q_EMIT measured();
    }
}

void Reading::copyCode(int index) const
{
    QGuiApplication::clipboard()->setText(m_page.code(index));
}

void Reading::copy() const
{
    if (holdsSelection() && text())
        QGuiApplication::clipboard()->setText(m_page.plain(*text(), m_from, m_to));
}

void Reading::cleanSelection()
{
    QClipboard *clipboard = QGuiApplication::clipboard();
    const QMimeData *chosen = clipboard->ownsSelection() ? clipboard->mimeData(QClipboard::Selection) : nullptr;
    // Nothing else here gives away more than plain text.
    if (chosen && chosen->hasHtml() && holdsSelection() && text())
        clipboard->setText(m_page.plain(*text(), m_from, m_to), QClipboard::Selection);
}

QString Reading::addressOf(const QString &link) const
{
    const Page::Link *known = m_page.link(link);
    return known ? toQt(core::safe_copy(toRust(known->address.toUtf8()))) : QString();
}

void Reading::follow(const QString &link)
{
    const Page::Link *known = m_page.link(link);
    if (!known || !m_workspace)
        return;
    const core::Link found = core::follow(toRust(known->address.toUtf8()), toRust(known->text.toUtf8()), toRust(m_folder.toUtf8()));
    if (found.kind == core::LinkKind::None) {
        m_workspace->advise(tr("There is nothing to open at %1.").arg(isolated(addressOf(link).left(300))));
        return;
    }
    const QUrl address = urlOf(found);
    if (!found.text_differs)
        return open(address, static_cast<int>(found.line));
    m_askedUrl = address;
    m_asked = toQt(core::safe_copy(found.address));
    Q_EMIT askedChanged();
}

void Reading::open(const QUrl &address, int line)
{
    if (isPage(address, line))
        openFile(m_host, address);
    else
        openPlace(address, line, m_workspace->editor());
}

void Reading::answer(bool opens)
{
    if (m_asked.isEmpty())
        return;
    m_asked.clear();
    if (opens)
        openPlace(m_askedUrl, 0, m_workspace->editor());
    Q_EMIT askedChanged();
}

void Reading::timerEvent(QTimerEvent *event)
{
    if (event->timerId() == m_poll.timerId()) {
        look();
    } else if (event->timerId() == m_settle.timerId()) {
        m_settle.stop();
        settle();
    } else {
        QObject::timerEvent(event);
    }
}
