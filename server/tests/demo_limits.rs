use axum::body::Body;
use axum::http::{Request, StatusCode};
use cek_agent::demo::server::demo_router_with_limit;
use cek_agent::demo::{Drainer, LogDrainer};
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;

fn app(max: usize) -> axum::Router {
    demo_router_with_limit(
        Arc::new(LogDrainer) as Arc<dyn Drainer>,
        None,
        max,
        Duration::from_secs(600),
    )
}

fn post(ip: Option<&str>, header: &str, body: String) -> Request<Body> {
    let mut b = Request::post("/agent/jujur").header("content-type", "application/json");
    if let Some(ip) = ip {
        b = b.header(header, ip);
    }
    b.body(Body::from(body)).unwrap()
}

fn small() -> String {
    r#"{"message":"halo","session":"x"}"#.into()
}

#[tokio::test]
async fn allows_up_to_limit_then_429() {
    let app = app(3);
    for _ in 0..3 {
        let r = app
            .clone()
            .oneshot(post(Some("1.2.3.4"), "cf-connecting-ip", small()))
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }
    let r = app
        .oneshot(post(Some("1.2.3.4"), "cf-connecting-ip", small()))
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn limit_is_per_ip() {
    let app = app(1);
    let a = app
        .clone()
        .oneshot(post(Some("1.1.1.1"), "cf-connecting-ip", small()))
        .await
        .unwrap();
    let b = app
        .clone()
        .oneshot(post(Some("2.2.2.2"), "cf-connecting-ip", small()))
        .await
        .unwrap();
    let a2 = app
        .oneshot(post(Some("1.1.1.1"), "cf-connecting-ip", small()))
        .await
        .unwrap();
    assert_eq!(a.status(), StatusCode::OK);
    assert_eq!(b.status(), StatusCode::OK);
    assert_eq!(a2.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn uses_first_x_forwarded_for_hop() {
    let app = app(1);
    let a = app
        .clone()
        .oneshot(post(Some("9.9.9.9, 10.0.0.1"), "x-forwarded-for", small()))
        .await
        .unwrap();
    let b = app
        .oneshot(post(Some("9.9.9.9, 10.0.0.2"), "x-forwarded-for", small()))
        .await
        .unwrap();
    assert_eq!(a.status(), StatusCode::OK);
    assert_eq!(b.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn requests_without_ip_share_one_bucket() {
    let app = app(1);
    let a = app.clone().oneshot(post(None, "", small())).await.unwrap();
    let b = app.oneshot(post(None, "", small())).await.unwrap();
    assert_eq!(a.status(), StatusCode::OK);
    assert_eq!(b.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn window_expires() {
    let app = demo_router_with_limit(
        Arc::new(LogDrainer) as Arc<dyn Drainer>,
        None,
        1,
        Duration::from_millis(150),
    );
    let a = app
        .clone()
        .oneshot(post(Some("3.3.3.3"), "cf-connecting-ip", small()))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(250)).await;
    let b = app
        .oneshot(post(Some("3.3.3.3"), "cf-connecting-ip", small()))
        .await
        .unwrap();
    assert_eq!(a.status(), StatusCode::OK);
    assert_eq!(b.status(), StatusCode::OK);
}

#[tokio::test]
async fn body_over_4kb_is_rejected() {
    let app = app(100);
    let big = format!(r#"{{"message":"{}","session":"x"}}"#, "a".repeat(5000));
    let r = app
        .clone()
        .oneshot(post(Some("4.4.4.4"), "cf-connecting-ip", big))
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let ok = app
        .oneshot(post(Some("4.4.4.4"), "cf-connecting-ip", small()))
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
}

#[tokio::test]
async fn chat_page_is_not_rate_limited() {
    let app = app(1);
    for _ in 0..3 {
        let r = app
            .clone()
            .oneshot(Request::get("/chat/jujur").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }
}
