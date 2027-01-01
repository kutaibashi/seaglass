#include "rows_model.h"

#include <algorithm>
#include <iterator>

namespace {

enum Role {
    KindRole = Qt::UserRole + 1,
    IdRole,
    ProjectRole,
    ProjectNameRole,
    TitleRole,
    NameRole,
    StateRole,
    WordRole,
    ClaudeRole,
    TalksRole,
    AssistantRole,
    AssistantNameRole,
    ProfileRole,
    FolderRole,
    OffersProjectRole,
    KeepsRole,
    BranchRole,
    OnServerRole,
    WordsRole,
    AddressRole,
    LineRole,
    LastRole,
    SinceRole,
    NumberRole,
    ProgressRole,
    ProgressFailedRole,
    ColourRole,
    AccountRole,
    FullRole,
    CallsRole,
    UnreadRole,
    DoneRole,
    AwayRole,
    FoldedRole,
    CountRole,
};

bool sameThing(const RowsModel::Row &one, const RowsModel::Row &other)
{
    return one.kind == other.kind && one.id == other.id;
}

} // namespace

int RowsModel::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : static_cast<int>(m_rows.size());
}

QVariant RowsModel::data(const QModelIndex &index, int role) const
{
    if (!checkIndex(index, CheckIndexOption::IndexIsValid))
        return {};
    const Row &row = m_rows[static_cast<std::size_t>(index.row())];
    switch (role) {
    case KindRole:
        return QVariant::fromValue(row.kind);
    case IdRole:
        return row.id;
    case ProjectRole:
        return row.project;
    case ProjectNameRole:
        return row.projectName;
    case TitleRole:
        return row.title;
    case NameRole:
        return row.name;
    case StateRole:
        return row.state;
    case WordRole:
        return row.word;
    case ClaudeRole:
        return row.claude;
    case TalksRole:
        return row.talks;
    case AssistantRole:
        return row.assistant;
    case AssistantNameRole:
        return row.assistantName;
    case ProfileRole:
        return row.profile;
    case FolderRole:
        return row.folder;
    case OffersProjectRole:
        return row.offersProject;
    case KeepsRole:
        return row.keeps;
    case BranchRole:
        return row.branch;
    case OnServerRole:
        return row.onServer;
    case WordsRole:
        return row.words;
    case AddressRole:
        return row.address;
    case LineRole:
        return row.line;
    case LastRole:
        return row.last;
    case SinceRole:
        return row.since;
    case NumberRole:
        return row.number;
    case ProgressRole:
        return row.progress;
    case ProgressFailedRole:
        return row.progressFailed;
    case ColourRole:
        return row.colour;
    case AccountRole:
        return row.account;
    case FullRole:
        return row.full;
    case CallsRole:
        return QVariant::fromValue(row.calls);
    case UnreadRole:
        return row.unread;
    case DoneRole:
        return row.done;
    case AwayRole:
        return row.away;
    case FoldedRole:
        return row.folded;
    case CountRole:
        return row.count;
    default:
        return {};
    }
}

QHash<int, QByteArray> RowsModel::roleNames() const
{
    return {
        {KindRole, "kind"},
        {IdRole, "itemId"},
        {ProjectRole, "project"},
        {ProjectNameRole, "projectName"},
        {TitleRole, "title"},
        {NameRole, "name"},
        {StateRole, "state_"},
        {WordRole, "word"},
        {ClaudeRole, "claude"},
        {TalksRole, "talks"},
        {AssistantRole, "assistant"},
        {AssistantNameRole, "assistantName"},
        {ProfileRole, "profile"},
        {FolderRole, "folder"},
        {OffersProjectRole, "offersProject"},
        {KeepsRole, "keeps"},
        {BranchRole, "branch"},
        {OnServerRole, "onServer"},
        {WordsRole, "words"},
        {AddressRole, "address"},
        {LineRole, "line"},
        {LastRole, "last"},
        {SinceRole, "since"},
        {NumberRole, "number"},
        {ProgressRole, "progress"},
        {ProgressFailedRole, "progressFailed"},
        {ColourRole, "projectColour"},
        {AccountRole, "account"},
        {FullRole, "full"},
        {CallsRole, "calls"},
        {UnreadRole, "unread"},
        {DoneRole, "done"},
        {AwayRole, "away"},
        {FoldedRole, "folded"},
        {CountRole, "count"},
    };
}

void RowsModel::become(const std::vector<Row> &rows)
{
    const auto isIn = [](const std::vector<Row> &list, const Row &row) {
        return std::ranges::any_of(list, [&](const Row &known) { return sameThing(known, row); });
    };
    for (int at = static_cast<int>(m_rows.size()) - 1; at >= 0; --at) {
        if (!isIn(rows, m_rows[static_cast<std::size_t>(at)])) {
            beginRemoveRows({}, at, at);
            m_rows.erase(m_rows.begin() + at);
            endRemoveRows();
        }
    }
    for (int at = 0; at < static_cast<int>(rows.size()); ++at) {
        const Row &row = rows[static_cast<std::size_t>(at)];
        const auto here = m_rows.begin() + at;
        const auto known = std::find_if(here, m_rows.end(), [&](const Row &other) { return sameThing(other, row); });
        if (known == m_rows.end()) {
            beginInsertRows({}, at, at);
            m_rows.insert(here, row);
            endInsertRows();
            continue;
        }
        if (known != here) {
            const int from = static_cast<int>(std::distance(m_rows.begin(), known));
            beginMoveRows({}, from, from, {}, at);
            std::rotate(here, known, known + 1);
            endMoveRows();
        }
        if (Row &now = m_rows[static_cast<std::size_t>(at)]; now != row) {
            now = row;
            Q_EMIT dataChanged(index(at), index(at));
        }
    }
}
