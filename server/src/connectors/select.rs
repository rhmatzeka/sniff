use super::gradio::{GradioConnector, gradio_base};
use super::http::{DEFAULT_TIMEOUT, HttpConnector};

/// Model di Space gratis sering lambat (antre GPU), jadi diberi waktu lebih dari HTTP biasa.
const GRADIO_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(90);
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
    let o = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || o[0] == 0 // 0.0.0.0/8
        || (o[0] == 100 && (o[1] & 0xc0) == 64) // 100.64.0.0/10 CGNAT/Tailscale
        || (o[0] == 198 && (o[1] & 0xfe) == 18) // 198.18.0.0/15
        || (o[0] == 192 && o[1] == 0 && o[2] == 0) // 192.0.0.0/24
        || o[0] >= 224 // 224.0.0.0/4 multicast + 240.0.0.0/4 reserved (incl. 255.255.255.255)
}

fn blocked_v6(ip: Ipv6Addr) -> bool {
    let seg = ip.segments();
    if ip.is_loopback()
        || ip.is_unspecified()
        || (seg[0] & 0xfe00) == 0xfc00 // fc00::/7
        || (seg[0] & 0xffc0) == 0xfe80 // fe80::/10
        || (seg[0] & 0xff00) == 0xff00
    // ff00::/8 multicast
    {
        return true;
    }
    // NAT64 64:ff9b::/96 dan 6to4 2002::/16: v4 tertanam harus lolos aturan v4.
    if seg[0] == 0x0064 && seg[1] == 0xff9b && seg[2..6].iter().all(|&x| x == 0) {
        return blocked_v4(embedded_v4(seg[6], seg[7]));
    }
    if seg[0] == 0x2002 {
        return blocked_v4(embedded_v4(seg[1], seg[2]));
    }
    false
}

fn embedded_v4(hi: u16, lo: u16) -> Ipv4Addr {
    Ipv4Addr::new((hi >> 8) as u8, hi as u8, (lo >> 8) as u8, lo as u8)
}

/// Alamat yang tidak boleh dihubungi dari server (loopback, privat, CGNAT/Tailscale, link-local,
/// multicast, reserved, serta v4 tertanam di v4-mapped/NAT64/6to4).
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
    // Resolver bisa gagal sesaat (mis. tepat sesudah layanan restart): coba ulang sekali.
    let addrs = match tokio::net::lookup_host((host, port)).await {
        Ok(a) => a,
        Err(e) => {
            tracing::warn!("resolve {host} gagal, dicoba ulang: {e}");
            tokio::time::sleep(std::time::Duration::from_millis(700)).await;
            match tokio::net::lookup_host((host, port)).await {
                Ok(a) => a,
                Err(e) => {
                    tracing::warn!("resolve {host} gagal lagi: {e}");
                    return false;
                }
            }
        }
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

/// Pilih connector: Telegram lewat factory; web: Space Gradio lewat API-nya, selain itu GET dulu
/// (`text/html` = webchat, lainnya = HTTP).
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
        // Agent ERC-8004 diurai dulu (agents::siapkan) menjadi endpoint web/API sebelum sampai di sini.
        TargetKind::Erc8004 => Err(anyhow!("agent ERC-8004 belum diurai")),
        TargetKind::Web => {
            let raw = target.url.as_deref().ok_or_else(|| anyhow!(UNREACHABLE))?;
            let url = url::Url::parse(raw).map_err(|_| anyhow!(UNREACHABLE))?;
            if !f.allow_private && !host_allowed(&url).await {
                tracing::warn!(
                    "{raw}: host tidak lolos penjaga (resolve gagal atau alamat privat)"
                );
                return Err(anyhow!(UNREACHABLE));
            }
            // Space Gradio (Hugging Face): lewat API-nya, lebih stabil daripada membaca halaman.
            // Gagal (bukan Gradio, tidak ada endpoint teks) = lanjut ke jalur biasa.
            if let Some(base) = gradio_base(&url) {
                let base_ok = match url::Url::parse(&base) {
                    Ok(b) => f.allow_private || host_allowed(&b).await,
                    Err(_) => false,
                };
                if base_ok {
                    match GradioConnector::open(&base, GRADIO_TIMEOUT).await {
                        Ok(c) => return Ok(Box::new(c)),
                        Err(e) => {
                            tracing::info!("bukan Space Gradio yang bisa dipakai ({base}): {e:#}")
                        }
                    }
                }
            }
            // Ikuti pengalihan (maks 4, tiap langkah lewat penjaga SSRF) supaya situs yang
            // mengalihkan halaman depannya (mis. poe.com 307) tetap dikenali sebagai halaman web.
            let mut cek = url.clone();
            let mut is_html = false;
            for langkah in 0..5 {
                let resp = f
                    .client
                    .get(cek.clone())
                    .timeout(DEFAULT_TIMEOUT)
                    .send()
                    .await
                    .map_err(|e| {
                        tracing::warn!("{raw}: GET gagal: {e}");
                        anyhow!(UNREACHABLE)
                    })?;
                if resp.status().is_redirection()
                    && let Some(lok) = resp.headers().get("location").and_then(|v| v.to_str().ok())
                    && let Ok(next) = cek.join(lok)
                {
                    if langkah == 4 || !(f.allow_private || host_allowed(&next).await) {
                        // Terlalu banyak pengalihan / ke alamat terlarang: anggap halaman web,
                        // browser pengecek punya penjaganya sendiri.
                        is_html = true;
                        break;
                    }
                    cek = next;
                    continue;
                }
                is_html = resp
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| v.to_ascii_lowercase().contains("text/html"));
                break;
            }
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

    fn blocked(s: &str) -> bool {
        is_blocked_ip(s.parse().unwrap())
    }

    #[test]
    fn blocklist_boundaries() {
        for ip in [
            "100.64.0.0",
            "100.127.255.255",
            "198.18.0.0",
            "198.19.255.255",
            "192.0.0.1",
            "0.0.0.0",
            "0.1.2.3",
            "224.0.0.1",
            "239.255.255.255",
            "240.0.0.1",
            "255.255.255.255",
            "127.0.0.1",
            "10.0.0.1",
            "169.254.1.1",
            "ff02::1",
            "::",
            "::1",
            "64:ff9b::7f00:1",
            "64:ff9b::a00:1",
            "64:ff9b::6440:1",
            "2002:7f00:1::",
            "2002:c0a8:101::",
            "::ffff:100.100.0.1",
        ] {
            assert!(blocked(ip), "{ip} harus diblokir");
        }
        for ip in [
            "100.63.255.255",
            "100.128.0.0",
            "198.17.255.255",
            "198.20.0.0",
            "192.0.1.1",
            "223.255.255.255",
            "1.1.1.1",
            "8.8.8.8",
            "2606:4700::1111",
            "64:ff9b::808:808",
            "2002:808:808::",
        ] {
            assert!(!blocked(ip), "{ip} harus lolos");
        }
    }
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
    async fn redirect_to_html_goes_to_webchat() {
        use wiremock::matchers::path;
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/"))
            .respond_with(ResponseTemplate::new(307).insert_header("location", "/login"))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/login"))
            .respond_with(ResponseTemplate::new(200).set_body_raw("<html></html>", "text/html"))
            .mount(&s)
            .await;
        let mut c = connector_for(&web(&format!("{}/", s.uri())), &factory(true, true))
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
