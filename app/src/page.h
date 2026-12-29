#pragma once

#include <QColor>
#include <QString>
#include <QStringList>
#include <QVariantList>

#include <vector>

class QTextBlock;
class QTextDocument;

/// A reply as a page: what is written into a document, and what lies around it.
class Page
{
public:
    struct Look
    {
        QColor dim;
        QColor link;
        /// Under code inside a sentence.
        QColor code;
        /// In points.
        double size = 0;
        /// Arabic letters as in books.
        bool naskh = false;
    };
    struct Link
    {
        QString address;
        QString text;
    };
    /// What the window draws around the text, as rectangles with more.
    struct Marks
    {
        /// Under code blocks.
        QVariantList codes;
        /// Before the items of lists.
        QVariantList signs;
        /// Beside quotes.
        QVariantList bars;
        /// Between rows of tables, and where the text asks for one.
        QVariantList lines;
    };

    void fill(QTextDocument &document, const QString &markdown, const Look &look);
    void clear(QTextDocument &document);
    /// A part of the text as others should get it: in reading order, and
    /// without the signs that only this page needs.
    QString plain(const QTextDocument &document, int from, int to) const;
    /// Where everything stands now.
    Marks marks(const QTextDocument &document) const;

    /// A link by its number, which stands in the document.
    const Link *link(const QString &number) const;
    QString code(int index) const { return m_codes.value(index); }
    bool isCut() const { return m_cut; }

private:
    std::vector<Link> m_links;
    QStringList m_codes;
    bool m_cut = false;
};
