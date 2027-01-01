#pragma once

#include <QObject>
#include <QString>
#include <QtQml/qqmlregistration.h>

#include "bridge/src/lib.rs.h"

#include "call_count.h"
#include "words.h"

/// A conversation with an AI, as everything that reads it or goes on with it needs it.
struct Talk
{
    Q_GADGET
    QML_VALUE_TYPE(talk)
    /// The command of its program, which its mark goes by.
    Q_PROPERTY(QString assistant MEMBER assistant)
    /// How it is called in a sentence.
    Q_PROPERTY(QString speaker READ speaker)
    /// The folder where that keeps its things: with Claude Code, the one of the account.
    Q_PROPERTY(QString home MEMBER home)
    /// Empty when there is none.
    Q_PROPERTY(QString id MEMBER id)
    /// Where it was held.
    Q_PROPERTY(QString folder MEMBER folder)
    /// How the AI is called in a sentence.
    Q_PROPERTY(QString speaker READ speaker)

public:
    QString assistant;
    QString home;
    QString id;
    QString folder;

    /// Under which name the core knows it.
    core::TalkName name() const { return {assistant.toStdString(), home.toStdString(), id.toStdString()}; }

    static Talk of(const core::TalkName &name, const rust::String &folder)
    {
        return {toQt(name.assistant), toQt(name.home), toQt(name.id), pathOf(folder)};
    }

    QString speaker() const { return shortName(assistant, toQt(core::assistant_name(toRust(assistant.toUtf8())))); }

    /// Whether it is the same one, wherever it was held.
    bool is(const Talk &other) const { return id == other.id && home == other.home && assistant == other.assistant; }

    bool operator==(const Talk &) const = default;
};
