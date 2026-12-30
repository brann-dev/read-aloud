// The little that Read Aloud needs of audio.cpp and its C interface does not have. It is compiled
// into audio.cpp's library by scripts/build-voices.mjs, and called by crates/helper/src/engine.
//
// The names begin with audiocpp_ because the library shows no others.

#include "audiocpp.h"
#include "engine/framework/core/backend.h"

#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <stdexcept>

#if defined(_WIN32)
#include <io.h>
#else
#include <unistd.h>
#endif

extern "C" {

// Is given a stretch of sound as soon as it is made: mono, `rate` samples a second. Not 0 to go on,
// 0 to have the reading broken off there.
typedef int (*audiocpp_ours_heard)(void * who, const float * samples, size_t count, int rate);

struct audiocpp_ours_listener {
    audiocpp_ours_heard heard;
    void * who;
};

// Is told of one card that the voices can be made on. `kind` is ggml's word: GPU, or IGPU for one that
// is a part of the processor and has no memory of its own. The two sizes are bytes, or -1.
typedef void (*audiocpp_ours_card)(void * who, const char * backend, int index, const char * name,
                                   const char * kind, int64_t memory, int64_t free_memory);

}

namespace {

// audio.cpp can break off a reading that is made whole, and not one that is handed over as it is made.
// Where it hands something over it stands between two steps of its work, and whatever is thrown there
// ends the reading, leaves the session as it was before, and becomes a status of the C interface.
void on_event(const audiocpp_event * event, void * user_data) {
    const auto * listener = static_cast<const audiocpp_ours_listener *>(user_data);
    const float * samples = nullptr;
    size_t frames = 0;
    int rate = 0;
    int channels = 0;
    if (audiocpp_result_audio(audiocpp_event_as_result(event), &samples, &frames, &rate, &channels) != AUDIOCPP_OK) {
        return;
    }
    if (channels != 1) throw std::runtime_error("the sound is not mono");
    if (listener->heard(listener->who, samples, frames, rate) == 0) throw std::runtime_error("broken off");
}

}  // namespace

extern "C" {

// Has the listener told of every stretch of sound of the session, which has to be a streaming one.
// The listener has to stay where it is for as long as the session speaks.
AUDIOCPP_API audiocpp_status audiocpp_ours_listen(audiocpp_session * session, const audiocpp_ours_listener * listener) {
    return audiocpp_stream_set_event_callback(session, on_event, const_cast<audiocpp_ours_listener *>(listener));
}

// Tells of every card, in the order of the numbers that a session is made with. 0 when that could not
// be found out.
AUDIOCPP_API int audiocpp_ours_cards(audiocpp_ours_card each, void * who) {
    // The parts for the cards and the processors lie beside the library, and it looks for them there only
    // when a registry is made. Asked for the cards before that, ggml would look somewhere else, once.
    audiocpp_registry * registry = nullptr;
    if (audiocpp_registry_create(nullptr, &registry) != AUDIOCPP_OK) return 0;
    audiocpp_registry_free(registry);
    try {
        for (const auto & device : engine::core::list_backend_devices(true)) {
            if (device.type != "GPU" && device.type != "IGPU") continue;
            const auto & memory = device.memory;
            each(who, device.backend_option.c_str(), device.index, device.name.c_str(), device.type.c_str(),
                 memory.available ? static_cast<int64_t>(memory.total_bytes) : -1,
                 memory.available ? static_cast<int64_t>(memory.free_bytes) : -1);
        }
        return 1;
    } catch (...) {
        return 0;
    }
}

// From now on, whatever the library or a driver prints goes to standard error: standard output is what
// the helper talks to the app over. It keeps a handle of its own to it, taken before this.
AUDIOCPP_API void audiocpp_ours_print_to_stderr(void) {
    std::fflush(stdout);
#if defined(_WIN32)
    _dup2(_fileno(stderr), _fileno(stdout));
#else
    dup2(STDERR_FILENO, STDOUT_FILENO);
#endif
}

// Ends the program at once, whatever its threads are at: no destructors, which would wait for the card
// or take away under a driver's thread what it still uses.
AUDIOCPP_API void audiocpp_ours_leave(int code) {
    std::_Exit(code);
}

}
