#include "microphone.h"

#include <condition_variable>
#include <mutex>
#include <system_error>
#include <thread>
#include <utility>

// Of all it can do, only this is needed. It looks for the sound system while it
// runs, so the program starts without one, too.
#define MA_NO_DECODING
#define MA_NO_ENCODING
#define MA_NO_GENERATION
#define MA_NO_RESOURCE_MANAGER
#define MA_NO_NODE_GRAPH
#define MA_NO_ENGINE
#define MA_ENABLE_ONLY_SPECIFIC_BACKENDS
#ifdef _WIN32
#define MA_ENABLE_WASAPI
#else
#define MA_ENABLE_PULSEAUDIO
#define MA_ENABLE_ALSA
#endif
#define MINIAUDIO_IMPLEMENTATION
#include <miniaudio.h>

struct Microphone::Shared
{
    std::mutex mutex;
    std::condition_variable changed;
    std::vector<float> sound;
    Fault fault = Fault::None;
    bool over = false;

    void fail(Fault why)
    {
        const std::lock_guard lock(mutex);
        if (!over && fault == Fault::None)
            fault = why;
        changed.notify_all();
    }
};

namespace {

constexpr ma_uint32 Rate = 16000;

Sound::Fault faultOf(ma_result result)
{
    return result == MA_ACCESS_DENIED ? Sound::Fault::Forbidden : Sound::Fault::Missing;
}

} // namespace

void Microphone::listen(const std::shared_ptr<Shared> &shared)
{
    ma_context_config surroundings = ma_context_config_init();
    surroundings.pulse.pApplicationName = "Seaglass";
    ma_context context;
    if (const ma_result result = ma_context_init(nullptr, 0, &surroundings, &context); result != MA_SUCCESS)
        return shared->fail(faultOf(result));

    ma_device_config wish = ma_device_config_init(ma_device_type_capture);
    wish.capture.format = ma_format_f32;
    wish.capture.channels = 1;
    wish.sampleRate = Rate;
    wish.periodSizeInMilliseconds = 20;
    wish.pulse.pStreamNameCapture = "Voice typing";
    wish.pUserData = shared.get();
    wish.dataCallback = [](ma_device *device, void *, const void *heard, ma_uint32 count) {
        auto &to = *static_cast<Shared *>(device->pUserData);
        const auto *values = static_cast<const float *>(heard);
        const std::lock_guard lock(to.mutex);
        to.sound.insert(to.sound.end(), values, values + count);
    };
    wish.notificationCallback = [](const ma_device_notification *news) {
        if (news->type == ma_device_notification_type_stopped)
            static_cast<Shared *>(news->pDevice->pUserData)->fail(Fault::Lost);
    };
    ma_device device;
    ma_result result = ma_device_init(&context, &wish, &device);
    if (result == MA_SUCCESS) {
        result = ma_device_start(&device);
        if (result == MA_SUCCESS) {
            std::unique_lock lock(shared->mutex);
            shared->changed.wait(lock, [&] { return shared->over || shared->fault != Fault::None; });
        }
        ma_device_uninit(&device);
    }
    if (result != MA_SUCCESS)
        shared->fail(faultOf(result));
    ma_context_uninit(&context);
}

Microphone::Microphone()
    : m_shared(std::make_shared<Shared>())
{
    try {
        // A sound system that hangs must not hold up the window, so nobody ever
        // waits for this one.
        std::thread([shared = m_shared] { listen(shared); }).detach();
    } catch (const std::system_error &) {
        m_shared->fail(Fault::Missing);
    }
}

Microphone::~Microphone()
{
    const std::lock_guard lock(m_shared->mutex);
    m_shared->over = true;
    m_shared->changed.notify_all();
}

std::vector<float> Microphone::take()
{
    const std::lock_guard lock(m_shared->mutex);
    return std::exchange(m_shared->sound, {});
}

Sound::Fault Microphone::fault() const
{
    const std::lock_guard lock(m_shared->mutex);
    return m_shared->fault;
}
