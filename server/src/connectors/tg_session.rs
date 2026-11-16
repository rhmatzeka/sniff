//! Sesi grammers yang disimpan sebagai file JSON (mode 0600).
//!
//! Penyimpanan SQLite bawaan grammers memakai libsql yang bentrok dengan sqlx di tautan akhir
//! (dua salinan simbol sqlite3), jadi sesi disimpan sendiri.

use grammers_session::types::{
    ChannelState, DcOption, PeerId, PeerInfo, UpdateState, UpdatesState,
};
use grammers_session::{BoxFuture, Session, SessionData};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

#[derive(Serialize, Deserialize)]
struct Stored {
    home_dc: i32,
    dc_options: Vec<DcOption>,
    peer_infos: Vec<PeerInfo>,
    updates_state: UpdatesState,
}

pub struct FileSession {
    path: PathBuf,
    data: Mutex<SessionData>,
}

impl FileSession {
    /// Muat dari `path`, atau mulai kosong kalau filenya belum ada.
    pub fn open(path: impl Into<PathBuf>) -> io::Result<Self> {
        let path = path.into();
        let mut data = SessionData::default();
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let s: Stored = serde_json::from_str(&text)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                data.home_dc = s.home_dc;
                for o in s.dc_options {
                    data.dc_options.insert(o.id, o);
                }
                for p in s.peer_infos {
                    data.peer_infos.insert(p.id(), p);
                }
                data.updates_state = s.updates_state;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        Ok(Self {
            path,
            data: Mutex::new(data),
        })
    }

    fn lock(&self) -> io::Result<MutexGuard<'_, SessionData>> {
        self.data
            .lock()
            .map_err(|_| io::Error::other("session lock is poisoned"))
    }

    /// Tulis ke disk lewat file sementara lalu rename, supaya tidak pernah setengah tertulis.
    pub fn save(&self) -> io::Result<()> {
        let d = self.lock()?;
        let stored = Stored {
            home_dc: d.home_dc,
            dc_options: d.dc_options.values().cloned().collect(),
            peer_infos: d.peer_infos.values().cloned().collect(),
            updates_state: d.updates_state.clone(),
        };
        drop(d);
        let json = serde_json::to_vec(&stored).map_err(io::Error::other)?;
        if let Some(dir) = self.path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = PathBuf::from(format!("{}.tmp", self.path.display()));
        {
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&tmp)?;
            f.write_all(&json)?;
        }
        std::fs::rename(&tmp, &self.path)
    }

    /// Ada kunci otorisasi di DC rumah, artinya pernah login di file ini.
    pub fn has_auth_key(&self) -> bool {
        self.lock().is_ok_and(|d| {
            d.dc_options
                .get(&d.home_dc)
                .is_some_and(|o| o.auth_key.is_some())
        })
    }
}

impl Session for FileSession {
    type Error = io::Error;

    fn home_dc_id(&self) -> Result<i32, io::Error> {
        Ok(self.lock()?.home_dc)
    }

    fn set_home_dc_id(&self, dc_id: i32) -> BoxFuture<'_, Result<(), io::Error>> {
        Box::pin(async move {
            self.lock()?.home_dc = dc_id;
            self.save()
        })
    }

    fn dc_option(&self, dc_id: i32) -> Result<Option<DcOption>, io::Error> {
        Ok(self.lock()?.dc_options.get(&dc_id).cloned())
    }

    fn set_dc_option(&self, dc_option: &DcOption) -> BoxFuture<'_, Result<(), io::Error>> {
        let dc_option = dc_option.clone();
        Box::pin(async move {
            self.lock()?.dc_options.insert(dc_option.id, dc_option);
            self.save()
        })
    }

    fn peer(&self, peer: PeerId) -> BoxFuture<'_, Result<Option<PeerInfo>, io::Error>> {
        Box::pin(async move { Ok(self.lock()?.peer_infos.get(&peer).cloned()) })
    }

    fn cache_peer(&self, peer: PeerInfo) -> BoxFuture<'_, Result<(), io::Error>> {
        Box::pin(async move {
            self.lock()?
                .peer_infos
                .entry(peer.id())
                .or_insert_with(|| peer.clone())
                .extend_info(&peer);
            self.save()
        })
    }

    fn updates_state(&self) -> BoxFuture<'_, Result<UpdatesState, io::Error>> {
        Box::pin(async move { Ok(self.lock()?.updates_state.clone()) })
    }

    fn set_update_state(&self, update: UpdateState) -> BoxFuture<'_, Result<(), io::Error>> {
        Box::pin(async move {
            {
                let mut data = self.lock()?;
                match update {
                    UpdateState::All(s) => data.updates_state = s,
                    UpdateState::Primary { pts, date, seq } => {
                        data.updates_state.pts = pts;
                        data.updates_state.date = date;
                        data.updates_state.seq = seq;
                    }
                    UpdateState::Secondary { qts } => data.updates_state.qts = qts,
                    UpdateState::Channel { id, pts } => {
                        data.updates_state.channels.retain(|c| c.id != id);
                        data.updates_state.channels.push(ChannelState { id, pts });
                    }
                }
            }
            self.save()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn persists_and_reloads() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("s.session");
        let s = FileSession::open(&p).unwrap();
        assert!(!s.has_auth_key());
        let mut o = s.dc_option(2).unwrap().unwrap();
        o.auth_key = Some([7u8; 256]);
        s.set_dc_option(&o).await.unwrap();
        s.set_home_dc_id(2).await.unwrap();
        drop(s);
        let s2 = FileSession::open(&p).unwrap();
        assert!(s2.has_auth_key());
        assert_eq!(s2.home_dc_id().unwrap(), 2);
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}
