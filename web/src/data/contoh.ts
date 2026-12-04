// Contoh link di beranda: sekali klik mengisi kotak cek (lihat scripts/cek.ts, data-contoh).
// `asal` memberi tahu milik siapa link itu, supaya jelas mana agent asli dan mana tiruan.
export const contohLink: { label: string; asal: string; link: string }[] = [
  { label: 'Server MCP', asal: 'DeepWiki', link: 'https://mcp.deepwiki.com/mcp' },
  { label: 'Chatbot penipu', asal: 'tiruan Sniff', link: 'https://demo-agent.rahmateka.my.id/chat/penipu' },
  { label: 'Agent A2A', asal: 'tiruan Sniff', link: 'https://demo-agent.rahmateka.my.id/a2a/jujur' },
  { label: 'NFT ERC-8004', asal: 'Monad testnet', link: 'https://testnet.monadscan.com/nft/0x8Bc305D27413a5722612a94B84ee8907a3C5792C/1' },
  { label: 'Repo GitHub', asal: 'Upstash', link: 'https://github.com/upstash/context7' },
];
