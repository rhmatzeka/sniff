use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use cek_agent::demo::server::{demo_router_with_caps, demo_router_with_limit};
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

fn post_from(peer: &str, spoof: &str) -> Request<Body> {
    let mut r = post(Some(spoof), "cf-connecting-ip", small());
    let addr: std::net::SocketAddr = format!("{peer}:5555").parse().unwrap();
    r.extensions_mut().insert(ConnectInfo(addr));
    r
}

#[tokio::test]
async fn spoofed_header_from_non_loopback_peer_is_ignored() {
    let app = app(1);
    let a = app
        .clone()
        .oneshot(post_from("8.8.8.8", "a"))
        .await
        .unwrap();
    let b = app.oneshot(post_from("8.8.8.8", "b")).await.unwrap();
    assert_eq!(a.status(), StatusCode::OK);
    assert_eq!(b.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn loopback_peer_header_is_trusted() {
    let app = app(1);
    let a = app
        .clone()
        .oneshot(post_from("127.0.0.1", "a"))
        .await
        .unwrap();
    let b = app.oneshot(post_from("127.0.0.1", "b")).await.unwrap();
    assert_eq!(a.status(), StatusCode::OK);
    assert_eq!(b.status(), StatusCode::OK);
}

#[tokio::test]
async fn tracked_keys_are_capped_under_rotation() {
    let app = demo_router_with_caps(
        Arc::new(LogDrainer) as Arc<dyn Drainer>,
        None,
        5,
        Duration::from_secs(600),
        3,
    );
    let mut ok = 0;
    for i in 0..10 {
        let r = app
            .clone()
            .oneshot(post(
                Some(&format!("10.0.0.{i}")),
                "cf-connecting-ip",
                small(),
            ))
            .await
            .unwrap();
        if r.status() == StatusCode::OK {
            ok += 1;
        }
    }
    assert_eq!(ok, 3, "hanya 3 IP baru yang dilacak, sisanya 429");
}

#[test]
fn rate_env_parsing_defaults_and_overrides() {
    use cek_agent::demo::server::{DEFAULT_MAX, DEFAULT_WINDOW, rate_from_env};
    use std::time::Duration;
    assert_eq!(DEFAULT_MAX, 120);
    assert_eq!(rate_from_env(None, None), (120, DEFAULT_WINDOW));
    assert_eq!(rate_from_env(Some("abc"), Some("0")), (120, DEFAULT_WINDOW));
    assert_eq!(
        rate_from_env(Some("5"), Some("30")),
        (5, Duration::from_secs(30))
    );
}
