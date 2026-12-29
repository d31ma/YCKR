#include <chrono>
#include <filesystem>
#include <fstream>

namespace yckr {

class JobProgress {
public:
    static void report(std::uint64_t done, std::uint64_t total, const std::string& unit, const std::string& note) {
        if (!yon::YonJob::active()) {
            return;
        }
        std::filesystem::path path = yon::YonJob::progress();
        if (done < total && isFresh(path)) {
            return;
        }
        replace(path, text(done, total, unit, note));
    }

    static std::string jobId() {
        return yon::YonJob::id();
    }

    static bool stopped() {
        return yon::YonJob::stopped();
    }

private:
    static constexpr std::chrono::milliseconds SHORTEST_WAIT{250};

    static bool isFresh(const std::filesystem::path& path) {
        std::error_code failure;
        std::filesystem::file_time_type written = std::filesystem::last_write_time(path, failure);
        return !failure && std::filesystem::file_time_type::clock::now() - written < SHORTEST_WAIT;
    }

    static std::string text(std::uint64_t done, std::uint64_t total, const std::string& unit, const std::string& note) {
        json::JsonObject progress;
        progress["done"] = done;
        progress["total"] = total;
        progress["unit"] = yon::YonText::repaired(unit);
        if (!note.empty()) {
            progress["text"] = yon::YonText::repaired(note);
        }
        return progress.toJsonString();
    }

    static void replace(const std::filesystem::path& path, const std::string& progress) {
        std::filesystem::path next = path;
        next += ".next";
        write(next, progress);
        std::filesystem::rename(next, path);
    }

    static void write(const std::filesystem::path& path, const std::string& progress) {
        std::ofstream file;
        file.exceptions(std::ios::failbit | std::ios::badbit);
        file.open(path, std::ios::binary | std::ios::trunc);
        std::filesystem::permissions(path, std::filesystem::perms::owner_read | std::filesystem::perms::owner_write);
        file << progress;
        file.close();
    }
};

}

using yckr::JobProgress;
