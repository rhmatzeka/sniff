//! Agent ERC-8004 (Trustless Agents): Identity Registry berbentuk ERC-721, `tokenURI(agentId)`
//! menunjuk berkas pendaftaran agent (JSON) yang mencantumkan endpoint-nya (A2A, MCP, web) dan
//! dompet agent. Sniff membaca registry lewat `eth_call` (tanpa transaksi), mengambil berkas
//! pendaftaran (https, ipfs, atau data:), lalu mengaudit endpoint yang tercantum.

use crate::connectors::select::host_allowed;
use serde_json::{Value, json};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(12);
const MAX_BERKAS: usize = 256 * 1024;

/// Satu jaringan EVM yang dikenal Sniff: nama, RPC publik (dicoba berurutan), explorer bergaya
/// Etherscan (punya halaman `/nft/{registry}/{id}`), dan host explorer lain yang menunjuk chain ini.
struct Chain {
    id: u64,
    nama: &'static str,
    rpc: &'static [&'static str],
    explorer: &'static str,
    host_lain: &'static [&'static str],
}

const fn c(
    id: u64,
    nama: &'static str,
    rpc: &'static [&'static str],
    explorer: &'static str,
    host_lain: &'static [&'static str],
) -> Chain {
    Chain { id, nama, rpc, explorer, host_lain }
}

/// Registry ERC-8004 resmi dipasang di alamat yang sama di banyak chain, jadi agent dari chain
/// mana pun di daftar ini bisa dicek. Chain lain tetap bisa lewat `RPC_URL_{chainId}`.
const CHAINS: &[Chain] = &[
    // Mainnet
    c(1, "Ethereum", &["https://ethereum-rpc.publicnode.com", "https://eth.drpc.org"], "https://etherscan.io", &["eth.blockscout.com"]),
    c(8453, "Base", &["https://base-rpc.publicnode.com", "https://mainnet.base.org"], "https://basescan.org", &["base.blockscout.com"]),
    c(10, "Optimism", &["https://optimism-rpc.publicnode.com", "https://mainnet.optimism.io"], "https://optimistic.etherscan.io", &["optimism.blockscout.com"]),
    c(42161, "Arbitrum", &["https://arbitrum-one-rpc.publicnode.com", "https://arb1.arbitrum.io/rpc"], "https://arbiscan.io", &["arbitrum.blockscout.com"]),
    c(137, "Polygon", &["https://polygon-bor-rpc.publicnode.com", "https://polygon.drpc.org"], "https://polygonscan.com", &["polygon.blockscout.com"]),
    c(56, "BNB Chain", &["https://bsc-rpc.publicnode.com", "https://bsc-dataseed.bnbchain.org"], "https://bscscan.com", &[]),
    c(43114, "Avalanche", &["https://avalanche-c-chain-rpc.publicnode.com", "https://api.avax.network/ext/bc/C/rpc"], "https://snowtrace.io", &["snowscan.xyz"]),
    c(143, "Monad", &["https://rpc.monad.xyz"], "https://monadscan.com", &["monadvision.com", "monadexplorer.com"]),
    c(59144, "Linea", &["https://linea-rpc.publicnode.com", "https://rpc.linea.build"], "https://lineascan.build", &[]),
    c(534352, "Scroll", &["https://scroll-rpc.publicnode.com", "https://rpc.scroll.io"], "https://scrollscan.com", &[]),
    c(42220, "Celo", &["https://celo-rpc.publicnode.com", "https://forno.celo.org"], "https://celoscan.io", &["celo.blockscout.com"]),
    c(100, "Gnosis", &["https://gnosis-rpc.publicnode.com", "https://rpc.gnosischain.com"], "https://gnosisscan.io", &["gnosis.blockscout.com"]),
    c(5000, "Mantle", &["https://mantle-rpc.publicnode.com", "https://rpc.mantle.xyz"], "https://mantlescan.xyz", &[]),
    c(130, "Unichain", &["https://unichain-rpc.publicnode.com", "https://mainnet.unichain.org"], "https://uniscan.xyz", &[]),
    c(146, "Sonic", &["https://sonic-rpc.publicnode.com", "https://rpc.soniclabs.com"], "https://sonicscan.org", &[]),
    c(480, "World Chain", &["https://worldchain-mainnet.g.alchemy.com/public"], "https://worldscan.org", &[]),
    c(2741, "Abstract", &["https://api.mainnet.abs.xyz"], "https://abscan.org", &[]),
    c(167000, "Taiko", &["https://rpc.mainnet.taiko.xyz"], "https://taikoscan.io", &[]),
    // Testnet
    c(11155111, "Ethereum Sepolia", &["https://ethereum-sepolia-rpc.publicnode.com", "https://sepolia.drpc.org"], "https://sepolia.etherscan.io", &["eth-sepolia.blockscout.com"]),
    c(84532, "Base Sepolia", &["https://base-sepolia-rpc.publicnode.com", "https://sepolia.base.org"], "https://sepolia.basescan.org", &["base-sepolia.blockscout.com"]),
    c(11155420, "Optimism Sepolia", &["https://optimism-sepolia-rpc.publicnode.com", "https://sepolia.optimism.io"], "https://sepolia-optimism.etherscan.io", &[]),
    c(421614, "Arbitrum Sepolia", &["https://arbitrum-sepolia-rpc.publicnode.com", "https://sepolia-rollup.arbitrum.io/rpc"], "https://sepolia.arbiscan.io", &[]),
    c(80002, "Polygon Amoy", &["https://polygon-amoy-bor-rpc.publicnode.com"], "https://amoy.polygonscan.com", &[]),
    c(97, "BNB Testnet", &["https://bsc-testnet-rpc.publicnode.com"], "https://testnet.bscscan.com", &[]),
    c(43113, "Avalanche Fuji", &["https://avalanche-fuji-c-chain-rpc.publicnode.com"], "https://testnet.snowtrace.io", &["testnet.snowscan.xyz"]),
    c(10143, "Monad Testnet", &["https://testnet-rpc.monad.xyz"], "https://testnet.monadscan.com", &["testnet.monadvision.com", "testnet.monadexplorer.com"]),
    c(59141, "Linea Sepolia", &["https://linea-sepolia-rpc.publicnode.com"], "https://sepolia.lineascan.build", &[]),
    c(1301, "Unichain Sepolia", &["https://unichain-sepolia-rpc.publicnode.com"], "https://sepolia.uniscan.xyz", &[]),
    c(5003, "Mantle Sepolia", &["https://rpc.sepolia.mantle.xyz"], "https://sepolia.mantlescan.xyz", &[]),
];

fn chain(id: u64) -> Option<&'static Chain> {
    CHAINS.iter().find(|c| c.id == id)
}

/// Nama jaringan untuk ditampilkan.
pub fn nama_chain(id: u64) -> String {
    chain(id).map_or_else(|| format!("chain {id}"), |c| c.nama.to_string())
}

/// Banyaknya jaringan yang dikenal (untuk teks dan tes).
pub fn banyak_chain() -> usize {
    CHAINS.len()
}

/// RPC per chain, dicoba berurutan: `RPC_URL_{chainId}` kalau diisi, chain utama Sniff
/// (`CHAIN_ID`, bawaan Monad testnet) boleh lewat `CHAIN_RPC_URL`, lalu RPC publik di tabel.
fn rpc_untuk(id: u64) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(u) = std::env::var(format!("RPC_URL_{id}"))
        && !u.trim().is_empty()
    {
        out.push(u);
    }
    if id == crate::chain::chain_id_env()
        && let Ok(u) = std::env::var("CHAIN_RPC_URL")
        && !u.trim().is_empty()
    {
        out.push(u);
    }
    if let Some(c) = chain(id) {
        out.extend(c.rpc.iter().map(|u| u.to_string()));
    }
    out.dedup();
    out
}

/// Explorer per chain (untuk link di rapor).
pub fn explorer(id: u64) -> Option<&'static str> {
    chain(id).map(|c| c.explorer)
}

/// Host explorer -> chain (Etherscan dan kerabatnya, plus Blockscout dan sejenisnya).
pub fn chain_dari_host(host: &str) -> Option<u64> {
    let h = host.strip_prefix("www.").unwrap_or(host);
    CHAINS
        .iter()
        .find(|c| c.explorer.strip_prefix("https://") == Some(h) || c.host_lain.contains(&h))
        .map(|c| c.id)
}

/// `agentId` desimal (sampai uint256) -> 32 byte hex.
fn uint256_hex(id: &str) -> Option<String> {
    let n = alloy::primitives::U256::from_str_radix(id, 10).ok()?;
    Some(format!("{n:064x}"))
}

/// `eth_call` ke RPC pertama yang menjawab. Revert dari kontrak tidak dicoba ulang di RPC lain.
async fn eth_call(rpc: &[String], to: &str, data: &str) -> Result<Vec<u8>, String> {
    let mut galat = String::from("tanpa RPC");
    for u in rpc {
        match eth_call_satu(u, to, data).await {
            Ok(b) => return Ok(b),
            Err(e) if e == "revert" => return Err(e),
            Err(e) => galat = e,
        }
    }
    Err(galat)
}

async fn eth_call_satu(rpc: &str, to: &str, data: &str) -> Result<Vec<u8>, String> {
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
    let rpc = rpc_untuk(chain);
    if rpc.is_empty() {
        return Err(format!("Jaringan {} belum didukung.", nama_chain(chain)));
    }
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
    fn tabel_chain_rapi() {
        assert!(banyak_chain() >= 25);
        let mut ids: Vec<u64> = CHAINS.iter().map(|c| c.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), CHAINS.len(), "chain id dobel");
        for c in CHAINS {
            assert!(!c.rpc.is_empty(), "{} tanpa RPC", c.nama);
            let host = c.explorer.strip_prefix("https://").expect("explorer https");
            assert_eq!(chain_dari_host(host), Some(c.id), "host {host}");
            for h in c.host_lain {
                assert_eq!(chain_dari_host(h), Some(c.id), "host {h}");
            }
        }
        assert_eq!(nama_chain(42161), "Arbitrum");
        assert_eq!(nama_chain(999_999), "chain 999999");
        assert_eq!(chain_dari_host("www.basescan.org"), Some(8453));
        assert_eq!(chain_dari_host("contoh.com"), None);
        assert!(rpc_untuk(999_999).is_empty());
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
