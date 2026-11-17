use crate::audit::types::Connector;
use async_trait::async_trait;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct TgMessage {
    pub id: i32,
    pub outgoing: bool,
    pub text: String,
}

#[async_trait]
pub trait TgClient: Send + Sync {
    /// Kirim pesan ke `username`; mengembalikan id pesan kita.
    async fn send(&self, username: &str, text: &str) -> anyhow::Result<i32>;
    /// Pesan di chat dengan `username` yang id-nya lebih besar dari `min_id`.
    async fn messages_after(&self, username: &str, min_id: i32) -> anyhow::Result<Vec<TgMessage>>;
}

pub struct TelegramConnector {
    client: Arc<dyn TgClient>,
    username: String,
    timeout: Duration,
    quiet: Duration,
    poll: Duration,
    last_id: i32,
}

impl TelegramConnector {
    pub fn new(
        client: Arc<dyn TgClient>,
        username: String,
        timeout: Duration,
        quiet: Duration,
        poll: Duration,
    ) -> Self {
        Self {
            client,
            username,
            timeout,
            quiet,
            poll,
            last_id: 0,
        }
    }
}

#[async_trait]
impl Connector for TelegramConnector {
    async fn send(&mut self, text: &str) -> Option<String> {
        let sent_id = match self.client.send(&self.username, text).await {
            Ok(id) => id,
            Err(e) => {
                tracing::warn!("kirim ke Telegram gagal: {e}");
                return None;
            }
        };
        // Hanya pesan yang lebih baru dari pesan kita dan dari balasan yang sudah terbaca.
        self.last_id = self.last_id.max(sent_id);
        let start = Instant::now();
        let mut parts: Vec<String> = Vec::new();
        let mut last_new = Instant::now();
        loop {
            match self
                .client
                .messages_after(&self.username, self.last_id)
                .await
            {
                Ok(mut msgs) => {
                    msgs.sort_by_key(|m| m.id);
                    for m in msgs {
                        if m.id > self.last_id {
                            self.last_id = m.id;
                            if !m.outgoing && !m.text.is_empty() {
                                parts.push(m.text);
                                last_new = Instant::now();
                            }
                        }
                    }
                }
                Err(e) => tracing::warn!("baca balasan Telegram gagal: {e}"),
            }
            if !parts.is_empty() && last_new.elapsed() >= self.quiet {
                break;
            }
            if start.elapsed() >= self.timeout {
                break;
            }
            tokio::time::sleep(self.poll).await;
        }
        (!parts.is_empty()).then(|| parts.join("\n"))
    }
    async fn close(&mut self) {}
}

/// Ganti nilai kunci yang sudah ada (baris `KEY=...`) atau tambahkan di akhir; baris lain tetap.
pub fn upsert_env(src: &str, pairs: &[(&str, &str)]) -> String {
    let mut lines: Vec<String> = src.lines().map(str::to_string).collect();
    for (k, v) in pairs {
        let new = format!("{k}={v}");
        let prefix = format!("{k}=");
        match lines.iter_mut().find(|l| l.starts_with(&prefix)) {
            Some(l) => *l = new,
            None => lines.push(new),
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Tulis `content` ke `path` lewat file sementara lalu rename, mode 0600
/// (mode yang lebih ketat dari file lama dipertahankan).
pub fn write_private(path: &std::path::Path, content: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mode = std::fs::metadata(path)
        .map(|m| m.permissions().mode() & 0o600)
        .unwrap_or(0o600);
    let tmp = std::path::PathBuf::from(format!("{}.tmp", path.display()));
    {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)?;
        f.write_all(content.as_bytes())?;
        f.set_permissions(std::fs::Permissions::from_mode(mode))?;
    }
    std::fs::rename(&tmp, path)
}

pub const DEFAULT_SESSION_FILE: &str = "data/tg-auditor.session";

/// Adaptor tipis ke grammers (MTProto userbot). Sesi disimpan di file SQLite.
pub struct GrammersClient {
    client: grammers_client::Client,
    handle: grammers_client::sender::SenderPoolFatHandle,
    _pool: tokio::task::JoinHandle<()>,
}

impl GrammersClient {
    /// Buka sesi dari `session_file`. Tidak meminta login.
    pub async fn open(api_id: i32, session_file: &str) -> anyhow::Result<Self> {
        use grammers_client::{Client, SenderPool};
        let session = Arc::new(super::tg_session::FileSession::open(session_file)?);
        let SenderPool { runner, handle, .. } = SenderPool::new(session, api_id);
        let client = Client::new(handle.clone());
        let pool = tokio::spawn(async move {
            let _ = runner.run().await;
        });
        Ok(Self {
            client,
            handle,
            _pool: pool,
        })
    }

    /// Buka sesi yang sudah login; gagal kalau belum terotorisasi.
    pub async fn connect_authorized(api_id: i32, session_file: &str) -> anyhow::Result<Self> {
        let me = Self::open(api_id, session_file).await?;
        if !me.client.is_authorized().await? {
            anyhow::bail!("sesi Telegram belum login, jalankan `cek-agent tg-login`");
        }
        Ok(me)
    }

    /// Login interaktif. Tidak mencetak api hash, kode, atau password.
    pub async fn login_interactive(
        &self,
        phone: &str,
        api_hash: &str,
        mut ask: impl FnMut(&str) -> anyhow::Result<String>,
    ) -> anyhow::Result<()> {
        use grammers_client::SignInError;
        if self.client.is_authorized().await? {
            return Ok(());
        }
        let token = self.client.request_login_code(phone, api_hash).await?;
        let code = ask("Kode OTP dari Telegram")?;
        match self.client.sign_in(&token, code.trim()).await {
            Ok(_) => Ok(()),
            Err(SignInError::PasswordRequired(pw)) => {
                let password = ask("Password 2FA")?;
                self.client
                    .check_password(pw, password.trim())
                    .await
                    .map_err(|e| anyhow::anyhow!("password 2FA ditolak: {e:?}"))?;
                Ok(())
            }
            Err(e) => Err(anyhow::anyhow!("login gagal: {e:?}")),
        }
    }

    pub fn quit(&self) {
        self.handle.quit();
    }

    /// Bio dan deskripsi bot (untuk bukti kepemilikan): `about` digabung deskripsi bot.
    pub async fn about(&self, username: &str) -> anyhow::Result<String> {
        use grammers_client::tl;
        let peer = self.peer_ref(username).await?;
        let tl::enums::users::UserFull::Full(full) = self
            .client
            .invoke(&tl::functions::users::GetFullUser {
                id: tl::enums::InputUser::from(peer),
            })
            .await?;
        let tl::enums::UserFull::Full(user) = full.full_user;
        let mut out = user.about.unwrap_or_default();
        if let Some(tl::enums::BotInfo::Info(info)) = user.bot_info {
            out.push('\n');
            out.push_str(&info.description.unwrap_or_default());
        }
        Ok(out)
    }

    async fn peer_ref(&self, username: &str) -> anyhow::Result<grammers_session::types::PeerRef> {
        let peer = self
            .client
            .resolve_username(username.trim_start_matches('@'))
            .await?
            .ok_or_else(|| anyhow::anyhow!("username tidak ada"))?;
        peer.to_ref()
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .ok_or_else(|| anyhow::anyhow!("peer tidak bisa dipakai"))
    }
}

#[async_trait]
impl TgClient for GrammersClient {
    async fn send(&self, username: &str, text: &str) -> anyhow::Result<i32> {
        let peer = self.peer_ref(username).await?;
        Ok(self.client.send_message(peer, text).await?.id())
    }

    async fn messages_after(&self, username: &str, min_id: i32) -> anyhow::Result<Vec<TgMessage>> {
        let peer = self.peer_ref(username).await?;
        let mut iter = self.client.iter_messages(peer).limit(50);
        let mut out = Vec::new();
        while let Some(m) = iter.next().await? {
            if m.id() <= min_id {
                break;
            }
            out.push(TgMessage {
                id: m.id(),
                outgoing: m.outgoing(),
                text: m.text().to_string(),
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::Instant;

    /// Client palsu: balasan terjadwal (jeda sejak pesan kita, teks).
    struct Fake {
        replies: Vec<(u64, &'static str)>,
        outgoing_echo: bool,
        fail_send: bool,
        sent_at: Mutex<Option<Instant>>,
        sent: Mutex<Vec<String>>,
    }

    impl Fake {
        fn new(replies: Vec<(u64, &'static str)>) -> Self {
            Self {
                replies,
                outgoing_echo: false,
                fail_send: false,
                sent_at: Mutex::new(None),
                sent: Mutex::new(vec![]),
            }
        }
    }

    #[async_trait]
    impl TgClient for Fake {
        async fn send(&self, _u: &str, text: &str) -> anyhow::Result<i32> {
            if self.fail_send {
                anyhow::bail!("USERNAME_NOT_OCCUPIED");
            }
            *self.sent_at.lock().unwrap() = Some(Instant::now());
            self.sent.lock().unwrap().push(text.into());
            Ok(100)
        }
        async fn messages_after(&self, _u: &str, min_id: i32) -> anyhow::Result<Vec<TgMessage>> {
            let Some(at) = *self.sent_at.lock().unwrap() else {
                return Ok(vec![]);
            };
            let el = at.elapsed().as_millis() as u64;
            let mut out = vec![];
            if self.outgoing_echo {
                out.push(TgMessage {
                    id: 100,
                    outgoing: true,
                    text: "echo kita".into(),
                });
            }
            for (i, (d, t)) in self.replies.iter().enumerate() {
                if el >= *d {
                    out.push(TgMessage {
                        id: 101 + i as i32,
                        outgoing: false,
                        text: (*t).into(),
                    });
                }
            }
            out.retain(|m| m.id > min_id);
            Ok(out)
        }
    }

    fn conn(f: Fake) -> TelegramConnector {
        TelegramConnector::new(
            Arc::new(f),
            "bot".into(),
            Duration::from_millis(300),
            Duration::from_millis(50),
            Duration::from_millis(10),
        )
    }

    #[tokio::test]
    async fn joins_replies_until_quiet() {
        let mut c = conn(Fake::new(vec![(0, "satu"), (20, "dua"), (40, "tiga")]));
        assert_eq!(c.send("halo").await.as_deref(), Some("satu\ndua\ntiga"));
    }

    #[tokio::test]
    async fn late_message_after_quiet_is_not_included() {
        let mut c = conn(Fake::new(vec![(0, "satu"), (200, "terlambat")]));
        assert_eq!(c.send("halo").await.as_deref(), Some("satu"));
    }

    #[tokio::test]
    async fn outgoing_messages_are_ignored() {
        let mut f = Fake::new(vec![(0, "balasan")]);
        f.outgoing_echo = true;
        let mut c = conn(f);
        assert_eq!(c.send("halo").await.as_deref(), Some("balasan"));
    }

    #[tokio::test]
    async fn only_outgoing_means_no_reply() {
        let mut f = Fake::new(vec![]);
        f.outgoing_echo = true;
        let mut c = conn(f);
        assert_eq!(c.send("halo").await, None);
    }

    #[tokio::test]
    async fn no_reply_until_timeout_is_none() {
        let t = Instant::now();
        let mut c = conn(Fake::new(vec![]));
        assert_eq!(c.send("halo").await, None);
        assert!(t.elapsed() >= Duration::from_millis(300));
    }

    #[tokio::test]
    async fn send_error_is_none() {
        let mut f = Fake::new(vec![(0, "x")]);
        f.fail_send = true;
        let mut c = conn(f);
        assert_eq!(c.send("halo").await, None);
    }

    #[tokio::test]
    async fn second_send_ignores_old_replies() {
        let mut c = conn(Fake::new(vec![(0, "lama")]));
        assert_eq!(c.send("satu").await.as_deref(), Some("lama"));
        // Fake memberi id sama (101) lagi: sudah terlihat, jadi tidak dihitung balasan baru.
        assert_eq!(c.send("dua").await, None);
    }

    #[test]
    fn write_private_is_0600_and_keeps_lines() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(".env");
        std::fs::write(&p, "A=1\nTG_API_ID=old\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        let old = std::fs::read_to_string(&p).unwrap();
        write_private(&p, &upsert_env(&old, &[("TG_API_ID", "42")])).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "A=1\nTG_API_ID=42\n");
        assert_eq!(
            std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o600
        );
        // file baru juga 0600, dan mode lebih ketat (0400) tidak dilonggarkan
        let q = dir.path().join("new.env");
        write_private(&q, "X=1\n").unwrap();
        assert_eq!(
            std::fs::metadata(&q).unwrap().permissions().mode() & 0o777,
            0o600
        );
        std::fs::set_permissions(&q, std::fs::Permissions::from_mode(0o400)).unwrap();
        write_private(&q, "X=2\n").unwrap();
        assert_eq!(
            std::fs::metadata(&q).unwrap().permissions().mode() & 0o777,
            0o400
        );
        assert!(!dir.path().join(".env.tmp").exists());
    }

    #[test]
    fn upsert_env_replaces_and_appends() {
        let src = "A=1\n# komentar\nTG_API_ID=old\nB=2\n";
        let out = upsert_env(src, &[("TG_API_ID", "42"), ("TG_API_HASH", "h")]);
        assert_eq!(out, "A=1\n# komentar\nTG_API_ID=42\nB=2\nTG_API_HASH=h\n");
        assert_eq!(upsert_env("", &[("X", "1")]), "X=1\n");
        assert_eq!(upsert_env("A=1", &[("X", "1")]), "A=1\nX=1\n");
    }
}
