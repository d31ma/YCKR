use super::ServerResponse;
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use yckr_contracts::{
    HandlerBody, HandlerBodyEncoding, HandlerHeaders, HandlerResponse, HandlerResponseKind,
};

struct SentAnswer {
    text: String,
}

impl SentAnswer {
    const LENGTH: &'static str = "content-length";
    const TYPE: &'static str = "content-type";
    const UNREADABLE: &'static str = "not base64!";

    async fn read(method: &str, answer: HandlerResponse) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("listener");
        let address = listener.local_addr().expect("address");
        let routes = Router::new().fallback(move |request: Request<Body>| {
            std::future::ready(Self::written(request.method(), answer))
        });
        let server = tokio::spawn(async move { axum::serve(listener, routes).await });
        let mut client = TcpStream::connect(address).await.expect("connection");
        let request =
            format!("{method} / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
        client.write_all(request.as_bytes()).await.expect("request");
        let mut text = String::new();
        client.read_to_string(&mut text).await.expect("answer");
        server.abort();
        Self { text }
    }

    fn written(method: &Method, answer: HandlerResponse) -> Response<Body> {
        if method == Method::HEAD {
            return ServerResponse::from_head_handler(answer);
        }
        ServerResponse::from_handler(answer)
    }

    fn values(&self, name: &str) -> Vec<&str> {
        self.text
            .lines()
            .filter_map(|line| line.split_once(": "))
            .filter(|(found, _)| *found == name)
            .map(|(_, value)| value)
            .collect()
    }
}

fn answer(status: u16, headers: &[(&str, &str)], body: &str) -> HandlerResponse {
    HandlerResponse {
        protocol_version: HandlerResponse::PROTOCOL_VERSION,
        kind: HandlerResponseKind::Response,
        request_id: String::from("sent"),
        status,
        headers: headers
            .iter()
            .map(|(name, value)| (String::from(*name), vec![String::from(*value)]))
            .collect::<HandlerHeaders>(),
        body: Some(HandlerBody {
            encoding: HandlerBodyEncoding::Utf8,
            data: String::from(body),
        }),
        error: None,
    }
}

fn unreadable(headers: &[(&str, &str)]) -> HandlerResponse {
    let mut unreadable = answer(200, headers, "");
    unreadable.body = Some(HandlerBody {
        encoding: HandlerBodyEncoding::Base64,
        data: String::from(SentAnswer::UNREADABLE),
    });
    unreadable
}

#[tokio::test]
async fn a_no_content_answer_is_sent_without_a_length() {
    for method in ["GET", "HEAD"] {
        for headers in [&[][..], &[(SentAnswer::LENGTH, "7")]] {
            let sent = SentAnswer::read(method, answer(204, headers, "{}")).await;
            assert!(sent.text.starts_with("HTTP/1.1 204"), "{}", sent.text);
            assert!(
                sent.values(SentAnswer::LENGTH).is_empty(),
                "{method} {headers:?}: {}",
                sent.text
            );
        }
    }
}

#[tokio::test]
async fn a_head_answer_is_sent_with_the_length_of_the_get_answer() {
    let get = SentAnswer::read("GET", answer(200, &[], "{}")).await;
    let head = SentAnswer::read("HEAD", answer(200, &[], "{}")).await;
    assert_eq!(get.values(SentAnswer::LENGTH), ["2"]);
    assert_eq!(head.values(SentAnswer::LENGTH), ["2"]);
}

#[tokio::test]
async fn a_head_answer_is_sent_with_the_length_that_the_handler_declares() {
    let declared = [(SentAnswer::LENGTH, "1234")];
    let head = SentAnswer::read("HEAD", answer(200, &declared, "")).await;
    assert_eq!(head.values(SentAnswer::LENGTH), ["1234"]);
}

#[tokio::test]
async fn a_head_answer_without_a_known_length_does_not_say_zero() {
    for status in [200, 304, 404] {
        let head = SentAnswer::read("HEAD", answer(status, &[], "")).await;
        assert!(head.values(SentAnswer::LENGTH).is_empty(), "{}", head.text);
    }
}

#[tokio::test]
async fn a_head_answer_for_an_unreadable_body_has_the_length_of_the_error() {
    let declared = [(SentAnswer::LENGTH, "7")];
    let get = SentAnswer::read("GET", unreadable(&declared)).await;
    let head = SentAnswer::read("HEAD", unreadable(&declared)).await;
    assert!(head.text.starts_with("HTTP/1.1 500"), "{}", head.text);
    assert_eq!(
        head.values(SentAnswer::LENGTH),
        get.values(SentAnswer::LENGTH)
    );
}

#[tokio::test]
async fn a_not_modified_answer_is_sent_without_an_invented_content_type() {
    for method in ["GET", "HEAD"] {
        let sent = SentAnswer::read(method, answer(304, &[], "")).await;
        assert!(sent.text.starts_with("HTTP/1.1 304"), "{}", sent.text);
        assert!(sent.values(SentAnswer::TYPE).is_empty(), "{}", sent.text);
    }
}

#[tokio::test]
async fn a_not_modified_answer_is_sent_with_the_content_type_of_the_handler() {
    let typed = [(SentAnswer::TYPE, "text/html")];
    for method in ["GET", "HEAD"] {
        let sent = SentAnswer::read(method, answer(304, &typed, "")).await;
        assert_eq!(sent.values(SentAnswer::TYPE), ["text/html"]);
    }
}

#[tokio::test]
async fn a_not_modified_answer_is_sent_without_a_length_or_a_body() {
    for method in ["GET", "HEAD"] {
        for headers in [&[][..], &[(SentAnswer::LENGTH, "7")]] {
            for body in ["", "{}"] {
                let sent = SentAnswer::read(method, answer(304, headers, body)).await;
                assert!(sent.text.starts_with("HTTP/1.1 304"), "{}", sent.text);
                assert!(sent.text.ends_with("\r\n\r\n"), "{}", sent.text);
                assert!(
                    sent.values(SentAnswer::LENGTH).is_empty(),
                    "{method} {headers:?} {body}: {}",
                    sent.text
                );
            }
        }
    }
}

#[tokio::test]
async fn a_head_answer_with_a_body_is_sent_with_the_length_of_that_body() {
    for status in [200, 404] {
        for declared in ["7", "0", "2"] {
            let headers = [(SentAnswer::LENGTH, declared)];
            let get = SentAnswer::read("GET", answer(status, &headers, "{}")).await;
            let head = SentAnswer::read("HEAD", answer(status, &headers, "{}")).await;
            assert_eq!(get.values(SentAnswer::LENGTH), ["2"]);
            assert_eq!(
                head.values(SentAnswer::LENGTH),
                ["2"],
                "{status} {declared}"
            );
        }
    }
}
