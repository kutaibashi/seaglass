#pragma once

#include <QList>
#include <QString>

#include "colours.h"

/// The colours of sessions under a name.
struct Scheme
{
    /// As the settings file calls it.
    QString value;
    /// As its makers call it.
    QString name;
    Colours colours;
    /// Light letters on a dark ground.
    bool night = true;

    /// The ready ones, and the files of Konsole on this computer whose ground is
    /// dark or light enough for the rest of the window.
    static QList<Scheme> all();
    /// The colours with that name for the night or the day. Without such ones,
    /// those of the window with this tint.
    static Colours of(const QString &value, Tint tint, bool night);
};
