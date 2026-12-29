#include "schemes.h"

#include <QDir>
#include <QSettings>
#include <QStandardPaths>

#include <optional>

#include "contrast.h"

namespace {

constexpr const char *Own = "glass";

/// The cursor must be found on any ground.
constexpr double CursorContrast = 4.5;

/// Whether the words around a session can be read on a ground, by night or day.
std::optional<bool> nightOf(const QColor &ground)
{
    // From 1 for black to 21 for white.
    const double light = contrast(ground, Qt::black);
    if (light <= 1.9)
        return true;
    if (light >= 16)
        return false;
    return std::nullopt;
}

Colours made(const QColor &text, const QColor &ground, const QColor &cursor, const std::array<QColor, 16> &sixteen, bool night)
{
    const double solid = Colours::of(Tint::Smoke, night).solid;
    const QColor found = readable(cursor, ground, solid, CursorContrast);
    return {text, ground, solid, found, found, sixteen};
}

QList<Scheme> ready()
{
    const auto scheme = [](const char *value, const char *name, bool night, QRgb text, QRgb ground, QRgb cursor, const std::array<QRgb, 16> &sixteen) {
        std::array<QColor, 16> colours;
        std::ranges::transform(sixteen, colours.begin(), [](QRgb colour) { return QColor(colour); });
        return Scheme{QString::fromLatin1(value), QString::fromLatin1(name), made(QColor(text), QColor(ground), QColor(cursor), colours, night), night};
    };
    return {
        scheme("gruvbox", "Gruvbox", true, 0xebdbb2, 0x282828, 0xfabd2f,
               {0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0xa89984,
                0x928374, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0xebdbb2}),
        scheme("gruvbox", "Gruvbox", false, 0x3c3836, 0xfbf1c7, 0x076678,
               {0xfbf1c7, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0x7c6f64,
                0x928374, 0x9d0006, 0x79740e, 0xb57614, 0x076678, 0x8f3f71, 0x427b58, 0x3c3836}),
        scheme("solarized", "Solarized", true, 0x93a1a1, 0x002b36, 0x2aa198,
               {0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
                0x586e75, 0xcb4b16, 0x93a1a1, 0x839496, 0x6c71c4, 0x6c71c4, 0x93a1a1, 0xfdf6e3}),
        scheme("solarized", "Solarized", false, 0x586e75, 0xfdf6e3, 0x268bd2,
               {0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
                0x586e75, 0xcb4b16, 0x657b83, 0x839496, 0x6c71c4, 0x6c71c4, 0x586e75, 0xfdf6e3}),
        scheme("catppuccin", "Catppuccin", true, 0xcdd6f4, 0x1e1e2e, 0x89b4fa,
               {0x45475a, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xbac2de,
                0x585b70, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xa6adc8}),
        scheme("catppuccin", "Catppuccin", false, 0x4c4f69, 0xeff1f5, 0x1e66f5,
               {0x5c5f77, 0xd20f39, 0x40a02b, 0xdf8e1d, 0x1e66f5, 0xea76cb, 0x179299, 0xacb0be,
                0x6c6f85, 0xd20f39, 0x40a02b, 0xdf8e1d, 0x1e66f5, 0xea76cb, 0x179299, 0xbcc0cc}),
    };
}

/// A colour of a file, as red, green and blue.
QColor colourIn(const QSettings &file, const QString &part)
{
    const QStringList numbers = file.value(part + QStringLiteral("/Color")).toStringList();
    if (numbers.size() < 3)
        return {};
    std::array<int, 3> values{};
    for (qsizetype index = 0; index < 3; ++index) {
        bool good = false;
        values[static_cast<std::size_t>(index)] = numbers[index].trimmed().toInt(&good);
        if (!good || values[static_cast<std::size_t>(index)] < 0 || values[static_cast<std::size_t>(index)] > 255)
            return {};
    }
    return {values[0], values[1], values[2]};
}

std::optional<Scheme> ofKonsole(const QFileInfo &about)
{
    const QSettings file(about.filePath(), QSettings::IniFormat);
    const QColor text = colourIn(file, QStringLiteral("Foreground"));
    const QColor ground = colourIn(file, QStringLiteral("Background"));
    const std::optional<bool> night = ground.isValid() ? nightOf(ground) : std::nullopt;
    if (!text.isValid() || !night)
        return std::nullopt;
    std::array<QColor, 16> sixteen;
    for (std::size_t index = 0; index < sixteen.size(); ++index) {
        const QString part = QStringLiteral("Color%1%2").arg(index % 8).arg(index < 8 ? QString() : QStringLiteral("Intense"));
        sixteen[index] = colourIn(file, part);
        if (!sixteen[index].isValid())
            return std::nullopt;
    }
    // The group `General` has no name of its own for `QSettings`.
    QString name = file.value(QStringLiteral("Description")).toStringList().join(QStringLiteral(", ")).simplified();
    if (name.isEmpty())
        name = about.completeBaseName();
    return Scheme{about.fileName(), name.left(60), made(text, ground, text, sixteen, *night), *night};
}

} // namespace

QList<Scheme> Scheme::all()
{
    QList<Scheme> found = ready();
    QStringList known;
    const QStringList folders = QStandardPaths::locateAll(QStandardPaths::GenericDataLocation, QStringLiteral("konsole"), QStandardPaths::LocateDirectory);
    for (const QString &folder : folders) {
        const QFileInfoList files = QDir(folder).entryInfoList({QStringLiteral("*.colorscheme")}, QDir::Files | QDir::Readable, QDir::Name);
        for (const QFileInfo &file : files) {
            // One's own come first and stand before those of the computer.
            if (known.contains(file.fileName()) || file.size() > 100'000)
                continue;
            known += file.fileName();
            if (const std::optional<Scheme> scheme = ofKonsole(file))
                found += *scheme;
        }
    }
    return found;
}

Colours Scheme::of(const QString &value, Tint tint, bool night)
{
    if (value != QLatin1StringView(Own)) {
        for (const Scheme &scheme : all()) {
            if (scheme.value == value && scheme.night == night)
                return scheme.colours;
        }
    }
    return Colours::of(tint, night);
}
