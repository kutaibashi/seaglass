#pragma once

#include <QObject>
#include <QStringList>
#include <QUrl>
#include <QtQml/qqmlregistration.h>

/// Asks Windows for its own window to choose a folder or a file, or
/// where to save something.
class FolderChooser : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QString title MEMBER m_title NOTIFY titleChanged)
    /// The name for the files that are wanted, if one is and no folder.
    Q_PROPERTY(QString filter MEMBER m_filter NOTIFY titleChanged)
    /// How their names end.
    Q_PROPERTY(QStringList endings MEMBER m_endings NOTIFY titleChanged)
    /// The name of what is saved, if something is.
    Q_PROPERTY(QString suggested MEMBER m_suggested NOTIFY titleChanged)
    /// Where it begins.
    Q_PROPERTY(QString folder MEMBER m_folder NOTIFY titleChanged)

public:
    using QObject::QObject;

    Q_INVOKABLE void open();

Q_SIGNALS:
    void titleChanged();
    void chosen(const QUrl &folder);
    /// Windows has no such window.
    void unavailable();

private:
    void ask();

    QString m_title;
    QString m_filter;
    QStringList m_endings{QStringLiteral("md"), QStringLiteral("markdown")};
    QString m_suggested;
    QString m_folder;
    bool m_asking = false;
};
