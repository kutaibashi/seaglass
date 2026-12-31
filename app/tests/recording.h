#pragma once

#include <QFile>

#include <algorithm>
#include <vector>

#include "voice.h"

/// Plays a recording ten times as fast as it was spoken, and then the quiet
/// of a room.
class Recording : public Sound
{
public:
    explicit Recording(std::vector<float> sound)
        : m_sound(std::move(sound))
    {
        ++begun;
        ++open;
        played = false;
    }
    ~Recording() override { --open; }

    std::vector<float> take() override
    {
        constexpr std::size_t Piece = 16000 / 25 * 10;
        if (m_at >= m_sound.size()) {
            played = true;
            std::vector<float> quiet(Piece / 10);
            for (std::size_t i = 0; i < quiet.size(); ++i)
                quiet[i] = i % 2 ? 0.001F : -0.001F;
            return quiet;
        }
        const auto from = m_sound.begin() + static_cast<std::ptrdiff_t>(m_at);
        const std::size_t count = std::min(Piece, m_sound.size() - m_at);
        m_at += count;
        return {from, from + static_cast<std::ptrdiff_t>(count)};
    }
    Fault fault() const override { return Fault::None; }

    static inline int begun = 0;
    static inline int open = 0;
    static inline bool played = false;

private:
    std::vector<float> m_sound;
    std::size_t m_at = 0;
};

inline std::vector<float> recorded(const char *name)
{
    QFile file(QStringLiteral(SPEECH "/") + QLatin1StringView(name));
    if (!file.open(QFile::ReadOnly))
        return {};
    const QByteArray bytes = file.readAll().mid(44);
    const auto *values = reinterpret_cast<const qint16 *>(bytes.constData());
    std::vector<float> sound(static_cast<std::size_t>(bytes.size()) / 2);
    std::transform(values, values + sound.size(), sound.begin(), [](qint16 value) { return static_cast<float>(value) / 32768.0F; });
    return sound;
}
