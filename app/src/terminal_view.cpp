#include "terminal_view.h"

#include <QRegularExpression>
#include <QAccessible>
#include <QClipboard>
#include <QDateTime>
#include <QDir>
#include <QGuiApplication>
#include <QKeyEvent>
#include <QQuickWindow>
#include <QSaveFile>
#include <QStandardPaths>
#include <QStyleHints>
#include <QThread>

#include <algorithm>
#include <cmath>
#include <utility>

#include "opening.h"
#include "reasons.h"
#include "row_painter.h"
#include "given_pictures.h"
#include "words.h"

namespace {

/// So long rests the mouse before a link under it is named, in milliseconds.
constexpr int Resting = 350;
/// So long nothing more is told to a screen reader, in milliseconds. A flood of
/// output would keep it from ever speaking.
constexpr int Telling = 100;

core::MouseButton buttonOf(Qt::MouseButton button)
{
    switch (button) {
    case Qt::LeftButton:
        return core::MouseButton::Left;
    case Qt::MiddleButton:
        return core::MouseButton::Middle;
    case Qt::RightButton:
        return core::MouseButton::Right;
    default:
        return core::MouseButton::None;
    }
}

/// What was selected last with the mouse, for desktops that don't keep it.
QString &lastChosen()
{
    static QString text;
    return text;
}

/// What a link leads to, as a person reads it.
QString addressOf(const core::Link &link)
{
    return link.kind == core::LinkKind::None ? QString() : toQt(link.address);
}

/// Text on its way to the program, underlined, one cell for each letter.
core::RowData composingRow(const QString &text, const Style &style)
{
    core::RowData row{};
    core::StretchData stretch{};
    stretch.kind = text.isRightToLeft() ? core::Kind::Island : core::Kind::Grid;
    const QByteArray utf8 = text.toUtf8();
    stretch.text = rust::String(utf8.constData(), static_cast<std::size_t>(utf8.size()));
    quint16 cells = 0;
    for (const QChar letter : text) {
        if (letter.isLowSurrogate() && cells > 0) {
            stretch.cell_of.push_back(static_cast<quint16>(cells - 1));
            continue;
        }
        stretch.cell_of.push_back(cells++);
        row.look_of.push_back(0);
    }
    stretch.end = cells;
    row.stretches.push_back(std::move(stretch));
    core::LookData look{};
    look.underline = core::Underline::Single;
    look.ground = style.colours.ground.rgba();
    row.looks.push_back(look);
    return row;
}

} // namespace

TerminalView::TerminalView(QQuickItem *parent)
    : QQuickItem(parent)
{
    Spoken::install();
    setFlag(ItemHasContents);
    setFlag(ItemIsFocusScope);
    setFlag(ItemAcceptsInputMethod);
    setFlag(ItemAcceptsDrops);
    setAcceptedMouseButtons(Qt::LeftButton | Qt::MiddleButton | Qt::RightButton);
    setAcceptHoverEvents(true);
    setCursor(Qt::IBeamCursor);
    m_guideAgain.setSingleShot(true);
    connect(&m_guideAgain, &QTimer::timeout, this, &TerminalView::lookForGuide);
    connect(this, &TerminalView::workspaceChanged, this, [this] {
        if (!m_workspace)
            return;
        const auto takeStyle = [this] {
            restyle();
            fit();
            sendColours();
        };
        connect(m_workspace, &Workspace::settingsChanged, this, &TerminalView::lookForGuide, Qt::UniqueConnection);
        disconnect(m_styles);
        m_styles = connect(m_workspace, &Workspace::styleChanged, this, takeStyle);
        takeStyle();
    });
}

TerminalView::~TerminalView() = default;

void TerminalView::componentComplete()
{
    QQuickItem::componentComplete();
    fit();
}

void TerminalView::geometryChange(const QRectF &now, const QRectF &before)
{
    QQuickItem::geometryChange(now, before);
    fit();
}

void TerminalView::itemChange(ItemChange change, const ItemChangeData &data)
{
    QQuickItem::itemChange(change, data);
    if (change == ItemDevicePixelRatioHasChanged)
        fit();
    if (change != ItemVisibleHasChanged || !data.boolValue)
        return;
    fit();
    // Whatever it printed out of sight waits to be drawn.
    polish();
}

void TerminalView::fit()
{
    // A session begins when it is shown for the first time.
    if (!isComponentComplete() || !isVisible() || width() < m_style.cell || height() < m_style.line)
        return;
    if (!m_session) {
        if (!m_ending)
            start();
        return;
    }
    // Programs make their pictures for the pixels of the screen.
    const double ratio = window() ? window()->effectiveDevicePixelRatio() : 1;
    (*m_session)->resize(static_cast<quint16>(width() / m_style.cell),
                         static_cast<quint16>(height() / m_style.line),
                         static_cast<quint32>(std::lround(m_style.cell * ratio)),
                         static_cast<quint32>(std::lround(m_style.line * ratio)));
}

void TerminalView::start()
{
    const auto cols = static_cast<quint16>(width() / m_style.cell);
    const auto rows = static_cast<quint16>(height() / m_style.line);
    core::TroubleData why{};
    try {
        if (m_workspace) {
            m_session.emplace(m_workspace->desk().start(static_cast<quint32>(m_id), cols, rows, why));
        } else {
            rust::Vec<rust::String> program;
            for (const QString &part : std::as_const(m_program))
                program.push_back(rust::String(part.toStdString()));
            const QByteArray folder = (m_folder.isEmpty() ? QDir::homePath() : m_folder).toUtf8();
            m_session.emplace(core::start_session(std::move(program), toRust(folder), cols, rows, why));
        }
    } catch (const rust::Error &) {
        setEnding([why] { return inWords(why); });
        return;
    }
    // It knows how many letters fit, and not yet how big they are.
    fit();
    (*m_session)->set_arrows_follow_text(m_arrowsFollowText);
    if (m_keepsOnTop)
        (*m_session)->keep_on_top(true);
    sendColours();
    if (hasActiveFocus())
        (*m_session)->send_focus(true);
    m_wake = std::make_unique<QSocketNotifier>((*m_session)->wake_fd(), QSocketNotifier::Read);
    connect(m_wake.get(), &QSocketNotifier::activated, this, &TerminalView::takeNews);
    lookForOffer();
    lookForPrompt();
}

void TerminalView::takeNews()
{
    (*m_session)->hush();
    takeCopied();
    takeQuestion();
    takeLink();
    takeAsked();
    takeHints();
    if (const core::OutlineData outline = (*m_session)->take_outline(); outline.fresh)
        Q_EMIT outlineCame(outline);
    takeMatches();
    if (isVisible()) {
        polish();
        if (window())
            window()->update();
    }
    const core::End end = (*m_session)->end();
    if (end.ended)
        setEnding([end] {
            return end.broken ? tr("The session stopped because of a fault: %1.").arg(isolated(toQt(end.reason)))
                              : tr("The program ended (%1).").arg(end.code);
        });
    if (!m_workspace)
        return;
    m_workspace->noteNews(m_id);
    lookForOffer();
    lookForPrompt();
    lookForGuide();
    // This view may be gone after it.
    if (end.ended)
        QMetaObject::invokeMethod(m_workspace, [workspace = m_workspace, id = m_id] { workspace->noteEnd(id); },
                                  Qt::QueuedConnection);
}

void TerminalView::updatePolish()
{
    if (!m_session || !isVisible())
        return;
    const core::Frame frame = (*m_session)->take_frame();
    if (frame.fresh) {
        show(frame);
        Q_EMIT screenTaken();
    }
}

void TerminalView::retry()
{
    m_wake.reset();
    m_session.reset();
    if (m_workspace)
        m_workspace->desk().forget_run(static_cast<quint32>(m_id));
    setEnding({});
    fit();
}

bool TerminalView::has(QLatin1StringView extra) const
{
    return m_workspace && m_workspace->has(extra);
}

void TerminalView::lookForGuide()
{
    core::GuideData told{};
    if (has(QLatin1StringView("guide")) && m_session && !m_ending)
        told = m_workspace->desk().guide(static_cast<quint32>(m_id), toRust(m_typed.toUtf8()), m_typingMore, m_asksFor,
                                         QGuiApplication::layoutDirection() == Qt::RightToLeft);
    if (told.again > 0)
        m_guideAgain.start(static_cast<int>(told.again));
    else
        m_guideAgain.stop();
    const auto guide = static_cast<Guide>(told.kind);
    const QString words = toQt(told.words);
    QVariantList parts;
    for (const core::GuidePart &part : told.parts)
        parts += QVariantMap{{QStringLiteral("text"), toQt(part.text)}, {QStringLiteral("words"), toQt(part.words)}};
    const auto way = static_cast<Way>(told.way);
    if (guide == m_guide && words == m_guideWords && parts == m_guideParts && way == m_guideWay)
        return;
    m_guide = guide;
    m_guideWords = words;
    m_guideWay = way;
    m_guideParts = std::move(parts);
    Q_EMIT guideChanged();
}

bool TerminalView::holdsBack(const core::KeyPress &press)
{
    if (!has(QLatin1StringView("careful")))
        return false;
    // The shell shows a letter a moment after it was typed. Whoever is that quick
    // doesn't notice the wait.
    constexpr qint64 Settled = 60;
    if (m_sinceKey.isValid() && m_sinceKey.elapsed() < Settled)
        QThread::msleep(static_cast<unsigned long>(Settled - m_sinceKey.elapsed()));
    const core::HeldCommand held = m_workspace->desk().hold(static_cast<quint32>(m_id), QGuiApplication::layoutDirection() == Qt::RightToLeft);
    if (!held.held)
        return false;
    askAgain(held);
    m_heldBack.press = press;
    return true;
}

bool TerminalView::holdsLine(const QString &line)
{
    if (!has(QLatin1StringView("careful")))
        return false;
    const core::HeldCommand held =
        m_workspace->desk().hold_line(static_cast<quint32>(m_id), toRust(line.toUtf8()), QGuiApplication::layoutDirection() == Qt::RightToLeft);
    if (!held.held)
        return false;
    askAgain(held);
    m_heldBack.isElsewhere = true;
    return true;
}

void TerminalView::askAgain(const core::HeldCommand &held)
{
    m_heldBack = {.title = toQt(held.title), .about = toQt(held.about), .safer = toQt(held.safer)};
    setAsk(Ask::CannotUndo, toQt(held.line));
}

void TerminalView::lookForPrompt()
{
    const int prompt = m_session && !m_ending ? static_cast<int>((*m_session)->prompt()) : -1;
    if (prompt == m_prompt)
        return;
    m_prompt = prompt;
    Q_EMIT promptChanged();
}

void TerminalView::lookForOffer()
{
    Offer offer = Offer::Nothing;
    QString text;
    if (m_workspace) {
        const core::Offer known = m_workspace->desk().offer(static_cast<quint32>(m_id));
        switch (known.kind) {
        case core::OfferKind::Talk:
            offer = Offer::Conversation;
            break;
        case core::OfferKind::Command:
            offer = Offer::Command;
            break;
        case core::OfferKind::Meant:
            offer = Offer::Meant;
            break;
        case core::OfferKind::Upstream:
            offer = Offer::Upstream;
            break;
        case core::OfferKind::Port:
            offer = Offer::Port;
            break;
        case core::OfferKind::Package:
            offer = Offer::Package;
            break;
        case core::OfferKind::None:
            break;
        }
        text = toQt(known.text);
    }
    if (offer == m_offer && text == m_offerText)
        return;
    m_offer = offer;
    m_offerText = text;
    Q_EMIT offerChanged();
}

void TerminalView::takeOffer(bool accept)
{
    if (!m_workspace || m_offer == Offer::Nothing)
        return;
    const auto id = static_cast<quint32>(m_id);
    if (accept)
        m_workspace->desk().accept(id);
    else
        m_workspace->desk().dismiss(id);
    m_workspace->noteNews(m_id);
    lookForOffer();
}

void TerminalView::setArrowsFollowText(bool follow)
{
    if (follow == m_arrowsFollowText)
        return;
    m_arrowsFollowText = follow;
    if (m_session)
        (*m_session)->set_arrows_follow_text(follow);
    Q_EMIT arrowsFollowTextChanged();
}

void TerminalView::setKeepsOnTop(bool keep)
{
    if (keep == m_keepsOnTop)
        return;
    m_keepsOnTop = keep;
    if (m_session)
        (*m_session)->keep_on_top(keep);
    Q_EMIT keepsOnTopChanged();
}

void TerminalView::setEnding(std::function<QString()> words)
{
    if (!m_ending && !words)
        return;
    m_ending = std::move(words);
    Q_EMIT endingChanged();
}

void TerminalView::show(const core::Frame &frame)
{
    std::unordered_map<std::uint64_t, std::unique_ptr<RowLayout>> layouts;
    const QRectF marked = currentArea();
    if (!QAccessible::isActive())
        m_followed = false;
    else if (!m_followed)
        spoken();
    m_rows.clear();
    for (const core::RowData &row : frame.rows) {
        m_rows.push_back(row.serial);
        if (row.fresh)
            layouts[row.serial] = std::make_unique<RowLayout>(row, m_style);
        else if (const auto known = m_layouts.find(row.serial); known != m_layouts.end())
            layouts[row.serial] = std::move(known->second);
    }
    m_layouts = std::move(layouts);
    m_columns = frame.cols;
    m_place = {static_cast<int>(frame.rows_total), static_cast<int>(frame.rows_above)};
    Q_EMIT placeChanged();
    m_pictures.assign(frame.pictures.begin(), frame.pictures.end());
    for (const core::ImageData &image : frame.images) {
        const QImage pixels(image.pixels.data(), static_cast<int>(image.width), static_cast<int>(image.height),
                            static_cast<qsizetype>(image.width) * 4, QImage::Format_RGBA8888);
        // The frame takes its pixels along when it goes.
        m_images[image.serial] = pixels.copy();
    }
    std::erase_if(m_images, [this](const auto &entry) {
        return std::ranges::none_of(m_pictures, [&](const core::PictureData &shown) { return shown.image == entry.first; });
    });
    m_selected.assign(frame.selected.begin(), frame.selected.end());
    m_found.assign(frame.found.begin(), frame.found.end());
    if (!std::ranges::equal(m_failed, frame.failed)) {
        m_failed.assign(frame.failed.begin(), frame.failed.end());
        Q_EMIT failedChanged();
    }
    const auto onTopRow = static_cast<int>(frame.on_top_row);
    if (QString onTop = toQt(frame.on_top); onTop != m_onTop || onTopRow != m_onTopRow) {
        m_onTop = std::move(onTop);
        m_onTopRow = onTopRow;
        Q_EMIT onTopChanged();
    }
    m_choices.assign(frame.choices.begin(), frame.choices.end());
    placeAnswers();
    m_typed = toQt(frame.typed);
    m_typingMore = frame.typing_more;
    m_asksFor = frame.asked;
    lookForGuide();
    m_cursor = {frame.cursor_row, frame.cursor_cell, frame.cursor_visible, frame.cursor_block};
    if (currentArea() != marked)
        Q_EMIT currentAreaChanged();
    int last = static_cast<int>(m_rows.size()) - 1;
    while (last > m_cursor.row && (!rowAt(last) || rowAt(last)->shownOrder().trimmed().isEmpty()))
        --last;
    if (const double filled = (last + 1) * m_style.line; filled != m_filled || frame.typed_row != m_typedRow) {
        m_filled = filled;
        m_typedRow = frame.typed_row;
        Q_EMIT filledChanged();
    }
    if (const QString title = toQt(frame.title); title != m_title) {
        m_title = title;
        Q_EMIT titleChanged();
    }
    if (const QString waiting = toQt(frame.waiting); waiting != m_waiting) {
        m_waiting = waiting;
        Q_EMIT waitingChanged();
    }
    if (!m_hints.empty()) {
        std::erase_if(m_hints, [this](const Hint &hint) { return hint.data.row >= m_rows.size() || m_rows[hint.data.row] != hint.serial; });
        Q_EMIT hintsChanged();
    }
    update();
    updateInputMethod(Qt::ImCursorRectangle);
    if (m_followed) {
        m_untold = true;
        if (!m_told.isActive())
            tellNews();
    }
}

const Spoken &TerminalView::spoken()
{
    if (!m_followed) {
        m_spoken = readScreen();
        m_followed = QAccessible::isActive();
    }
    return m_spoken;
}

Spoken TerminalView::readScreen() const
{
    Spoken screen;
    // Without the empty rows below the cursor.
    qsizetype end = 0;
    const auto [cursorRow, cursorCell] = cursorPlace();
    for (int row = 0; row < static_cast<int>(m_rows.size()); ++row) {
        if (row > 0)
            screen.text += u'\n';
        const RowLayout *layout = rowAt(row);
        const RowLayout::Reading reading = layout ? layout->reading() : RowLayout::Reading();
        const qsizetype start = screen.text.size();
        screen.text += reading.text;
        if (row == cursorRow) {
            const auto before = std::ranges::lower_bound(reading.cellOf, cursorCell) - reading.cellOf.begin();
            const int blanks = before < reading.text.size() ? 0 : cursorCell - (reading.cellOf.empty() ? 0 : reading.cellOf.back() + 1);
            screen.text += QString(std::max(0, blanks), u' ');
            screen.cursor = static_cast<int>(start + before) + std::max(0, blanks);
        }
        if (row <= cursorRow || !reading.text.isEmpty())
            end = screen.text.size();
    }
    screen.text.truncate(end);
    return screen;
}

void TerminalView::tellNews()
{
    m_untold = false;
    const Spoken before = std::exchange(m_spoken, readScreen());
    const std::vector<Spoken::Change> changes = Spoken::changes(before.text, m_spoken.text);
    if (changes.empty() && before.cursor == m_spoken.cursor)
        return;
    m_told.start(Telling, this);
    for (const Spoken::Change &change : changes) {
        if (!change.removed.isEmpty()) {
            QAccessibleTextRemoveEvent event(this, change.at, change.removed);
            QAccessible::updateAccessibility(&event);
        }
        if (!change.added.isEmpty()) {
            QAccessibleTextInsertEvent event(this, change.at, change.added);
            QAccessible::updateAccessibility(&event);
        }
    }
    QAccessibleTextCursorEvent event(this, m_spoken.cursor);
    QAccessible::updateAccessibility(&event);
}

QRectF TerminalView::spokenArea(int at) const
{
    if (at < 0 || at >= m_spoken.text.size())
        return {};
    const QStringView above = QStringView(m_spoken.text).first(at);
    const auto row = static_cast<int>(above.count(u'\n'));
    const RowLayout *layout = rowAt(row);
    if (!layout)
        return {};
    const auto place = static_cast<std::size_t>(at - (above.lastIndexOf(u'\n') + 1));
    const std::vector<int> cells = layout->reading().cellOf;
    // Behind the letters stand the blanks before the cursor.
    const int cell = place < cells.size() ? cells[place]
                                          : (cells.empty() ? 0 : cells.back() + 1) + static_cast<int>(place - cells.size());
    return layout->letterOf(std::clamp(cell, 0, std::max(0, m_columns + layout->led() + layout->taken() - 1))).translated(0, row * m_style.line);
}

int TerminalView::spokenAt(const QPointF &place) const
{
    const auto row = static_cast<int>(std::floor(place.y() / m_style.line));
    const RowLayout *layout = rowAt(row);
    const QList<QStringView> lines = QStringView(m_spoken.text).split(u'\n');
    if (!layout || row >= lines.size() || place.x() < 0 || place.x() > width())
        return -1;
    qsizetype start = 0;
    for (int above = 0; above < row; ++above)
        start += lines[above].size() + 1;
    const std::vector<int> cells = layout->reading().cellOf;
    const auto before = std::ranges::lower_bound(cells, layout->cellAt(place.x())) - cells.begin();
    return static_cast<int>(start + std::min<qsizetype>(before, lines[row].size()));
}

void TerminalView::setTextSize(double points)
{
    const double size = std::clamp(points, 6.0, 72.0);
    if (size == m_textSize)
        return;
    m_textSize = size;
    restyle();
    fit();
    Q_EMIT textSizeChanged();
}

void TerminalView::setNight(bool night)
{
    if (night == m_night)
        return;
    m_night = night;
    restyle();
    sendColours();
    Q_EMIT nightChanged();
}

void TerminalView::setClaude(bool claude)
{
    if (claude == m_claude)
        return;
    m_claude = claude;
    restyle();
    Q_EMIT claudeChanged();
}

void TerminalView::setNaskh(bool naskh)
{
    if (naskh == m_naskh)
        return;
    m_naskh = naskh;
    restyle();
    Q_EMIT naskhChanged();
}

void TerminalView::restyle()
{
    m_style = m_workspace ? Style::make(m_textSize, colours(), m_naskh, m_workspace->latinFont(), m_workspace->lineSpace())
                          : Style::make(m_textSize, colours(), m_naskh);
    m_style.tellsOwn = m_claude;
    if (m_session)
        show((*m_session)->redraw());
}

Colours TerminalView::colours() const
{
    if (m_workspace)
        return m_workspace->colours(m_night);
    return Colours::of(Tint::Smoke, m_night);
}

void TerminalView::sendColours()
{
    if (!m_session)
        return;
    const Colours chosen = colours();
    core::Colours sent{};
    sent.text = chosen.text.rgb();
    sent.ground = chosen.ground.rgb();
    sent.cursor = chosen.cursor.rgb();
    std::ranges::transform(chosen.sixteen, sent.sixteen.begin(), [](const QColor &colour) { return colour.rgb(); });
    sent.night = m_night;
    (*m_session)->use_colours(sent);
}

QSGNode *TerminalView::updatePaintNode(QSGNode *old, UpdatePaintNodeData *)
{
    auto *screen = static_cast<ScreenNode *>(old);
    if (!screen)
        screen = new ScreenNode;
    const RowPainter painter(*window(), m_style);
    screen->begin();
    for (std::size_t row = 0; row < m_rows.size(); ++row) {
        const auto layout = m_layouts.find(m_rows[row]);
        if (layout != m_layouts.end())
            screen->place(m_rows[row], *layout->second, painter, static_cast<double>(row) * m_style.line);
    }
    screen->end();
    screen->setOwn(ownAreas(), m_style.colours.own(), window()->effectiveDevicePixelRatio());
    screen->setPictures(*window(), pictures(), m_images);
    screen->setFound(foundAreas(false), foundAreas(true), m_style.colours.sixteen[4]);
    QColor colour = m_style.colours.focus;
    colour.setAlphaF(0.3F);
    screen->setSelection(selectedAreas(), colour);
    colour = m_style.colours.cursor;
    // The letter under a block stays readable.
    if (m_cursor.block)
        colour.setAlphaF(0.45F);
    screen->setCursor(m_cursor.visible ? cursorArea() : QRectF(), colour);

    if (m_composing.isEmpty()) {
        screen->setComposing({}, {});
    } else {
        const core::RowData row = composingRow(m_composing, m_style);
        const RowLayout layout(row, m_style);
        screen->setComposing({painter.paintGrounds(layout), painter.paintLetters(layout)}, composingArea().topLeft());
    }
    return screen;
}

QList<ShownPicture> TerminalView::pictures() const
{
    const QRectF room(0, 0, m_columns * m_style.cell, static_cast<double>(m_rows.size()) * m_style.line);
    QList<ShownPicture> shown;
    for (const core::PictureData &picture : m_pictures) {
        const QRectF area(picture.left * m_style.cell, picture.top * m_style.line, picture.width * m_style.cell,
                          picture.height * m_style.line);
        const QRectF part(picture.part_left, picture.part_top, picture.part_width, picture.part_height);
        if (const auto left = cropped({picture.image, picture.layer, area, part}, room))
            shown.append(*left);
    }
    return shown;
}

QRectF TerminalView::composingArea() const
{
    if (m_composing.isEmpty())
        return {};
    const RowLayout *layout = rowAt(cursorPlace().first);
    const QRectF cursor = cursorArea();
    const double wide = static_cast<double>(composingRow(m_composing, m_style).look_of.size()) * m_style.cell;
    const double left = layout && layout->startsRight() ? cursor.right() - wide : cursor.left();
    return {std::clamp(left, 0.0, std::max(0.0, width() - wide)), cursor.top(), wide, m_style.line};
}

std::pair<int, int> TerminalView::cursorPlace() const
{
    const RowLayout *layout = rowAt(m_cursor.row);
    if (!layout)
        return {m_cursor.row, m_cursor.cell};
    // The row below draws the end of this one, before its own letters.
    const int kept = m_columns - layout->lent();
    if (layout->lent() > 0 && m_cursor.cell >= kept)
        return {m_cursor.row + 1, m_cursor.cell - kept};
    return {m_cursor.row, m_cursor.cell + layout->led()};
}

QRectF TerminalView::cursorArea() const
{
    const auto [row, cell] = cursorPlace();
    const RowLayout *layout = rowAt(row);
    if (!layout)
        return {};
    const double y = row * m_style.line;
    if (m_cursor.block)
        return layout->letterOf(cell).translated(0, y);
    constexpr double Width = 2;
    const double x = layout->cursorX(cell) - Width / 2;
    return {std::clamp(x, 0.0, std::max(0.0, width() - Width)), y, Width, m_style.line};
}

void TerminalView::keyPressEvent(QKeyEvent *event)
{
    core::KeyPress press = keyPress(*event);
    // The places of C and V, whatever letters stand on them.
    constexpr quint32 PlaceOfC = 46;
    constexpr quint32 PlaceOfV = 47;
    if (has(QLatin1StringView("easy_copy")) && m_session && press.ctrl && !press.shift && !press.alt && !press.meta) {
        if (press.position == PlaceOfC) {
            m_kept = press.position;
            m_pointed.reset();
            m_workspace->wentShort(Workspace::Act::Copy);
            (*m_session)->copy_or_key(std::move(press));
            return;
        }
        if (press.position == PlaceOfV) {
            m_kept = press.position;
            m_workspace->wentShort(Workspace::Act::Paste);
            act(core::ActKind::Paste, press);
            return;
        }
    }
    const core::ActKind kind = actOf(press, m_workspace ? &m_workspace->desk() : nullptr);
    if (m_workspace && kind != core::ActKind::None)
        m_workspace->wentShort(static_cast<Workspace::Act>(kind));
    if (kind != core::ActKind::Hints && takeHint(*event, press)) {
        m_kept = press.position;
        return;
    }
    if (act(kind, press)) {
        m_kept = press.position;
        return;
    }
    // The rest is the window's, if there is one around this.
    if (m_workspace && kind != core::ActKind::None) {
        event->ignore();
        return;
    }
    if (!event->isAutoRepeat()) {
        m_down.insert(press.position);
    } else if (!m_down.contains(press.position)) {
        // It was pressed for something that has closed since.
        return;
    }
    const bool enters = event->key() == Qt::Key_Return || event->key() == Qt::Key_Enter;
    if (enters && m_ending && m_workspace) {
        m_kept = press.position;
        retry();
        return;
    }
    if (!m_session) {
        event->ignore();
        return;
    }
    if (m_offer != Offer::Nothing && !isModifier(press)) {
        const bool plain = !(event->modifiers() & (Qt::ShiftModifier | Qt::ControlModifier | Qt::AltModifier | Qt::MetaModifier));
        // Enter could be meant for the prompt, where a fix would come unasked.
        const bool takes = offersFix() ? event->key() == Qt::Key_Tab : enters;
        takeOffer(takes && plain);
        if (plain && (takes || event->key() == Qt::Key_Escape)) {
            m_kept = press.position;
            return;
        }
    }
    if (!isModifier(press))
        m_pointed.reset();
    if (enters && holdsBack(press)) {
        m_kept = press.position;
        return;
    }
    m_sinceKey.start();
    if (!isModifier(press))
        Q_EMIT typed();
    (*m_session)->send_key(std::move(press));
}

void TerminalView::keyReleaseEvent(QKeyEvent *event)
{
    core::KeyPress press = keyPress(*event);
    // A key held down goes up again and again on its way.
    if (press.repeat)
        return;
    m_down.remove(press.position);
    if (press.position == m_kept) {
        m_kept = 0;
        return;
    }
    if (m_session)
        (*m_session)->send_key(std::move(press));
}

bool TerminalView::perform(int act)
{
    return this->act(static_cast<core::ActKind>(act), {});
}

bool TerminalView::act(core::ActKind act, const core::KeyPress &press)
{
    const auto resize = [this](double points) {
        if (m_workspace)
            m_workspace->changeTextSize(points);
        else
            setTextSize(points == 0 ? NormalSize : m_textSize + points);
    };
    switch (act) {
    case core::ActKind::Flip:
        if (m_session)
            show((*m_session)->flip(static_cast<quint16>(m_pointed.value_or(m_cursor.row))));
        return true;
    case core::ActKind::Bigger:
        resize(1);
        return true;
    case core::ActKind::Smaller:
        resize(-1);
        return true;
    case core::ActKind::NormalSize:
        resize(0);
        return true;
    case core::ActKind::Find:
        if (!m_workspace)
            return false;
        Q_EMIT findRequested();
        return true;
    case core::ActKind::Hints:
        if (!m_hints.empty())
            clearHints();
        else if (m_session)
            (*m_session)->find_hints();
        return true;
    case core::ActKind::Fold:
        if (!m_workspace)
            return false;
        Q_EMIT foldRequested();
        return true;
    case core::ActKind::Write:
        if (!m_workspace)
            return false;
        Q_EMIT writeRequested();
        return true;
    case core::ActKind::Copy:
        if (m_session)
            (*m_session)->copy(press);
        return true;
    case core::ActKind::Paste:
        if (!pastePictures())
            pasteText(QGuiApplication::clipboard()->text());
        return true;
    case core::ActKind::CommandBefore:
    case core::ActKind::CommandAfter:
        if (m_session)
            (*m_session)->go_to_command(act == core::ActKind::CommandBefore ? -1 : 1);
        return true;
    case core::ActKind::CopyOutput:
        if (m_claude || (m_workspace && m_workspace->talks(m_id)))
            askForReply();
        else if (m_session)
            (*m_session)->copy_output();
        return true;
    default:
        return false;
    }
}

void TerminalView::pasteText(const QString &text)
{
    if (!m_session || text.isEmpty())
        return;
    takeOffer(false);
    (*m_session)->paste(toRust(text.toUtf8()));
}

bool TerminalView::waitsForCommand() const { return !m_claude && (m_prompt >= 0 || m_typedRow >= 0); }

void TerminalView::putSpoken(const QString &text)
{
    // What is said next begins a new word.
    pasteText(text + u' ');
}

bool TerminalView::pastePictures()
{
    const QMimeData *data = QGuiApplication::clipboard()->mimeData();
    return data && givePictures(*data);
}

bool TerminalView::givePictures(const QMimeData &data)
{
    if (!m_session || !m_workspace || !m_workspace->talks(m_id))
        return false;
    const core::Desk &desk = m_workspace->desk();
    const std::optional<QStringList> found = picturesIn(data, desk);
    if (!found)
        Q_EMIT told(tr("The picture can't be saved, so %1 can't have it.").arg(m_workspace->speakerIn(m_id)));
    // The AI makes a picture of each path.
    for (const QString &path : found.value_or(QStringList()))
        pasteText(toQt(desk.pasted_path(static_cast<quint32>(m_id), toRust(path.toUtf8()))));
    return !found || !found->isEmpty();
}

void TerminalView::askForReply()
{
    if (!m_workspace)
        return;
    const core::ConversationData talk = m_workspace->desk().conversation(static_cast<quint32>(m_id));
    if (!talk.known) {
        Q_EMIT told(m_workspace->whyNoTalk(m_id));
        return;
    }
    if (!m_reader) {
        try {
            m_reader = core::open_reader();
        } catch (const rust::Error &) {
            Q_EMIT told(tr("The reply can't be read at the moment."));
            return;
        }
        m_readerWake = std::make_unique<QSocketNotifier>((*m_reader)->wake_fd(), QSocketNotifier::Read);
        connect(m_readerWake.get(), &QSocketNotifier::activated, this, &TerminalView::takeReply);
    }
    (*m_reader)->read(++m_turn, talk.name, 1);
}

void TerminalView::takeReply()
{
    const core::ReadData read = (*m_reader)->take();
    if (!read.fresh || read.turn != m_turn)
        return;
    if (read.replies.empty()) {
        Q_EMIT told(tr("%1 has not replied here yet.").arg(m_workspace->speakerIn(m_id)));
        return;
    }
    putOnClipboard(toQt(read.replies.front().text));
    Q_EMIT told(tr("%1's last reply is copied.").arg(m_workspace->speakerIn(m_id)));
}

void TerminalView::scrollTo(int row)
{
    if (m_session)
        (*m_session)->scroll_to(static_cast<quint32>(std::max(0, row)));
}

bool TerminalView::takes(const QMimeData &data) const
{
    return m_session && (data.hasUrls() || data.hasText() || (m_workspace && m_workspace->talks(m_id) && data.hasImage()));
}

void TerminalView::dragEnterEvent(QDragEnterEvent *event)
{
    event->setAccepted(takes(*event->mimeData()));
}

void TerminalView::dragMoveEvent(QDragMoveEvent *event)
{
    // The desktop asks at each move, and only drops after a yes.
    event->setAccepted(takes(*event->mimeData()));
}

void TerminalView::dropEvent(QDropEvent *event)
{
    QString text;
    for (const QUrl &address : event->mimeData()->urls())
        text += asWord(address.isLocalFile() ? QDir::toNativeSeparators(address.toLocalFile()) : address.toString(QUrl::FullyEncoded)) + u' ';
    if (text.isEmpty())
        text = event->mimeData()->text();
    // What was dropped stays where it came from.
    event->setDropAction(Qt::CopyAction);
    event->accept();
    forceActiveFocus(Qt::MouseFocusReason);
    if (!givePictures(*event->mimeData()))
        pasteText(text);
}

void TerminalView::inputMethodEvent(QInputMethodEvent *event)
{
    if (m_session && !event->commitString().isEmpty()) {
        takeOffer(false);
        (*m_session)->send_text(toRust(event->commitString().toUtf8()));
    }
    m_composing = event->preeditString();
    update();
    event->accept();
}

QVariant TerminalView::inputMethodQuery(Qt::InputMethodQuery query) const
{
    switch (query) {
    case Qt::ImEnabled:
        return true;
    case Qt::ImCursorRectangle:
        return cursorArea();
    case Qt::ImHints:
        return static_cast<int>(Qt::ImhNoPredictiveText | Qt::ImhNoAutoUppercase);
    default:
        return QQuickItem::inputMethodQuery(query);
    }
}

void TerminalView::focusInEvent(QFocusEvent *event)
{
    QQuickItem::focusInEvent(event);
    if (m_workspace)
        m_workspace->show(m_id);
    if (m_session)
        (*m_session)->send_focus(true);
}

void TerminalView::focusOutEvent(QFocusEvent *event)
{
    QQuickItem::focusOutEvent(event);
    m_kept = 0;
    m_down.clear();
    if (m_session)
        (*m_session)->send_focus(false);
}

void TerminalView::hoverMoveEvent(QHoverEvent *event)
{
    if (event->position() != event->oldPosF())
        m_pointed = static_cast<int>(event->position().y() / m_style.line);
    if (m_held == core::MouseButton::None)
        m_mouse = event->position();
    pointAtPicture(event->position());
    moveTo(event->position(), core::MouseButton::None, event->modifiers());
}

void TerminalView::pointAtPicture(std::optional<QPointF> at)
{
    static const QRegularExpression name(QStringLiteral("\\[Image #(\\d{1,4})\\]"));
    int number = 0;
    QRectF area;
    const int row = at ? static_cast<int>(at->y() / m_style.line) : -1;
    if (const RowLayout *layout = m_claude ? rowAt(row) : nullptr) {
        const RowLayout::Reading &reading = layout->reading();
        for (const QRegularExpressionMatch &match : name.globalMatch(reading.text)) {
            const int first = reading.cellOf[static_cast<std::size_t>(match.capturedStart())];
            const int last = reading.cellOf[static_cast<std::size_t>(match.capturedEnd() - 1)];
            QRectF words;
            for (const QRectF &part : layout->rectsOf(first, last + 1))
                words |= part;
            if (words.left() <= at->x() && at->x() < words.right()) {
                number = match.captured(1).toInt();
                area = words.translated(0, row * m_style.line);
            }
        }
    }
    if (number == m_pointedPicture && area == m_pictureWords)
        return;
    m_pointedPicture = number;
    m_pictureWords = area;
    Q_EMIT pointedPictureChanged();
}

void TerminalView::hoverLeaveEvent(QHoverEvent *event)
{
    QQuickItem::hoverLeaveEvent(event);
    m_rest.stop();
    m_mouseCell = {-1, -1};
    setPointed({});
    pointAtPicture(std::nullopt);
}

const RowLayout *TerminalView::rowAt(int row) const
{
    if (row < 0 || static_cast<std::size_t>(row) >= m_rows.size())
        return nullptr;
    const auto layout = m_layouts.find(m_rows[static_cast<std::size_t>(row)]);
    return layout == m_layouts.end() ? nullptr : layout->second.get();
}

QList<QRectF> TerminalView::areasOf(int row, int from, int to) const
{
    QList<QRectF> areas;
    const auto add = [&](int at, int first, int last) {
        const RowLayout *layout = first < last ? rowAt(at) : nullptr;
        for (const QRectF &area : layout ? layout->rectsOf(first, last) : QList<QRectF>())
            areas.append(area.translated(0, at * m_style.line));
    };
    // Those that finish a word of the row above are drawn there.
    const RowLayout *here = rowAt(row);
    const int given = here ? here->given() : 0;
    add(row - 1, m_columns + from, m_columns + std::min(to, given));
    // Those before the first cell are the end of the row above, and those of its
    // own end stand in the row below.
    const int led = here ? here->led() : 0;
    const int kept = m_columns - (here ? here->lent() : 0);
    add(row, std::max(from, given) + led, std::min(to, kept) + led);
    add(row + 1, std::max(from, kept) - kept, std::min(to, m_columns) - kept);
    return areas;
}

QList<QRectF> TerminalView::ownAreas() const
{
    // Air around the text. There is an empty row above and below a message.
    constexpr double Beside = 10;
    constexpr double Over = 4;
    QList<QRectF> areas;
    bool goesOn = false;
    for (int row = 0; row < static_cast<int>(m_rows.size()); ++row) {
        const RowLayout *layout = rowAt(row);
        const bool own = layout && layout->isOwn();
        if (own && goesOn)
            areas.last().setHeight(areas.last().height() + m_style.line);
        else if (own)
            areas.append({-Beside, row * m_style.line - Over, width() + 2 * Beside, m_style.line + 2 * Over});
        goesOn = own;
    }
    return areas;
}

QList<QRectF> TerminalView::selectedAreas() const
{
    QList<QRectF> areas;
    for (const core::Selected &part : m_selected)
        areas += areasOf(part.row, part.from, part.to);
    return areas;
}

QList<QRectF> TerminalView::foundAreas(bool current) const
{
    QList<QRectF> areas;
    for (const core::FoundCells &part : m_found) {
        if (part.current == current)
            areas += areasOf(part.row, part.from, part.to);
    }
    return areas;
}

void TerminalView::takeHints()
{
    core::HintsData found = (*m_session)->take_hints();
    if (!found.fresh)
        return;
    m_hints.clear();
    m_hintBegun.clear();
    // Those under the fingers first. The nearest to the end get them.
    const auto letters = QStringLiteral("ASDFGHJKLQWERTYUIOPZXCVBNM");
    const auto many = static_cast<qsizetype>(found.hints.size());
    const bool pairs = many > letters.size();
    const auto rows = static_cast<int>(m_rows.size());
    for (qsizetype at = 0; at < std::min(many, letters.size() * letters.size()); ++at) {
        core::HintData &data = found.hints[static_cast<std::size_t>(many - 1 - at)];
        if (data.row >= rows)
            continue;
        QString name(letters[at % letters.size()]);
        if (pairs)
            name.prepend(letters[at / letters.size()]);
        const std::uint64_t serial = m_rows[data.row];
        m_hints.push_back({std::move(data), serial, name});
    }
    if (m_hints.empty())
        Q_EMIT told(tr("There is no path or link in sight."));
    Q_EMIT hintsChanged();
}

void TerminalView::clearHints()
{
    m_hintBegun.clear();
    if (std::exchange(m_hints, {}).empty())
        return;
    Q_EMIT hintsChanged();
}

bool TerminalView::takeHint(const QKeyEvent &event, const core::KeyPress &press)
{
    if (m_hints.empty() || isModifier(press))
        return false;
    const bool alone = !(event.modifiers() & (Qt::ControlModifier | Qt::AltModifier | Qt::MetaModifier));
    // By its place, whatever language it writes now.
    const QString letter = alone ? toQt(core::letter_at(press.position)) : QString();
    const QString letters = m_hintBegun + letter;
    const auto begins = [&](const Hint &hint) { return hint.letters.startsWith(letters); };
    const auto hint = std::ranges::find_if(m_hints, begins);
    if (letter.isEmpty() || hint == m_hints.end()) {
        clearHints();
        return true;
    }
    if (hint->letters != letters) {
        m_hintBegun = letters;
        Q_EMIT hintsChanged();
        return true;
    }
    const core::Link link = std::move(hint->data.link);
    clearHints();
    if (event.modifiers().testFlag(Qt::ShiftModifier)) {
        follow(link);
    } else {
        putOnClipboard(addressOf(link));
        Q_EMIT told(tr("Copied: %1").arg(isolated(toQt(core::safe_copy(link.address)))));
    }
    return true;
}

void TerminalView::setTakesAnswers(bool takes)
{
    if (takes == m_takesAnswers)
        return;
    m_takesAnswers = takes;
    Q_EMIT takesAnswersChanged();
    placeAnswers();
}

void TerminalView::placeAnswers()
{
    // Air around the text of an answer, and around its number.
    constexpr double Beside = 8;
    constexpr double Around = 3;
    constexpr int Settling = 500;
    QVariantList answers;
    QString asked;
    if (m_takesAnswers && !m_choices.empty()) {
        QRectF all;
        std::vector<QRectF> keys;
        for (const core::ChoiceData &choice : m_choices) {
            const RowLayout *layout = rowAt(choice.first);
            if (!layout)
                break;
            // The number and its full stop.
            QRectF key;
            for (const QRectF &part : layout->rectsOf(choice.cell, choice.cell + 2))
                key |= part;
            keys.push_back(key.translated(0, choice.first * m_style.line));
            QStringList words;
            for (int row = choice.first; row <= choice.last && rowAt(row); ++row) {
                const RowLayout::Reading reading = rowAt(row)->reading();
                const qsizetype begins = std::ranges::find_if(reading.text, [](QChar letter) { return !letter.isSpace(); }) - reading.text.begin();
                if (begins == reading.text.size())
                    continue;
                const int from = row == choice.first ? choice.cell : reading.cellOf[static_cast<std::size_t>(begins)];
                for (const QRectF &part : rowAt(row)->rectsOf(from, reading.cellOf.back() + 1))
                    all |= part.translated(0, row * m_style.line);
                words += reading.text.trimmed();
            }
            answers += QVariantMap{{QStringLiteral("number"), choice.number},
                                   {QStringLiteral("chosen"), choice.chosen},
                                   {QStringLiteral("words"), words.join(u' ').section(u'.', 1).trimmed()}};
        }
        if (answers.size() == static_cast<qsizetype>(m_choices.size())) {
            all.adjust(-Beside, 0, Beside, 0);
            for (qsizetype at = 0; at < answers.size(); ++at) {
                const core::ChoiceData &choice = m_choices[static_cast<std::size_t>(at)];
                QVariantMap answer = answers[at].toMap();
                answer[QStringLiteral("area")] = QRectF(all.left(), choice.first * m_style.line, all.width(), (choice.last - choice.first + 1) * m_style.line);
                answer[QStringLiteral("key")] = keys[static_cast<std::size_t>(at)].adjusted(-Around, 0, Around, 0);
                answers[at] = answer;
            }
            for (int row = std::max(0, m_choices.front().first - 3); row < m_choices.front().first; ++row)
                asked += (rowAt(row) ? rowAt(row)->reading().text : QString()) + u'\n';
        } else {
            answers.clear();
        }
    }
    if (answers == m_answers && asked == m_aboveAnswers)
        return;
    m_answers = std::move(answers);
    m_aboveAnswers = std::move(asked);
    m_answersRest.setRemainingTime(Settling);
    Q_EMIT answersChanged();
}

bool TerminalView::choose(int number)
{
    // One press is one answer, also when nothing changes on the screen.
    constexpr int Answered = 2000;
    const bool known = std::ranges::any_of(m_answers, [number](const QVariant &one) {
        return one.toMap().value(QStringLiteral("number")).toInt() == number;
    });
    if (!m_session || !known || !m_answersRest.hasExpired())
        return false;
    m_answersRest.setRemainingTime(Answered);
    (*m_session)->send_text(toRust(QByteArray::number(number)));
    return true;
}

QVariantList TerminalView::hints() const
{
    QVariantList all;
    for (const Hint &hint : m_hints) {
        // Rows that changed took theirs along.
        if (!hint.letters.startsWith(m_hintBegun) || m_rows[hint.data.row] != hint.serial)
            continue;
        const QList<QRectF> areas = areasOf(hint.data.row, hint.data.cell, hint.data.cell + 1);
        if (!areas.isEmpty())
            all += QVariantMap{{QStringLiteral("letters"), hint.letters},
                               {QStringLiteral("x"), areas.constFirst().center().x()},
                               {QStringLiteral("y"), areas.constFirst().top()}};
    }
    return all;
}

void TerminalView::askOutline()
{
    if (m_session)
        (*m_session)->ask_outline();
}

QVariantList TerminalView::failed() const
{
    QVariantList all;
    for (const core::FailedData &one : m_failed) {
        const quint64 seconds = one.took / 1000;
        const QString took = seconds < 1 ? tr("less than a second")
            : seconds < 60               ? tr("%1 s").arg(seconds)
            : seconds < 3600             ? tr("%1 min %2 s").arg(seconds / 60).arg(seconds % 60)
                                         : tr("%1 h %2 min").arg(seconds / 3600).arg(seconds / 60 % 60);
        all += QVariantMap{{QStringLiteral("row"), one.row},
                           {QStringLiteral("words"), tr("Failed with %1 (%2). It took %3.").arg(one.code).arg(timeOf(one.at), took)}};
    }
    return all;
}

QRectF TerminalView::currentArea() const
{
    const QList<QRectF> areas = foundAreas(true);
    return areas.isEmpty() ? QRectF() : areas.constFirst();
}

void TerminalView::find(const QString &text, int step, bool pattern)
{
    if (m_session)
        (*m_session)->find(toRust(text.toUtf8()), pattern, step);
}

void TerminalView::endFind()
{
    if (m_session)
        (*m_session)->end_find();
}

void TerminalView::takeMatches()
{
    const core::Matches now = (*m_session)->matches();
    if (now.known == m_matches.known && now.count == m_matches.count && now.wrong == m_matches.wrong && now.current == m_matches.current)
        return;
    m_matches = now;
    Q_EMIT findChanged();
}

core::MouseEvent TerminalView::mouseAt(QPointF at, core::MouseKind kind, core::MouseButton button,
                                       Qt::KeyboardModifiers modifiers) const
{
    const int last = std::max(0, static_cast<int>(m_rows.size()) - 1);
    const int row = std::clamp(static_cast<int>(std::floor(at.y() / m_style.line)), 0, last);
    const RowLayout *layout = rowAt(row);
    core::MouseEvent event{};
    event.kind = kind;
    event.button = button;
    event.row = static_cast<quint16>(row);
    event.cell = static_cast<quint16>(layout ? std::max(0, layout->cellAt(at.x())) : 0);
    event.after = layout && layout->isPastMiddle(event.cell, at.x());
    // The end of a word may belong to the row below, and its beginning to the
    // one above.
    if (const int led = layout ? layout->led() : 0; led > event.cell) {
        event.cell = static_cast<quint16>(m_columns - led + event.cell);
        --event.row;
    } else if (event.cell - led >= m_columns && row < last) {
        event.cell = static_cast<quint16>(event.cell - led - m_columns);
        ++event.row;
    } else {
        event.cell = static_cast<quint16>(event.cell - led);
    }
    event.clicks = m_click.count;
    // Claude Code has no use for these two, so they do the same as elsewhere.
    const bool ours = m_claude && (button == core::MouseButton::Middle || button == core::MouseButton::Right);
    event.shift = ours || modifiers.testFlag(Qt::ShiftModifier);
    event.ctrl = modifiers.testFlag(Qt::ControlModifier);
    event.alt = modifiers.testFlag(Qt::AltModifier);
    return event;
}

void TerminalView::mousePressEvent(QMouseEvent *event)
{
    forceActiveFocus(Qt::MouseFocusReason);
    // One button at a time.
    if (!m_session || m_held != core::MouseButton::None)
        return;
    const QStyleHints *hints = QGuiApplication::styleHints();
    const QPointF moved = event->position() - m_click.at;
    const bool again = event->button() == m_click.button
        && event->timestamp() - m_click.time < static_cast<quint64>(hints->mouseDoubleClickInterval())
        && moved.manhattanLength() < hints->mouseDoubleClickDistance();
    if (event->button() == Qt::LeftButton && event->modifiers() == Qt::ControlModifier) {
        const core::MouseEvent at =
            mouseAt(event->position(), core::MouseKind::Press, core::MouseButton::Left, event->modifiers());
        (*m_session)->find_link(at.row, at.cell, true);
        return;
    }
    const quint8 count = again && m_click.count < 3 ? static_cast<quint8>(m_click.count + 1) : quint8{1};
    m_click = {event->position(), event->timestamp(), event->button(), count};
    m_pressed = event->position();
    m_rest.stop();
    setPointed({});
    m_held = buttonOf(event->button());
    m_mouse = event->position();
    m_modifiers = event->modifiers();
    const core::MouseEvent press = mouseAt(m_mouse, core::MouseKind::Press, m_held, m_modifiers);
    m_mouseCell = {press.row, press.cell};
    (*m_session)->send_mouse(press);
}

void TerminalView::mouseDoubleClickEvent(QMouseEvent *event)
{
    // Presses are counted there.
    mousePressEvent(event);
}

void TerminalView::moveTo(QPointF at, core::MouseButton button, Qt::KeyboardModifiers modifiers)
{
    if (!m_session)
        return;
    const core::MouseEvent move = mouseAt(at, core::MouseKind::Move, button, modifiers);
    const std::pair<int, int> cell{move.row, move.cell};
    if (cell == m_mouseCell)
        return;
    m_mouseCell = cell;
    if (button == core::MouseButton::None && modifiers == Qt::ControlModifier) {
        m_wouldOpen = true;
        lookForLink();
        return;
    }
    m_wouldOpen = false;
    // Along a link its address stays. Elsewhere the mouse must rest first, so
    // that nothing flickers behind it.
    if (button == core::MouseButton::None && !m_pointedAddress.isEmpty())
        lookForLink();
    else if (button == core::MouseButton::None)
        m_rest.start(Resting, this);
    if (cursor().shape() == Qt::PointingHandCursor)
        setCursor(Qt::IBeamCursor);
    (*m_session)->send_mouse(move);
}

void TerminalView::mouseMoveEvent(QMouseEvent *event)
{
    if (m_held == core::MouseButton::None)
        return;
    m_mouse = event->position();
    m_modifiers = event->modifiers();
    moveTo(m_mouse, m_held, m_modifiers);
    const bool outside = m_mouse.y() < 0 || m_mouse.y() >= static_cast<double>(m_rows.size()) * m_style.line;
    if (!outside)
        m_beyond.stop();
    else if (!m_beyond.isActive())
        m_beyond.start(50, this);
}

void TerminalView::timerEvent(QTimerEvent *event)
{
    if (event->timerId() == m_rest.timerId()) {
        m_rest.stop();
        lookForLink();
        return;
    }
    if (event->timerId() == m_told.timerId()) {
        m_told.stop();
        if (m_untold && m_followed)
            tellNews();
        return;
    }
    if (event->timerId() != m_beyond.timerId()) {
        QQuickItem::timerEvent(event);
        return;
    }
    if (!m_session || m_held == core::MouseButton::None) {
        m_beyond.stop();
        return;
    }
    // The further out, the faster.
    const double below = m_mouse.y() - static_cast<double>(m_rows.size()) * m_style.line;
    const double rows = m_mouse.y() < 0 ? std::floor(m_mouse.y() / m_style.line) : 1 + std::floor(below / m_style.line);
    core::MouseEvent move = mouseAt(m_mouse, core::MouseKind::Move, m_held, m_modifiers);
    move.beyond = static_cast<int>(std::clamp(rows, -10.0, 10.0));
    (*m_session)->send_mouse(move);
}

void TerminalView::mouseReleaseEvent(QMouseEvent *event)
{
    if (buttonOf(event->button()) != m_held)
        return;
    m_mouse = event->position();
    m_modifiers = event->modifiers();
    mouseUngrabEvent();
}

void TerminalView::mouseUngrabEvent()
{
    m_beyond.stop();
    const core::MouseButton held = std::exchange(m_held, core::MouseButton::None);
    if (m_session && held != core::MouseButton::None)
        (*m_session)->send_mouse(mouseAt(m_mouse, core::MouseKind::Release, held, m_modifiers));
}

void TerminalView::wheelEvent(QWheelEvent *event)
{
    if (!m_session) {
        event->ignore();
        return;
    }
    // A notch of 120 is three lines. A touchpad sends many small parts of one.
    constexpr int Line = 40;
    m_turned -= event->angleDelta().y();
    const int lines = m_turned / Line;
    m_turned %= Line;
    if (lines != 0) {
        noteTurn(lines);
        (*m_session)->send_wheel(
            lines, mouseAt(event->position(), core::MouseKind::Move, core::MouseButton::None, event->modifiers()));
    }
}

void TerminalView::noteTurn(int lines)
{
    // So far, nobody wants to turn a wheel.
    constexpr int Far = 150;
    if (lines > 0 || rowsAbove() == 0) {
        m_turnedUp = 0;
        return;
    }
    const bool wasFar = m_turnedUp >= Far;
    m_turnedUp -= lines;
    if (m_workspace && !wasFar && m_turnedUp >= Far)
        m_workspace->wentLong(Workspace::Way::Scroll);
}

void TerminalView::turn(int delta)
{
    const QPointF middle(width() / 2, height() / 2);
    QWheelEvent event(middle, mapToGlobal(middle), QPoint(), QPoint(0, delta), Qt::NoButton, Qt::NoModifier, Qt::NoScrollPhase, false);
    wheelEvent(&event);
}

void TerminalView::lookForLink()
{
    if (m_session && m_mouseCell.first >= 0)
        (*m_session)->find_link(static_cast<quint16>(m_mouseCell.first), static_cast<quint16>(m_mouseCell.second), false);
}

void TerminalView::setPointed(const QString &address)
{
    if (address.isEmpty() && m_pointedAddress.isEmpty())
        return;
    m_pointedAddress = address;
    Q_EMIT pointedChanged();
}

void TerminalView::takeAsked()
{
    QClipboard *clipboard = QGuiApplication::clipboard();
    if (const QString chosen = toQt((*m_session)->take_chosen()); !chosen.isEmpty()) {
        lastChosen() = chosen;
        if (clipboard->supportsSelection())
            clipboard->setText(chosen, QClipboard::Selection);
        if (m_workspace && m_workspace->has(QLatin1StringView("copy_on_select")))
            putOnClipboard(chosen);
    }
    const core::Asked asked = (*m_session)->take_asked();
    if (asked.kind == core::AskedKind::Paste) {
        pasteText(clipboard->supportsSelection() ? clipboard->text(QClipboard::Selection) : lastChosen());
    } else if (asked.kind == core::AskedKind::Menu) {
        m_menuLink = asked.link;
        Q_EMIT menuRequested(m_pressed, addressOf(asked.link), asked.selected);
    }
}

void TerminalView::followLink()
{
    follow(m_menuLink);
}

void TerminalView::copyAddress()
{
    putOnClipboard(addressOf(m_menuLink));
}

void TerminalView::takeCopied()
{
    const core::Copied copied = (*m_session)->take_copied();
    if (!copied.fresh)
        return;
    const QString text = toQt(copied.text);
    if (copied.everything)
        return writeText(text);
    if (copied.output) {
        Q_EMIT told(text.isEmpty() ? tr("There is no output to copy here yet.") : tr("The last output is copied."));
        if (text.isEmpty())
            return;
    }
    putOnClipboard(text);
}

void TerminalView::saveText(const QUrl &file)
{
    if (!m_session || !file.isLocalFile())
        return;
    m_textTo = file.toLocalFile();
    m_textIsRead = false;
    (*m_session)->take_everything();
}

void TerminalView::editText()
{
    if (!m_session)
        return;
    // For this person alone, and gone when they log out.
    QString folder = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    folder = (folder.isEmpty() ? QDir::tempPath() : folder) + QStringLiteral("/seaglass-text");
    const QFileDevice::Permissions own = QFileDevice::ReadOwner | QFileDevice::WriteOwner | QFileDevice::ExeOwner;
    if (!QDir().exists(folder))
        QDir().mkdir(folder, own);
    m_textTo = folder + QStringLiteral("/session-%1-%2.txt").arg(m_id).arg(QDateTime::currentDateTime().toString(QStringLiteral("hhmmss")));
    m_textIsRead = true;
    (*m_session)->take_everything();
}

void TerminalView::writeText(const QString &text)
{
    const QString place = std::exchange(m_textTo, QString());
    if (place.isEmpty())
        return;
    if (text.isEmpty()) {
        Q_EMIT told(tr("There is no text here yet."));
        return;
    }
    QSaveFile file(place);
    const QByteArray bytes = text.toUtf8();
    if (!file.open(QFile::WriteOnly) || (m_textIsRead && !file.setPermissions(QFileDevice::ReadOwner | QFileDevice::WriteOwner))
        || file.write(bytes) != bytes.size() || !file.commit()) {
        Q_EMIT told(tr("The text can't be written to %1: %2.").arg(isolated(place), isolated(file.errorString())));
        return;
    }
    if (m_textIsRead)
        openPlace(QUrl::fromLocalFile(place), 0, m_workspace ? m_workspace->editor() : QString());
    else
        Q_EMIT told(tr("The text is saved as %1.").arg(isolated(place)));
}

void TerminalView::putOnClipboard(const QString &text)
{
    QGuiApplication::clipboard()->setText(text);
    if (core::has_hidden_controls(toRust(text.toUtf8())))
        setAsk(Ask::HiddenInCopy, toQt(core::safe_copy(toRust(text.toUtf8()))), text);
    else if (m_ask == Ask::HiddenInCopy)
        setAsk(Ask::Nothing);
}

void TerminalView::setAsk(Ask ask, const QString &shown, const QString &text)
{
    m_ask = ask;
    m_askText = shown;
    m_asked = text;
    Q_EMIT askChanged();
}

void TerminalView::answer(Answer answer)
{
    const Ask ask = m_ask;
    const QString text = m_asked;
    setAsk(Ask::Nothing);
    if (ask == Ask::CannotUndo && m_heldBack.isElsewhere) {
        Q_EMIT lineAnswered(answer, m_heldBack.safer);
        return;
    }
    if (answer == Answer::No)
        return;
    const auto safe = [&] { return toQt(core::safe_copy(toRust(text.toUtf8()))); };
    switch (ask) {
    case Ask::SeveralLines:
    case Ask::HiddenInPaste:
    case Ask::RunsUnseen:
        if (m_session)
            (*m_session)->paste_anyway(toRust((answer == Answer::Safe ? safe() : text).toUtf8()));
        break;
    case Ask::HiddenInCopy:
        if (answer == Answer::Safe)
            QGuiApplication::clipboard()->setText(safe());
        break;
    case Ask::OtherAddress:
        Q_EMIT openRequested(QUrl(text), 0);
        break;
    case Ask::CannotUndo:
        if (!m_session || !m_workspace)
            break;
        if (answer == Answer::Safe) {
            m_workspace->desk().put_instead(static_cast<quint32>(m_id), toRust(m_heldBack.safer.toUtf8()));
            Q_EMIT told(tr("Press Enter to move it into the bin."));
        } else {
            (*m_session)->send_key(core::KeyPress(m_heldBack.press));
        }
        break;
    case Ask::Nothing:
        break;
    }
}

void TerminalView::takeQuestion()
{
    const core::Question question = (*m_session)->take_question();
    if (question.fresh)
        setAsk(question.hidden_controls ? Ask::HiddenInPaste : question.runs_unseen ? Ask::RunsUnseen : Ask::SeveralLines, toQt(question.shown), toQt(question.text));
}

void TerminalView::takeLink()
{
    const core::Link link = (*m_session)->take_link();
    if (!link.fresh)
        return;
    if (link.open) {
        follow(link);
        return;
    }
    // The mouse may be gone meanwhile.
    const QString address = m_mouseCell.first < 0 ? QString() : addressOf(link);
    setCursor(m_wouldOpen && !address.isEmpty() ? Qt::PointingHandCursor : Qt::IBeamCursor);
    setPointed(address.isEmpty() ? address : toQt(core::safe_copy(link.address)));
}

void TerminalView::follow(const core::Link &link)
{
    if (link.kind == core::LinkKind::None)
        return;
    const QUrl address = urlOf(link);
    if (link.text_differs)
        setAsk(Ask::OtherAddress, toQt(core::safe_copy(link.address)), address.toString(QUrl::FullyEncoded));
    else
        Q_EMIT openRequested(address, static_cast<int>(link.line));
}

bool TerminalView::isPage(const QUrl &address, int line)
{
    return ::isPage(address, line);
}

void TerminalView::open(const QUrl &address, int line) const
{
    openPlace(address, line, m_workspace ? m_workspace->editor() : QString());
}
