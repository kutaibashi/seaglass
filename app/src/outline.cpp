#include "outline.h"

#include "words.h"

namespace {

/// A text with what fits standing out, and its blanks at the beginning kept.
QString marked(const rust::Vec<core::Span> &spans, const QColor &accent)
{
    QString text;
    for (const core::Span &span : spans) {
        const QString piece = toQt(span.text).toHtmlEscaped();
        text += span.marked ? QStringLiteral("<b><font color=\"%1\">%2</font></b>").arg(accent.name(), piece) : piece;
    }
    qsizetype blanks = 0;
    while (blanks < text.size() && text[blanks] == u' ')
        ++blanks;
    return QStringLiteral("&nbsp;").repeated(blanks) + text.sliced(blanks);
}

core::Fit fit(const QString &wanted, const QString &text)
{
    const QByteArray what = wanted.toUtf8();
    const QByteArray in = text.toUtf8();
    return core::fit(toRust(what), toRust(in));
}

} // namespace

void Outline::setView(TerminalView *view)
{
    if (view == m_view)
        return;
    if (m_view)
        disconnect(m_view, nullptr, this, nullptr);
    m_view = view;
    if (view)
        connect(view, &TerminalView::outlineCame, this, &Outline::take);
    Q_EMIT viewChanged();
}

void Outline::setOpen(bool open)
{
    if (open == m_open)
        return;
    m_open = open;
    m_ready = false;
    m_wanted.clear();
    m_sections.clear();
    m_current = -1;
    gather();
    if (open && m_view)
        m_view->askOutline();
    Q_EMIT openChanged();
    Q_EMIT wantedChanged();
}

void Outline::take(const core::OutlineData &outline)
{
    if (!m_open)
        return;
    m_sections.clear();
    for (const core::SectionData &data : outline.sections) {
        Section section{data.row, toQt(data.line), data.failed, true, {}};
        section.lines.reserve(data.lines.size());
        for (const core::PrintedLine &line : data.lines)
            section.lines.emplace_back(line.row, toQt(line.text));
        m_sections.push_back(std::move(section));
    }
    m_ready = true;
    gather();
    // The last command is the nearest one.
    setCurrent(count() - 1);
    Q_EMIT openChanged();
}

void Outline::setWanted(const QString &wanted)
{
    if (wanted == m_wanted)
        return;
    m_wanted = wanted;
    gather();
    setCurrent(m_rows.empty() ? -1 : 0);
    Q_EMIT wantedChanged();
}

void Outline::setCurrent(int current)
{
    current = std::clamp(current, count() > 0 ? 0 : -1, count() - 1);
    if (current == m_current)
        return;
    m_current = current;
    Q_EMIT currentChanged();
}

void Outline::gather()
{
    beginResetModel();
    m_rows.clear();
    const bool looks = !m_wanted.trimmed().isEmpty();
    for (std::size_t at = 0; at < m_sections.size(); ++at) {
        const Section &section = m_sections[at];
        const auto command = m_rows.size();
        const core::Fit named = fit(m_wanted, section.line);
        m_rows.push_back({at, -1, 0, looks && named.fits ? marked(named.spans, m_accent) : section.line.toHtmlEscaped()});
        int many = 0;
        for (std::size_t line = 0; line < section.lines.size(); ++line) {
            const QString &text = section.lines[line].second;
            if (!looks) {
                ++many;
                if (!section.folded)
                    m_rows.push_back({at, static_cast<int>(line), 0, {}});
                continue;
            }
            const core::Fit fits = fit(m_wanted, text);
            if (!fits.fits)
                continue;
            ++many;
            m_rows.push_back({at, static_cast<int>(line), 0, marked(fits.spans, m_accent)});
        }
        m_rows[command].many = many;
        if (looks && many == 0 && !named.fits)
            m_rows.pop_back();
    }
    endResetModel();
    Q_EMIT countChanged();
}

int Outline::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : count();
}

QVariant Outline::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() >= count())
        return {};
    const Row &row = m_rows[static_cast<std::size_t>(index.row())];
    const Section &section = m_sections[row.section];
    const bool isCommand = row.line < 0;
    const QString &text = isCommand ? section.line : section.lines[static_cast<std::size_t>(row.line)].second;
    switch (role) {
    case CommandRole:
        return isCommand;
    case TextRole:
        if (!row.text.isEmpty() || text.isEmpty())
            return row.text;
        return marked(fit({}, text).spans, m_accent);
    case PlainRole:
        return text;
    case FoldedRole:
        return section.folded && m_wanted.trimmed().isEmpty();
    case ManyRole:
        return row.many;
    case FailedRole:
        return isCommand && section.failed;
    case RightRole:
        // A command is read from the left, whatever is in it.
        return !isCommand && core::starts_right(toRust(text.toUtf8()));
    default:
        return {};
    }
}

QHash<int, QByteArray> Outline::roleNames() const
{
    return {{CommandRole, "isCommand"}, {TextRole, "words"},   {PlainRole, "plain"}, {FoldedRole, "folded"},
            {ManyRole, "many"},         {FailedRole, "failed"}, {RightRole, "fromRight"}};
}

void Outline::fold(int row, bool folded)
{
    if (row < 0 || row >= count() || !m_wanted.trimmed().isEmpty())
        return;
    const std::size_t at = m_rows[static_cast<std::size_t>(row)].section;
    Section &section = m_sections[at];
    if (section.folded == folded || section.lines.empty())
        return;
    const auto isIt = [at](const Row &one) { return one.section == at && one.line < 0; };
    const auto command = static_cast<int>(std::ranges::find_if(m_rows, isIt) - m_rows.begin());
    const auto many = static_cast<int>(section.lines.size());
    section.folded = folded;
    const auto first = m_rows.begin() + command + 1;
    if (folded) {
        beginRemoveRows({}, command + 1, command + many);
        m_rows.erase(first, first + many);
        endRemoveRows();
        setCurrent(command);
    } else {
        std::vector<Row> lines;
        for (int line = 0; line < many; ++line)
            lines.push_back({at, line, 0, {}});
        beginInsertRows({}, command + 1, command + many);
        m_rows.insert(first, lines.begin(), lines.end());
        endInsertRows();
    }
    Q_EMIT dataChanged(index(command), index(command), {FoldedRole});
    Q_EMIT countChanged();
}

void Outline::turn(int row)
{
    if (row < 0 || row >= count())
        return;
    const Row &one = m_rows[static_cast<std::size_t>(row)];
    if (one.line >= 0 || !m_wanted.trimmed().isEmpty() || m_sections[one.section].lines.empty())
        go(row);
    else
        fold(row, !m_sections[one.section].folded);
}

void Outline::go(int row)
{
    if (row < 0 || row >= count() || !m_view)
        return;
    const Row &one = m_rows[static_cast<std::size_t>(row)];
    const Section &section = m_sections[one.section];
    m_view->scrollTo(static_cast<int>(one.line < 0 ? section.row : section.lines[static_cast<std::size_t>(one.line)].first));
    Q_EMIT gone();
}
