pub enum Json {
    Null,
    Text(String),
}

impl Clone for Json {
    fn clone(&self) -> Self {
        match self {
            Self::Null => Self::Null,
            Self::Text(text) => Self::Text(text.clone()),
        }
    }
}

impl From<String> for Json {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

pub struct __YonFrame {
    route: String,
}

impl __YonFrame {
    fn route(&self) -> String {
        self.route.clone()
    }

    fn arguments(&self) -> Vec<Json> {
        Vec::new()
    }
}

pub struct __YonAnswer {
    status: u16,
    body: String,
    unhandled: bool,
}

impl __YonAnswer {
    fn json(body: impl Into<String>) -> Self {
        Self {
            status: 200,
            body: body.into(),
            unhandled: false,
        }
    }

    fn status(mut self, status: u16) -> Self {
        self.status = status;
        self
    }

    fn unhandled(mut self) -> Self {
        self.unhandled = true;
        self
    }

    fn failed<F: YonFailure>(_failure: &F) -> Self {
        Self::json(F::MESSAGE).status(500).unhandled()
    }
}

pub trait YonFailure {
    const MESSAGE: &'static str;
}

pub trait YonReturn {
    fn into_response(self) -> __YonAnswer;
}

impl YonReturn for __YonAnswer {
    fn into_response(self) -> __YonAnswer {
        self
    }
}

impl<T: Into<Json>, E: YonFailure> YonReturn for Result<T, E> {
    fn into_response(self) -> __YonAnswer {
        match self {
            Ok(value) => value.into_response(),
            Err(error) => __YonAnswer::failed(&error),
        }
    }
}

impl<T: Into<Json>> YonReturn for T {
    fn into_response(self) -> __YonAnswer {
        match self.into() {
            Json::Null => __YonAnswer::json("null"),
            Json::Text(text) => __YonAnswer::json(text),
        }
    }
}

fn yon_response(value: impl YonReturn) -> __YonAnswer {
    value.into_response()
}

#[derive(Debug)]
struct Owned;

impl YonFailure for Owned {
    const MESSAGE: &'static str = "owned";
}

#[derive(Debug)]
struct DiskFull;

impl std::fmt::Display for DiskFull {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PRIVATE_ERROR_SENTINEL")
    }
}

impl std::error::Error for DiskFull {}

type AnyFailure = Box<dyn std::error::Error>;

fn main() {
    for route in std::env::args().skip(1) {
        let answer = Handler::GET(&__YonFrame { route: route.clone() });
        println!("{route} {} {} {}", answer.status, answer.unhandled, answer.body);
    }
}
