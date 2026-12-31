#pragma once

#include <QElapsedTimer>
#include <QQuickItem>
#include <QTimer>

#include "workspace.h"

/// Hears one key with those held down, and says how people write it. While it
/// has the keyboard, no key does anything else.
class KeyCatcher : public QQuickItem
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace MEMBER m_workspace NOTIFY workspaceChanged)

public:
    using QQuickItem::QQuickItem;

Q_SIGNALS:
    void workspaceChanged();
    /// These keys were pressed, which now do this. Empty when they are needed
    /// for writing.
    void caught(const QString &keys, Workspace::Act now);
    /// Escape, Delete and Backspace alone.
    void gaveUp();
    void cleared();
    void usual();

protected:
    void keyPressEvent(QKeyEvent *event) override;

private:
    Workspace *m_workspace = nullptr;
};

/// Holds everything in the window and hears the keys that nothing in it wanted.
class WindowKeys : public QQuickItem
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace MEMBER m_workspace NOTIFY workspaceChanged)
    /// The workspace does nothing by itself: this window is not where its
    /// sessions show.
    Q_PROPERTY(bool onlyAsks MEMBER m_onlyAsks NOTIFY onlyAsksChanged)
    /// The keys that go to a session are held down, all but its number.
    Q_PROPERTY(bool showsNumbers READ showsNumbers NOTIFY showsNumbersChanged)
    /// The person speaks. Meanwhile Enter ends that and Escape throws it away.
    Q_PROPERTY(bool speaking MEMBER m_speaking NOTIFY speakingChanged)

public:
    explicit WindowKeys(QQuickItem *parent = nullptr);

    /// An Enter that comes right after another one was meant for the same
    /// thing. It reaches nothing.
    Q_INVOKABLE void holdEnter();
    bool showsNumbers() const { return m_showsNumbers; }
    bool eventFilter(QObject *window, QEvent *event) override;

Q_SIGNALS:
    void workspaceChanged();
    void onlyAsksChanged();
    void showsNumbersChanged();
    void speakingChanged();
    /// The keys to speak went down, and were let go.
    void speakPressed();
    void speakReleased();
    void speakEnded();
    void speakDropped();
    /// One of the keys was pressed, and its act comes next.
    void acting(Workspace::Act act);
    /// What the workspace can't do alone, because the window shows it or asks.
    void asked(Workspace::Act act);

protected:
    void keyPressEvent(QKeyEvent *event) override;

private:
    /// Whether a key comes too soon after the last Enter.
    bool swallows(const QKeyEvent &key);
    void watchHeld(const QKeyEvent &key);
    /// Whether a key has to do with speaking, and reaches nothing else.
    bool speaks(const QKeyEvent &key);
    void showNumbers(bool show);

    Workspace *m_workspace = nullptr;
    bool m_onlyAsks = false;
    bool m_showsNumbers = false;
    bool m_speaking = false;
    /// The places of the key that is held to speak, and of the one that ended it.
    quint32 m_speakKey = 0;
    quint32 m_endKey = 0;
    /// Since the last Enter, if another one is to be held back.
    QElapsedTimer m_enter;
    /// Until the numbers show. The same keys copy and paste.
    QTimer m_held;
};
