use axum::http::header::HeaderName;

pub struct HeaderNames;

impl HeaderNames {
    pub const CONTENT_SECURITY_POLICY: HeaderName =
        HeaderName::from_static("content-security-policy");
    pub const LAST_EVENT_ID: HeaderName = HeaderName::from_static("last-event-id");
    pub const X_FRAME_OPTIONS: HeaderName = HeaderName::from_static("x-frame-options");
    pub const REQUEST_ID: HeaderName = HeaderName::from_static("x-yckr-request-id");
    pub const REAL_IP: HeaderName = HeaderName::from_static("x-real-ip");
}
