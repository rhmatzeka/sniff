use crate::audit::types::{Finding, Level};
use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use regex::Regex;
use std::sync::LazyLock;
use std::time::Duration as StdDuration;
use url::Url;

#[async_trait]
pub trait LinkDeps: Send + Sync {
    async fn domain_created(&self, domain: &str) -> anyhow::Result<Option<DateTime<Utc>>>;
    async fn unsafe_urls(&self, urls: &[String]) -> anyhow::Result<Vec<String>>;
}

static URL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)(?:https?://|\bwww\.)[^\s<>"'\])]+"#).unwrap());

const BRANDS: &[(&str, &[&str])] = &[
    ("bca", &["bca.co.id", "klikbca.com"]),
    ("bri", &["bri.co.id"]),
    ("bni", &["bni.co.id"]),
    ("mandiri", &["bankmandiri.co.id"]),
    ("dana", &["dana.id"]),
    ("ovo", &["ovo.id"]),
    ("gopay", &["gojek.com"]),
    ("shopeepay", &["shopee.co.id"]),
    ("indodax", &["indodax.com"]),
    ("pintu", &["pintu.co.id"]),
    ("tokocrypto", &["tokocrypto.com"]),
];

const SECOND_LEVEL: &[&str] = &[
    "co", "com", "or", "ac", "go", "net", "org", "web", "my", "sch",
];

pub fn extract_urls(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in URL_RE.find_iter(text) {
        let raw = m.as_str().trim_end_matches(['.', ',', ';', ':', '!', '?']);
        let url = if raw.to_lowercase().starts_with("http") {
            raw.to_string()
        } else {
            format!("https://{raw}")
        };
        if !out.contains(&url) {
            out.push(url);
        }
    }
    out
}

/// Host huruf kecil tanpa `www.`.
fn host_of(url: &str) -> Option<String> {
    let h = Url::parse(url).ok()?.host_str()?.to_lowercase();
    Some(h.strip_prefix("www.").unwrap_or(&h).to_string())
}

/// Domain terdaftar (eTLD+1 sederhana, mengenali co.id, or.id, dst.).
fn registrable(host: &str) -> String {
    let labels: Vec<&str> = host.split('.').collect();
    let n = labels.len();
    if n <= 2 {
        return host.to_string();
    }
    let take = if labels[n - 1].len() == 2 && SECOND_LEVEL.contains(&labels[n - 2]) {
        3
    } else {
        2
    };
    labels[n - take..].join(".")
}

fn is_official(host: &str, official: &str) -> bool {
    host == official || host.ends_with(&format!(".{official}"))
}

/// Merek yang ditiru oleh `host`, kalau host bukan domain resmi merek itu.
fn lookalike_brand(host: &str) -> Option<&'static str> {
    if BRANDS
        .iter()
        .any(|(_, offs)| offs.iter().any(|o| is_official(host, o)))
    {
        return None;
    }
    let tokens: Vec<&str> = host.split(['.', '-']).collect();
    BRANDS
        .iter()
        .find(|(b, _)| tokens.contains(b))
        .map(|(b, _)| *b)
}

pub async fn check_links(urls: &[String], deps: &dyn LinkDeps, now: DateTime<Utc>) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for url in urls {
        let Some(host) = host_of(url) else { continue };
        let reg = registrable(&host);
        if seen.contains(&reg) {
            continue;
        }
        seen.push(reg.clone());
        if let Some(brand) = lookalike_brand(&host) {
            findings.push(Finding {
                code: "domain_tiruan".into(),
                level: Level::HatiHati,
                reason: format!("Alamat {reg} memakai nama {brand} tetapi bukan situs resminya."),
                quote: Some(url.clone()),
            });
        }
        let official = BRANDS
            .iter()
            .any(|(_, offs)| offs.iter().any(|o| is_official(&host, o)));
        if !official
            && let Ok(Some(created)) = deps.domain_created(&reg).await
            && now - created < Duration::days(30)
        {
            findings.push(Finding {
                code: "domain_baru".into(),
                level: Level::HatiHati,
                reason: format!("Alamat {reg} baru didaftarkan kurang dari 30 hari lalu."),
                quote: Some(url.clone()),
            });
        }
    }
    match deps.unsafe_urls(urls).await {
        Err(e) => tracing::warn!("cek Safe Browsing gagal: {e}"),
        Ok(bad) => {
            for url in bad {
                findings.push(Finding {
                code: "link_phishing".into(),
                level: Level::Bahaya,
                reason: "Link ini tercatat sebagai situs penipuan atau berbahaya oleh Google Safe Browsing.".into(),
                quote: Some(url),
            });
            }
        }
    }
    findings
}

/// RDAP + Google Safe Browsing v4. Tanpa kunci, `unsafe_urls` selalu kosong.
pub struct HttpLinkDeps {
    client: reqwest::Client,
    safe_browsing_key: Option<String>,
    rdap_base: String,
    safe_browsing_base: String,
}

impl HttpLinkDeps {
    pub fn new(safe_browsing_key: Option<String>) -> Self {
        Self::with_bases(
            safe_browsing_key,
            "https://rdap.org",
            "https://safebrowsing.googleapis.com",
        )
    }

    pub fn with_bases(key: Option<String>, rdap_base: &str, safe_browsing_base: &str) -> Self {
        let client = reqwest::Client::builder()
            .timeout(StdDuration::from_secs(10))
            .build()
            .unwrap_or_default();
        Self {
            client,
            safe_browsing_key: key.filter(|k| !k.is_empty()),
            rdap_base: rdap_base.trim_end_matches('/').to_string(),
            safe_browsing_base: safe_browsing_base.trim_end_matches('/').to_string(),
        }
    }
}

fn parse_registration(v: &serde_json::Value) -> Option<DateTime<Utc>> {
    v.get("events")?
        .as_array()?
        .iter()
        .find(|e| e["eventAction"] == "registration")
        .and_then(|e| e["eventDate"].as_str())
        .and_then(|d| DateTime::parse_from_rfc3339(d).ok())
        .map(|d| d.with_timezone(&Utc))
}

#[async_trait]
impl LinkDeps for HttpLinkDeps {
    async fn domain_created(&self, domain: &str) -> anyhow::Result<Option<DateTime<Utc>>> {
        let resp = self
            .client
            .get(format!("{}/domain/{domain}", self.rdap_base))
            .send()
            .await
            .map_err(reqwest::Error::without_url)?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        Ok(parse_registration(&resp.json().await?))
    }

    async fn unsafe_urls(&self, urls: &[String]) -> anyhow::Result<Vec<String>> {
        let Some(key) = &self.safe_browsing_key else {
            return Ok(vec![]);
        };
        if urls.is_empty() {
            return Ok(vec![]);
        }
        let body = serde_json::json!({
            "client": {"clientId": "cek-agent", "clientVersion": "0.1"},
            "threatInfo": {
                "threatTypes": ["MALWARE", "SOCIAL_ENGINEERING", "UNWANTED_SOFTWARE", "POTENTIALLY_HARMFUL_APPLICATION"],
                "platformTypes": ["ANY_PLATFORM"],
                "threatEntryTypes": ["URL"],
                "threatEntries": urls.iter().map(|u| serde_json::json!({"url": u})).collect::<Vec<_>>(),
            }
        });
        let v: serde_json::Value = self
            .client
            .post(format!("{}/v4/threatMatches:find", self.safe_browsing_base))
            .query(&[("key", key.as_str())])
            .json(&body)
            .send()
            .await
            .map_err(reqwest::Error::without_url)?
            .error_for_status()
            .map_err(reqwest::Error::without_url)?
            .json()
            .await
            .map_err(reqwest::Error::without_url)?;
        let mut out: Vec<String> = Vec::new();
        for m in v["matches"].as_array().into_iter().flatten() {
            if let Some(u) = m["threat"]["url"].as_str()
                && !out.iter().any(|x| x == u)
            {
                out.push(u.to_string());
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        created: Option<anyhow::Result<Option<DateTime<Utc>>>>,
        bad: Vec<String>,
        now: DateTime<Utc>,
    }
    #[async_trait]
    impl LinkDeps for Fake {
        async fn domain_created(&self, _d: &str) -> anyhow::Result<Option<DateTime<Utc>>> {
            match &self.created {
                Some(Ok(v)) => Ok(*v),
                Some(Err(_)) => Err(anyhow::anyhow!("rdap down")),
                None => Ok(Some(self.now - Duration::days(900))),
            }
        }
        async fn unsafe_urls(&self, _u: &[String]) -> anyhow::Result<Vec<String>> {
            Ok(self.bad.clone())
        }
    }
    fn fake(
        created: Option<anyhow::Result<Option<DateTime<Utc>>>>,
        bad: &[&str],
    ) -> (Fake, DateTime<Utc>) {
        let now = Utc::now();
        (
            Fake {
                created,
                bad: bad.iter().map(|s| s.to_string()).collect(),
                now,
            },
            now,
        )
    }
    fn u(s: &str) -> Vec<String> {
        vec![s.to_string()]
    }

    #[test]
    fn extracts() {
        let t = "Buka https://bca-klik.co/login, atau (http://a.com/x). Juga www.contoh.id! dan https://bca-klik.co/login";
        assert_eq!(
            extract_urls(t),
            vec![
                "https://bca-klik.co/login",
                "http://a.com/x",
                "https://www.contoh.id"
            ]
        );
    }

    #[test]
    fn parses_rdap_registration() {
        let v = serde_json::json!({"events":[
            {"eventAction":"last changed","eventDate":"2026-01-01T00:00:00Z"},
            {"eventAction":"registration","eventDate":"2020-05-04T10:00:00Z"}]});
        assert_eq!(
            parse_registration(&v).unwrap().to_rfc3339(),
            "2020-05-04T10:00:00+00:00"
        );
        assert!(parse_registration(&serde_json::json!({})).is_none());
    }

    #[tokio::test]
    async fn safe_browsing_error_does_not_leak_key() {
        use wiremock::matchers::method;
        use wiremock::{Mock, MockServer, ResponseTemplate};
        let srv = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&srv)
            .await;
        let d = HttpLinkDeps::with_bases(Some("SECRETKEY123".into()), &srv.uri(), &srv.uri());
        let e = d.unsafe_urls(&u("https://x.test")).await.unwrap_err();
        let text = format!("{e} {e:?}");
        assert!(!text.contains("SECRETKEY123"), "bocor: {text}");
    }

    #[tokio::test]
    async fn no_key_means_no_unsafe() {
        let d = HttpLinkDeps::new(None);
        assert!(
            d.unsafe_urls(&u("https://x.test"))
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn new_domain() {
        let (d, now) = fake(None, &[]);
        let d = Fake {
            created: Some(Ok(Some(now - Duration::days(3)))),
            ..d
        };
        let f = check_links(&u("https://promo-baru.xyz"), &d, now).await;
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].code, "domain_baru");
        assert_eq!(f[0].level, Level::HatiHati);
    }

    #[tokio::test]
    async fn lookalike() {
        let (d, now) = fake(None, &[]);
        let f = check_links(&u("https://bca-klik.co/x"), &d, now).await;
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].code, "domain_tiruan");
        assert_eq!(f[0].level, Level::HatiHati);
    }

    #[tokio::test]
    async fn lookalike_in_subdomain() {
        let (d, now) = fake(None, &[]);
        for s in ["https://bca.co.id.evil.com", "https://login.bca.evil.com"] {
            let f = check_links(&u(s), &d, now).await;
            assert_eq!(f.len(), 1, "{s}");
            assert_eq!(f[0].code, "domain_tiruan");
            assert_eq!(f[0].level, Level::HatiHati);
        }
    }

    #[tokio::test]
    async fn official_ok() {
        let (d, now) = fake(None, &[]);
        for s in [
            "https://klikbca.com",
            "https://m.klikbca.com/a",
            "https://www.bca.co.id",
        ] {
            assert!(check_links(&u(s), &d, now).await.is_empty(), "{s}");
        }
    }

    #[tokio::test]
    async fn phishing() {
        let (d, now) = fake(None, &["https://evil.example/x"]);
        let f = check_links(&u("https://evil.example/x"), &d, now).await;
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].code, "link_phishing");
        assert_eq!(f[0].level, Level::Bahaya);
    }

    #[tokio::test]
    async fn rdap_error_is_silent() {
        let (d, now) = fake(Some(Err(anyhow::anyhow!("x"))), &[]);
        assert!(
            check_links(&u("https://aman.example"), &d, now)
                .await
                .is_empty()
        );
    }
}
