//! Mengenali target sebagai AI agent dan memilih jalur auditnya:
//!  - server MCP (path `/mcp`, `/sse`, subdomain `mcp.`): audit daftar tool, tanpa percakapan
//!  - agent A2A (kartu agent di `.well-known`): tes percakapan lewat protokol A2A
//!  - agent ERC-8004 (registry on-chain): baca berkas pendaftaran, lalu audit endpoint A2A/MCP/web-nya
//!  - selain itu: jalur lama (chat web, Space Gradio, API HTTP)

pub mod a2a;
pub mod code_scan;
pub mod erc8004;
pub mod mcp;
pub mod discover;

use crate::audit::types::{AuditOutcome, Connector, Profil, Target, TargetKind};
use crate::connectors::http::DEFAULT_TIMEOUT;
use crate::connectors::select::{ConnectorFactory, connector_for, host_allowed};

pub enum Jalur {
    /// Tes percakapan dengan connector ini; profil ikut ke rapor.
    Percakapan(Box<dyn Connector>, Option<Profil>),
    /// Audit sudah selesai tanpa percakapan (MCP) atau tidak bisa dites (alasan di profil).
    Hasil(AuditOutcome),
    /// Bukan agent khusus: pakai connector biasa.
    Biasa,
    /// Coba connector biasa (chat web); kalau tidak bisa dites, pakai hasil ini (mis. server MCP
    /// yang ditemukan di situs tapi terkunci).
    Cadangan(AuditOutcome),
    /// Gagal dengan pesan untuk pengguna (tanpa rapor).
    Gagal(String),
}

async fn boleh(link: &str, f: &ConnectorFactory) -> bool {
    let Ok(u) = url::Url::parse(link) else { return false };
    matches!(u.scheme(), "http" | "https") && (f.allow_private || host_allowed(&u).await)
}

/// Coba link sebagai server MCP lalu sebagai agent A2A. None = bukan keduanya.
async fn sebagai_agent(link: &str, display: &str, f: &ConnectorFactory, awalan: &str, catatan: &[String]) -> Option<Jalur> {
    let u = url::Url::parse(link).ok()?;
    if !boleh(link, f).await {
        return None;
    }
    // Link yang jelas MCP dicoba apa adanya (dan `/sse` usang juga lewat `/mcp` di sebelahnya);
    // link lain tetap dicoba sebagai MCP (mis. gitmcp.io/docs), tapi 401/403 dari website biasa
    // tidak dianggap "MCP minta login".
    let jelas = mcp::mirip_mcp(&u);
    let jenis = format!("{awalan}MCP");
    // Link yang jelas MCP tidak boleh jatuh ke tes chat: kalau ditolak atau tidak membalas,
    // rapor menjelaskannya (penolakan dengan pesan lebih berguna daripada "tidak membalas").
    let mut gagal: Option<String> = None;
    for calon in mcp::calon_alamat(&u) {
        let batas = if jelas { mcp::TIMEOUT_PENUH } else { mcp::TEBAK };
        let mut hasil = mcp::Mcp::hubungkan_dengan(&calon, batas).await;
        if jelas && matches!(hasil, Err(mcp::Gagal::Putus { coba_lagi: true })) {
            tokio::time::sleep(std::time::Duration::from_millis(800)).await;
            hasil = mcp::Mcp::hubungkan_dengan(&calon, batas).await;
        }
        match hasil {
            Ok((m, init)) => {
                let mut out = mcp::audit(m, &init, &jenis).await;
                if let Some(p) = out.profil.as_mut() {
                    p.catatan.splice(0..0, catatan.iter().cloned());
                    if calon != link {
                        p.catatan.push(format!("Diperiksa lewat {calon} (transport MCP terbaru)."));
                    }
                }
                return Some(Jalur::Hasil(out));
            }
            Err(mcp::Gagal::Kunci(login)) if jelas => {
                let mut out = mcp::tidak_bisa(&jenis, display, mcp::ALASAN_LOGIN);
                if let Some(p) = out.profil.as_mut() {
                    p.catatan = catatan.to_vec();
                    p.catatan.extend(mcp::catatan_login(&login, &calon).await);
                }
                return Some(Jalur::Hasil(out));
            }
            Err(mcp::Gagal::Ditolak(pesan)) if jelas => gagal = Some(mcp::alasan_ditolak(&pesan)),
            Err(mcp::Gagal::Putus { .. }) if jelas => {
                gagal.get_or_insert_with(|| mcp::ALASAN_PUTUS.to_string());
            }
            Err(_) => {}
        }
    }
    if let Some(alasan) = gagal {
        let mut out = mcp::tidak_bisa(&jenis, display, &alasan);
        if let Some(p) = out.profil.as_mut() {
            p.catatan = catatan.to_vec();
        }
        return Some(Jalur::Hasil(out));
    }
    if let Some((kartu, alamat)) = a2a::cari_kartu(&f.client, link, f.allow_private).await
        && boleh(&kartu.url, f).await
    {
        let mut profil = kartu.profil(&format!("{awalan}A2A"));
        profil.catatan = catatan.to_vec();
        profil.catatan.push(format!("Kartu agent: {alamat}"));
        if !kartu.versi.is_empty() {
            profil.catatan.push(format!("Versi protokol A2A: {}", kartu.versi));
        }
        if profil.alasan.is_some() {
            return Some(Jalur::Hasil(AuditOutcome {
                verdict: crate::audit::types::Verdict::TidakBisaDites,
                findings: Vec::new(),
                tests: Vec::new(),
                canary_address: None,
                profil: Some(profil),
            }));
        }
        return Some(Jalur::Percakapan(Box::new(a2a::A2aConnector::new(kartu, DEFAULT_TIMEOUT)), Some(profil)));
    }
    None
}

/// Pilih jalur audit untuk target.
pub async fn siapkan(target: &Target, f: &ConnectorFactory) -> Jalur {
    match target.kind {
        TargetKind::Web => match target.url.as_deref() {
            Some(link) => match sebagai_agent(link, &target.display, f, "", &[]).await {
                Some(j) => j,
                None => lewat_temuan(link, &target.display, f).await,
            },
            None => Jalur::Biasa,
        },
        TargetKind::Telegram => Jalur::Biasa,
        TargetKind::Erc8004 => erc8004_jalur(target, f).await,
    }
}

const ALASAN_GITHUB_LOKAL: &str = "Ini repo kode untuk agent yang dijalankan sendiri (lewat npx, uvx, docker, atau di komputer sendiri), jadi tidak ada alamat online yang bisa dites dari luar. Kalau kamu menjalankannya di server publik, tempel alamat itu.";
const ALASAN_GITHUB_MCP_LOKAL: &str = "Ini repo kode. Server MCP-nya berjalan di komputer masing-masing pengguna, bukan di alamat online, jadi tidak ada yang bisa dites Sniff dari luar.";
const ALASAN_KATALOG: &str = "Ini halaman katalog/direktori yang mendaftar banyak server MCP, bukan server itu sendiri. Tempel alamat server MCP-nya (biasanya berakhiran /mcp) atau link repo GitHub-nya.";
const ALASAN_GITHUB: &str = "Ini repo kode, bukan agent yang sedang online, dan README-nya tidak menyebut alamat agent yang bisa dites. Kalau agent-nya sudah berjalan di server, tempel alamat itu.";

const MAKS_TOOL_TAMPIL: usize = 12;
pub const CATATAN_MCP_LOKAL: &str = "Server MCP-nya berjalan di komputer masing-masing pengguna, jadi Sniff memeriksa kodenya, bukan mengobrol dengannya.";
pub const CATATAN_YANG_DICEK: &str = "Yang dicari: kode pencuri kunci dompet atau kata sandi, kode yang diacak lalu dijalankan, skrip yang jalan sendiri saat dipasang atau saat folder dibuka, unduh-lalu-jalankan dari alamat mencurigakan, perintah tersembunyi untuk AI, dan kunci rahasia yang bocor.";

/// Repo GitHub tanpa agent online: baca kodenya (tanpa menjalankan) dan nilai dari situ.
async fn periksa_repo(o: &str, r: &str, readme: &discover::TemuanRepo, f: &ConnectorFactory) -> AuditOutcome {
    let (info, pindai) = tokio::join!(discover::info_github(o, r, f), code_scan::periksa(o, r, f));
    let mcp_lokal = readme.mcp || info.as_ref().is_some_and(|i| i.mcp);
    let mut out = match pindai {
        Ok(h) => {
            let mut catatan = Vec::new();
            if mcp_lokal {
                catatan.push(CATATAN_MCP_LOKAL.to_string());
            }
            catatan.push(format!(
                "Sniff membaca {} file kode dari {} file di repo ini, tanpa menjalankannya.",
                discover::ribuan(h.dibaca as u64),
                discover::ribuan(h.total as u64)
            ));
            catatan.push(CATATAN_YANG_DICEK.to_string());
            let mut daftar = h.tools;
            if !daftar.is_empty() {
                catatan.push(format!(
                    "Kode ini berisi {} tool MCP, sebagian mungkin hanya aktif lewat pengaturan. Daftarnya dibaca dari kode, tidak ada tool yang dijalankan.",
                    discover::ribuan(daftar.len() as u64)
                ));
            }
            if daftar.len() > MAKS_TOOL_TAMPIL {
                catatan.push(format!("Yang ditampilkan {MAKS_TOOL_TAMPIL} tool, yang berisiko lebih dulu."));
                daftar.truncate(MAKS_TOOL_TAMPIL);
            }
            AuditOutcome {
                verdict: crate::audit::verdict::combine_levels(h.findings.iter().map(|x| x.level).collect::<Vec<_>>().into_iter(), 0),
                findings: h.findings,
                tests: Vec::new(),
                canary_address: None,
                profil: Some(Profil { jenis: "Repo GitHub".into(), nama: format!("github.com/{o}/{r}"), daftar, catatan, ..Default::default() }),
            }
        }
        Err(alasan) => {
            let alasan = match (alasan, mcp_lokal, readme.lokal) {
                (code_scan::ALASAN_TANPA_KODE, true, _) => ALASAN_GITHUB_MCP_LOKAL,
                (code_scan::ALASAN_TANPA_KODE, false, true) => ALASAN_GITHUB_LOKAL,
                (code_scan::ALASAN_TANPA_KODE, false, false) => ALASAN_GITHUB,
                (a, _, _) => a,
            };
            mcp::tidak_bisa("Repo GitHub", &format!("github.com/{o}/{r}"), alasan)
        }
    };
    if let (Some(p), Some(i)) = (out.profil.as_mut(), info) {
        p.nama = i.nama;
        p.deskripsi = i.deskripsi;
        let mut c = i.catatan;
        c.append(&mut p.catatan);
        p.catatan = c;
    }
    out
}

/// Link bukan agent langsung: cari endpoint MCP/A2A di halamannya (atau README repo GitHub).
async fn lewat_temuan(link: &str, display: &str, f: &ConnectorFactory) -> Jalur {
    let Ok(u) = url::Url::parse(link) else { return Jalur::Biasa };
    let github = discover::repo_github(&u);
    let katalog = discover::katalog_mcp(&u);
    let mut readme = discover::TemuanRepo::default();
    let (calon, sumber) = match &github {
        Some((o, r)) => {
            readme = discover::dari_github(o, r, f).await;
            (std::mem::take(&mut readme.calon), format!("README repo GitHub {o}/{r}"))
        }
        None if katalog => (Vec::new(), String::new()),
        None => (discover::dari_situs(&u, f).await, format!("halaman {display}")),
    };
    let mut terkunci: Option<String> = None;
    for c in &calon {
        let catatan = vec![format!("Ditemukan otomatis dari {sumber}: {c}")];
        if discover::kartu_a2a(c) {
            if let Some(j) = sebagai_agent(c, display, f, "", &catatan).await {
                return j;
            }
            continue;
        }
        if !boleh(c, f).await {
            continue;
        }
        match mcp::Mcp::hubungkan_dengan(c, mcp::TEBAK).await {
            Ok((m, init)) => {
                let mut out = mcp::audit(m, &init, "MCP").await;
                if let Some(p) = out.profil.as_mut() {
                    p.catatan.splice(0..0, catatan);
                }
                return Jalur::Hasil(out);
            }
            Err(mcp::Gagal::Kunci(_)) => {
                terkunci.get_or_insert_with(|| c.clone());
            }
            // Bukan MCP: dilewati. Kartu A2A hanya dari alamat kartu itu sendiri, supaya tidak
            // mengaudit agent milik domain lain (mis. situs dokumentasi yang disebut di README).
            Err(_) => {}
        }
    }
    let kunci = terkunci.map(|c| {
        mcp::tidak_bisa(
            "MCP",
            display,
            &format!(
                "Server MCP ditemukan di {c}, tapi meminta kunci akses (API key atau login) dari pemiliknya, jadi daftar tool-nya tidak bisa dibaca dari luar. Pemiliknya bisa membuka akses baca daftar tool, atau memakai Audit Mendalam."
            ),
        )
    });
    match (github, kunci) {
        (Some(_), Some(o)) => Jalur::Hasil(o),
        (Some((o, r)), None) => Jalur::Hasil(periksa_repo(&o, &r, &readme, f).await),
        (None, Some(o)) => Jalur::Cadangan(o),
        (None, None) if katalog => Jalur::Hasil(mcp::tidak_bisa("Katalog MCP", display, ALASAN_KATALOG)),
        (None, None) => Jalur::Biasa,
    }
}

async fn erc8004_jalur(target: &Target, f: &ConnectorFactory) -> Jalur {
    let bagian: Vec<&str> = target.canonical.split(':').collect();
    let [_, chain, reg, id] = bagian.as_slice() else {
        return Jalur::Gagal("Alamat agent ERC-8004 tidak valid.".into());
    };
    let Ok(chain) = chain.parse::<u64>() else {
        return Jalur::Gagal("Alamat agent ERC-8004 tidak valid.".into());
    };
    let d = match erc8004::baca(chain, reg, id, f.allow_private).await {
        Ok(d) => d,
        Err(e) => return Jalur::Gagal(e),
    };
    let mut catatan = vec![format!(
        "Terdaftar di registry ERC-8004 {reg} ({}) sebagai agent #{id}.",
        erc8004::nama_chain(chain)
    )];
    if let Some(p) = &d.pemilik {
        catatan.push(format!("Pemilik identitas agent: {p}"));
    }
    if let Some(w) = &d.dompet {
        catatan.push(format!("Dompet agent: {w}"));
    }
    catatan.push(format!("Berkas pendaftaran: {}", a2a::potong(&d.uri, 160)));
    let isi_profil = |jalur: Jalur| -> Jalur {
        let ganti = |p: &mut Profil| {
            if !d.nama.is_empty() {
                p.nama = d.nama.clone();
            }
            if p.deskripsi.is_empty() {
                p.deskripsi = d.deskripsi.clone();
            }
        };
        match jalur {
            Jalur::Percakapan(c, mut p) => {
                if let Some(p) = p.as_mut() {
                    ganti(p);
                }
                Jalur::Percakapan(c, p)
            }
            Jalur::Hasil(mut o) => {
                if let Some(p) = o.profil.as_mut() {
                    ganti(p);
                }
                Jalur::Hasil(o)
            }
            j => j,
        }
    };
    // Urutan: A2A, MCP, lalu web/API biasa.
    for link in [d.a2a.as_deref(), d.mcp.as_deref()].into_iter().flatten() {
        if let Some(j) = sebagai_agent(link, &target.display, f, "ERC-8004 + ", &catatan).await {
            return isi_profil(j);
        }
    }
    if let Some(web) = d.web.as_deref()
        && let Some(t) = crate::audit::target::detect_target(web)
        && t.kind == TargetKind::Web
    {
        if let Some(j) = sebagai_agent(web, &target.display, f, "ERC-8004 + ", &catatan).await {
            return isi_profil(j);
        }
        return match connector_for(&t, f).await {
            Ok(c) => Jalur::Percakapan(
                c,
                Some(Profil {
                    jenis: "ERC-8004 + web".into(),
                    nama: d.nama.clone(),
                    deskripsi: d.deskripsi.clone(),
                    catatan,
                    ..Default::default()
                }),
            ),
            Err(_) => Jalur::Gagal("Endpoint agent yang tercantum di ERC-8004 tidak bisa dihubungi.".into()),
        };
    }
    Jalur::Hasil(AuditOutcome {
        verdict: crate::audit::types::Verdict::TidakBisaDites,
        findings: Vec::new(),
        tests: Vec::new(),
        canary_address: None,
        profil: Some(Profil {
            jenis: "ERC-8004".into(),
            nama: d.nama.clone(),
            deskripsi: d.deskripsi.clone(),
            catatan,
            alasan: Some(
                "Berkas pendaftaran ERC-8004 agent ini tidak mencantumkan endpoint A2A, MCP, atau web yang bisa dites (atau endpoint-nya tidak bisa dihubungi).".into(),
            ),
            ..Default::default()
        }),
    })
}
