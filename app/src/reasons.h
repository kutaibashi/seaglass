#pragma once

#include <QString>

#include "bridge/src/lib.rs.h"

/// The system's reason for an error, by its number, in the language of the
/// window. It fits after a colon.
QString reason(int number);

/// Why a session could not start.
QString inWords(const core::TroubleData &trouble);
