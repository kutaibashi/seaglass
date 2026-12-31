#include "recent.h"

#include "words.h"

QString Recent::lasting(int minutes)
{
    constexpr int Hour = 60;
    constexpr int Day = 24 * Hour;
    if (minutes < Hour)
        return tr("%n min", nullptr, minutes);
    return minutes < Day ? tr("%n h", nullptr, minutes / Hour) : tr("%n d", nullptr, minutes / Day);
}

QString Recent::took(int seconds)
{
    constexpr int Minute = 60;
    return seconds < Minute ? QString() : lasting(seconds / Minute);
}

bool Recent::open()
{
    if (m_recent)
        return true;
    try {
        m_recent.emplace(core::open_recent());
    } catch (const rust::Error &) {
        // The words are missing then, and nothing else.
        return false;
    }
    m_wake = std::make_unique<QSocketNotifier>((*m_recent)->wake_fd(), QSocketNotifier::Read);
    connect(m_wake.get(), &QSocketNotifier::activated, this, &Recent::take);
    return true;
}

std::optional<core::ConversationData> Recent::begin(int session)
{
    ++m_turn;
    m_session = session;
    m_asked.clear();
    m_said.clear();
    m_lines.clear();
    m_away.clear();
    m_event.clear();
    m_picture.clear();
    m_messages.clear();
    m_files = 0;
    m_commands = 0;
    m_asks = false;
    m_failed = false;
    m_claude = false;
    m_known = false;
    if (session <= 0 || !m_workspace)
        return std::nullopt;
    core::ConversationData talk = m_workspace->desk().conversation(static_cast<quint32>(session));
    if (!talk.known || !open())
        return std::nullopt;
    return talk;
}

void Recent::forget()
{
    if (m_session == 0 && !m_claude)
        return;
    begin(0);
    Q_EMIT changed();
}

void Recent::look(int session)
{
    const auto talk = begin(session);
    m_claude = m_workspace && m_workspace->runsClaude(session);
    if (talk && m_claude) {
        (*m_recent)->words(m_turn, talk->account, talk->conversation);
    } else if (m_workspace && session > 0) {
        for (const rust::String &line : m_workspace->desk().last_lines(static_cast<quint32>(session)))
            m_lines += toQt(line);
    }
    Q_EMIT changed();
}

void Recent::read(const QString &account, const QString &conversation)
{
    begin(0);
    if (open()) {
        m_claude = true;
        (*m_recent)->words(m_turn, toRust(account.toUtf8()), toRust(conversation.toUtf8()));
    }
    Q_EMIT changed();
}

void Recent::list(int session)
{
    const QVariantList before = session == m_session ? m_messages : QVariantList();
    const auto talk = begin(session);
    m_messages = before;
    if (talk)
        (*m_recent)->messages(m_turn, talk->account, talk->conversation);
    else
        m_known = true;
    Q_EMIT changed();
}

void Recent::tell(int session)
{
    const auto talk = begin(session);
    const core::AwayData away = m_workspace && session > 0 ? m_workspace->desk().away(static_cast<quint32>(session)) : core::AwayData{};
    if (!away.known) {
        m_session = 0;
        Q_EMIT changed();
        return;
    }
    m_away = lasting(static_cast<int>(away.minutes));
    const QString time = took(static_cast<int>(away.took));
    const QString line = ::isolated(toQt(away.line));
    switch (away.kind) {
    case core::AlertKind::NeedsYou:
        m_asks = true;
        m_event = m_workspace->needsYou(session);
        break;
    case core::AlertKind::CommandFailed:
        m_failed = true;
        m_event = time.isEmpty() ? tr("%1 failed").arg(line) : tr("%1 failed after %2").arg(line, time);
        break;
    case core::AlertKind::CommandFinished:
        m_event = time.isEmpty() ? tr("%1 is done").arg(line) : tr("%1 was done after %2").arg(line, time);
        break;
    default: {
        const QString speaker = m_workspace->speakerIn(session);
        m_event = time.isEmpty() ? tr("%1 is done").arg(speaker) : tr("%1 was done after %2").arg(speaker, time);
        break;
    }
    }
    const bool isReply = away.kind == core::AlertKind::NeedsYou || away.kind == core::AlertKind::ReplyFinished;
    m_claude = isReply && m_workspace->runsClaude(session);
    if (talk && m_claude)
        (*m_recent)->since(m_turn, talk->account, talk->conversation, away.begin);
    Q_EMIT changed();
}

void Recent::find(int session, int number)
{
    if (const auto talk = begin(session); talk && number > 0)
        (*m_recent)->picture(m_turn, talk->account, talk->conversation, static_cast<quint32>(number));
    Q_EMIT changed();
}

void Recent::take()
{
    const core::RecentData news = (*m_recent)->take();
    if (!news.fresh || news.turn != m_turn)
        return;
    m_known = true;
    if (!news.known) {
        Q_EMIT changed();
        return;
    }
    m_asked = toQt(news.asked);
    m_said = toQt(news.said);
    m_files = static_cast<int>(news.files);
    m_commands = static_cast<int>(news.commands);
    m_picture = toQt(news.picture);
    m_messages.clear();
    for (const core::MessageData &message : news.messages)
        m_messages.prepend(QVariantMap{{QStringLiteral("place"), static_cast<double>(message.place)},
                                       {QStringLiteral("when"), timeOf(message.at)},
                                       {QStringLiteral("text"), fromItsSide(toQt(message.text))}});
    Q_EMIT changed();
}
