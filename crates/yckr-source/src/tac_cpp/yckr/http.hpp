namespace yckr {

class TacCall {
public:
    bool publicRead = false;
    bool revalidate = false;
};

}

namespace yckr::http {

class HttpMethod {
public:
    static const HttpMethod Get;
    static const HttpMethod Post;
    static const HttpMethod Put;
    static const HttpMethod Patch;
    static const HttpMethod Delete;
    static const HttpMethod Head;

    explicit HttpMethod(std::string method) : method(std::move(method)) {}

    const std::string& toString() const {
        return method;
    }

    bool operator==(const HttpMethod& other) const {
        return method == other.method;
    }

private:
    std::string method;
};

inline const HttpMethod HttpMethod::Get{"GET"};
inline const HttpMethod HttpMethod::Post{"POST"};
inline const HttpMethod HttpMethod::Put{"PUT"};
inline const HttpMethod HttpMethod::Patch{"PATCH"};
inline const HttpMethod HttpMethod::Delete{"DELETE"};
inline const HttpMethod HttpMethod::Head{"HEAD"};

}

namespace yckr::http {

enum class HttpStatusCode : int {
    OK = 200,
    Created = 201,
    Accepted = 202,
    NoContent = 204,
    BadRequest = 400,
    Unauthorized = 401,
    Forbidden = 403,
    NotFound = 404,
    Conflict = 409,
    UnprocessableEntity = 422,
    InternalServerError = 500,
};

}

namespace yckr::http {

class HttpRequestException : public TacCodedError {
public:
    static constexpr const char* HTTP_STATUS = "HTTP_STATUS";
    static constexpr const char* FAILED = "The HTTP request failed.";

    explicit HttpRequestException(const std::string& code)
        : TacCodedError("The browser HTTP request failed: " + code + ".", code) {}

    HttpRequestException(const std::string& code, const std::string& message) : TacCodedError(message, code) {}

    HttpRequestException(int status, std::optional<json::JsonNode> body)
        : HttpRequestException(HTTP_STATUS, FAILED, status, std::move(body)) {}

    HttpRequestException(const std::string& code, const std::string& message, int status, std::optional<json::JsonNode> body)
        : TacCodedError(message, code), status(status), body(std::move(body)) {}

    int statusCode() const {
        return status;
    }

    const std::optional<json::JsonNode>& content() const {
        return body;
    }

    template <typename T>
    std::optional<T> readBodyFromJson() const {
        return body.has_value() ? decoded<T>(*body) : std::nullopt;
    }

private:
    int status = 0;
    std::optional<json::JsonNode> body;

    template <typename T>
    static std::optional<T> decoded(const json::JsonNode& value) {
        try {
            return json::JsonSerializer::deserialize<T>(value);
        } catch (const std::exception&) {
            return std::nullopt;
        }
    }
};

}

namespace yckr::http {

class HttpContent {
public:
    HttpContent() = default;

    explicit HttpContent(std::string json) : json(std::move(json)) {}

    std::string readAsString() const {
        return json;
    }

    template <typename T>
    T readFromJson() const {
        return json::JsonSerializer::deserialize<T>(json);
    }

private:
    std::string json = "null";
};

class StringContent : public HttpContent {
public:
    explicit StringContent(std::string json) : HttpContent(std::move(json)) {}
};

class JsonContent {
public:
    template <typename T>
    static HttpContent create(const T& value) {
        return HttpContent(json::JsonSerializer::serialize(value));
    }
};

}

namespace yckr::http {

class HttpHeaders {
public:
    void add(const std::string& name, const std::string& value) {
        values[name] = value;
    }

    bool contains(const std::string& name) const {
        return values.count(name) > 0;
    }

    std::optional<std::string> get(const std::string& name) const {
        for (const auto& [written, value] : values) {
            if (sameName(written, name)) {
                return value;
            }
        }
        return std::nullopt;
    }

    const std::map<std::string, std::string>& all() const {
        return values;
    }

private:
    std::map<std::string, std::string> values;

    static bool sameName(const std::string& left, const std::string& right) {
        return std::equal(left.begin(), left.end(), right.begin(), right.end(), [](char first, char second) {
            return std::tolower(static_cast<unsigned char>(first)) == std::tolower(static_cast<unsigned char>(second));
        });
    }
};

}

namespace yckr::http {

class HttpRequestMessage {
public:
    HttpMethod method;
    std::string requestUri;
    HttpHeaders headers;
    std::optional<HttpContent> content;

    HttpRequestMessage(HttpMethod method, std::string requestUri)
        : method(std::move(method)), requestUri(std::move(requestUri)) {}
};

class HttpResponseMessage {
public:
    HttpStatusCode statusCode = HttpStatusCode::OK;
    std::string reasonPhrase = "OK";
    HttpHeaders headers;
    HttpContent content;

    bool isSuccessStatusCode() const {
        int code = static_cast<int>(statusCode);
        return code >= 200 && code < 300;
    }

    HttpResponseMessage& ensureSuccessStatusCode() {
        if (!isSuccessStatusCode()) {
            throw HttpRequestException("HTTP_STATUS");
        }
        return *this;
    }
};

}
namespace yckr::http {

class TacBrowserRequest {
public:
    static constexpr double DEADLINE_MILLISECONDS = 30000;
    static constexpr int MOST_RESPONSE_BYTES = 1048576;
    static constexpr std::size_t MOST_VALUE_BYTES = 256;

    static std::string text(const HttpRequestMessage& request, const TacCall& call = TacCall()) {
        std::size_t mark = request.requestUri.find('?');
        json::JsonObject sent;
        sent["method"] = request.method.toString();
        sent["path"] = request.requestUri.substr(0, mark);
        sent["query"] = query(mark == std::string::npos ? std::string() : request.requestUri.substr(mark + 1));
        sent["headers"] = headers(request.headers);
        sent["redirect"] = "error";
        sent["credentials"] = "omit";
        sent["deadline"] = std::floor(TacHost::epochMilliseconds() + DEADLINE_MILLISECONDS);
        sent["maxResponseBytes"] = MOST_RESPONSE_BYTES;
        sent["publicRead"] = call.publicRead;
        sent["revalidate"] = call.revalidate;
        if (request.content.has_value()) {
            sent["body"] = json::JsonNode::parse(request.content->readAsString());
        }
        return sent.toJsonString();
    }

    static HttpResponseMessage response(const std::string& answer) {
        json::JsonNode settled = json::JsonNode::parse(answer);
        if (settled.containsKey("error")) {
            throw failure(settled["error"]);
        }
        HttpResponseMessage response;
        response.content = HttpContent(settled["value"].toJsonString());
        return response;
    }

    static HttpRequestException failure(const json::JsonNode& error) {
        bool named = error.getValueKind() == json::JsonValueKind::Object && error.containsKey("code");
        std::string code = named ? error["code"].getValue<std::string>() : "HTTP_NETWORK";
        HttpRequestException plain(code);
        return HttpRequestException(code, plain.what(), status(error), body(error));
    }

    static int status(const json::JsonNode& error) {
        bool numbered = error.getValueKind() == json::JsonValueKind::Object && error.containsKey("status") && error["status"].getValueKind() == json::JsonValueKind::Number;
        return numbered ? static_cast<int>(error["status"].getValue<double>()) : 0;
    }

    static std::optional<json::JsonNode> body(const json::JsonNode& error) {
        bool present = error.getValueKind() == json::JsonValueKind::Object && error.containsKey("body");
        return present ? std::optional<json::JsonNode>(error["body"]) : std::nullopt;
    }

    static std::string segment(const std::string& value) {
        bool dots = value == "." || value == "..";
        if (value.empty() || value.size() > MOST_VALUE_BYTES || dots || holdsRefusedByte(value) || !isUnicode(value)) {
            throw HttpRequestException("HTTP_ORIGIN");
        }
        std::string written;
        for (char current : value) {
            written += writtenByte(static_cast<unsigned char>(current));
        }
        return written;
    }

    template <typename T>
    static std::string segment(const T& value) {
        return segment(text(value));
    }

    template <typename T>
    static std::string text(const T& value) {
        json::JsonNode node = json::JsonSerializer::serializeToNode(value);
        bool written = node.getValueKind() == json::JsonValueKind::String;
        return written ? node.getValue<std::string>() : node.toJsonString();
    }

    static std::string text(const char* value) {
        return std::string(value);
    }

    template <typename T>
    static void addQuery(HttpRequestMessage& request, const std::string& key, const T& value) {
        bool first = request.requestUri.find('?') == std::string::npos;
        request.requestUri += (first ? "?" : "&") + key + "=" + text(value);
    }

private:
    static bool holdsRefusedByte(const std::string& value) {
        return std::any_of(value.begin(), value.end(), [](unsigned char current) {
            return current < 0x20 || current == 0x7F || current == '/' || current == '\\';
        });
    }

    static std::string writtenByte(unsigned char current) {
        static constexpr char DIGITS[] = "0123456789ABCDEF";
        bool letter = (current >= 'a' && current <= 'z') || (current >= 'A' && current <= 'Z');
        bool mark = current == '-' || current == '.' || current == '_' || current == '~';
        if (letter || mark || (current >= '0' && current <= '9')) {
            return std::string(1, static_cast<char>(current));
        }
        return {'%', DIGITS[current >> 4], DIGITS[current & 15]};
    }

    static bool isUnicode(const std::string& value) {
        std::size_t at = 0;
        while (at < value.size()) {
            std::size_t length = characterBytes(value, at);
            if (length == 0) {
                return false;
            }
            at += length;
        }
        return true;
    }

    static std::size_t characterBytes(const std::string& value, std::size_t at) {
        unsigned char lead = static_cast<unsigned char>(value[at]);
        std::size_t length = lead < 0x80 ? 1 : lead < 0xC2 ? 0 : lead < 0xE0 ? 2 : lead < 0xF0 ? 3 : lead < 0xF5 ? 4 : 0;
        bool complete = length > 0 && at + length <= value.size();
        return complete && holdsFollowers(value.substr(at, length)) ? length : 0;
    }

    static bool holdsFollowers(const std::string& character) {
        bool following = std::all_of(character.begin() + 1, character.end(), [](unsigned char current) {
            return (current & 0xC0) == 0x80;
        });
        return following && holdsPlainSecond(character);
    }

    static bool holdsPlainSecond(const std::string& character) {
        unsigned char lead = static_cast<unsigned char>(character[0]);
        unsigned char second = character.size() > 1 ? static_cast<unsigned char>(character[1]) : 0;
        bool tooLong = (lead == 0xE0 && second < 0xA0) || (lead == 0xF0 && second < 0x90);
        bool outside = (lead == 0xED && second > 0x9F) || (lead == 0xF4 && second > 0x8F);
        return !tooLong && !outside;
    }

    static json::JsonNode query(const std::string& written) {
        json::JsonObject values;
        std::size_t start = 0;
        while (start < written.size()) {
            std::size_t end = written.find('&', start);
            std::string pair = written.substr(start, end == std::string::npos ? std::string::npos : end - start);
            std::size_t equals = pair.find('=');
            values[pair.substr(0, equals)] = equals == std::string::npos ? std::string() : pair.substr(equals + 1);
            start = end == std::string::npos ? written.size() : end + 1;
        }
        return values;
    }

    static json::JsonNode headers(const HttpHeaders& written) {
        json::JsonObject values;
        for (const auto& [name, value] : written.all()) {
            values[name] = value;
        }
        return values;
    }
};

}

