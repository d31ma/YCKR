#include <cstdlib>
#include <filesystem>

namespace yckr::yon {

class YonJob {
public:
    static void begin(const std::string& requestId) {
        received() = requestId;
    }

    static bool active() {
        return !progress().empty();
    }

    static std::string id() {
        return active() ? received() : std::string();
    }

    static bool stopped() {
        std::error_code failure;
        return active() && std::filesystem::exists(stop(), failure);
    }

    static std::filesystem::path progress() {
        const char* named = std::getenv("KYCKR_JOB_PROGRESS");
        return named == nullptr ? std::filesystem::path() : std::filesystem::path(named);
    }

private:
    static std::filesystem::path stop() {
        std::filesystem::path path = progress();
        path += ".stop";
        return path;
    }

    static std::string& received() {
        static std::string requestId;
        return requestId;
    }
};

}
