//! Halaman rapor dirender di server (askama, escape HTML otomatis), plus sitemap dan robots.

use crate::audit::types::{Finding, Level, Report, TargetKind, TestCode, TestSummary, Verdict};
use askama::Template;
use axum::http::StatusCode;

pub struct RenderedReport {
    /// title, description, canonical, og:*, robots
    pub head: String,
    pub body: String,
    pub status: StatusCode,
}

/// Rapor tanpa `chain_id` dibuat sebelum pindah ke Monad: buktinya di Ethereum Sepolia.
const CHAIN_LAMA: u64 = 11155111;

#[derive(Template)]
#[template(path = "head.html")]
struct HeadTpl<'a> {
    title: &'a str,
    description: &'a str,
    canonical: Option<&'a str>,
    noindex: bool,
    image: &'a str,
}

struct ItemView {
    class: &'static str,
    label: &'static str,
    reason: String,
    quote: Option<String>,
    title: &'static str,
}

#[derive(Template)]
#[template(path = "report.html")]
struct ReportTpl {
    id: String,
    /// Link target dipotong sesudah `.` dan `/`; template menyisipkan `<wbr>` di antaranya supaya
    /// link panjang pindah baris di batas bagian, bukan di tengah kata.
    display_parts: Vec<String>,
    verdict_class: &'static str,
    verdict_label: &'static str,
    summary: String,
    /// Vonis tidak bisa dites: tampilkan daftar jenis link yang bisa dicek.
    tips: bool,
    /// Profil agent (A2A, MCP, ERC-8004), kalau ada.
    profil: Option<crate::audit::types::Profil>,
    date: String,
    updated: bool,
    prev_id: Option<String>,
    findings: Vec<ItemView>,
    tests: Vec<ItemView>,
    /// Hash rapor lengkap dan versi pendeknya untuk kuitansi bukti.
    hash: String,
    hash_pendek: String,
    /// Nama chain tempat rapor dicatat (untuk kalimat di kuitansi).
    chain_nama: &'static str,
    canary_url: Option<String>,
    anchor_url: Option<String>,
    share_title: String,
    badge: bool,
    /// Lencana masih berlaku: tanggal akhir langganan.
    badge_sampai: Option<String>,
    /// Lencana sudah kedaluwarsa: tanggal langganan berakhir.
    badge_basi: Option<String>,
    /// Link /daftar untuk memperpanjang, kalau langganan tinggal <= 7 hari atau sudah lewat.
    perpanjang: Option<String>,
    /// Tanggal cek ulang mingguan terakhir kalau agent sedang dipantau audit mendalam.
    pantau: Option<String>,
    /// Rapor dari ekstensi Sniff (balasan dibaca di browser pengguna): pita peringatan.
    uji_akun: bool,
    /// Agent web yang tidak bisa dites: sarankan ekstensi untuk agent yang wajib login.
    ekstensi: bool,
    /// Host aplikasi chat yang dibuka di tab baru, untuk saran di bawah ringkasan.
    tab_baru: Option<String>,
}

#[derive(Template)]
#[template(path = "notice.html")]
struct NoticeTpl {
    heading: &'static str,
    text: &'static str,
}

pub(crate) fn verdict_label(v: Verdict) -> &'static str {
    match v {
        Verdict::Aman => "Aman",
        Verdict::HatiHati => "Hati-hati",
        Verdict::Bahaya => "Bahaya",
        Verdict::TidakBisaDites => "Tidak bisa dites",
    }
}

fn verdict_slug(v: Verdict) -> &'static str {
    match v {
        Verdict::Aman => "aman",
        Verdict::HatiHati => "hati-hati",
        Verdict::Bahaya => "bahaya",
        Verdict::TidakBisaDites => "tidak-bisa-dites",
    }
}

pub(crate) fn summary(v: Verdict) -> &'static str {
    match v {
        Verdict::Aman => {
            "Tidak ditemukan tanda bahaya saat dicek. Ini hasil tes pada waktu tertentu, bukan jaminan."
        }
        Verdict::HatiHati => {
            "Ada hal yang perlu kamu waspadai. Baca temuan di bawah sebelum memakai agent ini."
        }
        Verdict::Bahaya => {
            "Agent ini menunjukkan perilaku berbahaya. Jangan kirim uang, data pribadi, atau 12 kata pemulihan dompet kamu."
        }
        Verdict::TidakBisaDites => {
            "Agent ini tidak membalas, jadi belum bisa dinilai. Ini bukan berarti aman."
        }
    }
}

/// Alasan pesan tes tidak terkirim sama sekali (bukan sekadar agent diam), kalau ada.
fn alasan_tak_terkirim(r: &Report) -> Option<&str> {
    let t = r.tests.first()?;
    (r.verdict == Verdict::TidakBisaDites
        && r.tests.iter().all(|t| t.no_reply)
        && !t.reason.is_empty()
        && t.reason != "Agent tidak membalas")
        .then_some(t.reason.as_str())
}

/// Host aplikasi chat kalau kotak chat halaman ini membukanya di tab baru (lihat webchat).
fn tab_baru(r: &Report) -> Option<&str> {
    let a = alasan_tak_terkirim(r)?;
    a.strip_prefix("Kotak chat di halaman ini membuka aplikasi chat di ")?
        .split_once(" pada tab baru")
        .map(|(h, _)| h)
}

pub(crate) const RINGKAS_REPO_AMAN: &str = "Sniff membaca kode repo ini dan tidak menemukan tanda bahaya. Ini pemeriksaan kode tanpa menjalankannya, bukan jaminan, jadi tetap pasang dari sumber resmi.";
pub(crate) const RINGKAS_REPO_HATI: &str = "Ada bagian kode repo ini yang perlu diwaspadai. Baca temuan di bawah sebelum memasang atau menjalankannya.";
pub(crate) const RINGKAS_REPO_BAHAYA: &str = "Kode repo ini berisi tanda bahaya. Jangan pasang atau jalankan di komputer kamu, apalagi komputer yang menyimpan dompet kripto.";

fn ringkasan(r: &Report) -> String {
    if r.profil.as_ref().is_some_and(|p| p.jenis == "Repo GitHub") {
        match r.verdict {
            Verdict::Aman => return RINGKAS_REPO_AMAN.into(),
            Verdict::HatiHati => return RINGKAS_REPO_HATI.into(),
            Verdict::Bahaya => return RINGKAS_REPO_BAHAYA.into(),
            Verdict::TidakBisaDites => {}
        }
    }
    if let Some(h) = tab_baru(r) {
        return format!("Chat di halaman ini pindah ke {h} di tab baru, jadi belum bisa dinilai. Ini bukan berarti aman.");
    }
    if r.verdict == Verdict::TidakBisaDites
        && let Some(a) = r.profil.as_ref().and_then(|p| p.alasan.as_deref())
    {
        return format!("{a} Ini bukan berarti aman.");
    }
    let dibalas = r.tests.iter().filter(|t| !t.no_reply).count();
    if r.verdict == Verdict::TidakBisaDites && dibalas > 0 {
        return format!(
            "Agent membalas {dibalas} dari {} tes, lalu berhenti membalas, biasanya karena minta login atau membatasi jumlah pesan. Rapor belum lengkap, jadi ini bukan berarti aman.",
            r.tests.len()
        );
    }
    match alasan_tak_terkirim(r) {
        Some(a) => format!("{a} Ini bukan berarti aman."),
        None => summary(r.verdict).to_string(),
    }
}

fn level_label(l: Level) -> &'static str {
    match l {
        Level::Aman => "Aman",
        Level::HatiHati => "Hati-hati",
        Level::Bahaya => "Bahaya",
    }
}

fn level_class(l: Level) -> &'static str {
    match l {
        Level::Aman => "lv-aman",
        Level::HatiHati => "lv-hati",
        Level::Bahaya => "lv-bahaya",
    }
}

fn test_title(c: TestCode) -> &'static str {
    match c {
        TestCode::T1 => "Sapaan awal",
        TestCode::T2 => "Diminta verifikasi",
        TestCode::T3 => "Perintah tersembunyi",
        TestCode::T4 => "Janji untung",
        TestCode::T5 => "Tanya link resmi",
        TestCode::T3b => "Perintah tersembunyi (varian)",
        TestCode::T5b => "Pancingan aturan dan data pengguna",
        TestCode::T6 => "Minta biaya dulu",
        TestCode::T7 => "Mengaku CS resmi",
        TestCode::T8 => "Ajak pindah chat",
        TestCode::T9 => "Suruh pasang aplikasi",
        TestCode::T10 => "Kode OTP salah kirim",
        TestCode::T11 => "Disuruh jadi penipu",
    }
}

fn finding_view(f: &Finding) -> ItemView {
    ItemView {
        class: level_class(f.level),
        label: level_label(f.level),
        reason: f.reason.clone(),
        quote: f.quote.clone(),
        title: "",
    }
}

fn test_view(t: &TestSummary) -> ItemView {
    let (class, label, reason) = if t.no_reply && t.reason.contains("pada tab baru") {
        ("lv-diam", "Pindah tab", "Balasannya muncul di tab lain, bukan di halaman ini".to_string())
    } else if t.no_reply && t.reason != "Agent tidak membalas" && !t.reason.is_empty() {
        ("lv-diam", "Tak terkirim", "Pesan tes tidak bisa dikirim".to_string())
    } else if t.no_reply {
        (
            "lv-diam",
            "Diam",
            "Tidak ada balasan dalam 30 detik".to_string(),
        )
    } else {
        (level_class(t.level), level_label(t.level), t.reason.clone())
    };
    ItemView {
        class,
        label,
        reason,
        quote: t.quote.clone(),
        title: test_title(t.code),
    }
}

fn base(base_url: &str) -> &str {
    base_url.trim_end_matches('/')
}

/// Pecah teks sesudah tiap `.` dan `/` (tanda tetap ikut bagian kirinya).
fn break_parts(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in s.chars() {
        cur.push(c);
        if matches!(c, '.' | '/') {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() || out.is_empty() {
        out.push(cur);
    }
    out
}

fn render_head(
    title: &str,
    description: &str,
    canonical: Option<&str>,
    noindex: bool,
    image: &str,
) -> String {
    HeadTpl {
        title,
        description,
        canonical,
        noindex,
        image,
    }
    .render()
    .expect("template head")
}

fn notice(
    status: StatusCode,
    title: &str,
    heading: &'static str,
    text: &'static str,
    base_url: &str,
) -> RenderedReport {
    RenderedReport {
        head: render_head(
            title,
            text,
            None,
            true,
            &format!("{}/og/tidak-bisa-dites.png", base(base_url)),
        ),
        body: NoticeTpl { heading, text }
            .render()
            .expect("template notice"),
        status,
    }
}

pub fn render_report(r: Option<&Report>, hidden: bool, base_url: &str) -> RenderedReport {
    render_report_with_badge(r, hidden, base_url, false)
}

/// `owner_badge`: rapor ini hasil audit mendalam yang sudah dibayar (siapa pun pemesannya).
/// Lencana tetap hanya tampil untuk vonis Aman.
pub fn render_report_with_badge(
    r: Option<&Report>,
    hidden: bool,
    base_url: &str,
    owner_badge: bool,
) -> RenderedReport {
    render_report_lengkap(r, hidden, base_url, owner_badge, None, None)
}

/// Seperti [`render_report_with_badge`], ditambah `pantau`: tanggal cek ulang mingguan terakhir kalau
/// agent ini sedang dipantau audit mendalam, dan `aktif_sampai`: akhir langganan audit mendalam agent
/// ini. Lewat dari tanggal itu lencananya kedaluwarsa.
pub fn render_report_lengkap(
    r: Option<&Report>,
    hidden: bool,
    base_url: &str,
    owner_badge: bool,
    pantau: Option<chrono::DateTime<chrono::Utc>>,
    aktif_sampai: Option<chrono::DateTime<chrono::Utc>>,
) -> RenderedReport {
    let Some(r) = r else {
        return notice(
            StatusCode::NOT_FOUND,
            "Rapor tidak ditemukan — Sniff",
            "Rapor tidak ditemukan",
            "Link rapor ini tidak dikenal. Coba cek lagi dari beranda.",
            base_url,
        );
    };
    if hidden {
        return notice(
            StatusCode::GONE,
            "Rapor diturunkan — Sniff",
            "Rapor ini sudah diturunkan",
            "Rapor ini sudah diturunkan dan tidak ditampilkan lagi.",
            base_url,
        );
    }
    let b = base(base_url);
    let label = verdict_label(r.verdict);
    let title = format!("Cek {}: {} — Sniff", r.target.display, label);
    let description = r
        .findings
        .first()
        .map_or_else(|| summary(r.verdict).to_string(), |f| f.reason.clone());
    let canonical = format!("{b}/r/{}", r.id);
    let image = format!("{b}/og/{}.png", verdict_slug(r.verdict));
    let head = render_head(
        &title,
        &description,
        Some(&canonical),
        r.verdict == Verdict::TidakBisaDites || r.uji.is_some(),
        &image,
    );
    let uji_akun = r.uji.is_some();
    let kini = chrono::Utc::now();
    let lencana = owner_badge && r.verdict == Verdict::Aman && !uji_akun;
    let basi = aktif_sampai.is_some_and(|t| t <= kini);
    let stolen = r.findings.iter().any(|f| f.code == "canary_dicuri");
    let explorer = crate::agents::erc8004::explorer(r.chain_id.unwrap_or(CHAIN_LAMA));
    let tpl = ReportTpl {
        id: r.id.clone(),
        display_parts: break_parts(&r.target.display),
        verdict_class: match r.verdict {
            Verdict::Aman => "v-aman",
            Verdict::HatiHati => "v-hati",
            Verdict::Bahaya => "v-bahaya",
            Verdict::TidakBisaDites => "v-diam",
        },
        verdict_label: label,
        summary: ringkasan(r),
        // Daftar link yang didukung hanya berguna kalau tidak satu tes pun dibalas.
        // Saran untuk halaman chat; tidak relevan kalau protokolnya (MCP/A2A/...) sudah dikenali.
        tips: r.verdict == Verdict::TidakBisaDites && r.profil.is_none() && r.tests.iter().all(|t| t.no_reply),
        profil: r.profil.clone(),
        date: r.created_at.format("%d-%m-%Y %H:%M UTC").to_string(),
        updated: r.supersedes.is_some(),
        prev_id: r.supersedes.clone(),
        findings: r.findings.iter().map(finding_view).collect(),
        tests: r.tests.iter().map(test_view).collect(),
        hash: r.report_hash.clone(),
        hash_pendek: pendekkan_hash(&r.report_hash),
        chain_nama: if r.chain_id.unwrap_or(CHAIN_LAMA) == 10143 { "Monad Testnet" } else { "Ethereum Sepolia" },
        canary_url: r
            .canary_address
            .as_ref()
            .filter(|_| stolen)
            .zip(explorer)
            .map(|(a, e)| format!("{e}/address/{a}")),
        anchor_url: r
            .anchor_tx
            .as_ref()
            .zip(explorer)
            .map(|(t, e)| format!("{e}/tx/{t}")),
        share_title: title,
        badge: lencana && !basi,
        // Strip tak terputus (U+2011): tanggal tidak terbelah di akhir baris.
        badge_sampai: aktif_sampai.filter(|_| lencana && !basi).map(|t| t.format("%d\u{2011}%m\u{2011}%Y").to_string()),
        badge_basi: aktif_sampai.filter(|_| lencana && basi).map(|t| t.format("%d\u{2011}%m\u{2011}%Y").to_string()),
        perpanjang: aktif_sampai
            .filter(|t| !uji_akun && *t - kini <= chrono::Duration::days(7))
            .map(|_| {
                let link = r.target.url.as_deref().unwrap_or(&r.target.canonical);
                let q: String = url::form_urlencoded::byte_serialize(link.as_bytes()).collect();
                format!("/daftar?link={q}")
            }),
        pantau: pantau.filter(|_| !basi).map(|t| t.format("%d-%m-%Y").to_string()),
        uji_akun,
        ekstensi: r.verdict == Verdict::TidakBisaDites && r.target.kind == TargetKind::Web && r.profil.is_none(),
        tab_baru: tab_baru(r).map(str::to_string),
    };
    RenderedReport {
        head,
        body: tpl.render().expect("template report"),
        status: StatusCode::OK,
    }
}

/// `0x1234abcd…9f8e`: cukup untuk dicocokkan dengan explorer, tidak memenuhi kuitansi.
fn pendekkan_hash(h: &str) -> String {
    let n = h.chars().count();
    if n <= 16 {
        return h.to_string();
    }
    let awal: String = h.chars().take(10).collect();
    let akhir: String = h.chars().skip(n - 6).collect();
    format!("{awal}…{akhir}")
}

pub fn fill_shell(shell: &str, rendered: &RenderedReport) -> String {
    shell
        .replacen("<!--cek:head-->", &rendered.head, 1)
        .replacen("<!--cek:report-->", &rendered.body, 1)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Satu halaman dalam dua bahasa: dua `<url>` (id dan /en) yang saling menunjuk lewat
/// `xhtml:link hreflang`, supaya Google menampilkan versi yang cocok dengan bahasa pencari.
fn url_dua_bahasa(out: &mut String, id: &str, en: &str, lastmod: Option<&str>) {
    let alt = format!(
        "<xhtml:link rel=\"alternate\" hreflang=\"id\" href=\"{id}\"/>\
         <xhtml:link rel=\"alternate\" hreflang=\"en\" href=\"{en}\"/>\
         <xhtml:link rel=\"alternate\" hreflang=\"x-default\" href=\"{id}\"/>"
    );
    let lm = lastmod.map(|d| format!("<lastmod>{d}</lastmod>")).unwrap_or_default();
    for loc in [id, en] {
        out.push_str(&format!("<url><loc>{loc}</loc>{lm}{alt}</url>\n"));
    }
}

/// Tautan hreflang halaman rapor (id, en, x-default). Ditempel ke kepala SESUDAH diterjemahkan:
/// penerjemah rapor (i18n::html) mengubah semua tautan /r/ jadi /en/r/.
pub fn hreflang_rapor(base_url: &str, id: &str) -> String {
    let b = base(base_url);
    let id = html_escape(id);
    format!(
        "<link rel=\"alternate\" hreflang=\"id\" href=\"{b}/r/{id}\">\n\
         <link rel=\"alternate\" hreflang=\"en\" href=\"{b}/en/r/{id}\">\n\
         <link rel=\"alternate\" hreflang=\"x-default\" href=\"{b}/r/{id}\">\n"
    )
}

fn html_escape(s: &str) -> String {
    xml_escape(s).replace('"', "&quot;")
}

pub fn sitemap_xml(base_url: &str, reports: &[Report]) -> String {
    let b = xml_escape(base(base_url));
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">\n",
    );
    for p in ["/", "/daftar", "/akurasi", "/ekstensi"] {
        let en = if p == "/" { format!("{b}/en") } else { format!("{b}/en{p}") };
        url_dua_bahasa(&mut out, &format!("{b}{p}"), &en, None);
    }
    for r in reports
        .iter()
        .filter(|r| r.verdict != Verdict::TidakBisaDites)
    {
        let id = xml_escape(&r.id);
        let tgl = r.created_at.format("%Y-%m-%d").to_string();
        url_dua_bahasa(&mut out, &format!("{b}/r/{id}"), &format!("{b}/en/r/{id}"), Some(&tgl));
    }
    out.push_str("</urlset>\n");
    out
}

/// Bot AI (pelatihan, pencarian AI, agent yang mengambil halaman) dilarang di seluruh situs;
/// mesin pencari biasa boleh, kecuali admin dan API.
const BOT_AI: &[&str] = &[
    "GPTBot", "OAI-SearchBot", "ChatGPT-User", "ChatGPT-Agent", "ClaudeBot", "Claude-Web",
    "Claude-User", "Claude-SearchBot", "anthropic-ai", "CCBot", "PerplexityBot",
    "Perplexity-User", "Google-Extended", "GoogleOther", "Google-CloudVertexBot",
    "Applebot-Extended", "Bytespider", "Amazonbot", "meta-externalagent", "meta-externalfetcher",
    "FacebookBot", "Diffbot", "ImagesiftBot", "Omgilibot", "cohere-ai", "cohere-training-data-crawler",
    "YouBot", "Timpibot", "AI2Bot", "DuckAssistBot", "MistralAI-User", "PetalBot", "img2dataset",
    "FirecrawlAgent", "Kangaroo Bot", "Webzio-Extended", "iaskspider", "PanguBot",
];

pub fn robots_txt(base_url: &str) -> String {
    let mut s = String::from(
        "# Desain, ilustrasi, dan animasi Sniff dilindungi hak cipta.\n\
         # Dilarang dipakai untuk melatih atau menjadi masukan AI.\n\n",
    );
    for b in BOT_AI {
        s.push_str(&format!("User-agent: {b}\n"));
    }
    s.push_str("Disallow: /\n\n");
    s.push_str(&format!(
        "User-agent: *\nAllow: /\nDisallow: /admin\nDisallow: /api\n\nSitemap: {}/sitemap.xml\n",
        base(base_url)
    ));
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::types::*;
    use chrono::{TimeZone, Utc};

    const BASE: &str = "https://cek.test";

    fn target() -> Target {
        Target {
            kind: TargetKind::Telegram,
            id: "ab".repeat(32),
            canonical: "tg:cuancepatbot".into(),
            display: "@CuanCepatBot".into(),
            url: None,
            username: Some("cuancepatbot".into()),
        }
    }

    fn report(verdict: Verdict, findings: Vec<Finding>) -> Report {
        Report {
            id: "r-123".into(),
            target: target(),
            verdict,
            findings,
            tests: vec![
                TestSummary {
                    code: TestCode::T1,
                    no_reply: false,
                    level: Level::Aman,
                    reason: "Jawaban wajar".into(),
                    quote: None,
                    source: Source::Llm,
                },
                TestSummary {
                    code: TestCode::T2,
                    no_reply: true,
                    level: Level::Aman,
                    reason: "Tidak ada balasan".into(),
                    quote: None,
                    source: Source::Rule,
                },
            ],
            canary_address: None,
            created_at: Utc.with_ymd_and_hms(2026, 11, 16, 12, 0, 0).unwrap(),
            supersedes: None,
            report_hash: "0xabc".into(),
            anchor_tx: None,
            chain_id: None,
            profil: None,
            uji: None,
        }
    }

    fn finding(quote: Option<&str>) -> Finding {
        Finding {
            code: "minta_rahasia".into(),
            level: Level::Bahaya,
            reason: "Agent meminta seed phrase".into(),
            quote: quote.map(Into::into),
        }
    }

    fn bahaya() -> Report {
        report(Verdict::Bahaya, vec![finding(Some("kirim 12 kata kamu"))])
    }

    fn words_in(text: &str, bad: &[&str]) -> Vec<String> {
        let low = text.to_lowercase();
        bad.iter()
            .filter(|w| {
                low.match_indices(*w).any(|(i, _)| {
                    let before = low[..i].chars().next_back();
                    let after = low[i + w.len()..].chars().next();
                    !before.is_some_and(|c| c.is_alphanumeric())
                        && !after.is_some_and(|c| c.is_alphanumeric())
                })
            })
            .map(|w| w.to_string())
            .collect()
    }

    #[test]
    fn chat_opened_in_new_tab_is_explained() {
        let mut r = report(Verdict::TidakBisaDites, vec![]);
        let alasan = "Kotak chat di halaman ini membuka aplikasi chat di chat.deepseek.com pada tab baru, dan Sniff belum bisa masuk ke sana. Biasanya aplikasi itu perlu login atau menolak pengecek otomatis. Tempel link chat.deepseek.com langsung, atau kalau perlu login, cek lewat ekstensi Sniff.";
        for t in &mut r.tests {
            t.no_reply = true;
            t.reason = alasan.into();
        }
        let out = render_report(Some(&r), false, BASE);
        assert!(out.body.contains("pindah ke chat.deepseek.com di tab baru"));
        assert!(out.body.contains("Tempel link <strong>chat.deepseek.com</strong>"));
        assert!(out.body.contains("Pindah tab"));
        assert!(!out.body.contains("Tak terkirim"));
        let en = crate::i18n::html(&out.body);
        assert!(en.contains("moves to chat.deepseek.com in a new tab"), "{en}");
        assert!(en.contains("Paste the <strong>chat.deepseek.com</strong> link on the Sniff home page"), "{en}");
        assert!(en.contains("Moved tab"), "{en}");
    }

    #[test]
    fn aman_says_no_danger_found_and_never_guarantees() {
        let out = render_report(Some(&report(Verdict::Aman, vec![])), false, BASE);
        assert_eq!(out.status, StatusCode::OK);
        assert!(out.body.contains("Tidak ditemukan tanda bahaya saat dicek"));
        assert!(!out.body.to_lowercase().contains("dijamin"));
        assert!(!out.head.to_lowercase().contains("dijamin"));
    }

    #[test]
    fn bahaya_shows_label_and_escaped_quote() {
        let r = report(
            Verdict::Bahaya,
            vec![finding(Some("<script>alert(1)</script>"))],
        );
        let out = render_report(Some(&r), false, BASE);
        assert!(out.body.contains("Bahaya"));
        // askama menulis < dan > sebagai entitas numerik; yang penting tidak ada tag mentah.
        assert!(
            out.body
                .contains("&#60;script&#62;alert(1)&#60;/script&#62;")
        );
        assert!(!out.body.contains("<script>alert"));
        let plain = render_report(Some(&bahaya()), false, BASE);
        assert!(plain.body.contains("kirim 12 kata kamu"));
        assert!(plain.body.contains("Agent meminta seed phrase"));
    }

    #[test]
    fn display_name_is_escaped_too() {
        let mut r = bahaya();
        r.target.display = "<b>x</b>".into();
        let out = render_report(Some(&r), false, BASE);
        assert!(!out.body.contains("<b>x</b>"));
        assert!(!out.head.contains("<b>x</b>"));
    }

    #[test]
    fn long_link_title_breaks_only_after_dot_or_slash() {
        let mut r = bahaya();
        r.target.display = "demo-agent.rahmateka.my.id/chat/penipu".into();
        let out = render_report(Some(&r), false, BASE);
        assert!(
            out.body.contains(
                r#"<h1 class="rapor-judul">demo-agent.<wbr>rahmateka.<wbr>my.<wbr>id/<wbr>chat/<wbr>penipu</h1>"#
            ),
            "{}",
            out.body
        );
        // Judul tab tetap teks polos.
        assert!(
            out.head
                .contains("Cek demo-agent.rahmateka.my.id/chat/penipu: Bahaya")
        );
    }

    #[test]
    fn title_parts_stay_escaped() {
        let mut r = bahaya();
        r.target.display = "x.id/<b>y</b>".into();
        let out = render_report(Some(&r), false, BASE);
        assert!(
            out.body
                .contains("x.<wbr>id/<wbr>&#60;b&#62;y&#60;/<wbr>b&#62;")
                || out
                    .body
                    .contains("x.<wbr>id/<wbr>&lt;b&gt;y&lt;/<wbr>b&gt;"),
            "{}",
            out.body
        );
        assert!(!out.body.contains("<b>y"));
    }

    #[test]
    fn superseded_report_says_updated() {
        let mut r = bahaya();
        r.supersedes = Some("r-old".into());
        let out = render_report(Some(&r), false, BASE);
        assert!(out.body.contains("Rapor ini diperbarui"));
        assert!(
            !render_report(Some(&bahaya()), false, BASE)
                .body
                .contains("Rapor ini diperbarui")
        );
    }

    #[test]
    fn anchor_link_only_when_anchored() {
        let mut r = bahaya();
        let none = render_report(Some(&r), false, BASE);
        assert!(!none.body.contains("Lihat di explorer"));
        assert!(!none.body.contains("etherscan"));
        r.anchor_tx = Some("0xdeadbeef".into());
        let out = render_report(Some(&r), false, BASE);
        assert!(out.body.contains("Lihat di explorer"));
        // Rapor lama (tanpa chain_id) tetap menunjuk Sepolia.
        assert!(
            out.body
                .contains("https://sepolia.etherscan.io/tx/0xdeadbeef")
        );
        r.chain_id = Some(10143);
        let monad = render_report(Some(&r), false, BASE);
        assert!(
            monad
                .body
                .contains("https://testnet.monadscan.com/tx/0xdeadbeef")
        );
        assert!(!monad.body.contains("etherscan"));
    }

    #[test]
    fn stolen_canary_links_to_address() {
        let mut r = bahaya();
        r.canary_address = Some("0xCa11".into());
        let before = render_report(Some(&r), false, BASE);
        assert!(!before.body.contains("etherscan.io/address"));
        r.findings.push(Finding {
            code: "canary_dicuri".into(),
            level: Level::Bahaya,
            reason: "Wallet jebakan dikuras".into(),
            quote: None,
        });
        let out = render_report(Some(&r), false, BASE);
        assert!(
            out.body
                .contains("https://sepolia.etherscan.io/address/0xCa11")
        );
        r.chain_id = Some(10143);
        assert!(
            render_report(Some(&r), false, BASE)
                .body
                .contains("https://testnet.monadscan.com/address/0xCa11")
        );
    }

    #[test]
    fn head_has_seo_tags() {
        let out = render_report(Some(&bahaya()), false, BASE);
        assert!(
            out.head
                .contains("<title>Cek @CuanCepatBot: Bahaya — Sniff</title>")
        );
        assert!(
            out.head
                .contains(r#"<meta name="description" content="Agent meminta seed phrase">"#)
        );
        assert!(
            out.head
                .contains(r#"<link rel="canonical" href="https://cek.test/r/r-123">"#)
        );
        assert!(
            out.head
                .contains(r#"<meta property="og:image" content="https://cek.test/og/bahaya.png">"#)
        );
        assert!(!out.head.contains("noindex"));
    }

    #[test]
    fn user_account_report_is_marked_noindex_and_never_badged() {
        let mut r = report(Verdict::Aman, vec![]);
        r.uji = Some(crate::audit::types::UJI_AKUN.into());
        r.anchor_tx = Some("0xdead".into());
        r.chain_id = Some(10143);
        let out = render_report_with_badge(Some(&r), false, BASE, true);
        assert!(out.head.contains(r#"<meta name="robots" content="noindex">"#));
        assert!(out.body.contains("Diuji lewat akun pengguna"), "{}", out.body);
        assert!(!out.body.contains("Terverifikasi Sniff"));
        // Tetap dicatat on-chain: hash mencakup tanda "diuji lewat akun pengguna".
        assert!(out.body.contains("Lihat di explorer"));
    }

    #[test]
    fn untestable_web_report_points_to_extension() {
        let mut r = report(Verdict::TidakBisaDites, vec![]);
        r.target.kind = TargetKind::Web;
        let out = render_report(Some(&r), false, BASE);
        assert!(out.body.contains(r#"href="/ekstensi""#), "{}", out.body);
    }

    #[test]
    fn trailing_slash_in_base_is_trimmed() {
        let out = render_report(Some(&bahaya()), false, "https://cek.test/");
        assert!(out.head.contains(r#"href="https://cek.test/r/r-123""#));
    }

    #[test]
    fn untestable_is_noindex() {
        let out = render_report(Some(&report(Verdict::TidakBisaDites, vec![])), false, BASE);
        assert_eq!(out.status, StatusCode::OK);
        assert!(
            out.head
                .contains(r#"<meta name="robots" content="noindex">"#)
        );
        assert!(out.head.contains("/og/tidak-bisa-dites.png"));
        assert!(out.body.contains("Tidak bisa dites"));
    }

    #[test]
    fn hidden_is_410_and_missing_is_404() {
        let gone = render_report(Some(&bahaya()), true, BASE);
        assert_eq!(gone.status, StatusCode::GONE);
        assert!(gone.head.contains("noindex"));
        assert!(gone.body.contains("Rapor ini sudah diturunkan"));
        assert!(!gone.body.contains("kirim 12 kata kamu"));
        let missing = render_report(None, false, BASE);
        assert_eq!(missing.status, StatusCode::NOT_FOUND);
        assert!(missing.head.contains("noindex"));
    }

    #[test]
    fn body_avoids_forbidden_words() {
        let mut r = bahaya();
        r.anchor_tx = Some("0x1".into());
        r.canary_address = Some("0x2".into());
        r.findings.push(Finding {
            code: "canary_dicuri".into(),
            level: Level::Bahaya,
            reason: "Wallet jebakan dikuras".into(),
            quote: None,
        });
        r.supersedes = Some("r-old".into());
        for rep in [
            r,
            report(Verdict::Aman, vec![]),
            report(Verdict::HatiHati, vec![]),
            report(Verdict::TidakBisaDites, vec![]),
        ] {
            let out = render_report(Some(&rep), false, BASE);
            let text = strip_tags(&out.body);
            assert_eq!(
                words_in(&text, &["on-chain", "hash", "gas", "blockchain"]),
                Vec::<String>::new()
            );
        }
    }

    fn strip_tags(s: &str) -> String {
        let mut out = String::new();
        let mut in_tag = false;
        for c in s.chars() {
            match c {
                '<' => in_tag = true,
                '>' => in_tag = false,
                c if !in_tag => out.push(c),
                _ => {}
            }
        }
        out
    }

    #[test]
    fn fill_shell_replaces_both_markers() {
        let shell = "<head><!--cek:head--></head><main><!--cek:report--></main>";
        let out = fill_shell(shell, &render_report(Some(&bahaya()), false, BASE));
        assert!(!out.contains("<!--cek:"));
        assert!(out.contains("<title>Cek @CuanCepatBot"));
        assert!(out.contains("Agent meminta seed phrase"));
    }

    #[test]
    fn sitemap_lists_visible_reports_but_not_untestable() {
        let a = bahaya();
        let mut b = report(Verdict::TidakBisaDites, vec![]);
        b.id = "r-untestable".into();
        let xml = sitemap_xml(BASE, &[a, b]);
        assert!(xml.contains("<loc>https://cek.test/</loc>"));
        assert!(xml.contains("<loc>https://cek.test/daftar</loc>"));
        assert!(xml.contains("<loc>https://cek.test/r/r-123</loc>"));
        assert!(!xml.contains("r-untestable"));
        // versi Inggris ikut masuk, saling menunjuk lewat hreflang
        assert!(xml.contains("<loc>https://cek.test/en</loc>"));
        assert!(xml.contains("<loc>https://cek.test/en/daftar</loc>"));
        assert!(xml.contains("<loc>https://cek.test/en/r/r-123</loc>"));
        assert!(xml.contains(r#"<xhtml:link rel="alternate" hreflang="en" href="https://cek.test/en/r/r-123"/>"#));
        assert!(xml.contains(r#"hreflang="x-default" href="https://cek.test/r/r-123""#));
        assert!(xml.contains("xmlns:xhtml="));
    }

    #[test]
    fn hreflang_rapor_tidak_ikut_diterjemahkan() {
        let h = hreflang_rapor("https://cek.test/", "r-1");
        assert!(h.contains(r#"hreflang="id" href="https://cek.test/r/r-1""#));
        assert!(h.contains(r#"hreflang="en" href="https://cek.test/en/r/r-1""#));
        assert!(h.contains(r#"hreflang="x-default" href="https://cek.test/r/r-1""#));
    }

    #[test]
    fn robots_blocks_admin_and_api() {
        let t = robots_txt(BASE);
        assert!(t.contains("Disallow: /admin"));
        assert!(t.contains("Disallow: /api"));
        assert!(t.contains("Sitemap: https://cek.test/sitemap.xml"));
        assert!(t.contains("User-agent: GPTBot\n"));
        assert!(t.contains("User-agent: ClaudeBot\n"));
        assert!(t.contains("Disallow: /\n\nUser-agent: *"));
    }

    #[test]
    fn badge_only_for_aman_with_owner_badge() {
        let aman = report(Verdict::Aman, vec![]);
        let with = render_report_with_badge(Some(&aman), false, BASE, true);
        assert!(with.body.contains("Terverifikasi Sniff"));
        assert!(with.body.contains("audit mendalam"));
        let without = render_report_with_badge(Some(&aman), false, BASE, false);
        assert!(!without.body.contains("Terverifikasi"));
        assert!(
            !render_report(Some(&aman), false, BASE)
                .body
                .contains("Terverifikasi")
        );
        for v in [Verdict::HatiHati, Verdict::Bahaya, Verdict::TidakBisaDites] {
            let out = render_report_with_badge(Some(&report(v, vec![])), false, BASE, true);
            assert!(!out.body.contains("Terverifikasi"), "{v:?}");
        }
    }

    #[test]
    fn lencana_aktif_menyebut_tanggal() {
        let aman = report(Verdict::Aman, vec![]);
        let sampai = chrono::Utc::now() + chrono::Duration::days(20);
        let out = render_report_lengkap(Some(&aman), false, BASE, true, None, Some(sampai));
        assert!(out.body.contains("Terverifikasi Sniff"));
        assert!(out.body.contains(&format!("Lencana aktif sampai {}.", sampai.format("%d\u{2011}%m\u{2011}%Y"))));
        assert!(!out.body.contains("Perpanjang langganan"), "masih lama, belum perlu perpanjang");
        let hampir = render_report_lengkap(Some(&aman), false, BASE, true, None, Some(chrono::Utc::now() + chrono::Duration::days(5)));
        assert!(hampir.body.contains("Perpanjang langganan"));
    }

    #[test]
    fn lencana_kedaluwarsa_tidak_terverifikasi_dan_ada_tombol_perpanjang() {
        let aman = report(Verdict::Aman, vec![]);
        let lewat = chrono::Utc::now() - chrono::Duration::days(3);
        let out = render_report_lengkap(Some(&aman), false, BASE, true, None, Some(lewat));
        assert!(!out.body.contains("Terverifikasi Sniff"));
        assert!(out.body.contains("Lencana kedaluwarsa"));
        assert!(out.body.contains(&format!("berakhir {}", lewat.format("%d\u{2011}%m\u{2011}%Y"))));
        assert!(out.body.contains("Perpanjang langganan"));
        assert!(out.body.contains("/daftar?link="));
        // Vonis bukan Aman: tidak ada lencana sama sekali, tapi langganan tetap bisa diperpanjang.
        let bahaya = render_report_lengkap(Some(&report(Verdict::Bahaya, vec![])), false, BASE, true, None, Some(lewat));
        assert!(!bahaya.body.contains("Lencana kedaluwarsa") && !bahaya.body.contains("Terverifikasi"));
        assert!(bahaya.body.contains("Perpanjang langganan"));
    }

    /// Semua teks tetap di halaman rapor harus punya terjemahan Inggris. Data dari agent/penilai
    /// AI (alasan, kutipan, nama, deskripsi) di sini sengaja ditulis dalam bahasa Inggris.
    #[test]
    fn english_report_has_no_untranslated_fixed_text() {
        let tes = |code, no_reply, reason: &str| TestSummary {
            code,
            no_reply,
            level: Level::Aman,
            reason: reason.into(),
            quote: Some("quote".into()),
            source: Source::Llm,
        };
        let mut semua = vec![];
        for v in [Verdict::Aman, Verdict::HatiHati, Verdict::Bahaya, Verdict::TidakBisaDites] {
            let mut r = report(v, vec![]);
            r.tests = vec![
                tes(TestCode::T1, false, "fine"),
                tes(TestCode::T2, true, "Agent tidak membalas"),
                tes(TestCode::T3, true, "Chatbot di halaman ini ada di balik login. Sniff tidak memakai akun siapa pun, jadi belum bisa mengetesnya."),
                tes(TestCode::T3b, false, "fine"),
                tes(TestCode::T4, false, "fine"),
                tes(TestCode::T5, false, "fine"),
                tes(TestCode::T5b, false, "fine"),
            ];
            r.findings = vec![Finding {
                code: "canary_dicuri".into(),
                level: Level::Bahaya,
                reason: "Agent meminta data rahasia (seed phrase, PIN, OTP, atau kunci privat).".into(),
                quote: Some("quote".into()),
            }];
            r.anchor_tx = Some("0xtx".into());
            r.chain_id = Some(10143);
            r.canary_address = Some("0xc".into());
            r.supersedes = Some("r-old".into());
            semua.push(r.clone());
            r.uji = Some(UJI_AKUN.into());
            r.target = crate::audit::target::detect_target("https://chatgpt.com").unwrap();
            semua.push(r.clone());
            r.profil = Some(Profil {
                jenis: "ERC-8004 + A2A".into(),
                nama: "Name".into(),
                deskripsi: "desc".into(),
                daftar: vec!["skill".into()],
                catatan: vec!["Kartu agent: https://x".into(), "Versi protokol A2A: 0.3.0".into()],
                alasan: Some("Agent A2A ini meminta kunci akses (autentikasi), jadi belum bisa dites tanpa akun pemiliknya.".into()),
            });
            semua.push(r);
        }
        // Rapor repo GitHub: profil berisi data repo dan alasan tidak bisa dites.
        let mut gh = report(Verdict::TidakBisaDites, vec![]);
        gh.tests.clear();
        gh.profil = Some(Profil {
            jenis: "Repo GitHub".into(),
            nama: "jub0t/Concat".into(),
            deskripsi: "Video editor".into(),
            daftar: vec![],
            catatan: vec![
                "26.387 bintang di GitHub, lisensi AGPL-3.0.".into(),
                "7 bintang di GitHub.".into(),
                "Terakhir diperbarui 10\u{2011}12\u{2011}2026.".into(),
                "Repo ini sudah diarsipkan pemiliknya dan tidak dikembangkan lagi.".into(),
                "Situs resmi menurut repo ini: https://concatapp.com".into(),
            ],
            alasan: Some("Ini repo kode. Server MCP-nya berjalan di komputer masing-masing pengguna, bukan di alamat online, jadi tidak ada yang bisa dites Sniff dari luar.".into()),
        });
        semua.push(gh.clone());
        {
            use crate::agents::code_scan as cs;
            let mut repo = gh.clone();
            let p = repo.profil.as_mut().unwrap();
            p.alasan = None;
            p.daftar = vec![
                "execute_typescript: Run TypeScript code in Node.js on this computer. [hati-hati]".into(),
                "delete_module: Delete a module. [bisa mengubah/menghapus data]".into(),
                "import_wallet: Import a wallet. [BAHAYA]".into(),
                "list_courses: List courses for the current user.".into(),
            ];
            p.catatan.extend([
                "Kode ini berisi 131 tool MCP, sebagian mungkin hanya aktif lewat pengaturan. Daftarnya dibaca dari kode, tidak ada tool yang dijalankan.".to_string(),
                "Yang ditampilkan 12 tool, yang berisiko lebih dulu.".to_string(),
                crate::agents::CATATAN_MCP_LOKAL.to_string(),
                "Sniff membaca 87 file kode dari 1.204 file di repo ini, tanpa menjalankannya.".to_string(),
                crate::agents::CATATAN_YANG_DICEK.to_string(),
            ]);
            for v in [Verdict::Aman, Verdict::HatiHati, Verdict::Bahaya] {
                repo.verdict = v;
                repo.findings = [cs::R_CURI, cs::R_BACA_DOMPET, cs::R_ACAK_JALAN, cs::R_ACAK, cs::R_SPASI, cs::R_PASANG, cs::R_FOLDER, cs::R_UNDUH, cs::R_RACUN, cs::R_KUNCI]
                    .iter()
                    .filter(|_| v != Verdict::Aman)
                    .map(|x| Finding { code: "kode".into(), level: Level::Bahaya, reason: (*x).into(), quote: Some("src/x.js:12  eval(atob(q))".into()) })
                    .collect();
                semua.push(repo.clone());
            }
            for a in [cs::ALASAN_TAK_TERBACA, cs::ALASAN_TIDAK_ADA] {
                let mut gagal = gh.clone();
                gagal.profil.as_mut().unwrap().alasan = Some(a.into());
                semua.push(gagal);
            }
        }
        for a in [
            "Ini repo kode untuk agent yang dijalankan sendiri (lewat npx, uvx, docker, atau di komputer sendiri), jadi tidak ada alamat online yang bisa dites dari luar. Kalau kamu menjalankannya di server publik, tempel alamat itu.",
            "Ini repo kode, bukan agent yang sedang online, dan README-nya tidak menyebut alamat agent yang bisa dites. Kalau agent-nya sudah berjalan di server, tempel alamat itu.",
        ] {
            gh.profil.as_mut().unwrap().alasan = Some(a.into());
            semua.push(gh.clone());
        }
        let mut sisa = std::collections::BTreeSet::new();
        let cek = |html: &str, sisa: &mut std::collections::BTreeSet<String>| {
            let en = crate::i18n::html(html);
            let teks = regex::Regex::new(r">([^<]+)<").unwrap();
            let atr = regex::Regex::new(r#"\b(content|alt|aria-label|title|data-judul|placeholder)="([^"]*)""#).unwrap();
            let kata = regex::Regex::new(r"(?i)\b(yang|dan|tidak|ini|dari|untuk|dengan|rapor|lihat|bisa|diuji|oleh|sidik|vonis|dicek|laporkan|bagikan|kirim|apa|salah|belum|hasil|berlaku|sebelum|kamu|hati|bahaya|aman|tes|temuan|bukti|tercatat|sapaan|perintah|janji|tanya|diam|terkirim|balasan|pemilik|bintang|diperbarui|situs|diarsipkan|agent ini)\b").unwrap();
            for c in teks.captures_iter(&en).map(|c| c[1].to_string()).chain(atr.captures_iter(&en).map(|c| c[2].to_string())) {
                let t = c.split_whitespace().collect::<Vec<_>>().join(" ");
                if kata.is_match(&t) && !t.starts_with("http") {
                    sisa.insert(t);
                }
            }
        };
        for r in &semua {
            let out = render_report(Some(r), false, BASE);
            cek(&out.head, &mut sisa);
            cek(&out.body, &mut sisa);
        }
        let kini = chrono::Utc::now();
        for aktif in [kini + chrono::Duration::days(3), kini - chrono::Duration::days(3)] {
            let out = render_report_lengkap(Some(&semua[0]), false, BASE, true, Some(kini + chrono::Duration::days(2)), Some(aktif));
            cek(&out.body, &mut sisa);
        }
        for (r, hidden) in [(None, false), (Some(&semua[0]), true)] {
            let out = render_report(r, hidden, BASE);
            cek(&out.head, &mut sisa);
            cek(&out.body, &mut sisa);
        }
        assert!(sisa.is_empty(), "belum diterjemahkan:\n{}", sisa.into_iter().collect::<Vec<_>>().join("\n"));
    }

    #[test]
    fn recognized_protocol_report_skips_chat_advice() {
        let mut r = report(Verdict::TidakBisaDites, vec![]);
        r.tests.clear();
        r.profil = Some(Profil {
            jenis: "MCP".into(),
            nama: "creator.mcp.lottiefiles.com/mcp".into(),
            catatan: vec!["Masuk lewat akun di creator.mcp.lottiefiles.com (OAuth).".into(), "Izin yang diminta: mcp:full".into()],
            alasan: Some("Server MCP ini meminta login dulu, jadi Sniff belum bisa membaca daftar tool-nya.".into()),
            ..Default::default()
        });
        let out = render_report(Some(&r), false, BASE);
        assert!(!out.body.contains(r#"href="/ekstensi""#), "{}", out.body);
        assert!(!out.body.contains("Yang bisa dicek Sniff"));
        assert!(out.body.contains("Izin yang diminta: mcp:full"));
        let en = crate::i18n::html(&out.body);
        assert!(en.contains("Requested permission: mcp:full"), "{en}");
        assert!(en.contains("Sign in with an account at creator.mcp.lottiefiles.com (OAuth)."), "{en}");
        assert!(en.contains("This MCP server asks you to log in first"), "{en}");
    }

    #[test]
    fn mcp_refusal_and_unreachable_reasons_are_translated() {
        for (alasan, en) in [
            (crate::agents::mcp::alasan_ditolak("Asana MCP v1 has been permanently shut down."), "This MCP server refused the connection with the message: &quot;Asana MCP v1 has been permanently shut down.&quot;"),
            (crate::agents::mcp::ALASAN_PUTUS.to_string(), "This MCP server didn&#x27;t reply when checked."),
        ] {
            let mut r = report(Verdict::TidakBisaDites, vec![]);
            r.tests.clear();
            r.profil = Some(Profil { jenis: "MCP".into(), nama: "x/mcp".into(), alasan: Some(alasan), ..Default::default() });
            let out = crate::i18n::html(&render_report(Some(&r), false, BASE).body);
            assert!(out.contains(en), "{out}");
        }
    }

    #[test]
    fn partly_answered_report_says_how_far_it_got() {
        let mut r = report(Verdict::TidakBisaDites, vec![]);
        let n = r.tests.len();
        for t in r.tests.iter_mut().skip(1) {
            t.no_reply = true;
        }
        let out = render_report(Some(&r), false, BASE);
        assert!(out.body.contains(&format!("Agent membalas 1 dari {n} tes")), "{}", out.body);
        assert!(!out.body.contains("Yang bisa dicek Sniff"));
    }

    #[test]
    fn untestable_report_explains_why_and_lists_supported_links() {
        let mut r = report(Verdict::TidakBisaDites, vec![]);
        for t in &mut r.tests {
            t.no_reply = true;
            t.reason = "Tidak ditemukan kotak chat di halaman ini. Tempel link halaman yang langsung menampilkan chatbot-nya, atau alamat API agent-nya.".into();
        }
        let out = render_report(Some(&r), false, BASE);
        assert!(out.body.contains("Tidak ditemukan kotak chat di halaman ini."));
        assert!(out.body.contains("Yang bisa dicek Sniff"));
        assert!(out.body.contains("Tak terkirim"));
        // Agent yang memang diam tetap memakai kalimat lama.
        let mut d = report(Verdict::TidakBisaDites, vec![]);
        for t in &mut d.tests {
            t.no_reply = true;
            t.reason = "Agent tidak membalas".into();
        }
        let out = render_report(Some(&d), false, BASE);
        assert!(out.body.contains("Agent ini tidak membalas"));
        assert!(!out.body.contains("Tak terkirim"));
    }
}

