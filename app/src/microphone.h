#pragma once

#include <memory>
#include <vector>

/// Where sound comes from: 16000 values a second, of one ear.
class Sound
{
public:
    enum class Fault {
        None,
        /// There is no microphone.
        Missing,
        /// The system doesn't let the program hear it.
        Forbidden,
        /// It was taken away meanwhile.
        Lost,
    };

    Sound() = default;
    Sound(const Sound &) = delete;
    Sound &operator=(const Sound &) = delete;
    virtual ~Sound() = default;

    /// What came since the last time.
    virtual std::vector<float> take() = 0;
    virtual Fault fault() const = 0;
};

/// The microphone that the desktop has chosen. It listens from the beginning of
/// this to its end. Opening it takes a moment, for which nobody waits.
class Microphone : public Sound
{
public:
    Microphone();
    ~Microphone() override;

    std::vector<float> take() override;
    Fault fault() const override;

private:
    struct Shared;
    static void listen(const std::shared_ptr<Shared> &shared);

    std::shared_ptr<Shared> m_shared;
};
