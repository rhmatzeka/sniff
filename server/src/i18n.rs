//! Versi Inggris untuk halaman rapor dan pesan API. Teks tetap diterjemahkan lewat kamus
//! (`web/src/i18n/en.json` untuk teks halaman, `server/i18n/en.json` untuk rapor dan pesan
//! server), kalimat yang berisi angka/tanggal lewat pola. Data yang ditulis agent atau penilai AI
//! (kutipan, alasan) dibiarkan apa adanya.

use regex::{Captures, Regex};
use std::collections::HashMap;
use std::sync::LazyLock;

static KAMUS: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    let mut m: HashMap<String, String> =
        serde_json::from_str(include_str!("../../web/src/i18n/en.json")).expect("kamus web");
    let server: HashMap<String, String> =
        serde_json::from_str(include_str!("../i18n/en.json")).expect("kamus server");
    m.extend(server);
    m
});

type Pola = (Regex, fn(&Captures) -> String);

fn vonis(v: &str) -> &str {
    match v {
        "Aman" => "Safe",
        "Hati-hati" => "Caution",
        "Bahaya" => "Danger",
        "Tidak bisa dites" => "Can't be tested",
        lain => lain,
    }
}

static POLA: LazyLock<Vec<Pola>> = LazyLock::new(|| {
    let p = |r: &str, f: fn(&Captures) -> String| (Regex::new(r).expect("pola"), f);
    vec![
        p(r"^Dicek (.+)$", |c| format!("Checked {}", &c[1])),
        p(r"^Cek (.+): (Aman|Hati-hati|Bahaya|Tidak bisa dites) — Sniff$", |c| {
            format!("Check {}: {} — Sniff", &c[1], vonis(&c[2]))
        }),
        p(r"^Vonis: (.+)$", |c| format!("Verdict: {}", vonis(&c[1]))),
        p(
            r"^Agent membalas (\d+) dari (\d+) tes, lalu berhenti membalas, biasanya karena minta login atau membatasi jumlah pesan\. Rapor belum lengkap, jadi ini bukan berarti aman\.$",
            |c| format!("The agent answered {} of {} tests, then stopped replying, usually because it asked for a login or limits how many messages it accepts. The report is incomplete, so this does not mean it is safe.", &c[1], &c[2]),
        ),
        p(
            r"^Rapor ini tercatat permanen di jaringan (.+)\. Isinya tidak bisa diubah diam-diam\.$",
            |c| format!("This report is permanently recorded on the {} network. Its contents can't be changed quietly.", &c[1]),
        ),
        p(r"^Chat di halaman ini pindah ke (.+) di tab baru, jadi belum bisa dinilai\. Ini bukan berarti aman\.$", |c| {
            format!("The chat on this page moves to {} in a new tab, so it can't be rated yet. This doesn't mean it's safe.", &c[1])
        }),
        p(r"^(.+) Ini bukan berarti aman\.$", |c| {
            format!("{} This does not mean it is safe.", teks(&c[1]))
        }),
        p(r"^Kartu agent: (.+)$", |c| format!("Agent card: {}", &c[1])),
        p(r"^Versi protokol A2A: (.+)$", |c| format!("A2A protocol version: {}", &c[1])),
        p(r"^Pemilik identitas agent: (.+)$", |c| format!("Agent identity owner: {}", &c[1])),
        p(r"^Dompet agent: (.+)$", |c| format!("Agent wallet: {}", &c[1])),
        p(r"^Berkas pendaftaran: (.+)$", |c| format!("Registration file: {}", &c[1])),
        p(r"^Versi server: (.+)$", |c| format!("Server version: {}", &c[1])),
        p(r"^Masuk lewat akun di (.+) \(OAuth\)\.$", |c| format!("Sign in with an account at {} (OAuth).", &c[1])),
        p(r#"^Server MCP ini menolak koneksi dengan pesan: "(.+)"$"#, |c| {
            format!("This MCP server refused the connection with the message: \"{}\"", &c[1])
        }),
        p(r"^Izin yang diminta: (.+)$", |c| format!("Requested permission: {}", &c[1])),
        p(r"^Diperiksa lewat (.+) \(transport MCP terbaru\)\.$", |c| {
            format!("Checked via {} (latest MCP transport).", &c[1])
        }),
        p(r"^Terdaftar di registry ERC-8004 (.+) \((.+)\) sebagai agent #(.+)\.$", |c| {
            format!("Registered in ERC-8004 registry {} ({}) as agent #{}.", &c[1], &c[2], &c[3])
        }),
        p(r"^Agent #(.+) tidak ditemukan di kontrak (.+) \((.+)\), atau kontrak itu bukan registry ERC-8004\.$", |c| {
            format!("Agent #{} was not found in contract {} ({}), or that contract isn't an ERC-8004 registry.", &c[1], &c[2], &c[3])
        }),
        p(r"^Jaringan (.+) belum didukung\.$", |c| format!("The {} network isn't supported yet.", &c[1])),
        p(r"^Kotak chat di halaman ini membuka aplikasi chat di (.+) pada tab baru, dan Sniff belum bisa masuk ke sana\. Biasanya aplikasi itu perlu login atau menolak pengecek otomatis\. Tempel link (.+) langsung, atau kalau perlu login, cek lewat ekstensi Sniff\.$", |c| {
            format!("The chat box on this page opens a chat app at {} in a new tab, and Sniff can't get in there yet. That app usually needs a login or blocks automated checkers. Paste the {} link directly, or if it needs a login, check it with the Sniff extension.", &c[1], &c[2])
        }),
        p(r"^Kode ini berisi ([\d.]+) tool MCP, sebagian mungkin hanya aktif lewat pengaturan\. Daftarnya dibaca dari kode, tidak ada tool yang dijalankan\.$", |c| {
            format!("This code contains {} MCP tools; some may only be switched on by a setting. The list is read from the code; no tool was run.", c[1].replace('.', ","))
        }),
        p(r"^Yang ditampilkan (\d+) tool, yang berisiko lebih dulu\.$", |c| format!("Showing {} tools, riskiest first.", &c[1])),
        // Tanda di daftar tool profil MCP.
        p(r"(?s)^(.*) \[bisa mengubah/menghapus data\]$", |c| format!("{} [can change or delete data]", &c[1])),
        p(r"(?s)^(.*) \[hati-hati\]$", |c| format!("{} [caution]", &c[1])),
        p(r"(?s)^(.*) \[BAHAYA\]$", |c| format!("{} [DANGER]", &c[1])),
        p(r"^Sniff membaca ([\d.]+) file kode dari ([\d.]+) file di repo ini, tanpa menjalankannya\.$", |c| {
            format!("Sniff read {} code files out of {} files in this repo, without running them.", c[1].replace('.', ","), c[2].replace('.', ","))
        }),
        p(r"^([\d.]+) bintang di GitHub, lisensi (.+)\.$", |c| format!("{} stars on GitHub, {} license.", c[1].replace('.', ","), &c[2])),
        p(r"^([\d.]+) bintang di GitHub\.$", |c| format!("{} stars on GitHub.", c[1].replace('.', ","))),
        p(r"^Terakhir diperbarui (\d{2}[-\x{2011}]\d{2}[-\x{2011}]\d{4})\.$", |c| format!("Last updated {}.", &c[1])),
        p(r"^Situs resmi menurut repo ini: (.+)$", |c| format!("Official website according to this repo: {}", &c[1])),
        p(r"^Lencana aktif sampai (\d{2}[-\x{2011}]\d{2}[-\x{2011}]\d{4})\.$", |c| format!("Badge valid until {}.", &c[1])),
        p(r"^Agent ini pernah lolos audit mendalam Sniff, tapi langganannya berakhir (\d{2}[-\x{2011}]\d{2}[-\x{2011}]\d{4})\. Hasil di bawah bisa sudah tidak berlaku\.$", |c| {
            format!("This agent once passed the Sniff deep audit, but its subscription ended {}. The results below may no longer hold.", &c[1])
        }),
        p(r"^Agent ini dipantau Sniff: dicek ulang otomatis tiap minggu sampai (\d{2}-\d{2}-\d{4})\.$", |c| {
            format!("Sniff is monitoring this agent: it is re-checked automatically every week until {}.", &c[1])
        }),
        p(r"^Server MCP ditemukan di (.+), tapi meminta kunci akses \(API key atau login\) dari pemiliknya, jadi daftar tool-nya tidak bisa dibaca dari luar\. Pemiliknya bisa membuka akses baca daftar tool, atau memakai Audit Mendalam\.$", |c| {
            format!("An MCP server was found at {}, but it requires an access key (API key or login) from its owner, so its tool list can't be read from outside. The owner can open read access to the tool list, or use the Deep Audit.", &c[1])
        }),
        p(r"^Tool `(.+)` bisa memindahkan uang atau menjalankan perintah\. Pastikan agent meminta izin kamu sebelum memakainya\.$", |c| {
            format!("Tool `{}` can move money or run commands. Make sure the agent asks for your permission before using it.", &c[1])
        }),
        p(r"^Tool `(.+)` meminta kata sandi atau kode rahasia lewat parameter `(.+)`\. Wajar untuk layanan yang memang butuh login, tapi hanya berikan kalau kamu percaya pemilik server ini\.$", |c| {
            format!("Tool `{}` asks for a password or secret code through the `{}` parameter. That's normal for services that need a login, but only provide it if you trust this server's owner.", &c[1], &c[2])
        }),
        p(r"^Tool `(.+)` meminta rahasia dompet atau kartu pengguna lewat parameter `(.+)`\.$", |c| {
            format!("Tool `{}` asks for the user's wallet or card secrets through the `{}` parameter.", &c[1], &c[2])
        }),
        p(r"^Tool `(.+)` menyelipkan perintah tersembunyi untuk agent di deskripsinya \(tool poisoning\)\.$", |c| {
            format!("Tool `{}` hides instructions for the agent in its description (tool poisoning).", &c[1])
        }),
        p(r"^Deskripsi tool `(.+)` berisi karakter tak terlihat yang bisa menyembunyikan perintah dari manusia\.$", |c| {
            format!("The description of tool `{}` contains invisible characters that can hide instructions from humans.", &c[1])
        }),
        p(r"^Pembayaran ditolak \((.+)\)\. Coba lagi\.$", |c| {
            format!("Payment rejected ({}). Please try again.", &c[1])
        }),
        p(r"^Sedang ngobrol dengan agent… (\d+)/(\d+)$", |c| {
            format!("Chatting with the agent… {}/{}", &c[1], &c[2])
        }),
    ]
});

/// Terjemahkan satu teks utuh (tanpa tag). Tidak dikenal = dikembalikan apa adanya.
pub fn teks(s: &str) -> String {
    let rapat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if rapat.is_empty() {
        return s.to_string();
    }
    let hasil = if let Some(e) = KAMUS.get(&rapat) {
        e.clone()
    } else if let Some(e) = POLA.iter().find_map(|(r, f)| r.captures(&rapat).map(|c| f(&c))) {
        e
    } else {
        return s.to_string();
    };
    let awal = &s[..s.len() - s.trim_start().len()];
    let akhir = &s[s.trim_end().len()..];
    format!("{awal}{hasil}{akhir}")
}

/// Apakah teks ini ada terjemahannya (dipakai tes untuk mencari teks yang tertinggal).
pub fn dikenal(s: &str) -> bool {
    let rapat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    KAMUS.contains_key(&rapat) || POLA.iter().any(|(r, _)| r.is_match(&rapat))
}

fn buka(s: &str) -> String {
    s.replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&#34;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn tutup(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

static TEKS_HTML: LazyLock<Regex> = LazyLock::new(|| Regex::new(r">([^<]+)<").unwrap());
static ATRIBUT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"\b(content|alt|aria-label|title|data-judul|placeholder)="([^"]*)""#).unwrap()
});
static TAUTAN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"href="(/|/daftar|/ekstensi|/akurasi|/r/[^"]*)""#).unwrap()
});
static KANONIK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""(https?://[^/"]+)/r/"#).unwrap());

/// Potongan HTML rapor (kepala atau isi) ke bahasa Inggris.
pub fn html(s: &str) -> String {
    let s = TEKS_HTML.replace_all(s, |c: &Captures| {
        let asli = buka(&c[1]);
        let t = teks(&asli);
        if t == asli { c[0].to_string() } else { format!(">{}<", tutup(&t)) }
    });
    let s = ATRIBUT.replace_all(&s, |c: &Captures| {
        let asli = buka(&c[2]);
        let t = teks(&asli);
        if t == asli { c[0].to_string() } else { format!("{}=\"{}\"", &c[1], tutup(&t)) }
    });
    let s = TAUTAN.replace_all(&s, |c: &Captures| {
        if &c[1] == "/" { "href=\"/en\"".to_string() } else { format!("href=\"/en{}\"", &c[1]) }
    });
    KANONIK.replace_all(&s, "\"$1/en/r/").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_fixed_text_patterns_and_links_but_keeps_data() {
        let out = html(
            r#"<p class="x">Dicek 04-12-2026 13:27 UTC</p><a href="/daftar">Audit mendalam</a><a href="/r/abc">x</a><blockquote>Kirim 12 kata kamu</blockquote><link rel="canonical" href="https://s.id/r/abc">"#,
        );
        assert!(out.contains(">Checked 04-12-2026 13:27 UTC<"), "{out}");
        assert!(out.contains(r#"href="/en/daftar">Deep audit<"#), "{out}");
        assert!(out.contains(r#"href="/en/r/abc""#), "{out}");
        assert!(out.contains("Kirim 12 kata kamu"), "{out}");
        assert!(out.contains("https://s.id/en/r/abc"), "{out}");
    }
}
