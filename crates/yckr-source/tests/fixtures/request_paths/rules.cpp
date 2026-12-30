class RequestPathRules {
public:
    static std::string decoded(const std::string& hexadecimal) {
        std::string text;
        for (std::size_t at = 0; at < hexadecimal.size(); at += 2) {
            text += static_cast<char>(std::stoi(hexadecimal.substr(at, 2), nullptr, 16));
        }
        return text;
    }

    static std::string written(const std::string& text) {
        try {
            return yckr::http::TacBrowserRequest::segment(text);
        } catch (const yckr::http::HttpRequestException&) {
            return "refused";
        }
    }

    static void check(const std::string& text, const std::string& expected) {
        std::string answer = written(text);
        if (answer != expected) {
            throw std::runtime_error(text + ": " + answer);
        }
    }

    static int run() {
        std::ifstream table("table.txt");
        std::string line;
        int count = 0;
        while (std::getline(table, line)) {
            std::size_t first = line.find('\t');
            std::size_t second = line.find('\t', first + 1);
            std::string expected = line.substr(second + 1);
            check(decoded(line.substr(first + 1, second - first - 1)), expected == "refused" ? expected : decoded(expected));
            count += 1;
        }
        for (const char* text : {"\xff", "\xc0\xaf", "\xed\xa0\x80", "\xf4\x90\x80\x80", "\xe2\x82"}) {
            check(text, "refused");
        }
        std::cout << "request path rules passed: " << count << std::endl;
        return 0;
    }
};

int main() {
    return RequestPathRules::run();
}
