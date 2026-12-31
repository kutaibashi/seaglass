#pragma once

#include <QBasicTimer>
#include <QElapsedTimer>
#include <QObject>
#include <QPointer>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

#include <functional>
#include <memory>
#include <optional>

#include "microphone.h"
#include "words.h"
#include "workspace.h"

/// Writes down what the person says, on this computer. It hears nothing but
/// between a press of the keys and their end.
class Voice : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace MEMBER m_workspace)
    Q_PROPERTY(State state READ state NOTIFY changed)
    /// The keys were let go at once, so it goes on until they are pressed again.
    Q_PROPERTY(bool handsFree READ isHandsFree NOTIFY changed)
    /// What was understood so far: what stays, and what may still change.
    Q_PROPERTY(QString sure READ sure NOTIFY changed)
    Q_PROPERTY(QString open READ open NOTIFY changed)
    /// "en" or "ar", or nothing until it is known.
    Q_PROPERTY(QString language READ language NOTIFY changed)
    /// Why it stopped by itself, for a moment.
    Q_PROPERTY(QString note READ note NOTIFY changed)
    /// How loud the last moments were, from 0 to 1.
    Q_PROPERTY(QVariantList levels READ levels NOTIFY levelsChanged)

public:
    enum class State {
        Off,
        Listening,
        /// The microphone is off, and the text comes at once.
        Finishing,
    };
    Q_ENUM(State)

    /// Tests let it hear a recording.
    inline static std::function<std::unique_ptr<Sound>()> source;
    /// Where the models are. Tests may name another place.
    inline static QString folder;
    static QString usualFolder();

    explicit Voice(QObject *parent = nullptr);

    State state() const { return m_state; }
    bool isHandsFree() const { return m_handsFree; }
    QString sure() const { return m_sure; }
    QString open() const { return m_open; }
    QString language() const { return m_language; }
    QString note() const { return m_note; }
    QVariantList levels() const { return m_levels; }

    /// Begins. `held` says that the keys are down. `command` says that a shell
    /// waits for the text.
    Q_INVOKABLE void begin(bool held, bool command);
    /// The keys are pressed once more, or let go.
    Q_INVOKABLE void press();
    Q_INVOKABLE void release();
    /// That was all.
    Q_INVOKABLE void finish();
    /// Throws it away.
    Q_INVOKABLE void cancel();
    /// Says something in its place for a moment.
    Q_INVOKABLE void say(const QString &note);
    /// The text has no other place, so it goes to the clipboard.
    Q_INVOKABLE static void copy(const QString &text);

Q_SIGNALS:
    void changed();
    void levelsChanged();
    /// The whole text.
    void written(const QString &text);

protected:
    void timerEvent(QTimerEvent *event) override;

private:
    void listen();
    void read();
    /// Ends by itself and says why. What was understood by then stays.
    void stop(const QString &why);
    void end(const QString &note);
    void measure(const std::vector<float> &sound);

    QPointer<Workspace> m_workspace;
    std::optional<rust::Box<core::Voice>> m_core;
    std::unique_ptr<Sound> m_sound;
    State m_state = State::Off;
    bool m_handsFree = false;
    QString m_sure;
    QString m_open;
    QString m_language;
    QString m_note;
    QVariantList m_levels;
    /// Of all that was heard.
    qsizetype m_count = 0;
    float m_loudest = 0;
    /// Since it began, since there was a new word, and since that was all.
    QElapsedTimer m_since;
    QElapsedTimer m_sinceWord;
    QElapsedTimer m_sinceEnd;
    /// What is said when the text is there.
    QString m_after;
    QBasicTimer m_step;
    QBasicTimer m_noteEnds;
    /// The models take much memory, and are read again in half a second.
    QBasicTimer m_forgets;
};
