#include "writing.h"

#include <QClipboard>
#include <QGuiApplication>
#include <QMimeData>
#include <QTextBlock>
#include <QTextCursor>
#include <QTextLayout>
#include <QTimerEvent>

#include <algorithm>
#include <utility>

#include "given_pictures.h"
#include "words.h"

namespace {

constexpr int StepMs = 30;
constexpr int LookMs = 250;
constexpr int KeepMs = 500;
/// So many looks without the text, and Claude has not taken it up.
constexpr int LooksWithout = 4;

static_assert(static_cast<int>(Writing::May::NotClaude) == static_cast<int>(core::MaySend::NotClaude));

/// The side of a paragraph. An empty one stays where it is.
QTextBlockFormat formatFor(const QTextBlock &paragraph)
{
    QTextBlockFormat format;
    const bool right = core::starts_right(toRust(paragraph.text().toUtf8()));
    format.setLayoutDirection(right ? Qt::RightToLeft : Qt::LeftToRight);
    format.setAlignment((right ? Qt::AlignRight : Qt::AlignLeft) | Qt::AlignAbsolute);
    return format;
}

bool fits(const QTextBlock &paragraph, const QTextBlockFormat &format)
{
    const QTextBlockFormat now = paragraph.blockFormat();
    return now.layoutDirection() == format.layoutDirection() && now.alignment() == format.alignment();
}

} // namespace

Writing::Writing(QObject *parent)
    : QObject(parent)
{
}

void Writing::setWorkspace(Workspace *workspace)
{
    if (workspace == m_workspace)
        return;
    m_workspace = workspace;
    if (workspace) {
        connect(workspace, &Workspace::ending, this, [this] {
            stop();
            if (m_keep.isActive())
                keep();
            m_look.stop();
        });
        connect(workspace, &Workspace::draftsWanted, this, [this] {
            if (m_keep.isActive())
                keep();
        });
    }
    Q_EMIT workspaceChanged();
}

QTextDocument *Writing::text() const
{
    return m_document ? m_document->textDocument() : nullptr;
}

void Writing::setDocument(QQuickTextDocument *document)
{
    if (document == m_document)
        return;
    m_document = document;
    if (QTextDocument *text = this->text()) {
        text->setDefaultCursorMoveStyle(Qt::VisualMoveStyle);
        connect(text, &QTextDocument::contentsChange, this, &Writing::noteChange);
        connect(text, &QTextDocument::contentsChanged, this, &Writing::arrange);
    }
    Q_EMIT documentChanged();
}

void Writing::noteChange(int position, int, int added)
{
    if (m_arranging)
        return;
    m_from = m_from < 0 ? position : std::min(m_from, position);
    m_to = std::max(m_to, position + added);
}

void Writing::arrange()
{
    QTextDocument *text = this->text();
    if (m_arranging || m_from < 0 || !text)
        return;
    const int from = std::exchange(m_from, -1);
    const int to = std::exchange(m_to, -1);
    m_arranging = true;
    for (QTextBlock paragraph = text->findBlock(from); paragraph.isValid() && paragraph.position() <= to;
         paragraph = paragraph.next()) {
        if (paragraph.text().trimmed().isEmpty())
            continue;
        const QTextBlockFormat format = formatFor(paragraph);
        if (fits(paragraph, format))
            continue;
        QTextCursor(paragraph).mergeBlockFormat(format);
    }
    m_arranging = false;
    if (m_result != Result::Nothing && !isSending()) {
        m_result = Result::Nothing;
        Q_EMIT changed();
    }
    m_keep.start(KeepMs, this);
}

void Writing::undo()
{
    QTextDocument *text = this->text();
    if (!text)
        return;
    m_arranging = true;
    const QString before = text->toPlainText();
    while (text->isUndoAvailable() && text->toPlainText() == before)
        text->undo();
    m_arranging = false;
    m_keep.start(KeepMs, this);
}

void Writing::redo()
{
    QTextDocument *text = this->text();
    if (!text)
        return;
    m_arranging = true;
    const QString before = text->toPlainText();
    while (text->isRedoAvailable() && text->toPlainText() == before)
        text->redo();
    // The sides that changed with it follow.
    const QString after = text->toPlainText();
    while (text->isRedoAvailable()) {
        text->redo();
        if (text->toPlainText() != after) {
            text->undo();
            break;
        }
    }
    m_arranging = false;
    m_keep.start(KeepMs, this);
}

int Writing::beyond(int position, bool left) const
{
    const QTextDocument *text = this->text();
    const QTextBlock paragraph = text ? text->findBlock(position) : QTextBlock();
    if (!paragraph.isValid() || !paragraph.layout())
        return -1;
    const int inside = position - paragraph.position();
    const QTextLayout &layout = *paragraph.layout();
    if ((left ? layout.leftCursorPosition(inside) : layout.rightCursorPosition(inside)) != inside)
        return -1;
    const bool on = left == (paragraph.textDirection() == Qt::RightToLeft);
    const QTextBlock next = on ? paragraph.next() : paragraph.previous();
    if (!next.isValid())
        return -1;
    return on ? next.position() : next.position() + next.length() - 1;
}

QString Writing::draft() const
{
    return m_workspace ? toQt(m_workspace->desk().draft(static_cast<quint32>(m_session))) : QString();
}

QList<QUrl> Writing::pictures() const
{
    QList<QUrl> addresses;
    for (const QString &path : m_pictures)
        addresses += QUrl::fromLocalFile(path);
    return addresses;
}

void Writing::setPictures(const QStringList &pictures)
{
    if (pictures == m_pictures)
        return;
    m_pictures = pictures;
    if (m_workspace) {
        rust::Vec<rust::String> files;
        for (const QString &path : pictures)
            files.push_back(toRustString(path));
        m_workspace->desk().keep_pictures(static_cast<quint32>(m_session), {files.data(), files.size()});
    }
    m_result = Result::Nothing;
    Q_EMIT picturesChanged();
    Q_EMIT changed();
}

bool Writing::take(const QMimeData &data)
{
    if (!m_workspace)
        return false;
    const std::optional<QStringList> found = picturesIn(data, m_workspace->desk());
    if (!found) {
        m_result = Result::NotSaved;
        Q_EMIT changed();
        return true;
    }
    if (found->isEmpty())
        return false;
    // On its way, the message stays as it is.
    if (!isSending())
        setPictures(m_pictures + *found);
    return true;
}

bool Writing::paste()
{
    const QMimeData *data = QGuiApplication::clipboard()->mimeData();
    return data && take(*data);
}

QString Writing::drop(const QList<QUrl> &files, const QByteArray &picture, const QString &text)
{
    QMimeData data;
    if (!files.isEmpty())
        data.setUrls(files);
    const bool local = std::ranges::any_of(files, &QUrl::isLocalFile);
    if (!picture.isEmpty() && !local) {
        data.setUrls({});
        data.setImageData(QImage::fromData(picture));
        data.setData(QStringLiteral("image/png"), picture);
    }
    if (take(data) || isSending())
        return {};
    QStringList names;
    for (const QUrl &file : files)
        names += file.isLocalFile() ? file.toLocalFile() : file.toString(QUrl::FullyEncoded);
    return names.isEmpty() ? text : names.join(u' ');
}

void Writing::removePicture(int index)
{
    if (isSending() || index < 0 || index >= m_pictures.size())
        return;
    QStringList left = m_pictures;
    left.removeAt(index);
    setPictures(left);
}

void Writing::begin()
{
    if (m_workspace) {
        QStringList kept;
        for (const rust::String &path : m_workspace->desk().pictures(static_cast<quint32>(m_session)))
            kept += toQt(path);
        setPictures(kept);
    }
    QTextDocument *text = this->text();
    if (!text)
        return;
    // Forgets what could be undone.
    text->setUndoRedoEnabled(false);
    if (text->isEmpty()) {
        const bool right = QGuiApplication::layoutDirection() == Qt::RightToLeft;
        QTextBlockFormat format;
        format.setLayoutDirection(right ? Qt::RightToLeft : Qt::LeftToRight);
        format.setAlignment((right ? Qt::AlignRight : Qt::AlignLeft) | Qt::AlignAbsolute);
        QTextCursor(text->firstBlock()).mergeBlockFormat(format);
    }
    text->setUndoRedoEnabled(true);
    m_keep.stop();
}

void Writing::clear()
{
    if (QTextDocument *text = this->text())
        text->clear();
    setPictures({});
    keep();
    begin();
}

void Writing::keep()
{
    m_keep.stop();
    if (const QTextDocument *text = this->text(); m_workspace && text) {
        // Nothing but blanks is no message.
        const QString draft = text->toPlainText();
        m_workspace->desk().keep_draft(static_cast<quint32>(m_session),
                                       toRust(draft.trimmed().isEmpty() ? QByteArray() : draft.toUtf8()));
    }
}

void Writing::setOpen(bool open)
{
    if (open == m_open)
        return;
    m_open = open;
    if (open) {
        look();
        m_look.start(LookMs, this);
    } else {
        stop();
        m_look.stop();
        m_result = Result::Nothing;
        if (m_keep.isActive())
            keep();
        Q_EMIT changed();
    }
    Q_EMIT openChanged();
}

void Writing::look()
{
    if (!m_workspace || isSending())
        return;
    const May may = static_cast<May>(m_workspace->desk().may_send(static_cast<quint32>(m_session)));
    if (std::exchange(m_may, may) != may)
        Q_EMIT changed();
    if (m_result == Result::Held)
        follow();
}

void Writing::follow()
{
    const QByteArray message = text()->toPlainText().toUtf8();
    switch (m_workspace->desk().find_message(static_cast<quint32>(m_session), toRust(message))) {
    case core::InTheBox::Yes:
        m_rested = m_may == May::Yes;
        m_without = 0;
        break;
    case core::InTheBox::No:
        // Only when Claude rested before and works right after, it was sent for
        // sure. In doubt the draft stays.
        if (m_rested && m_may == May::Working) {
            m_result = Result::Nothing;
            Q_EMIT sent();
        } else if (++m_without >= LooksWithout) {
            m_result = Result::Nothing;
            Q_EMIT changed();
        }
        break;
    default:
        break;
    }
}

void Writing::send()
{
    look();
    const QTextDocument *text = this->text();
    if (!m_workspace || !text || isSending() || m_may != May::Yes || m_result == Result::Held)
        return;
    if (const auto there = m_workspace->desk().pictures(static_cast<quint32>(m_session));
        static_cast<qsizetype>(there.size()) != m_pictures.size()) {
        QStringList left;
        for (const rust::String &path : there)
            left += toQt(path);
        setPictures(left);
        m_result = Result::Gone;
        Q_EMIT changed();
        return;
    }
    if (!m_workspace->desk().send_message(static_cast<quint32>(m_session), toRust(text->toPlainText().toUtf8())))
        return;
    m_result = Result::Nothing;
    m_done = 0;
    m_step.start(StepMs, this);
    Q_EMIT changed();
}

void Writing::step()
{
    if (!m_workspace)
        return end(Result::Ended);
    const core::Sending now = m_workspace->desk().go_on_sending(static_cast<quint32>(m_session));
    switch (now.state) {
    case core::SendingState::Typing:
        m_done = now.all > 0 ? static_cast<int>(100ULL * now.done / now.all) : 0;
        Q_EMIT changed();
        break;
    case core::SendingState::Sent:
        end(Result::Nothing);
        Q_EMIT sent();
        break;
    case core::SendingState::StateChanged:
        end(Result::Changed);
        break;
    case core::SendingState::NotShown:
        end(Result::NotShown);
        break;
    case core::SendingState::NoPicture:
        end(Result::NoPicture);
        break;
    case core::SendingState::HeldText:
        m_rested = true;
        m_without = 0;
        end(Result::Held);
        Q_EMIT handedOver();
        break;
    default:
        end(Result::Ended);
        break;
    }
}

void Writing::end(Result result)
{
    m_step.stop();
    m_result = result;
    look();
    Q_EMIT changed();
}

void Writing::stop()
{
    if (!isSending())
        return;
    if (m_workspace)
        m_workspace->desk().stop_sending(static_cast<quint32>(m_session));
    end(Result::Stopped);
}

void Writing::copy() const
{
    if (const QTextDocument *text = this->text())
        QGuiApplication::clipboard()->setText(text->toPlainText());
}

void Writing::timerEvent(QTimerEvent *event)
{
    if (event->timerId() == m_step.timerId())
        step();
    else if (event->timerId() == m_look.timerId())
        look();
    else if (event->timerId() == m_keep.timerId())
        keep();
    else
        QObject::timerEvent(event);
}
