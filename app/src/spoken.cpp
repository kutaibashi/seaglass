#include "spoken.h"

#include <QAccessibleObject>
#include <QQuickWindow>

#include <algorithm>
#include <utility>

#include "terminal_view.h"

namespace {

/// Where two texts differ, without what is the same before and behind.
void compare(int at, QStringView before, QStringView after, std::vector<Spoken::Change> &changes)
{
    const auto [old, now] = std::ranges::mismatch(before, after);
    const auto same = old - before.begin();
    before = before.sliced(same);
    after = after.sliced(same);
    qsizetype end = 0;
    while (end < std::min(before.size(), after.size()) && before[before.size() - 1 - end] == after[after.size() - 1 - end])
        ++end;
    before.chop(end);
    after.chop(end);
    if (!before.isEmpty() || !after.isEmpty())
        changes.push_back({at + static_cast<int>(same), before.toString(), after.toString()});
}

/// The lines of a text, and where each begins.
struct Lines
{
    explicit Lines(const QString &text)
        : lines(QStringView(text).split(u'\n'))
    {
        qsizetype at = 0;
        for (const QStringView line : lines) {
            starts.push_back(at);
            at += line.size() + 1;
        }
        starts.push_back(at);
    }
    std::size_t size() const { return static_cast<std::size_t>(lines.size()); }
    QStringView operator[](std::size_t line) const { return lines[static_cast<qsizetype>(line)]; }

    QList<QStringView> lines;
    /// One more than there are lines: where another one would begin.
    std::vector<qsizetype> starts;
};

/// The pairs of lines that are in both texts, in order, as many as there are.
std::vector<std::pair<std::size_t, std::size_t>> kept(const Lines &before, const Lines &after)
{
    const std::size_t wide = after.size() + 1;
    // For every pair, how many lines from there on can be kept.
    std::vector<int> most((before.size() + 1) * wide, 0);
    for (std::size_t old = before.size(); old-- > 0;) {
        for (std::size_t now = after.size(); now-- > 0;) {
            most[old * wide + now] = before[old] == after[now]
                                       ? most[(old + 1) * wide + now + 1] + 1
                                       : std::max(most[(old + 1) * wide + now], most[old * wide + now + 1]);
        }
    }
    std::vector<std::pair<std::size_t, std::size_t>> pairs;
    std::size_t old = 0;
    std::size_t now = 0;
    while (old < before.size() && now < after.size()) {
        if (before[old] == after[now])
            pairs.emplace_back(old++, now++);
        else if (most[(old + 1) * wide + now] >= most[old * wide + now + 1])
            ++old;
        else
            ++now;
    }
    return pairs;
}

/// A session as a screen reader sees it.
class Session : public QAccessibleObject, public QAccessibleTextInterface
{
public:
    explicit Session(TerminalView *view)
        : QAccessibleObject(view)
    {
    }

    void *interface_cast(QAccessible::InterfaceType type) override
    {
        return type == QAccessible::TextInterface ? static_cast<QAccessibleTextInterface *>(this) : nullptr;
    }
    QWindow *window() const override { return view()->window(); }
    QAccessibleInterface *parent() const override
    {
        // Only some of the items around it are known to readers.
        for (QQuickItem *item = view()->parentItem(); item; item = item->parentItem()) {
            if (QAccessibleInterface *known = QAccessible::queryAccessibleInterface(item))
                return known;
        }
        return view()->window() ? QAccessible::queryAccessibleInterface(view()->window()) : nullptr;
    }
    QAccessibleInterface *child(int) const override { return nullptr; }
    int childCount() const override { return 0; }
    int indexOfChild(const QAccessibleInterface *) const override { return -1; }
    QString text(QAccessible::Text what) const override
    {
        return what == QAccessible::Name ? view()->spokenName() : QString();
    }
    QRect rect() const override { return onScreen(view()->boundingRect()); }
    QAccessible::Role role() const override { return QAccessible::Terminal; }
    QAccessible::State state() const override
    {
        QAccessible::State state;
        state.focusable = true;
        state.focused = view()->hasActiveFocus();
        state.multiLine = true;
        state.invisible = !view()->isVisible();
        return state;
    }

    int characterCount() const override { return static_cast<int>(view()->spoken().text.size()); }
    QString text(int from, int to) const override { return view()->spoken().text.mid(from, std::max(0, to - from)); }
    int cursorPosition() const override { return view()->spoken().cursor; }
    // The program alone moves its cursor.
    void setCursorPosition(int) override {}
    QRect characterRect(int at) const override
    {
        const QRectF area = view()->spokenArea(at);
        return area.isNull() ? QRect() : onScreen(area);
    }
    int offsetAtPoint(const QPoint &point) const override
    {
        return view()->spokenAt(view()->mapFromGlobal(QPointF(point)));
    }
    void selection(int, int *from, int *to) const override { *from = *to = 0; }
    int selectionCount() const override { return 0; }
    void addSelection(int, int) override {}
    void removeSelection(int) override {}
    void setSelection(int, int, int) override {}
    void scrollToSubstring(int, int) override {}
    QString attributes(int, int *from, int *to) const override
    {
        *from = 0;
        *to = characterCount();
        return {};
    }

private:
    TerminalView *view() const { return static_cast<TerminalView *>(object()); }
    QRect onScreen(const QRectF &area) const
    {
        return QRectF(view()->mapToGlobal(area.topLeft()), area.size()).toRect();
    }
};

} // namespace

std::vector<Spoken::Change> Spoken::changes(const QString &before, const QString &after)
{
    std::vector<Change> changes;
    const Lines old(before);
    const Lines now(after);
    std::size_t oldLine = 0;
    std::size_t nowLine = 0;
    // What stands between two lines that stayed.
    const auto between = [&](std::size_t oldEnd, std::size_t nowEnd) {
        if (oldEnd - oldLine == nowEnd - nowLine) {
            // Such as a clock in one line, and a sign that turns in another.
            for (; oldLine < oldEnd; ++oldLine, ++nowLine)
                compare(static_cast<int>(now.starts[nowLine]), old[oldLine], now[nowLine], changes);
            return;
        }
        qsizetype oldFrom = old.starts[oldLine];
        qsizetype nowFrom = now.starts[nowLine];
        qsizetype oldTo = old.starts[oldEnd];
        qsizetype nowTo = now.starts[nowEnd];
        if (oldEnd == old.size()) {
            // The last line has no end, so the one before gives its own.
            --oldTo;
            --nowTo;
            if (nowLine > 0) {
                --oldFrom;
                --nowFrom;
            }
        }
        compare(static_cast<int>(nowFrom), QStringView(before).sliced(oldFrom, oldTo - oldFrom),
                QStringView(after).sliced(nowFrom, nowTo - nowFrom), changes);
    };
    for (const auto &[oldKept, nowKept] : kept(old, now)) {
        between(oldKept, nowKept);
        oldLine = oldKept + 1;
        nowLine = nowKept + 1;
    }
    between(old.size(), now.size());
    return changes;
}

void Spoken::install()
{
    static const bool once = [] {
        QAccessible::installFactory([](const QString &name, QObject *object) -> QAccessibleInterface * {
            auto *view = name == QStringLiteral("TerminalView") ? qobject_cast<TerminalView *>(object) : nullptr;
            return view ? new Session(view) : nullptr;
        });
        return true;
    }();
    Q_UNUSED(once)
}
