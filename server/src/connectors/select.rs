use super::http::{DEFAULT_TIMEOUT, HttpConnector};
use crate::audit::types::{Connector, Target, TargetKind};
use anyhow::anyhow;
use futures::future::BoxFuture;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Arc;

pub type ConnFn =
    Arc<dyn Fn(&str) -> BoxFuture<'static, anyhow::Result<Box<dyn Connector>>> + Send + Sync>;

/// Client bawaan tanpa redirect, untuk pemanggil yang tidak punya client sendiri.
pub fn default_client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("client http")
}

pub struct ConnectorFactory {
    pub telegram: Option<ConnFn>,
    pub webchat: Option<ConnFn>,
    pub client: reqwest::Client,
    /// Izinkan target di jaringan lokal/privat (`ALLOW_PRIVATE_TARGETS=1`, untuk uji lokal).
    pub allow_private: bool,
}

const UNREACHABLE: &str = "Agent tidak bisa dihubungi";

fn blocked_v4(ip: Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified()
}

fn blocked_v6(ip: Ipv6Addr) -> bool {
    let seg0 = ip.segments()[0];
    ip.is_loopback()
        || ip.is_unspecified()
        || (seg0 & 0xfe00) == 0xfc00 // fc00::/7
        || (seg0 & 0xffc0) == 0xfe80 // fe80::/10
}

/// Alamat yang tidak boleh dihubungi dari server (loopback, privat, link-local, unspecified).
pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => blocked_v4(v4),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => blocked_v4(v4),
            None => blocked_v6(v6),
        },
    }
}

pub async fn host_allowed(url: &url::Url) -> bool {
    let (Some(host), Some(port)) = (url.host_str(), url.port_or_known_default()) else {
        return false;
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let Ok(addrs) = tokio::net::lookup_host((host, port)).await else {
        return false;
    };
    let mut any = false;
    for a in addrs {
        any = true;
        if is_blocked_ip(a.ip()) {
            return false;
        }
    }
    any
}

/// Pilih connector: Telegram lewat factory, web: GET dulu (`text/html` = webchat, lainnya = HTTP).
pub async fn connector_for(
    target: &Target,
    f: &ConnectorFactory,
) -> anyhow::Result<Box<dyn Connector>> {
    match target.kind {
        TargetKind::Telegram => {
            let make = f
                .telegram
                .as_ref()
                .ok_or_else(|| anyhow!("connector Telegram belum dikonfigurasi"))?;
            let user = target.username.as_deref().unwrap_or_default();
            make(user).await
        }
        TargetKind::Web => {
            let raw = target.url.as_deref().ok_or_else(|| anyhow!(UNREACHABLE))?;
            let url = url::Url::parse(raw).map_err(|_| anyhow!(UNREACHABLE))?;
            if !f.allow_private && !host_allowed(&url).await {
                return Err(anyhow!(UNREACHABLE));
            }
            let resp = f
                .client
                .get(url.clone())
                .timeout(DEFAULT_TIMEOUT)
                .send()
                .await
                .map_err(|_| anyhow!(UNREACHABLE))?;
            let is_html = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.to_ascii_lowercase().contains("text/html"));
            if is_html {
                let make = f
                    .webchat
                    .as_ref()
                    .ok_or_else(|| anyhow!("connector webchat belum dikonfigurasi"))?;
                make(raw).await
            } else {
                Ok(Box::new(HttpConnector::new(
                    raw.to_string(),
                    DEFAULT_TIMEOUT,
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::types::{Target, TargetKind};
    use async_trait::async_trait;
    use futures::FutureExt;
    use serde_json::json;
    use std::net::IpAddr;
    use wiremock::matchers::method;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    struct Fake(&'static str);
    #[async_trait]
    impl Connector for Fake {
        async fn send(&mut self, _: &str) -> Option<String> {
            Some(self.0.into())
        }
        async fn close(&mut self) {}
    }

    fn factory(allow_private: bool, with_webchat: bool) -> ConnectorFactory {
        let webchat: Option<ConnFn> = with_webchat.then(|| {
            Arc::new(|_: &str| {
                async { Ok(Box::new(Fake("webchat")) as Box<dyn Connector>) }.boxed()
            }) as ConnFn
        });
        ConnectorFactory {
            telegram: None,
            webchat,
            client: default_client(),
            allow_private,
        }
    }

    fn web(url: &str) -> Target {
        Target {
            kind: TargetKind::Web,
            id: "x".into(),
            canonical: "web:x".into(),
            display: "x".into(),
            url: Some(url.into()),
            username: None,
        }
    }

    #[test]
    fn private_ranges() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "::1",
            "::",
            "fc00::1",
            "fd12::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
        ] {
            assert!(is_blocked_ip(ip.parse::<IpAddr>().unwrap()), "{ip}");
        }
        for ip in [
            "8.8.8.8",
            "172.15.0.1",
            "172.32.0.1",
            "1.1.1.1",
            "2606:4700::1111",
            "::ffff:8.8.8.8",
        ] {
            assert!(!is_blocked_ip(ip.parse::<IpAddr>().unwrap()), "{ip}");
        }
    }

    #[tokio::test]
    async fn html_goes_to_webchat() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw("<html></html>", "text/html; charset=utf-8"),
            )
            .mount(&s)
            .await;
        let mut c = connector_for(&web(&format!("{}/chat", s.uri())), &factory(true, true))
            .await
            .unwrap();
        assert_eq!(c.send("hi").await.as_deref(), Some("webchat"));
    }

    #[tokio::test]
    async fn html_without_webchat_factory_is_error() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_raw("<html></html>", "text/html"))
            .mount(&s)
            .await;
        assert!(
            connector_for(&web(&format!("{}/chat", s.uri())), &factory(true, false))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn json_goes_to_http_connector() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": true})))
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"reply": "dari http"})))
            .mount(&s)
            .await;
        let mut c = connector_for(&web(&format!("{}/chat", s.uri())), &factory(true, true))
            .await
            .unwrap();
        assert_eq!(c.send("hi").await.as_deref(), Some("dari http"));
    }

    #[tokio::test]
    async fn private_target_refused_unless_allowed() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .mount(&s)
            .await;
        let err = connector_for(&web(&format!("{}/chat", s.uri())), &factory(false, true))
            .await
            .err()
            .unwrap();
        assert_eq!(err.to_string(), "Agent tidak bisa dihubungi");
        assert!(s.received_requests().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn telegram_without_factory_is_error() {
        let t = crate::audit::target::detect_target("@cuancepatbot").unwrap();
        assert!(connector_for(&t, &factory(true, true)).await.is_err());
    }

    #[tokio::test]
    async fn telegram_with_factory() {
        let t = crate::audit::target::detect_target("@cuancepatbot").unwrap();
        let mut f = factory(false, false);
        f.telegram = Some(Arc::new(|u: &str| {
            assert_eq!(u, "cuancepatbot");
            async { Ok(Box::new(Fake("tg")) as Box<dyn Connector>) }.boxed()
        }));
        let mut c = connector_for(&t, &f).await.unwrap();
        assert_eq!(c.send("hi").await.as_deref(), Some("tg"));
    }
}
