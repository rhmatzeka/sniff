#!/usr/bin/env bash
# Deploy IdentityRegistry (gaya ERC-8004) ke Sepolia lalu daftarkan agent demo penipu dan jujur.
# Kunci privat dibaca tanpa ditampilkan (atau dari env DEPLOY_PRIVATE_KEY). Butuh Foundry (forge, cast).
# Pakai: scripts/daftar-8004-demo.sh            (deploy baru)
#        REGISTRY=0x... scripts/daftar-8004-demo.sh   (hanya mendaftarkan ke registry yang sudah ada)
set -euo pipefail
cd "$(dirname "$0")/../contracts"
RPC="${RPC:-https://ethereum-sepolia-rpc.publicnode.com}"
DEMO="${DEMO:-https://demo-agent.rahmateka.my.id}"
PK="${DEPLOY_PRIVATE_KEY:-}"
if [ -z "$PK" ]; then
  read -rsp "Kunci privat dompet Sepolia (tidak ditampilkan): " PK
  echo
fi
echo "Dompet: $(cast wallet address --private-key "$PK")"
echo "Saldo : $(cast balance "$(cast wallet address --private-key "$PK")" --rpc-url "$RPC" --ether) SepETH"
if [ -z "${REGISTRY:-}" ]; then
  OUT=$(forge create src/IdentityRegistry.sol:IdentityRegistry --rpc-url "$RPC" --private-key "$PK" --broadcast)
  REGISTRY=$(echo "$OUT" | grep -o "Deployed to: 0x[0-9a-fA-F]*" | awk '{print $3}')
  echo "Registry: $REGISTRY"
fi
for who in penipu jujur; do
  cast send "$REGISTRY" "register(string)" "$DEMO/8004/$who.json" --rpc-url "$RPC" --private-key "$PK" >/dev/null
  ID=$(cast call "$REGISTRY" "totalAgents()(uint256)" --rpc-url "$RPC")
  echo "Agent $who: #$ID  https://sepolia.etherscan.io/nft/$REGISTRY/$ID"
done
unset PK
