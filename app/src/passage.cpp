#include "passage.h"

#include <QAbstractTextDocumentLayout>
#include <QGuiApplication>
#include <QMimeData>
#include <QTextBlock>
#include <QTextDocument>
#include <QTextLayout>

#include "bridge/src/lib.rs.h"
#include "words.h"

namespace {

/// So much of a long text is shown at first.
constexpr int BriefLines = 3;

/// Where that many lines end, or 0 if there are no more.
double briefOf(const QTextDocument &document)
{
    int lines = 0;
    double end = 0;
    for (QTextBlock block = document.begin(); block.isValid(); block = block.next()) {
        const QPointF corner = document.documentLayout()->blockBoundingRect(block).topLeft();
        for (int at = 0; at < block.layout()->lineCount(); ++at) {
            if (++lines > BriefLines)
                return end;
            end = corner.y() + block.layout()->lineAt(at).rect().bottom();
        }
    }
    return 0;
}

} // namespace

Passage::Passage(QObject *parent)
    : QObject(parent)
{
    connect(this, &Passage::lookChanged, this, &Passage::write);
    connect(QGuiApplication::clipboard(), &QClipboard::selectionChanged, this, &Passage::cleanSelection);
}

void Passage::componentComplete()
{
    m_complete = true;
    write();
}

QTextDocument *Passage::text() const
{
    return m_document ? m_document->textDocument() : nullptr;
}

void Passage::write()
{
    QTextDocument *document = text();
    if (!m_complete || !document)
        return;
    m_page.fill(*document, m_markdown, {m_dim, m_link, m_code, m_textSize, m_naskh});
    measure();
}

void Passage::measure()
{
    const QTextDocument *document = text();
    // Before it has its width, every letter may stand on a line of its own.
    if (!document || document->textWidth() <= 0)
        return;
    m_marks = m_page.marks(*document);
    m_brief = briefOf(*document);
    Q_EMIT measured();
}

void Passage::copy() const
{
    if (holdsSelection() && text())
        QGuiApplication::clipboard()->setText(m_page.plain(*text(), m_from, m_to));
}

void Passage::copyCode(int index) const
{
    QGuiApplication::clipboard()->setText(m_page.code(index));
}

void Passage::cleanSelection()
{
    QClipboard *clipboard = QGuiApplication::clipboard();
    if (!holdsSelection() || !text() || !clipboard->ownsSelection())
        return;
    const QMimeData *chosen = clipboard->mimeData(QClipboard::Selection);
    // Nothing else here gives away more than plain text.
    if (chosen && chosen->hasHtml())
        clipboard->setText(m_page.plain(*text(), m_from, m_to), QClipboard::Selection);
}

QString Passage::addressOf(const QString &link) const
{
    const Page::Link *known = m_page.link(link);
    return known ? toQt(core::safe_copy(toRust(known->address.toUtf8()))) : QString();
}

void Passage::follow(const QString &link)
{
    if (const Page::Link *known = m_page.link(link))
        Q_EMIT followed(known->address, known->text);
}
