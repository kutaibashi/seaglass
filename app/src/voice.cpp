#include "voice.h"

#include <QClipboard>
#include <QCoreApplication>
#include <QDir>
#include <QGuiApplication>
#include <QTimerEvent>

#include <algorithm>
#include <cmath>
#include <utility>

using namespace std::chrono_literals;

namespace {

/// Let go sooner than this, the keys were pressed and not held.
constexpr qint64 Tap = 350;
/// The last word is still on its way when the keys are let go.
constexpr qint64 Tail = 200;
/// By then a microphone that works has said something.
constexpr qint64 Patience = 3000;
/// Even a quiet room is louder.
constexpr float Nothing = 0.0001F;
constexpr qint64 WithoutWords = 30'000;
constexpr qint64 Longest = 10 * 60'000;
constexpr int Levels = 16;

} // namespace

QString Voice::usualFolder()
{
    const QDir here(QCoreApplication::applicationDirPath());
    // Beside the program on Windows, where it is installed, and where it is built.
    for (const char *place : {"voice", "../share/seaglass/voice", "../../third-party/voices", "../third-party/voices"}) {
        const QDir found(here.filePath(QString::fromLatin1(place)));
        if (found.exists())
            return found.canonicalPath();
    }
    return here.filePath(QStringLiteral("voice"));
}

Voice::Voice(QObject *parent)
    : QObject(parent)
{
}

void Voice::begin(bool held, bool command)
{
    if (m_state != State::Off || !m_workspace || !m_workspace->has(QLatin1StringView("voice")))
        return;
    if (!m_core)
        m_core = core::open_voice(toRust((folder.isEmpty() ? usualFolder() : folder).toUtf8()));
    // First of all, so that no word is lost.
    m_sound = source ? source() : std::make_unique<Microphone>();
    const QString language = m_workspace->voiceLanguage();
    (*m_core)->begin(language == u"en", language == u"ar", toRust(m_workspace->voiceWords().toUtf8()), command);
    m_state = State::Listening;
    m_handsFree = !held;
    m_sure.clear();
    m_open.clear();
    m_language = language == u"both" ? QString() : language;
    m_note.clear();
    m_after.clear();
    m_levels = QVariantList(Levels, 0.0);
    m_count = 0;
    m_loudest = 0;
    m_since.start();
    m_sinceWord.start();
    m_noteEnds.stop();
    m_forgets.stop();
    m_step.start(40ms, Qt::PreciseTimer, this);
    Q_EMIT changed();
    Q_EMIT levelsChanged();
}

void Voice::press()
{
    if (m_state == State::Listening && m_handsFree)
        finish();
}

void Voice::release()
{
    if (m_state != State::Listening || m_handsFree)
        return;
    if (m_since.elapsed() >= Tap)
        return finish();
    m_handsFree = true;
    Q_EMIT changed();
}

void Voice::finish()
{
    if (m_state != State::Listening)
        return;
    m_state = State::Finishing;
    m_sinceEnd.start();
    Q_EMIT changed();
}

void Voice::cancel()
{
    if (m_state != State::Off)
        end({});
}

void Voice::say(const QString &note)
{
    m_note = note;
    if (note.isEmpty())
        m_noteEnds.stop();
    else
        m_noteEnds.start(6s, this);
    Q_EMIT changed();
}

void Voice::copy(const QString &text) { QGuiApplication::clipboard()->setText(text); }

void Voice::end(const QString &note)
{
    m_sound.reset();
    m_step.stop();
    if (m_core)
        (*m_core)->give_up();
    m_state = State::Off;
    m_handsFree = false;
    m_sure.clear();
    m_open.clear();
    m_forgets.start(5min, this);
    say(note);
}

void Voice::stop(const QString &why)
{
    if (m_sure.isEmpty() && m_open.isEmpty())
        return end(why);
    m_after = why;
    finish();
}

void Voice::timerEvent(QTimerEvent *event)
{
    if (event->timerId() == m_step.timerId()) {
        if (m_sound)
            listen();
        if (m_state != State::Off)
            read();
    } else if (event->timerId() == m_noteEnds.timerId()) {
        say({});
    } else if (event->timerId() == m_forgets.timerId()) {
        m_forgets.stop();
        if (m_core)
            (*m_core)->forget();
    } else {
        QObject::timerEvent(event);
    }
}

void Voice::listen()
{
    const std::vector<float> sound = m_sound->take();
    if (!sound.empty()) {
        (*m_core)->sound({sound.data(), sound.size()});
        m_count += static_cast<qsizetype>(sound.size());
        measure(sound);
    }
    if (m_state == State::Finishing) {
        if (m_sinceEnd.elapsed() >= Tail || m_sound->fault() != Sound::Fault::None) {
            m_sound.reset();
            (*m_core)->end();
        }
        return;
    }
    switch (m_sound->fault()) {
    case Sound::Fault::Missing:
        return stop(tr("There is no microphone that works."));
    case Sound::Fault::Forbidden:
        return stop(tr("The system doesn't let Seaglass use the microphone. Its privacy settings can change that."));
    case Sound::Fault::Lost:
        return stop(tr("The microphone is gone."));
    case Sound::Fault::None:
        break;
    }
    if (m_since.elapsed() >= Patience && m_loudest < Nothing)
        return stop(tr("The microphone gives no sound. It may be muted, or another one is chosen in the sound settings."));
    if (m_sinceWord.elapsed() >= WithoutWords)
        return stop(tr("It stopped, because there were no words for 30 seconds."));
    if (m_since.elapsed() >= Longest)
        stop(tr("It stopped after 10 minutes. Press the keys to go on."));
}

void Voice::measure(const std::vector<float> &sound)
{
    double sum = 0;
    for (const float value : sound) {
        m_loudest = std::max(m_loudest, std::abs(value));
        sum += static_cast<double>(value) * static_cast<double>(value);
    }
    // From a whisper to a loud voice, as ears hear it.
    const double loud = 10 * std::log10(sum / static_cast<double>(sound.size()) + 1e-10);
    m_levels.removeFirst();
    m_levels += std::clamp((loud + 55) / 40, 0.0, 1.0);
    Q_EMIT levelsChanged();
}

void Voice::read()
{
    bool news = false;
    for (;;) {
        const core::HeardData heard = (*m_core)->take();
        switch (heard.kind) {
        case core::HeardKind::Live: {
            const QString sure = toQt(heard.sure);
            const QString open = toQt(heard.open);
            const QString language = heard.arabic ? QStringLiteral("ar") : QStringLiteral("en");
            if (sure != m_sure || open != m_open)
                m_sinceWord.start();
            else if (language == m_language)
                continue;
            m_sure = sure;
            m_open = open;
            m_language = language;
            news = true;
            continue;
        }
        case core::HeardKind::Done: {
            const QString text = toQt(heard.sure);
            const QString after = std::exchange(m_after, {});
            if (!text.isEmpty())
                end(after);
            else if (m_loudest < Nothing)
                end(tr("The microphone gives no sound. It may be muted, or another one is chosen in the sound settings."));
            else
                end(tr("There were no words in it."));
            if (!text.isEmpty())
                Q_EMIT written(text);
            return;
        }
        case core::HeardKind::Missing:
            return end(tr("What understands speech is missing. Installing Seaglass again brings it back."));
        case core::HeardKind::Broken:
            return end(tr("What understands speech is damaged. Installing Seaglass again repairs it."));
        default:
            break;
        }
        break;
    }
    if (news)
        Q_EMIT changed();
}
