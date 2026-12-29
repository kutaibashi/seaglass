#pragma once

#include <QBasicTimer>
#include <QList>
#include <QObject>
#include <QPointer>
#include <QQuickTextDocument>
#include <QStringList>
#include <QTextDocument>
#include <QUrl>
#include <QtQml/qqmlregistration.h>

#include "workspace.h"

class QMimeData;

/// A long message to Claude Code: its draft, the sides of its paragraphs, and
/// how it is sent.
class Writing : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace READ workspace WRITE setWorkspace NOTIFY workspaceChanged)
    Q_PROPERTY(int session MEMBER m_session NOTIFY sessionChanged)
    /// Where it is written.
    Q_PROPERTY(QQuickTextDocument *document READ document WRITE setDocument NOTIFY documentChanged)
    /// The person sees it. Only then it looks how Claude stands.
    Q_PROPERTY(bool open READ isOpen WRITE setOpen NOTIFY openChanged)
    Q_PROPERTY(Writing::May may READ may NOTIFY changed)
    Q_PROPERTY(Writing::Result result READ result NOTIFY changed)
    Q_PROPERTY(bool sending READ isSending NOTIFY changed)
    /// The pictures that go with it.
    Q_PROPERTY(QList<QUrl> pictures READ pictures NOTIFY picturesChanged)
    /// How much of it was typed, in percent.
    Q_PROPERTY(int done READ done NOTIFY changed)

public:
    // The same numbers as in the core.
    enum class May { Yes, Working, Asks, Unknown, NotClaude };
    Q_ENUM(May)
    /// How the last try ended.
    enum class Result {
        Nothing,
        /// Claude began to do or ask something.
        Changed,
        NotShown,
        /// Claude did not take a picture.
        NoPicture,
        /// It stands behind other text, and the person has to send both.
        Held,
        Ended,
        /// By the person.
        Stopped,
        /// A picture could not be saved.
        NotSaved,
        /// The file of a picture is gone.
        Gone,
    };
    Q_ENUM(Result)

    explicit Writing(QObject *parent = nullptr);

    Workspace *workspace() const { return m_workspace; }
    void setWorkspace(Workspace *workspace);
    QQuickTextDocument *document() const { return m_document; }
    void setDocument(QQuickTextDocument *document);
    bool isOpen() const { return m_open; }
    void setOpen(bool open);
    May may() const { return m_may; }
    Result result() const { return m_result; }
    bool isSending() const { return m_step.isActive(); }
    int done() const { return m_done; }
    QList<QUrl> pictures() const;

    /// What was written here before.
    Q_INVOKABLE QString draft() const;
    /// Takes the text as it is for the beginning, which no undo goes behind.
    Q_INVOKABLE void begin();
    /// Forgets the text, on the disk as well.
    Q_INVOKABLE void clear();
    /// Takes the pictures that were copied. Returns whether there were any.
    Q_INVOKABLE bool paste();
    /// The same for what was dropped: files, a picture without one, or a text.
    /// Returns what belongs into the text.
    Q_INVOKABLE QString drop(const QList<QUrl> &files, const QByteArray &picture, const QString &text);
    Q_INVOKABLE void removePicture(int index);
    /// Takes back what was written last, or brings it again. A side that
    /// changed because of it is no step of its own.
    Q_INVOKABLE void undo();
    Q_INVOKABLE void redo();
    /// Where an arrow key leads out of a paragraph, or -1 inside of one.
    Q_INVOKABLE int beyond(int position, bool left) const;
    Q_INVOKABLE void send();
    Q_INVOKABLE void stop();
    Q_INVOKABLE void copy() const;

Q_SIGNALS:
    void workspaceChanged();
    void sessionChanged();
    void documentChanged();
    void openChanged();
    void picturesChanged();
    void changed();
    /// All of it is with Claude.
    void sent();
    /// It stands in Claude's own box, and the person has to press Enter there.
    void handedOver();

protected:
    void timerEvent(QTimerEvent *event) override;

private:
    QTextDocument *text() const;
    bool take(const QMimeData &data);
    void setPictures(const QStringList &pictures);
    void noteChange(int position, int removed, int added);
    void arrange();
    void keep();
    void look();
    /// Looks what became of a message that the person has to send.
    void follow();
    void step();
    void end(Result result);

    QPointer<Workspace> m_workspace;
    QPointer<QQuickTextDocument> m_document;
    int m_session = 0;
    bool m_open = false;
    May m_may = May::NotClaude;
    Result m_result = Result::Nothing;
    int m_done = 0;
    QStringList m_pictures;
    /// Claude was at rest when the message was last seen in its box.
    bool m_rested = false;
    /// So many looks have not found it there since.
    int m_without = 0;
    /// What changed since the sides were looked at.
    int m_from = -1;
    int m_to = -1;
    bool m_arranging = false;
    QBasicTimer m_step;
    QBasicTimer m_look;
    QBasicTimer m_keep;
};
