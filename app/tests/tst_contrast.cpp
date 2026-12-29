#include <QTest>

#include <algorithm>

#include "bridge/src/lib.rs.h"
#include "colours.h"
#include "contrast.h"
#include "row_layout.h"

namespace {

const QList<const Colours *> All{
    &Colours::of(Tint::Smoke, true), &Colours::of(Tint::Smoke, false), &Colours::of(Tint::Blue, true),
    &Colours::of(Tint::Blue, false), &Colours::of(Tint::Teal, true),   &Colours::of(Tint::Teal, false),
};

double worst(const QColor &text, const QColor &panel, double solid)
{
    const auto over = [&](double behind) {
        const auto part = [&](double value) { return static_cast<float>(value * solid + behind * (1 - solid)); };
        return QColor::fromRgbF(part(panel.redF()), part(panel.greenF()), part(panel.blueF()));
    };
    return std::min(contrast(text, over(0)), contrast(text, over(1)));
}

/// A row of letters that all look the same.
core::RowData rowWith(const QString &text, const core::LookData &look)
{
    core::RowData row{};
    core::StretchData stretch{};
    stretch.kind = core::Kind::Grid;
    stretch.text = rust::String(text.toStdString());
    for (quint16 cell = 0; cell < text.size(); ++cell) {
        stretch.cell_of.push_back(cell);
        row.look_of.push_back(0);
    }
    stretch.end = static_cast<quint16>(text.size());
    row.stretches.push_back(std::move(stretch));
    row.looks.push_back(look);
    return row;
}

QColor drawn(const RowLayout &row)
{
    return row.pieces().front().text->formats().constFirst().format.foreground().color();
}

} // namespace

class ContrastTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void contrastIsTheKnownMeasure()
    {
        QCOMPARE(contrast(Qt::white, Qt::black), 21.0);
        QCOMPARE(contrast(Qt::red, Qt::red), 1.0);
        QVERIFY(std::abs(contrast(QColor(0x777777), Qt::white) - 4.48) < 0.01);
    }

    void whatIsReadIsClearlyReadable()
    {
        for (const Colours *colours : All) {
            QVERIFY(worst(colours->text, colours->ground, colours->solid) >= 7);
            QVERIFY(worst(colours->focus, colours->ground, colours->solid) >= 4.5);
            QVERIFY(worst(colours->cursor, colours->ground, colours->solid) >= 3);
        }
    }

    void theWordsOfThePersonStandOutAndAreRead()
    {
        for (const Colours *colours : All) {
            QVERIFY(contrast(colours->text, colours->own()) >= 7);
            // It is seen, and no more than that.
            const double seen = contrast(colours->own(), colours->ground);
            QVERIFY2(seen >= 1.12 && seen <= 1.45, qPrintable(QString::number(seen)));
        }
    }

    void whatThePersonSaidIsClearByDay()
    {
        // White on grey, as Claude Code sends it at night, and its paler sign.
        core::LookData strong{};
        strong.text = 0xffffffff;
        strong.ground = 0xff323232;
        core::LookData pale = strong;
        pale.text = 0xffa8a8a8;
        for (const Colours *colours : All) {
            Style style = Style::make(17, *colours);
            style.tellsOwn = true;
            QCOMPARE(drawn(RowLayout(rowWith(QStringLiteral("words"), strong), style)), colours->text);
            QVERIFY(contrast(drawn(RowLayout(rowWith(QStringLiteral("words"), pale), style)), colours->own()) >= 4.5);
        }
    }

    void codeIsClearOnALineThatChanged()
    {
        // The panel lets a little of the desktop through, and takes a little of
        // green and red.
        for (const Colours *colours : All) {
            for (const Token token : {Token::Word, Token::Text, Token::Number, Token::Comment}) {
                for (const QColor &sign : {colours->sixteen[1], colours->sixteen[2]})
                    QVERIFY(worst(colours->ofToken(token), mixed(colours->ground, sign, 0.13), 0.87) >= 5);
            }
        }
    }

    void wordsWithoutAColourAreClearOnAnyGround()
    {
        // A line that changed, on a dark red, while it is day.
        core::LookData look{};
        look.ground = 0xff7a2936;
        for (const Colours *colours : All)
            QVERIFY(contrast(drawn(RowLayout(rowWith(QStringLiteral("line"), look), Style::make(17, *colours))), QColor(0x7a2936)) >= 7);
    }

    void theSixteenAreReadable()
    {
        for (const Colours *colours : All) {
            int moved = 0;
            for (const QColor &colour : colours->sixteen) {
                const QColor seen = readable(colour, colours->ground, colours->solid);
                QVERIFY(worst(seen, colours->ground, colours->solid) >= 4.5);
                moved += seen != colour;
            }
            // Black at night, white by day.
            QCOMPARE(moved, 1);
        }
    }

    void aWeakColourMovesOnlyAsFarAsNeeded()
    {
        const Colours &night = Colours::of(Tint::Smoke, true);
        const QColor grey = readable(QColor(0x808080), night.ground, night.solid);
        const double reached = worst(grey, night.ground, night.solid);
        QVERIFY(reached >= 4.5 && reached < 4.7);
        // It keeps its kind: a dark red becomes a lighter red.
        const QColor red = readable(QColor(0x8b0000), night.ground, night.solid);
        QVERIFY(red.red() > red.green() && red.red() > red.blue());
        // On a middle grey, whichever way is shorter.
        QVERIFY(contrast(readable(QColor(0x909090), QColor(0x777777), 1), QColor(0x777777)) >= 4.5);
        // Where nothing is enough, the best there is.
        QCOMPARE(readable(QColor(0x909090), QColor(0x777777), 0.2), QColor(Qt::white));
    }

    void lettersAreReadableOnTheirOwnGround()
    {
        const Style style = Style::make(17);
        core::LookData look{};
        look.text = 0xFF555555;
        look.ground = 0xFF666666;
        QVERIFY(contrast(drawn(RowLayout(rowWith(QStringLiteral("abc"), look), style)), QColor(0x666666)) >= 4.5);
        look.ground = 0;
        QVERIFY(worst(drawn(RowLayout(rowWith(QStringLiteral("abc"), look), style)), style.colours.ground,
                      style.colours.solid) >= 4.5);
        look.dim = true;
        QVERIFY(worst(drawn(RowLayout(rowWith(QStringLiteral("abc"), look), style)), style.colours.ground,
                      style.colours.solid) >= 4.5);
    }

    void shapesKeepTheirColour()
    {
        // Pictures made of blocks, and signs that join two grounds.
        const Style style = Style::make(17);
        core::LookData look{};
        look.text = 0xFF555555;
        look.ground = 0xFF666666;
        QCOMPARE(RowLayout(rowWith(QStringLiteral("▀"), look), style).borders().constFirst().colour, QColor(0x555555));
        QCOMPARE(RowLayout(rowWith(QStringLiteral("\uE0B0"), look), style).borders().constFirst().colour, QColor(0x555555));
        // Those of this kind that a font draws.
        QCOMPARE(drawn(RowLayout(rowWith(QStringLiteral("\uE0C0"), look), style)), QColor(0x555555));
    }
};

QTEST_MAIN(ContrastTest)
#include "tst_contrast.moc"
