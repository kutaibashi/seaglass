#include "changes_model.h"

#include <QClipboard>
#include <QDir>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QTimerEvent>

#include <algorithm>
#include <utility>

#include "opening.h"
#include "words.h"

namespace {

constexpr int PollMs = 1000;
/// A file with more lines than this stays closed until somebody wants it.
constexpr std::size_t Long = 400;
/// So many lines are repeated with a note. Claude can read the others itself.
constexpr int MostQuoted = 12;

enum Role { KindRole = Qt::UserRole + 1, PathRole, TextRole, NumberRole, AddedRole, RemovedRole, OpenRole, PartsRole };

static_assert(static_cast<int>(ChangesModel::State::NoTalk) == static_cast<int>(core::ChangesState::NoTalk));
static_assert(static_cast<int>(Token::Comment) == static_cast<int>(core::TokenKind::Comment));

ChangesModel::Kind kindOf(core::LineKind kind)
{
    switch (kind) {
    case core::LineKind::Added:
        return ChangesModel::Kind::Added;
    case core::LineKind::Removed:
        return ChangesModel::Kind::Removed;
    case core::LineKind::Gap:
        return ChangesModel::Kind::Gap;
    default:
        return ChangesModel::Kind::Same;
    }
}

bool isLine(ChangesModel::Kind kind)
{
    using Kind = ChangesModel::Kind;
    return kind == Kind::Same || kind == Kind::Added || kind == Kind::Removed;
}

QChar signOf(ChangesModel::Kind kind)
{
    return kind == ChangesModel::Kind::Added ? u'+' : kind == ChangesModel::Kind::Removed ? u'-' : u' ';
}

} // namespace

int ChangesModel::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : static_cast<int>(m_rows.size());
}

QVariant ChangesModel::data(const QModelIndex &index, int role) const
{
    if (!checkIndex(index, CheckIndexOption::IndexIsValid))
        return {};
    const Row &row = m_rows[static_cast<std::size_t>(index.row())];
    switch (role) {
    case KindRole:
        return QVariant::fromValue(row.kind);
    case PathRole:
        return row.path;
    case TextRole:
        return row.text;
    case NumberRole:
        return row.number;
    case AddedRole:
        return row.added;
    case RemovedRole:
        return row.removed;
    case OpenRole:
        return row.open;
    case PartsRole: {
        QVariantList parts;
        for (const Part &part : row.parts)
            parts.push_back(QVariant(QVariantList{part.from, part.length, static_cast<int>(part.token)}));
        return parts;
    }
    default:
        return {};
    }
}

QHash<int, QByteArray> ChangesModel::roleNames() const
{
    return {
        {KindRole, "kind"},       {PathRole, "path"},       {TextRole, "line"},  {NumberRole, "number"},
        {AddedRole, "added"},     {RemovedRole, "removed"}, {OpenRole, "isOpen"},
        {PartsRole, "parts"},
    };
}

void ChangesModel::setWorkspace(Workspace *workspace)
{
    if (workspace == m_workspace)
        return;
    m_workspace = workspace;
    if (workspace) {
        // It goes with its session.
        connect(workspace, &Workspace::changed, this, [this] {
            const auto &panes = m_workspace->panes()->rows();
            if (isOpen() && std::ranges::none_of(panes, [&](const auto &row) { return row.id == m_host; }))
                close();
        });
    }
    Q_EMIT workspaceChanged();
}

void ChangesModel::setWatched(bool watched)
{
    if (watched == isWatched())
        return;
    if (watched) {
        m_poll.start(PollMs, this);
        ask();
    } else {
        m_poll.stop();
    }
    Q_EMIT watchedChanged();
}

void ChangesModel::setSince(Since since)
{
    if (since == m_since)
        return;
    m_since = since;
    forget();
    ask();
    Q_EMIT opened();
}

void ChangesModel::openFor(int session)
{
    if (!m_workspace || session <= 0)
        return;
    if (!m_differ) {
        try {
            m_differ = core::open_differ();
            m_wake = std::make_unique<QSocketNotifier>((*m_differ)->wake_fd(), QSocketNotifier::Read);
            connect(m_wake.get(), &QSocketNotifier::activated, this, &ChangesModel::take);
        } catch (const rust::Error &) {
            m_workspace->advise(tr("Nothing can be read at the moment. Closing some sessions may help."));
            return;
        }
    }
    if (session != m_host) {
        m_host = session;
        m_since = Since::Commit;
        m_folder.clear();
        m_chosen.clear();
        readNotes();
        forget();
    }
    ask();
    Q_EMIT opened();
}

void ChangesModel::close()
{
    if (!isOpen())
        return;
    m_host = 0;
    m_folder.clear();
    m_chosen.clear();
    m_since = Since::Commit;
    m_notes.clear();
    forget();
    Q_EMIT opened();
}

void ChangesModel::forget()
{
    ++m_turn;
    m_files.clear();
    m_root.clear();
    m_cut = false;
    m_state = State::Looking;
    arrange();
}

void ChangesModel::ask()
{
    if (!isOpen() || !m_workspace || !m_differ)
        return;
    const core::ConversationData talk = m_workspace->desk().conversation(static_cast<quint32>(m_host));
    const QString folder = m_workspace->workFolder(m_host);
    if (folder.isEmpty())
        return;
    const QString account = toQt(talk.account);
    const QString conversation = toQt(talk.conversation);
    if (std::exchange(m_hasTalk, talk.known) != talk.known) {
        if (!talk.known && m_since == Since::Talk)
            return setSince(Since::Commit);
        Q_EMIT changed();
    }
    const bool other = folder != m_folder || (m_since == Since::Talk && conversation != m_conversation);
    m_folder = folder;
    m_account = account;
    m_conversation = conversation;
    if (other)
        forget();
    const bool back = m_since == Since::Talk;
    (*m_differ)->look(m_turn, toRust(folder.toUtf8()), toRust(back ? account.toUtf8() : QByteArray()),
                      toRust(back ? conversation.toUtf8() : QByteArray()));
}

void ChangesModel::take()
{
    const core::ChangesData news = (*m_differ)->take();
    if (!news.fresh || !isOpen() || news.turn != m_turn)
        return;
    m_state = static_cast<State>(news.state);
    m_root = toQt(news.root);
    m_cut = news.cut;
    m_files.clear();
    for (const core::ChangeData &change : news.files) {
        File file;
        Row &head = file.head;
        head.path = toQt(change.path);
        head.added = static_cast<int>(change.added);
        head.removed = static_cast<int>(change.removed);
        switch (change.kind) {
        case core::ChangeKind::New:
            head.text = tr("new");
            break;
        case core::ChangeKind::Gone:
            head.text = tr("deleted");
            file.there = false;
            break;
        case core::ChangeKind::Renamed:
            head.text = tr("was %1").arg(isolated(toQt(change.before)));
            break;
        default:
            break;
        }
        for (const core::LineData &line : change.lines) {
            Row row{kindOf(line.kind), head.path, toQt(line.text), static_cast<int>(line.number)};
            if (row.kind == Kind::Added || row.kind == Kind::Removed) {
                for (const core::TokenData &token : line.tokens)
                    row.parts.push_back({static_cast<int>(token.from), static_cast<int>(token.length), static_cast<Token>(token.kind)});
            }
            file.lines.push_back(std::move(row));
        }
        // Lines that stayed make it no longer to read.
        file.opensItself = file.lines.size() <= Long;
        if (change.binary)
            file.lines.push_back({Kind::Cut, head.path, tr("This file is no text.")});
        else if (change.cut)
            file.lines.push_back({Kind::Cut, head.path, tr("There is more, too much to show here.")});
        m_files.push_back(std::move(file));
    }
    arrange();
}

void ChangesModel::arrange()
{
    std::vector<Row> rows;
    m_added = 0;
    m_removed = 0;
    m_highest = 0;
    // A note stands below its lines. One whose lines are not there stands at
    // the head of its file, or of everything.
    std::vector<bool> placed(m_notes.size());
    const auto place = [&](auto fits, bool alone) {
        for (std::size_t index = 0; index < m_notes.size(); ++index) {
            const Note &note = m_notes[index];
            if (placed[index] || !fits(note))
                continue;
            placed[index] = true;
            rows.push_back({Kind::Note, alone ? note.path + u':' + note.place : QString(), note.text, static_cast<int>(index)});
        }
    };
    place([&](const Note &note) {
        return std::ranges::none_of(m_files, [&](const File &file) { return file.head.path == note.path; });
    }, true);
    for (const File &file : m_files) {
        m_added += file.head.added;
        m_removed += file.head.removed;
        Row head = file.head;
        head.open = m_chosen.value(head.path, file.opensItself);
        rows.push_back(head);
        const auto isAt = [](const Note &note, const Row &line) {
            return note.kind == line.kind && note.number == line.number && note.path == line.path && note.line == line.text;
        };
        place([&](const Note &note) {
            return note.path == head.path
                && (!head.open || std::ranges::none_of(file.lines, [&](const Row &line) { return isAt(note, line); }));
        }, true);
        if (!head.open)
            continue;
        for (const Row &line : file.lines) {
            m_highest = std::max(m_highest, line.number);
            rows.push_back(line);
            place([&](const Note &note) { return isAt(note, line); }, false);
        }
    }
    become(std::move(rows));
    Q_EMIT changed();
}

void ChangesModel::become(std::vector<Row> rows)
{
    const auto [oldFrom, newFrom] = std::ranges::mismatch(m_rows, rows);
    const auto from = oldFrom - m_rows.begin();
    // As many as stayed at the end.
    auto oldTo = std::ssize(m_rows);
    auto newTo = std::ssize(rows);
    while (oldTo > from && newTo > from
           && m_rows[static_cast<std::size_t>(oldTo - 1)] == rows[static_cast<std::size_t>(newTo - 1)]) {
        --oldTo;
        --newTo;
    }
    const auto both = std::min(oldTo, newTo);
    const auto at = [](std::ptrdiff_t row) { return static_cast<int>(row); };
    if (newTo > both) {
        beginInsertRows({}, at(both), at(newTo - 1));
        std::vector<Row> next(rows.begin(), rows.begin() + newTo);
        next.insert(next.end(), m_rows.begin() + oldTo, m_rows.end());
        std::ranges::copy(m_rows.begin() + from, m_rows.begin() + both, next.begin() + from);
        m_rows = std::move(next);
        endInsertRows();
    } else if (oldTo > both) {
        beginRemoveRows({}, at(both), at(oldTo - 1));
        m_rows.erase(m_rows.begin() + both, m_rows.begin() + oldTo);
        endRemoveRows();
    }
    m_rows = std::move(rows);
    if (both > from)
        Q_EMIT dataChanged(index(at(from)), index(at(both - 1)));
}

QString ChangesModel::painted(const QString &line, const QVariantList &parts, int tint, bool night)
{
    const Colours &colours = Colours::of(static_cast<Tint>(tint), night);
    QString text;
    bool blank = true;
    // Of several blanks, styled text would show one.
    const auto write = [&](QStringView piece) {
        for (const QChar letter : piece) {
            if (letter == u' ' && blank)
                text += QStringLiteral("&nbsp;");
            else
                text += QString(letter).toHtmlEscaped();
            blank = letter == u' ';
        }
    };
    const QStringView all(line);
    qsizetype at = 0;
    for (const QVariant &each : parts) {
        const QVariantList part = each.toList();
        const qsizetype from = std::clamp<qsizetype>(part.value(0).toInt(), at, all.size());
        const qsizetype to = std::clamp<qsizetype>(from + part.value(1).toInt(), from, all.size());
        write(all.sliced(at, from - at));
        text += QStringLiteral("<font color=\"%1\">").arg(colours.ofToken(static_cast<Token>(part.value(2).toInt())).name());
        write(all.sliced(from, to - from));
        text += QStringLiteral("</font>");
        at = to;
    }
    write(all.sliced(at));
    return text;
}

int ChangesModel::toggle(int row)
{
    if (row < 0 || row >= rowCount())
        return -1;
    while (row > 0 && m_rows[static_cast<std::size_t>(row)].kind != Kind::File)
        --row;
    const Row head = m_rows[static_cast<std::size_t>(row)];
    if (head.kind != Kind::File)
        return row;
    m_chosen[head.path] = !head.open;
    arrange();
    return row;
}

void ChangesModel::edit(int row) const
{
    if (row < 0 || row >= rowCount() || !m_workspace)
        return;
    const Row &chosen = m_rows[static_cast<std::size_t>(row)];
    const auto file = std::ranges::find(m_files, chosen.path, [](const File &one) { return one.head.path; });
    if (file == m_files.end() || !file->there)
        return;
    int line = chosen.number;
    if (chosen.kind == Kind::File) {
        const auto first = std::ranges::find_if(file->lines, [](const Row &one) {
            return one.kind == Kind::Added || one.kind == Kind::Removed;
        });
        line = first == file->lines.end() ? 0 : first->number;
    }
    openPlace(QUrl::fromLocalFile(QDir(m_root).filePath(chosen.path)), line, m_workspace->editor());
}

void ChangesModel::copy(int from, int to) const
{
    QStringList lines;
    for (int row = std::max(0, from); row <= to && row < rowCount(); ++row) {
        const Row &one = m_rows[static_cast<std::size_t>(row)];
        if (one.kind == Kind::File)
            lines += one.path;
        else if (isLine(one.kind) || (one.kind == Kind::Note && from == to))
            lines += one.text;
    }
    if (!lines.isEmpty())
        QGuiApplication::clipboard()->setText(lines.join(u'\n'));
}

QVariantMap ChangesModel::lines(int from, int to) const
{
    const auto at = [this](int row) -> const Row & { return m_rows[static_cast<std::size_t>(row)]; };
    if (from < 0 || from >= rowCount() || !isLine(at(from).kind))
        return {};
    const int step = to < from ? -1 : 1;
    int last = from;
    for (int row = from; row >= 0 && row < rowCount() && at(row).kind != Kind::File; row += step) {
        last = isLine(at(row).kind) ? row : last;
        if (row == to)
            break;
    }
    const auto [begin, end] = std::minmax(from, last);
    QStringList code;
    QStringList keys;
    // Those of the file as it is now, if there are any.
    int lowest = 0;
    int highest = 0;
    bool now = false;
    for (int row = begin; row <= end; ++row) {
        const Row &line = at(row);
        if (!isLine(line.kind))
            continue;
        keys += QStringLiteral("%1:%2").arg(static_cast<int>(line.kind)).arg(line.number);
        if (code.size() < MostQuoted)
            code += (signOf(line.kind) + QStringLiteral(" ") + line.text).trimmed().isEmpty() ? QString() : signOf(line.kind) + QStringLiteral(" ") + line.text;
        else if (code.size() == MostQuoted)
            code += QStringLiteral("...");
        const bool isNow = line.kind != Kind::Removed;
        if (now && !isNow)
            continue;
        if (lowest == 0 || (isNow && !now))
            lowest = line.number;
        now = isNow;
        highest = line.number;
    }
    const QString place = lowest == highest ? QString::number(lowest) : QStringLiteral("%1-%2").arg(lowest).arg(highest);
    return {
        {QStringLiteral("path"), at(end).path},
        {QStringLiteral("place"), place},
        {QStringLiteral("keys"), keys},
        {QStringLiteral("code"), code.join(u'\n')},
        {QStringLiteral("kind"), static_cast<int>(at(end).kind)},
        {QStringLiteral("number"), at(end).number},
        {QStringLiteral("line"), at(end).text},
    };
}

void ChangesModel::addNote(const QVariantMap &lines, const QString &text)
{
    if (!isOpen() || lines.isEmpty() || text.trimmed().isEmpty())
        return;
    const auto word = [&](const char *name) { return lines.value(QLatin1StringView(name)).toString(); };
    m_notes.push_back({word("path"), word("place"), word("code"), static_cast<Kind>(lines.value(QStringLiteral("kind")).toInt()),
                       lines.value(QStringLiteral("number")).toInt(), word("line"), text.trimmed()});
    keepNotes();
}

void ChangesModel::setNote(int note, const QString &text)
{
    if (note < 0 || note >= notes())
        return;
    if (text.trimmed().isEmpty())
        m_notes.erase(m_notes.begin() + note);
    else
        m_notes[static_cast<std::size_t>(note)].text = text.trimmed();
    keepNotes();
}

void ChangesModel::forgetNotes()
{
    m_notes.clear();
    keepNotes();
}

bool ChangesModel::startsRight(const QString &text)
{
    return core::starts_right(toRust(text.toUtf8()));
}

QString ChangesModel::fromItsSide(const QString &text)
{
    QStringList lines = text.split(u'\n');
    for (QString &line : lines)
        line.prepend(startsRight(line) ? QChar(0x200f) : QChar(0x200e));
    return lines.join(u'\n');
}

QString ChangesModel::message() const
{
    // Claude looks for the files from where it works.
    const QDir from(QFileInfo(m_folder).canonicalFilePath());
    QStringList parts;
    for (const Note &note : m_notes) {
        const QString path = from.relativeFilePath(QDir(m_root).filePath(note.path));
        parts += path + u':' + note.place + u'\n' + note.code + u'\n' + note.text + u'\n';
    }
    return parts.join(u'\n');
}

void ChangesModel::keepNotes()
{
    if (!m_workspace || !isOpen())
        return;
    QJsonArray all;
    for (const Note &note : m_notes) {
        all += QJsonObject{
            {QStringLiteral("path"), note.path},   {QStringLiteral("place"), note.place},
            {QStringLiteral("code"), note.code},   {QStringLiteral("kind"), static_cast<int>(note.kind)},
            {QStringLiteral("number"), note.number}, {QStringLiteral("line"), note.line},
            {QStringLiteral("text"), note.text},
        };
    }
    const QByteArray text = all.isEmpty() ? QByteArray() : QJsonDocument(all).toJson(QJsonDocument::Compact);
    m_workspace->desk().keep_notes(static_cast<quint32>(m_host), toRust(text));
    arrange();
}

void ChangesModel::readNotes()
{
    m_notes.clear();
    const QString text = toQt(m_workspace->desk().notes(static_cast<quint32>(m_host)));
    const QJsonArray all = QJsonDocument::fromJson(text.toUtf8()).array();
    for (const QJsonValue &one : all) {
        const auto word = [&](const char *name) { return one[QLatin1StringView(name)].toString(); };
        m_notes.push_back({word("path"), word("place"), word("code"), static_cast<Kind>(one[QLatin1StringView("kind")].toInt()),
                           one[QLatin1StringView("number")].toInt(), word("line"), word("text")});
    }
}

void ChangesModel::timerEvent(QTimerEvent *event)
{
    if (event->timerId() == m_poll.timerId())
        ask();
    else
        QAbstractListModel::timerEvent(event);
}
