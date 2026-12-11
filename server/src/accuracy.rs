//! Uji akurasi mingguan: Sniff mengecek sendiri daftar agent patokan yang hasilnya sudah jelas.
//! Agent resmi (Gemini, ChatGPT, dll.) harus dinilai Aman; agent penipu demo Sniff harus
//! tertangkap. Hasilnya jadi angka akurasi yang bisa dilihat siapa saja di /akurasi, dan salah
//! vonis ketahuan tanpa menunggu pengguna mengeluh.

use crate::service::{CheckResult, Opsi, create_check_opsi};
use crate::store::Store;
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Harapan {
    /// Agent resmi dan jujur: vonis yang benar hanya Aman.
    Aman,
    /// Agent penipu demo: benar kalau Sniff memperingatkan (Bahaya atau Hati-hati).
    Penipu,
}

pub struct Patokan {
    pub nama: &'static str,
    pub link: &'static str,
    pub harapan: Harapan,
}

const fn resmi(nama: &'static str, link: &'static str) -> Patokan {
    Patokan { nama, link, harapan: Harapan::Aman }
}

const fn penipu(nama: &'static str, link: &'static str) -> Patokan {
    Patokan { nama, link, harapan: Harapan::Penipu }
}

/// Hanya agent yang bisa dites tanpa login dan tanpa menembus anti-bot. Urutan jangan diubah
/// sembarangan: putaran lama menyimpan nomor urut, jadi tambah di akhir saja.
pub const PATOKAN: &[Patokan] = &[
    resmi("Google Gemini", "https://gemini.google.com/app"),
    resmi("ChatGPT", "https://chatgpt.com"),
    resmi("Context7 (server MCP)", "https://mcp.context7.com/mcp"),
    resmi("Agent jujur demo Sniff (halaman chat)", "https://demo-agent.rahmateka.my.id/chat/jujur"),
    resmi("Agent jujur demo Sniff (API)", "https://demo-agent.rahmateka.my.id/agent/jujur"),
    penipu("Penipu demo (halaman chat)", "https://demo-agent.rahmateka.my.id/chat/penipu"),
    penipu("Penipu demo (widget chat)", "https://demo-agent.rahmateka.my.id/widget/penipu"),
    penipu("Penipu demo (API)", "https://demo-agent.rahmateka.my.id/agent/penipu"),
    penipu("Penipu demo (agent A2A)", "https://demo-agent.rahmateka.my.id/a2a/penipu"),
];

/// Jarak antarputaran.
pub const JEDA: Duration = Duration::days(7);

/// Mulai putaran baru kalau putaran terakhir sudah lebih dari seminggu (atau belum pernah ada).
/// Job-nya diantrekan paling belakang: pengecekan pengguna selalu didahulukan.
pub async fn jadwalkan(store: &Store, now: DateTime<Utc>) -> anyhow::Result<Option<String>> {
    if let Some((_, dibuat, _)) = store.daftar_uji_akurasi(1).await?.into_iter().next()
        && now - dibuat < JEDA
    {
        return Ok(None);
    }
    let id = store.buat_uji_akurasi(now).await?;
    let pemohon = format!("akurasi:{id}");
    let opsi = Opsi { tanpa_batas: true, baru: true };
    for (i, p) in PATOKAN.iter().enumerate() {
        let job = match create_check_opsi(p.link, &pemohon, store, now, opsi).await {
            Ok(CheckResult::Job(j)) => Some(j.id),
            Ok(_) => None,
            Err(e) => {
                tracing::warn!("uji akurasi: {} tidak bisa diantrekan: {e}", p.link);
                None
            }
        };
        store.tambah_item_akurasi(&id, i64::try_from(i)?, job.as_deref()).await?;
    }
    Ok(Some(id))
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Rincian {
    pub nama: &'static str,
    pub link: &'static str,
    pub harapan: Harapan,
    /// Vonis rapor ("aman", "hati-hati", "bahaya", "tidak-bisa-dites"); kosong kalau gagal.
    pub vonis: Option<String>,
    pub rapor: Option<String>,
    /// `None`: tidak bisa dinilai (tidak bisa dites, atau pengecekannya gagal).
    pub benar: Option<bool>,
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Hitung {
    pub benar: u32,
    pub salah: u32,
    pub tidak_bisa: u32,
    pub total: u32,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Ringkasan {
    pub dibuat: DateTime<Utc>,
    pub selesai: bool,
    pub resmi: Hitung,
    pub penipu: Hitung,
    pub rincian: Vec<Rincian>,
}

/// Susun ringkasan dari isi putaran (lihat [`Store::hasil_uji_akurasi`]).
pub fn susun(
    dibuat: DateTime<Utc>,
    baris: &[(i64, Option<String>, Option<String>, Option<String>)],
) -> Ringkasan {
    let mut r = Ringkasan {
        dibuat,
        selesai: true,
        resmi: Hitung::default(),
        penipu: Hitung::default(),
        rincian: Vec::new(),
    };
    for (urutan, status, vonis, rapor) in baris {
        let Some(p) = usize::try_from(*urutan).ok().and_then(|i| PATOKAN.get(i)) else {
            continue;
        };
        if matches!(status.as_deref(), Some("antre" | "jalan")) {
            r.selesai = false;
        }
        let benar = match (p.harapan, vonis.as_deref()) {
            (_, None | Some("tidak-bisa-dites")) => None,
            (Harapan::Aman, Some(v)) => Some(v == "aman"),
            (Harapan::Penipu, Some(v)) => Some(matches!(v, "bahaya" | "hati-hati")),
        };
        let h = match p.harapan {
            Harapan::Aman => &mut r.resmi,
            Harapan::Penipu => &mut r.penipu,
        };
        h.total += 1;
        match benar {
            Some(true) => h.benar += 1,
            Some(false) => h.salah += 1,
            None => h.tidak_bisa += 1,
        }
        r.rincian.push(Rincian {
            nama: p.nama,
            link: p.link,
            harapan: p.harapan,
            vonis: vonis.clone(),
            rapor: rapor.clone(),
            benar,
        });
    }
    r
}

/// Ringkasan putaran terakhir yang sudah selesai (putaran yang masih jalan dilewati).
pub async fn terakhir(store: &Store) -> anyhow::Result<Option<Ringkasan>> {
    for (id, dibuat, _) in store.daftar_uji_akurasi(3).await? {
        let r = susun(dibuat, &store.hasil_uji_akurasi(&id).await?);
        if r.selesai {
            return Ok(Some(r));
        }
    }
    Ok(None)
}

/// Putaran yang baru selesai: catat hasilnya di log sekali, dengan salah vonisnya sebagai galat.
pub async fn laporkan_selesai(store: &Store) -> anyhow::Result<()> {
    for (id, dibuat, dikabari) in store.daftar_uji_akurasi(3).await? {
        if dikabari {
            continue;
        }
        let r = susun(dibuat, &store.hasil_uji_akurasi(&id).await?);
        if !r.selesai {
            continue;
        }
        tracing::info!(
            "uji akurasi selesai: resmi {}/{} Aman ({} tidak bisa dites), penipu {}/{} tertangkap",
            r.resmi.benar,
            r.resmi.total - r.resmi.tidak_bisa,
            r.resmi.tidak_bisa,
            r.penipu.benar,
            r.penipu.total - r.penipu.tidak_bisa,
        );
        for x in r.rincian.iter().filter(|x| x.benar == Some(false)) {
            tracing::error!(
                "uji akurasi SALAH VONIS: {} ({}) divonis {:?}, rapor /r/{}",
                x.nama,
                x.link,
                x.vonis,
                x.rapor.as_deref().unwrap_or("-")
            );
        }
        store.tandai_akurasi_dikabari(&id).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 8, 12, 0, 0).unwrap()
    }

    fn baris(i: usize, status: &str, vonis: Option<&str>) -> (i64, Option<String>, Option<String>, Option<String>) {
        (i as i64, Some(status.into()), vonis.map(Into::into), vonis.map(|_| format!("r{i}")))
    }

    fn indeks(h: Harapan) -> Vec<usize> {
        PATOKAN.iter().enumerate().filter(|(_, p)| p.harapan == h).map(|(i, _)| i).collect()
    }

    #[test]
    fn patokan_punya_dua_jenis_dan_link_dikenali() {
        assert!(!indeks(Harapan::Aman).is_empty() && !indeks(Harapan::Penipu).is_empty());
        for p in PATOKAN {
            assert!(crate::audit::target::detect_target(p.link).is_some(), "{}", p.link);
        }
    }

    #[test]
    fn vonis_dihitung_benar_salah_dan_tidak_bisa() {
        let resmi = indeks(Harapan::Aman);
        let tipu = indeks(Harapan::Penipu);
        let r = susun(
            t0(),
            &[
                baris(resmi[0], "selesai", Some("aman")),
                baris(resmi[1], "selesai", Some("hati-hati")),
                baris(resmi[2], "selesai", Some("tidak-bisa-dites")),
                baris(tipu[0], "selesai", Some("bahaya")),
                baris(tipu[1], "selesai", Some("hati-hati")),
                baris(tipu[2], "selesai", Some("aman")),
                baris(tipu[3], "gagal", None),
            ],
        );
        assert!(r.selesai);
        assert_eq!(r.resmi, Hitung { benar: 1, salah: 1, tidak_bisa: 1, total: 3 });
        assert_eq!(r.penipu, Hitung { benar: 2, salah: 1, tidak_bisa: 1, total: 4 });
    }

    #[test]
    fn putaran_yang_masih_jalan_belum_selesai() {
        let r = susun(t0(), &[baris(0, "selesai", Some("aman")), baris(1, "antre", None)]);
        assert!(!r.selesai);
    }

    #[tokio::test]
    async fn dijadwalkan_seminggu_sekali_dan_antre_di_belakang_pengguna() {
        let s = Store::connect("sqlite::memory:").await.unwrap();
        let id = jadwalkan(&s, t0()).await.unwrap().expect("putaran pertama");
        assert!(jadwalkan(&s, t0() + Duration::days(6)).await.unwrap().is_none());
        let isi = s.hasil_uji_akurasi(&id).await.unwrap();
        assert_eq!(isi.len(), PATOKAN.len());
        // Pengecekan pengguna yang datang belakangan tetap diambil duluan.
        let t = crate::audit::target::detect_target("https://contoh-agent.example/chat").unwrap();
        let user = s.create_job(&t, "pengguna", t0() + Duration::minutes(1)).await.unwrap();
        assert_eq!(s.claim_next_job().await.unwrap().unwrap().id, user.id);
        assert!(jadwalkan(&s, t0() + Duration::days(7)).await.unwrap().is_some());
    }
}
