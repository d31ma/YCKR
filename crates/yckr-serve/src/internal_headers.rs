use axum::http::header::{CONNECTION, CONTENT_LENGTH, TRANSFER_ENCODING};
use axum::http::{HeaderMap, HeaderName};

pub struct InternalHeaders;

impl InternalHeaders {
    pub const BACKEND_CALL: &'static str = "x-yckr-backend-call";
    pub const STATUS: &'static str = "x-yckr-status";
    pub const RESPONSE_PREFIX: &'static str = "x-yckr-response-";
    pub const SHARED_PATH: &'static str = "x-yckr-shared-path";
    pub const HEADER_LIST: &'static str = "x-yckr-header-list";
    pub const FRAMING_PREFIX: &'static str = "x-yckr-framing-";
    const FRAMING: [HeaderName; 2] = [CONTENT_LENGTH, TRANSFER_ENCODING];
    const HOPS: [HeaderName; 2] = [CONNECTION, HeaderName::from_static("keep-alive")];

    pub fn remove_from(headers: &mut HeaderMap) {
        let response_names = Self::response_names(headers);
        headers.remove(Self::BACKEND_CALL);
        headers.remove(Self::STATUS);
        headers.remove(Self::SHARED_PATH);
        headers.remove(Self::HEADER_LIST);
        Self::remove_all(headers, response_names);
    }

    pub fn remove_from_answer(headers: &mut HeaderMap) {
        headers.remove(Self::HEADER_LIST);
    }

    pub fn hidden_framing(headers: &mut HeaderMap) -> HeaderMap {
        Self::hidden(headers, Self::FRAMING)
    }

    pub fn restore_framing(headers: &mut HeaderMap) {
        Self::restore(headers, Self::FRAMING);
    }

    pub fn hidden_hops(headers: &mut HeaderMap) -> HeaderMap {
        Self::hidden(headers, Self::HOPS)
    }

    pub fn restore_hops(headers: &mut HeaderMap) {
        Self::restore_each_hidden(headers, Self::HOPS);
    }

    fn hidden(headers: &mut HeaderMap, names: [HeaderName; 2]) -> HeaderMap {
        let mut hidden = HeaderMap::new();
        for name in names {
            let prefixed = Self::request_name(&name);
            Self::move_values(headers, &name, &mut hidden, &prefixed);
        }
        hidden
    }

    fn restore(headers: &mut HeaderMap, names: [HeaderName; 2]) {
        let mut restored = HeaderMap::new();
        for name in names {
            headers.remove(&name);
            let prefixed = Self::request_name(&name);
            Self::move_values(headers, &prefixed, &mut restored, &name);
        }
        headers.extend(restored);
    }

    fn restore_each_hidden(headers: &mut HeaderMap, names: [HeaderName; 2]) {
        for name in names {
            Self::restore_when_hidden(headers, &name);
        }
    }

    fn restore_when_hidden(headers: &mut HeaderMap, name: &HeaderName) {
        let prefixed = Self::request_name(name);
        if !headers.contains_key(&prefixed) {
            return;
        }
        headers.remove(name);
        let mut restored = HeaderMap::new();
        Self::move_values(headers, &prefixed, &mut restored, name);
        headers.extend(restored);
    }

    fn request_name(name: &HeaderName) -> HeaderName {
        HeaderName::try_from(format!("{}{name}", Self::FRAMING_PREFIX))
            .unwrap_or_else(|_| name.clone())
    }

    fn move_values(
        from: &mut HeaderMap,
        name: &HeaderName,
        to: &mut HeaderMap,
        as_name: &HeaderName,
    ) {
        for value in from.get_all(name) {
            to.append(as_name.clone(), value.clone());
        }
        from.remove(name);
    }

    fn response_names(headers: &HeaderMap) -> Vec<HeaderName> {
        headers
            .keys()
            .filter(|name| Self::is_prefixed(name.as_str()))
            .cloned()
            .collect()
    }

    fn is_prefixed(name: &str) -> bool {
        [Self::RESPONSE_PREFIX, Self::FRAMING_PREFIX]
            .iter()
            .any(|prefix| name.starts_with(prefix))
    }

    fn remove_all(headers: &mut HeaderMap, names: Vec<HeaderName>) {
        for name in names {
            headers.remove(name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::InternalHeaders;
    use axum::http::{HeaderMap, HeaderValue};

    #[test]
    fn the_internal_headers_go_and_every_other_header_stays() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-yckr-backend-call",
            HeaderValue::from_static("middleware-before"),
        );
        headers.insert("x-yckr-status", HeaderValue::from_static("204"));
        headers.insert("x-yckr-shared-path", HeaderValue::from_static("1"));
        headers.insert("x-yckr-header-list", HeaderValue::from_static("[]"));
        headers.insert(
            "x-yckr-framing-content-length",
            HeaderValue::from_static("5"),
        );
        headers.append(
            "x-yckr-response-x-after",
            HeaderValue::from_static("forged"),
        );
        headers.append(
            "x-yckr-response-x-after",
            HeaderValue::from_static("again"),
        );
        headers.insert("x-yckr-request-id", HeaderValue::from_static("kept"));
        headers.insert("accept", HeaderValue::from_static("application/json"));
        InternalHeaders::remove_from(&mut headers);
        let mut names: Vec<&str> = headers.keys().map(axum::http::HeaderName::as_str).collect();
        names.sort_unstable();
        assert_eq!(names, ["accept", "x-yckr-request-id"]);
    }

    #[test]
    fn hidden_framing_headers_come_back_in_place_of_the_wire_ones() {
        let mut sent = HeaderMap::new();
        sent.insert("content-length", HeaderValue::from_static("5"));
        sent.insert("accept", HeaderValue::from_static("text/html"));
        let hidden = InternalHeaders::hidden_framing(&mut sent);
        assert_eq!(sent.get("content-length"), None);
        let mut arrived = sent;
        arrived.insert("content-length", HeaderValue::from_static("0"));
        arrived.extend(hidden);
        InternalHeaders::restore_framing(&mut arrived);
        assert_eq!(
            arrived.get("content-length"),
            Some(&HeaderValue::from_static("5"))
        );
        assert_eq!(arrived.get("x-yckr-framing-content-length"), None);
        assert_eq!(arrived.get("transfer-encoding"), None);
        assert_eq!(arrived.len(), 2);
    }

    #[test]
    fn hidden_hop_headers_come_back_on_the_backend_side() {
        let mut sent = HeaderMap::new();
        sent.insert("connection", HeaderValue::from_static("close"));
        sent.insert("keep-alive", HeaderValue::from_static("timeout=5"));
        sent.insert("accept", HeaderValue::from_static("text/html"));
        let hidden = InternalHeaders::hidden_hops(&mut sent);
        assert_eq!(sent.get("connection"), None);
        assert_eq!(sent.get("keep-alive"), None);
        let mut arrived = sent;
        arrived.extend(hidden);
        InternalHeaders::restore_hops(&mut arrived);
        assert_eq!(
            arrived.get("connection"),
            Some(&HeaderValue::from_static("close"))
        );
        assert_eq!(
            arrived.get("keep-alive"),
            Some(&HeaderValue::from_static("timeout=5"))
        );
        assert_eq!(arrived.get("x-yckr-framing-connection"), None);
        assert_eq!(arrived.len(), 3);
    }

    #[test]
    fn a_wire_upgrade_connection_header_stays_when_nothing_was_hidden() {
        let mut arrived = HeaderMap::new();
        arrived.insert("connection", HeaderValue::from_static("upgrade"));
        arrived.insert("upgrade", HeaderValue::from_static("websocket"));
        InternalHeaders::restore_hops(&mut arrived);
        assert_eq!(
            arrived.get("connection"),
            Some(&HeaderValue::from_static("upgrade"))
        );
        assert_eq!(arrived.len(), 2);
    }
}
