#pragma once

#include <QClipboard>
#include <QColor>
#include <QObject>
#include <QPointer>
#include <QQmlParserStatus>
#include <QQuickTextDocument>
#include <QString>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

#include "page.h"

/// One of several texts under each other, each of them a small page.
class Passage : public QObject, public QQmlParserStatus
{
    Q_OBJECT
    Q_INTERFACES(QQmlParserStatus)
    QML_ELEMENT
    /// Where it is written.
    Q_PROPERTY(QQuickTextDocument *document MEMBER m_document NOTIFY lookChanged)
    Q_PROPERTY(QString markdown MEMBER m_markdown NOTIFY lookChanged)
    Q_PROPERTY(QColor dim MEMBER m_dim NOTIFY lookChanged)
    Q_PROPERTY(QColor link MEMBER m_link NOTIFY lookChanged)
    Q_PROPERTY(QColor code MEMBER m_code NOTIFY lookChanged)
    Q_PROPERTY(double textSize MEMBER m_textSize NOTIFY lookChanged)
    Q_PROPERTY(bool naskh MEMBER m_naskh NOTIFY lookChanged)
    // What is chosen in it.
    Q_PROPERTY(int selectionStart MEMBER m_from NOTIFY chosen)
    Q_PROPERTY(int selectionEnd MEMBER m_to NOTIFY chosen)
    /// Where its third line ends. 0 if there are no more, and -1 as long as that is
    /// not known.
    Q_PROPERTY(double brief READ brief NOTIFY measured)
    Q_PROPERTY(bool cut READ isCut NOTIFY measured)
    // Around the text. See `Page::Marks`.
    Q_PROPERTY(QVariantList codes READ codes NOTIFY measured)
    Q_PROPERTY(QVariantList signs READ signs NOTIFY measured)
    Q_PROPERTY(QVariantList bars READ bars NOTIFY measured)
    Q_PROPERTY(QVariantList lines READ lines NOTIFY measured)

public:
    explicit Passage(QObject *parent = nullptr);

    void classBegin() override {}
    void componentComplete() override;

    double brief() const { return m_brief; }
    bool isCut() const { return m_page.isCut(); }
    QVariantList codes() const { return m_marks.codes; }
    QVariantList signs() const { return m_marks.signs; }
    QVariantList bars() const { return m_marks.bars; }
    QVariantList lines() const { return m_marks.lines; }

    /// Looks where everything stands, after the text was laid out anew.
    Q_INVOKABLE void measure();
    /// Copies what is chosen, as plain text.
    Q_INVOKABLE void copy() const;
    /// Copies a block of code.
    Q_INVOKABLE void copyCode(int index) const;
    /// Where a link leads, safe to show.
    Q_INVOKABLE QString addressOf(const QString &link) const;
    /// Somebody pressed a link.
    Q_INVOKABLE void follow(const QString &link);

Q_SIGNALS:
    void lookChanged();
    void chosen();
    void measured();
    void followed(const QString &address, const QString &text);

private:
    QTextDocument *text() const;
    bool holdsSelection() const { return m_from < m_to; }
    void write();
    /// What is chosen with the mouse can be pasted elsewhere at once. Others get it
    /// as plain text, too.
    void cleanSelection();

    QPointer<QQuickTextDocument> m_document;
    QString m_markdown;
    QColor m_dim;
    QColor m_link;
    QColor m_code;
    double m_textSize = 0;
    bool m_naskh = false;
    int m_from = 0;
    int m_to = 0;
    bool m_complete = false;
    double m_brief = -1;
    Page m_page;
    Page::Marks m_marks;
};
