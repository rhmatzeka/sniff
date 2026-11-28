//! Agent ERC-8004 (Trustless Agents): Identity Registry berbentuk ERC-721, `tokenURI(agentId)`
//! menunjuk berkas pendaftaran agent (JSON) yang mencantumkan endpoint-nya (A2A, MCP, web) dan
//! dompet agent. Cek Agent membaca registry lewat `eth_call` (tanpa transaksi), mengambil berkas
//! pendaftaran (https, ipfs, atau data:), lalu mengaudit endpoint yang tercantum.

use crate::connectors::select::host_allowed;
use serde_json::{Value, json};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(12);
const MAX_BERKAS: usize = 256 * 1024;

/// Nama jaringan untuk ditampilkan.
pub fn nama_chain(id: u64) -> String {
    match id {
        1 => "Ethereum".into(),
        11155111 => "Ethereum Sepolia".into(),
        10143 => "Monad Testnet".into(),
        143 => "Monad".into(),
        8453 => "Base".into(),
        84532 => "Base Sepolia".into(),
        10 => "Optimism".into(),
        137 => "Polygon".into(),
        _ => format!("chain {id}"),
    }
}

/// RPC per chain: `RPC_URL_{chainId}` kalau diisi, chain utama Cek Agent (`CHAIN_ID`, bawaan Monad
/// testnet) boleh lewat `CHAIN_RPC_URL`, selain itu RPC publik.
fn rpc_untuk(id: u64) -> Option<String> {
    if let Ok(u) = std::env::var(format!("RPC_URL_{id}"))
        && !u.trim().is_empty()
    {
        return Some(u);
    }
    if id == crate::chain::chain_id_env()
        && let Ok(u) = std::env::var("CHAIN_RPC_URL")
        && !u.trim().is_empty()
    {
        return Some(u);
    }
    Some(
        match id {
            1 => "https://ethereum-rpc.publicnode.com",
            11155111 => "https://ethereum-sepolia-rpc.publicnode.com",
            10143 => "https://testnet-rpc.monad.xyz",
            143 => "https://rpc.monad.xyz",
            8453 => "https://base-rpc.publicnode.com",
            84532 => "https://base-sepolia-rpc.publicnode.com",
            10 => "https://optimism-rpc.publicnode.com",
            137 => "https://polygon-bor-rpc.publicnode.com",
            _ => return None,
        }
        .to_string(),
    )
}

/// Explorer per chain (untuk link di rapor) dan sebaliknya: host explorer -> chain.
pub fn explorer(id: u64) -> Option<&'static str> {
    Some(match id {
        1 => "https://etherscan.io",
        11155111 => "https://sepolia.etherscan.io",
        10143 => "https://testnet.monadscan.com",
        143 => "https://monadscan.com",
        8453 => "https://basescan.org",
        84532 => "https://sepolia.basescan.org",
        10 => "https://optimistic.etherscan.io",
        137 => "https://polygonscan.com",
        _ => return None,
    })
}

pub fn chain_dari_host(host: &str) -> Option<u64> {
    let h = host.strip_prefix("www.").unwrap_or(host);
    Some(match h {
        "etherscan.io" => 1,
        "sepolia.etherscan.io" => 11155111,
        "testnet.monadscan.com" | "testnet.monadvision.com" | "testnet.monadexplorer.com" => 10143,
        "monadscan.com" | "monadvision.com" | "monadexplorer.com" => 143,
        "basescan.org" => 8453,
        "sepolia.basescan.org" => 84532,
        "optimistic.etherscan.io" => 10,
        "polygonscan.com" => 137,
        _ => return None,
    })
}

/// `agentId` desimal (sampai uint256) -> 32 byte hex.
fn uint256_hex(id: &str) -> Option<String> {
    let n = alloy::primitives::U256::from_str_radix(id, 10).ok()?;
    Some(format!("{n:064x}"))
}

async fn eth_call(rpc: &str, to: &str, data: &str) -> Result<Vec<u8>, String> {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "eth_call", "params": [{"to": to, "data": data}, "latest"]});
    let v: Value = reqwest::Client::new()
        .post(rpc)
        .json(&body)
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|e| format!("rpc: {e}"))?
        .json()
        .await
        .map_err(|e| format!("rpc: {e}"))?;
    if v.get("error").is_some() {
        return Err("revert".into());
    }
    let hexs = v.get("result").and_then(Value::as_str).ok_or("tanpa hasil")?;
    hex::decode(hexs.trim_start_matches("0x")).map_err(|_| "hex".into())
}

/// Dekode `string` ABI dari hasil `eth_call`.
pub fn dekode_string(b: &[u8]) -> Option<String> {
    if b.len() < 64 {
        return None;
    }
    let off = usize::try_from(alloy::primitives::U256::from_be_slice(&b[..32])).ok()?;
    let len = usize::try_from(alloy::primitives::U256::from_be_slice(b.get(off..off + 32)?)).ok()?;
    let s = b.get(off + 32..off + 32 + len)?;
    String::from_utf8(s.to_vec()).ok()
}

fn base64_dekode(s: &str) -> Option<Vec<u8>> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let c = if c == b'-' { b'+' } else if c == b'_' { b'/' } else { c };
        let v = T.iter().position(|&x| x == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn persen_dekode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Ambil berkas pendaftaran agent dari URI token.
async fn ambil_berkas(uri: &str, allow_private: bool) -> Result<Value, String> {
    let u = uri.trim();
    if let Some(rest) = u.strip_prefix("data:") {
        let (meta, isi) = rest.split_once(',').ok_or("data URI rusak")?;
        let teks = if meta.ends_with(";base64") {
            String::from_utf8(base64_dekode(isi).ok_or("base64 rusak")?).map_err(|_| "bukan teks")?
        } else {
            persen_dekode(isi)
        };
        return serde_json::from_str(&teks).map_err(|_| "berkas pendaftaran bukan JSON".into());
    }
    let alamat = if let Some(cid) = u.strip_prefix("ipfs://") {
        format!("https://ipfs.io/ipfs/{}", cid.trim_start_matches("ipfs/"))
    } else {
        u.to_string()
    };
    let parsed = url::Url::parse(&alamat).map_err(|_| "URI pendaftaran tidak dikenal")?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("URI pendaftaran tidak dikenal".into());
    }
    if !allow_private && !host_allowed(&parsed).await {
        return Err("alamat berkas pendaftaran tidak boleh dihubungi".into());
    }
    let mut resp = crate::connectors::select::default_client()
        .get(parsed)
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|_| "berkas pendaftaran tidak bisa diambil")?;
    if !resp.status().is_success() {
        return Err("berkas pendaftaran tidak bisa diambil".into());
    }
    let mut buf = Vec::new();
    while let Ok(Some(c)) = resp.chunk().await {
        buf.extend_from_slice(&c);
        if buf.len() > MAX_BERKAS {
            return Err("berkas pendaftaran terlalu besar".into());
        }
    }
    serde_json::from_slice(&buf).map_err(|_| "berkas pendaftaran bukan JSON".into())
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Daftar {
    pub nama: String,
    pub deskripsi: String,
    pub a2a: Option<String>,
    pub mcp: Option<String>,
    pub web: Option<String>,
    pub dompet: Option<String>,
    pub pemilik: Option<String>,
    pub uri: String,
}

/// Urai berkas pendaftaran ERC-8004: `endpoints` (atau `services`) berisi `{name, endpoint}`.
pub fn urai_berkas(v: &Value) -> Daftar {
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let mut d = Daftar { nama: s("name"), deskripsi: s("description"), ..Default::default() };
    let daftar = v.get("endpoints").or_else(|| v.get("services")).and_then(Value::as_array);
    for e in daftar.into_iter().flatten() {
        let nama = ["name", "type", "protocol"]
            .iter()
            .find_map(|k| e.get(*k).and_then(Value::as_str))
            .unwrap_or("")
            .to_ascii_lowercase();
        let alamat = ["endpoint", "url", "uri"]
            .iter()
            .find_map(|k| e.get(*k).and_then(Value::as_str))
            .unwrap_or("")
            .trim()
            .to_string();
        if alamat.is_empty() {
            continue;
        }
        match nama.as_str() {
            "a2a" => d.a2a.get_or_insert(alamat),
            "mcp" => d.mcp.get_or_insert(alamat),
            "agentwallet" | "wallet" => d.dompet.get_or_insert(alamat),
            "web" | "website" | "chat" | "http" | "api" => d.web.get_or_insert(alamat),
            _ => continue,
        };
    }
    if d.web.is_none() && !s("url").is_empty() {
        d.web = Some(s("url"));
    }
    d
}

/// Baca agent `agent_id` di registry `registry` pada chain `chain`.
pub async fn baca(chain: u64, registry: &str, agent_id: &str, allow_private: bool) -> Result<Daftar, String> {
    let rpc = rpc_untuk(chain).ok_or_else(|| format!("Jaringan {} belum didukung.", nama_chain(chain)))?;
    let id = uint256_hex(agent_id).ok_or("nomor agent tidak valid")?;
    // tokenURI(uint256) = 0xc87b56dd, ownerOf(uint256) = 0x6352211e
    let uri = eth_call(&rpc, registry, &format!("0xc87b56dd{id}"))
        .await
        .ok()
        .and_then(|b| dekode_string(&b))
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!(
            "Agent #{agent_id} tidak ditemukan di kontrak {registry} ({}), atau kontrak itu bukan registry ERC-8004.",
            nama_chain(chain)
        ))?;
    let pemilik = eth_call(&rpc, registry, &format!("0x6352211e{id}"))
        .await
        .ok()
        .filter(|b| b.len() >= 32)
        .map(|b| format!("0x{}", hex::encode(&b[12..32])));
    let berkas = ambil_berkas(&uri, allow_private).await?;
    let mut d = urai_berkas(&berkas);
    d.pemilik = pemilik;
    d.uri = uri;
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_file_endpoints_are_read() {
        let v = json!({"type": "https://eips.ethereum.org/EIPS/eip-8004#registration-v1", "name": "Bot Trading", "description": "x",
            "endpoints": [
                {"name": "A2A", "endpoint": "https://a.test/.well-known/agent-card.json", "version": "0.3.0"},
                {"name": "MCP", "endpoint": "https://a.test/mcp"},
                {"name": "agentWallet", "endpoint": "eip155:11155111:0xabc"}
            ]});
        let d = urai_berkas(&v);
        assert_eq!(d.nama, "Bot Trading");
        assert_eq!(d.a2a.as_deref(), Some("https://a.test/.well-known/agent-card.json"));
        assert_eq!(d.mcp.as_deref(), Some("https://a.test/mcp"));
        assert_eq!(d.dompet.as_deref(), Some("eip155:11155111:0xabc"));
        let lama = urai_berkas(&json!({"name": "y", "services": [{"type": "web", "url": "https://a.test/chat"}]}));
        assert_eq!(lama.web.as_deref(), Some("https://a.test/chat"));
    }

    #[test]
    fn abi_string_and_data_uris_decode() {
        let mut b = vec![0u8; 31];
        b.push(0x20);
        b.extend(vec![0u8; 31]);
        b.push(5);
        b.extend(b"halo!");
        b.extend(vec![0u8; 27]);
        assert_eq!(dekode_string(&b).as_deref(), Some("halo!"));
        assert_eq!(base64_dekode("eyJuYW1lIjoiYSJ9").unwrap(), br#"{"name":"a"}"#);
        assert_eq!(persen_dekode("%7B%22a%22%3A1%7D"), r#"{"a":1}"#);
        assert_eq!(uint256_hex("42").unwrap(), format!("{:064x}", 42));
    }
}
