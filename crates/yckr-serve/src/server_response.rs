use crate::header_names::HeaderNames;
use axum::Router;
use axum::body::{Body, HttpBody as _};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_LENGTH, CONTENT_TYPE, HeaderValue, REFERRER_POLICY, RETRY_AFTER,
    X_CONTENT_TYPE_OPTIONS,
};
use axum::http::response::Builder;
use axum::http::{Response, StatusCode};
use base64::Engine as _;
use tokio_util::io::ReaderStream;
use tower_http::set_header::SetResponseHeaderLayer;
use yckr_contracts::{HandlerBody, HandlerBodyEncoding, HandlerHeaders, HandlerResponse};
use yckr_core::failure::Failure;

pub struct ServerResponse;

impl ServerResponse {
    const FRAMING_HEADERS: [&'static str; 3] =
        ["content-length", "transfer-encoding", "connection"];
    const STATUS_BY_CODE: [(u16, StatusCode); 2] = [
        (2111, StatusCode::SERVICE_UNAVAILABLE),
        (2110, StatusCode::GATEWAY_TIMEOUT),
    ];
    const WITHOUT_LENGTH: [StatusCode; 2] = [StatusCode::NO_CONTENT, StatusCode::NOT_MODIFIED];
    const RETRY_AFTER_SECONDS: &'static str = "1";

    pub fn text(status: StatusCode, message: &str) -> Response<Body> {
        Response::builder()
            .status(status)
            .header(CONTENT_TYPE, "text/plain; charset=utf-8")
            .body(Body::from(String::from(message)))
            .unwrap_or_else(|_| Response::new(Body::empty()))
    }

    #[must_use]
    pub fn failure_answer(kind: &str, request_id: &str, failure: &Failure) -> Response<Body> {
        let status = Self::failure_status(failure);
        let mut response = Self::text(status, &format!("{kind} failed. Reference: {request_id}."));
        Self::insert_request_id(&mut response, request_id);
        Self::insert_retry_after(&mut response, status);
        response
    }

    fn failure_status(failure: &Failure) -> StatusCode {
        let codes: Vec<u16> = failure
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.code.number())
            .collect();
        Self::STATUS_BY_CODE
            .iter()
            .find(|(code, _)| codes.contains(code))
            .map_or(StatusCode::INTERNAL_SERVER_ERROR, |(_, status)| *status)
    }

    fn insert_retry_after(response: &mut Response<Body>, status: StatusCode) {
        if status == StatusCode::SERVICE_UNAVAILABLE {
            response.headers_mut().insert(
                RETRY_AFTER,
                HeaderValue::from_static(Self::RETRY_AFTER_SECONDS),
            );
        }
    }

    pub fn insert_request_id(response: &mut Response<Body>, request_id: &str) {
        Self::insert_request_id_value(response, HeaderValue::from_str(request_id).ok());
    }

    #[must_use]
    pub fn from_handler(response: HandlerResponse) -> Response<Body> {
        Self::readable_answer(response).unwrap_or_else(Self::invalid_handler_answer)
    }

    fn readable_answer(response: HandlerResponse) -> Option<Response<Body>> {
        let status =
            StatusCode::from_u16(response.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let keeps_types = [
            status == StatusCode::NOT_MODIFIED,
            Self::has_content_type(&response.headers),
        ]
        .contains(&true);
        let builder =
            Self::with_handler_headers(Response::builder().status(status), &response.headers);
        let builder = Self::with_default_content_type(builder, keeps_types);
        Self::body_bytes(response.body)
            .and_then(|body| builder.body(Body::from(body)).ok())
            .map(Self::empty_when_no_content)
            .map(Self::empty_when_not_modified)
    }

    fn invalid_handler_answer() -> Response<Body> {
        Self::text(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Invalid handler response.",
        )
    }

    fn empty_when_no_content(answer: Response<Body>) -> Response<Body> {
        if answer.status() != StatusCode::NO_CONTENT {
            return answer;
        }
        let (mut head, _) = answer.into_parts();
        head.headers.remove(CONTENT_TYPE);
        Response::from_parts(head, Body::empty())
    }

    fn empty_when_not_modified(answer: Response<Body>) -> Response<Body> {
        if answer.status() != StatusCode::NOT_MODIFIED {
            return answer;
        }
        answer.map(|_| Body::empty())
    }

    #[must_use]
    pub fn from_head_handler(response: HandlerResponse) -> Response<Body> {
        let length = Self::plain_length(&response.headers);
        Self::readable_answer(response).map_or_else(Self::invalid_handler_answer, |answer| {
            Self::with_known_length(answer, length)
        })
    }

    fn with_known_length(answer: Response<Body>, length: Option<HeaderValue>) -> Response<Body> {
        let sendable = length.filter(|_| Self::takes_declared_length(&answer));
        let mut answer = Self::unsized_when_empty(answer);
        Self::insert_length(&mut answer, sendable);
        answer
    }

    fn takes_declared_length(answer: &Response<Body>) -> bool {
        let may_have_length = !Self::WITHOUT_LENGTH.contains(&answer.status());
        [may_have_length, Self::is_empty(answer)] == [true, true]
    }

    fn is_empty(answer: &Response<Body>) -> bool {
        answer.body().size_hint().exact() == Some(0)
    }

    fn unsized_when_empty(answer: Response<Body>) -> Response<Body> {
        if !Self::is_empty(&answer) {
            return answer;
        }
        answer.map(|_| Body::from_stream(ReaderStream::new(tokio::io::empty())))
    }

    fn plain_length(headers: &HandlerHeaders) -> Option<HeaderValue> {
        let values: Vec<&String> = headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case(CONTENT_LENGTH.as_str()))
            .flat_map(|(_, values)| values.iter())
            .collect();
        let single = <[&String; 1]>::try_from(values).ok()?;
        Self::digits_only(single[0])
    }

    fn digits_only(value: &str) -> Option<HeaderValue> {
        let plain = [
            !value.is_empty(),
            value.bytes().all(|byte| byte.is_ascii_digit()),
        ];
        (plain == [true, true])
            .then(|| HeaderValue::from_str(value).ok())
            .flatten()
    }

    fn insert_length(answer: &mut Response<Body>, length: Option<HeaderValue>) {
        if let Some(value) = length {
            answer.headers_mut().insert(CONTENT_LENGTH, value);
        }
    }

    #[must_use]
    pub fn from_middleware(response: HandlerResponse) -> Response<Body> {
        let status =
            StatusCode::from_u16(response.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let builder =
            Self::with_handler_headers(Response::builder().status(status), &response.headers);
        Self::body_bytes(response.body)
            .and_then(|body| builder.body(Body::from(body)).ok())
            .map_or_else(
                Self::invalid_middleware_answer,
                Self::empty_when_not_modified,
            )
    }

    fn invalid_middleware_answer() -> Response<Body> {
        Self::text(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Invalid middleware response.",
        )
    }

    fn body_bytes(body: Option<HandlerBody>) -> Option<Vec<u8>> {
        match body {
            None => Some(Vec::new()),
            Some(body) if body.encoding == HandlerBodyEncoding::Base64 => {
                base64::engine::general_purpose::STANDARD
                    .decode(body.data)
                    .ok()
            }
            Some(body) => Some(body.data.into_bytes()),
        }
    }

    #[must_use]
    pub fn is_framing_header(name: &str) -> bool {
        Self::FRAMING_HEADERS
            .iter()
            .any(|framing| name.eq_ignore_ascii_case(framing))
    }

    pub fn defensive_headers(
        application: Router,
        hosts: &yckr_core::safety::DeclaredHosts,
    ) -> Router {
        application
            .layer(SetResponseHeaderLayer::if_not_present(
                CACHE_CONTROL,
                HeaderValue::from_static("no-store"),
            ))
            .layer(SetResponseHeaderLayer::if_not_present(
                REFERRER_POLICY,
                HeaderValue::from_static("no-referrer"),
            ))
            .layer(SetResponseHeaderLayer::if_not_present(
                HeaderNames::X_FRAME_OPTIONS,
                HeaderValue::from_static("DENY"),
            ))
            .layer(SetResponseHeaderLayer::if_not_present(
                X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ))
            .layer(SetResponseHeaderLayer::if_not_present(
                HeaderNames::CONTENT_SECURITY_POLICY,
                Self::content_security_policy(hosts),
            ))
    }

    fn content_security_policy(hosts: &yckr_core::safety::DeclaredHosts) -> HeaderValue {
        let policy = yckr_core::content_security_policy::ContentSecurityPolicy::server(
            &hosts.connect_sources(),
        );
        HeaderValue::from_str(&policy)
            .unwrap_or_else(|_| HeaderValue::from_static("default-src 'self'"))
    }

    fn insert_request_id_value(response: &mut Response<Body>, value: Option<HeaderValue>) {
        if let Some(value) = value {
            response
                .headers_mut()
                .insert(HeaderNames::REQUEST_ID, value);
        }
    }

    fn with_handler_headers(builder: Builder, headers: &HandlerHeaders) -> Builder {
        headers
            .iter()
            .filter(|(name, _)| !Self::is_framing_header(name))
            .flat_map(|(name, values)| values.iter().map(move |value| (name, value)))
            .fold(builder, |builder, (name, value)| {
                builder.header(name, value)
            })
    }

    fn has_content_type(headers: &HandlerHeaders) -> bool {
        headers
            .iter()
            .any(|(name, values)| Self::is_content_type_with_value(name, values))
    }

    fn is_content_type_with_value(name: &str, values: &[String]) -> bool {
        name.eq_ignore_ascii_case("content-type") && !values.is_empty()
    }

    fn with_default_content_type(builder: Builder, keeps_types: bool) -> Builder {
        if keeps_types {
            return builder;
        }
        builder.header(CONTENT_TYPE, "application/json; charset=utf-8")
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod sent_answer_tests;

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use yckr_contracts::HandlerResponseKind;

    fn answer(data: &str) -> HandlerResponse {
        HandlerResponse {
            protocol_version: HandlerResponse::PROTOCOL_VERSION,
            kind: HandlerResponseKind::Response,
            request_id: String::from("binary"),
            status: 200,
            headers: HandlerHeaders::new(),
            body: Some(HandlerBody {
                encoding: HandlerBodyEncoding::Base64,
                data: String::from(data),
            }),
            error: None,
        }
    }

    #[tokio::test]
    async fn a_base64_handler_body_is_written_as_its_bytes() {
        let response = ServerResponse::from_handler(answer("AH+A/1BORw=="));
        let bytes = axum::body::to_bytes(response.into_body(), 64)
            .await
            .expect("body");
        assert_eq!(bytes.as_ref(), b"\x00\x7f\x80\xffPNG");
        let broken = ServerResponse::from_handler(answer("not base64!"));
        assert_eq!(broken.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    fn failure(code: u16) -> Failure {
        Failure::one(yckr_core::failure::diagnostic(
            Failure::yckr_code(code),
            "canary",
            None,
            None,
        ))
    }

    #[test]
    fn a_handler_failure_answers_with_the_status_that_names_its_cause() {
        for (code, status, retry) in [
            (2110, StatusCode::GATEWAY_TIMEOUT, None),
            (2111, StatusCode::SERVICE_UNAVAILABLE, Some("1")),
            (2104, StatusCode::INTERNAL_SERVER_ERROR, None),
        ] {
            let response =
                ServerResponse::failure_answer("Handler execution", "0ABC", &failure(code));
            assert_eq!(response.status(), status, "YC{code}");
            let retry_after = response
                .headers()
                .get(RETRY_AFTER)
                .and_then(|value| value.to_str().ok());
            assert_eq!(retry_after, retry, "YC{code}");
            assert!(response.headers().contains_key(HeaderNames::REQUEST_ID));
        }
    }

    fn with_length(values: &[&str]) -> HandlerResponse {
        let mut response = answer("");
        response.headers.insert(
            String::from("content-length"),
            values.iter().map(|value| (*value).to_owned()).collect(),
        );
        response
    }

    fn lengths(response: &Response<Body>) -> Vec<String> {
        response
            .headers()
            .get_all(axum::http::header::CONTENT_LENGTH)
            .iter()
            .filter_map(|value| value.to_str().ok().map(str::to_owned))
            .collect()
    }

    #[test]
    fn a_head_answer_keeps_one_plain_content_length() {
        let response = ServerResponse::from_head_handler(with_length(&["1234"]));
        assert_eq!(lengths(&response), vec![String::from("1234")]);
    }

    #[test]
    fn a_head_answer_drops_a_content_length_that_is_not_plain() {
        for values in [
            vec!["12, 34"],
            vec!["12", "34"],
            vec!["-1"],
            vec!["+5"],
            vec![""],
            vec!["1 2"],
        ] {
            let response = ServerResponse::from_head_handler(with_length(&values));
            assert!(lengths(&response).is_empty(), "{values:?}");
        }
    }

    #[test]
    fn a_normal_answer_does_not_keep_the_handler_content_length() {
        let response = ServerResponse::from_handler(with_length(&["1234"]));
        assert!(lengths(&response).iter().all(|length| length != "1234"));
    }

    fn answer_with(status: u16, content_type: &[&str]) -> HandlerResponse {
        let mut response = answer("e30=");
        response.status = status;
        response.headers.insert(
            String::from("Content-Type"),
            content_type
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
        );
        response
    }

    fn content_types(response: &Response<Body>) -> Vec<&[u8]> {
        response
            .headers()
            .get_all(CONTENT_TYPE)
            .iter()
            .map(HeaderValue::as_bytes)
            .collect()
    }

    async fn body_of(response: Response<Body>) -> Vec<u8> {
        axum::body::to_bytes(response.into_body(), 64)
            .await
            .expect("body")
            .to_vec()
    }

    #[test]
    fn a_no_content_answer_gets_no_default_content_type() {
        let response = ServerResponse::from_handler(answer_with(204, &[]));
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert!(content_types(&response).is_empty());
    }

    #[test]
    fn a_no_content_answer_drops_the_content_type_of_the_handler() {
        let response = ServerResponse::from_handler(answer_with(204, &["text/plain"]));
        assert!(content_types(&response).is_empty());
    }

    #[tokio::test]
    async fn a_no_content_answer_has_no_body() {
        let response = ServerResponse::from_handler(answer_with(204, &[]));
        assert!(body_of(response).await.is_empty());
    }

    #[test]
    fn a_no_content_answer_keeps_the_other_headers() {
        let mut no_content = answer_with(204, &[]);
        no_content
            .headers
            .insert(String::from("x-kept"), vec![String::from("yes")]);
        let response = ServerResponse::from_handler(no_content);
        assert_eq!(response.headers()["x-kept"], "yes");
    }

    #[test]
    fn a_no_content_answer_to_head_has_no_content_type() {
        let response = ServerResponse::from_head_handler(answer_with(204, &[]));
        assert!(content_types(&response).is_empty());
    }

    #[tokio::test]
    async fn an_answer_with_content_keeps_the_default_content_type_and_its_body() {
        let response = ServerResponse::from_handler(answer_with(200, &[]));
        assert_eq!(
            content_types(&response),
            [b"application/json; charset=utf-8"]
        );
        assert_eq!(body_of(response).await, b"{}");
    }

    #[test]
    fn an_answer_with_content_keeps_the_content_type_of_the_handler() {
        let response = ServerResponse::from_handler(answer_with(200, &["text/plain"]));
        assert_eq!(content_types(&response), [b"text/plain"]);
    }

    #[tokio::test]
    async fn a_not_modified_answer_has_no_body() {
        for writer in [
            ServerResponse::from_handler,
            ServerResponse::from_head_handler,
            ServerResponse::from_middleware,
        ] {
            let response = writer(answer_with(304, &["text/html"]));
            assert_eq!(response.status(), StatusCode::NOT_MODIFIED);
            assert_eq!(content_types(&response), [b"text/html"]);
            assert!(body_of(response).await.is_empty());
        }
    }
}
