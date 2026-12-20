#!/usr/bin/env bash
# CommonFund'u Stellar testnet'e kurar.
#
# Testnet'te Circle USDC basılamadığı için demo, kendi çıkardığımız "USDC"
# test varlığını (Stellar Asset Contract) kullanır. Kontrat yalnızca bu tek
# token'ı kabul eder; gerçek ağda adres Circle USDC olur.
#
# Çıktı: deployments/testnet.json ve apps/web/.env.local
set -euo pipefail
cd "$(dirname "$0")/.."

NET=testnet
APY_BPS=${APY_BPS:-600}            # MockVault yıllık getirisi (%6)
VAULT_RESERVE=${VAULT_RESERVE:-100000000000}  # 10 000 USDC getiri rezervi

key() {
  stellar keys address "$1" >/dev/null 2>&1 || stellar keys generate "$1" --network "$NET" --fund >/dev/null
  stellar keys address "$1"
}

DEPLOYER=$(key cf-deployer)
ISSUER=$(key cf-usdc-issuer)
echo "deployer: $DEPLOYER"
echo "issuer:   $ISSUER"

echo "→ USDC test varlığı (SAC)"
USDC_ID=$(stellar contract asset deploy --asset "USDC:$ISSUER" --source cf-usdc-issuer --network "$NET" 2>/dev/null \
  || stellar contract id asset --asset "USDC:$ISSUER" --network "$NET")
echo "usdc:     $USDC_ID"

echo "→ wasm derleme"
stellar contract build >/dev/null

echo "→ MockVault"
VAULT_ID=$(stellar contract deploy --wasm target/wasm32v1-none/release/mock_vault.wasm \
  --source cf-deployer --network "$NET" -- --token "$USDC_ID" --apy_bps "$APY_BPS")
echo "vault:    $VAULT_ID"

echo "→ vault getiri rezervi"
stellar contract invoke --id "$USDC_ID" --source cf-usdc-issuer --network "$NET" -- \
  mint --to "$VAULT_ID" --amount "$VAULT_RESERVE" >/dev/null

echo "→ CommonFund"
CF_ID=$(stellar contract deploy --wasm target/wasm32v1-none/release/commonfund.wasm \
  --source cf-deployer --network "$NET" -- --usdc "$USDC_ID" --vault "\"$VAULT_ID\"")
echo "commonfund: $CF_ID"

RPC_URL=https://soroban-testnet.stellar.org
cat > deployments/testnet.json <<JSON
{
  "network": "testnet",
  "rpcUrl": "$RPC_URL",
  "commonfund": "$CF_ID",
  "usdc": "$USDC_ID",
  "usdcIssuer": "$ISSUER",
  "vault": "$VAULT_ID"
}
JSON

mkdir -p apps/web
cat > apps/web/.env.local <<ENV
NEXT_PUBLIC_STELLAR_NETWORK=testnet
NEXT_PUBLIC_RPC_URL=$RPC_URL
NEXT_PUBLIC_COMMONFUND_CONTRACT_ID=$CF_ID
NEXT_PUBLIC_USDC_CONTRACT_ID=$USDC_ID
NEXT_PUBLIC_USDC_ISSUER=$ISSUER
ENV
echo "✓ deployments/testnet.json ve apps/web/.env.local yazıldı"
