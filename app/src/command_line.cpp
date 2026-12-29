#include "command_line.h"

#include <QCoreApplication>
#include <QKeyEvent>
#include <QTextDocument>
#include <QTextOption>

#include "keyboard.h"
#include "words.h"

void CommandLine::setWorkspace(Workspace *workspace)
{
    if (m_workspace == workspace)
        return;
    if (m_workspace)
        m_workspace->disconnect(this);
    m_workspace = workspace;
    if (workspace)
        connect(workspace, &Workspace::guessed, this, [this](int session, const QString &line, const QVariantList &guesses) {
            if (!m_quiet && session == m_session && line == m_asked)
                setGuesses(guesses);
        });
    Q_EMIT workspaceChanged();
}

void CommandLine::setField(QQuickItem *field)
{
    if (m_field == field)
        return;
    if (m_field)
        m_field->removeEventFilter(this);
    m_field = field;
    if (field) {
        field->installEventFilter(this);
        // A command begins on the left, whatever it begins with.
        if (const auto *text = field->property("textDocument").value<QQuickTextDocument *>()) {
            QTextOption option = text->textDocument()->defaultTextOption();
            option.setTextDirection(Qt::LeftToRight);
            text->textDocument()->setDefaultTextOption(option);
        }
    }
    Q_EMIT fieldChanged();
}

void CommandLine::setGuesses(const QVariantList &guesses)
{
    if (m_guesses == guesses)
        return;
    m_guesses = guesses;
    Q_EMIT guessesChanged();
}

void CommandLine::guess(const QString &line)
{
    if (!m_workspace)
        return;
    m_asked = line;
    m_quiet = false;
    QVariantList still = m_guesses;
    still.removeIf([&](const QVariant &guess) {
        const QString whole = guess.toMap().value(QStringLiteral("line")).toString();
        return !whole.startsWith(line) || whole == line;
    });
    setGuesses(still);
    m_workspace->guess(m_session, line);
}

void CommandLine::forget()
{
    m_quiet = true;
    setGuesses({});
}

void CommandLine::run(const QString &line)
{
    forget();
    if (m_workspace)
        m_workspace->desk().run_line(static_cast<quint32>(m_session), toRust(line.toUtf8()));
}

void CommandLine::put(const QString &line)
{
    forget();
    if (m_workspace && !line.isEmpty())
        m_workspace->desk().put_line(static_cast<quint32>(m_session), toRust(line.toUtf8()));
}

/// Whether a key is one for the session, though the box has the keyboard.
bool CommandLine::isBashs(const QKeyEvent &event)
{
    const core::KeyPress press = keyPress(event);
    if (isModifier(press))
        return false;
    const bool isEmpty = m_field->property("text").toString().isEmpty();
    const bool isMarked = !m_field->property("selectedText").toString().isEmpty();
    const core::ActKind act = actOf(press, m_workspace ? &m_workspace->desk() : nullptr);
    if (act != core::ActKind::None)
        return act == core::ActKind::Copy && !isMarked;
    if (m_view->isHinting() || event.key() == Qt::Key_PageUp || event.key() == Qt::Key_PageDown)
        return true;
    if (press.alt || press.meta)
        return false;
    if (!press.ctrl) {
        const bool enters = event.key() == Qt::Key_Return || event.key() == Qt::Key_Enter;
        return isEmpty && !press.shift && (enters || (event.key() == Qt::Key_Tab && m_view->offersFix()));
    }
    // By its place, for the Arabic keyboard.
    const QString letter = toQt(core::letter_at(press.position)).toLower();
    if (letter == u"r") {
        // Bash looks through its own memory.
        Q_EMIT left();
        return true;
    }
    return letter == u"l" || (isEmpty && (letter == u"c" || letter == u"d"));
}

bool CommandLine::eventFilter(QObject *field, QEvent *event)
{
    if (field != m_field || !m_view)
        return false;
    if (event->type() == QEvent::KeyRelease) {
        const auto *key = static_cast<QKeyEvent *>(event);
        if (!m_passed.contains(key->nativeScanCode()))
            return false;
        if (!key->isAutoRepeat())
            m_passed.remove(key->nativeScanCode());
    } else if (event->type() == QEvent::KeyPress) {
        const auto *key = static_cast<QKeyEvent *>(event);
        if (!isBashs(*key))
            return false;
        m_passed.insert(key->nativeScanCode());
    } else {
        return false;
    }
    QCoreApplication::sendEvent(m_view, event);
    return true;
}
