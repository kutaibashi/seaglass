#pragma once

#include <QMimeData>
#include <QStringList>

#include <optional>

#include "bridge/src/lib.rs.h"

/// The files of the pictures in what was copied or dropped, as Claude Code can
/// read them. A picture without such a file is saved for it. Empty when it is
/// something else, or a text as well; nothing when saving failed.
std::optional<QStringList> picturesIn(const QMimeData &data, const core::Desk &desk);
