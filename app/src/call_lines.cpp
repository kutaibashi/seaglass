#include "call_lines.h"

#include <algorithm>
#include <iterator>
#include <utility>

int CallLines::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : static_cast<int>(m_lines.size());
}

QVariant CallLines::data(const QModelIndex &index, int role) const
{
    const CallLine *line = at(index.row());
    return line && role == Qt::UserRole ? QVariant::fromValue(*line) : QVariant();
}

QHash<int, QByteArray> CallLines::roleNames() const
{
    return {{Qt::UserRole, "line"}};
}

const CallLine *CallLines::at(int row) const
{
    return row >= 0 && row < rowCount() ? &m_lines[static_cast<std::size_t>(row)] : nullptr;
}

void CallLines::become(std::vector<CallLine> lines)
{
    const auto isSame = [](const CallLine &one, const CallLine &other) { return one.key == other.key; };
    // What is new or gone mostly stands in one place. Around it nothing moves.
    const auto [first, newFirst] = std::ranges::mismatch(m_lines, lines, isSame);
    const auto begin = std::distance(m_lines.begin(), first);
    const auto [last, newLast] = std::mismatch(m_lines.rbegin(), std::make_reverse_iterator(first), lines.rbegin(),
                                               std::make_reverse_iterator(newFirst), isSame);
    const auto gone = std::distance(first, last.base());
    const auto fresh = std::distance(newFirst, newLast.base());
    if (gone > 0) {
        beginRemoveRows({}, static_cast<int>(begin), static_cast<int>(begin + gone - 1));
        m_lines.erase(first, last.base());
        endRemoveRows();
    }
    if (fresh > 0) {
        beginInsertRows({}, static_cast<int>(begin), static_cast<int>(begin + fresh - 1));
        m_lines.insert(m_lines.begin() + begin, newFirst, newLast.base());
        endInsertRows();
    }
    for (std::size_t row = 0; row < lines.size(); ++row) {
        if (m_lines[row] == lines[row])
            continue;
        m_lines[row] = std::move(lines[row]);
        const QModelIndex changed = index(static_cast<int>(row));
        Q_EMIT dataChanged(changed, changed);
    }
}
