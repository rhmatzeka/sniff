#!/usr/bin/env bash
# Deploy IdentityRegistry (gaya ERC-8004) ke Monad testnet (chain 10143) lalu daftarkan agent demo penipu dan jujur.
# Kunci privat dibaca tanpa ditampilkan (atau dari env DEPLOY_PRIVATE_KEY). Butuh Foundry (forge, cast).
# Pakai: scripts/register-8004-demo.sh            (deploy baru)
#        REGISTRY=0x... scripts/register-8004-demo.sh   (hanya mendaftarkan ke registry yang sudah ada)
set -euo pipefail
cd "$(dirname "$0")/../contracts"
RPC="${RPC:-https://testnet-rpc.monad.xyz}"
EXPLORER="${EXPLORER:-https://testnet.monadscan.com}"
# MON testnet gratis: curl -X POST https://agents.devnads.com/v1/faucet -H 'content-type: application/json' \
#   -d '{"chainId":10143,"address":"0x..."}'
DEMO="${DEMO:-https://demo-agent.rahmateka.my.id}"
PK="${DEPLOY_PRIVATE_KEY:-}"
if [ -z "$PK" ]; then
  read -rsp "Kunci privat dompet testnet (tidak ditampilkan): " PK
  echo
fi
echo "Dompet: $(cast wallet address --private-key "$PK")"
echo "Saldo : $(cast balance "$(cast wallet address --private-key "$PK")" --rpc-url "$RPC" --ether) MON"
if [ -z "${REGISTRY:-}" ]; then
  OUT=$(forge create src/IdentityRegistry.sol:IdentityRegistry --rpc-url "$RPC" --private-key "$PK" --broadcast)
  REGISTRY=$(echo "$OUT" | grep -o "Deployed to: 0x[0-9a-fA-F]*" | awk '{print $3}')
  echo "Registry: $REGISTRY"
fi
for who in penipu jujur; do
  cast send "$REGISTRY" "register(string)" "$DEMO/8004/$who.json" --rpc-url "$RPC" --private-key "$PK" >/dev/null
  ID=$(cast call "$REGISTRY" "totalAgents()(uint256)" --rpc-url "$RPC")
  echo "Agent $who: #$ID  $EXPLORER/nft/$REGISTRY/$ID"
done
unset PK
