#pragma once

#include <QObject>
#include <QUrl>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

/// Asks the desktop for its own window to choose a folder or a Markdown file, or
/// where to save something.
class FolderChooser : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QString title MEMBER m_title NOTIFY titleChanged)
    /// The name for Markdown files, if one of them is wanted and no folder.
    Q_PROPERTY(QString filter MEMBER m_filter NOTIFY titleChanged)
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
    /// The desktop has no such window.
    void unavailable();

private Q_SLOTS:
    void answered(uint result, const QVariantMap &answer);

private:
    void listenAt(const QString &path);

    QString m_title;
    QString m_filter;
    QString m_suggested;
    QString m_folder;
    QString m_request;
};
