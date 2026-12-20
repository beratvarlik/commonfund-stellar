#!/usr/bin/env bash
# 5 cüzdanla hazır bir demo döngüsü kurar (1 dönem = 60 sn).
#
# Ayşe 1. sırayı alır: parası yok, Zeynep ve Can 150'şer USDC kefil olur,
# eksik kalan kısım pottan bekletilir. Mehmet 2. sırayı alır; demoda
# ödemeyi bırakacak olan odur. Sıralar çakışmadığı için döngü hemen başlar.
set -euo pipefail
cd "$(dirname "$0")/.."

NET=testnet
CF=$(python -c "import json;print(json.load(open('deployments/testnet.json'))['commonfund'])")
USDC=$(python -c "import json;print(json.load(open('deployments/testnet.json'))['usdc'])")
ISSUER=$(python -c "import json;print(json.load(open('deployments/testnet.json'))['usdcIssuer'])")
UNIT=10000000
NAMES=(ayse mehmet zeynep can elif)

inv() { stellar contract invoke --id "$CF" --network "$NET" --source "$1" -- "${@:2}"; }

for n in "${NAMES[@]}"; do
  k="cf-demo-$n"
  stellar keys address "$k" >/dev/null 2>&1 || stellar keys generate "$k" --network "$NET" --fund >/dev/null
  addr=$(stellar keys address "$k")
  # USDC trustline (varsa hata yok sayılır) ve 1 000 USDC
  stellar tx new change-trust --source "$k" --network "$NET" --line "USDC:$ISSUER" >/dev/null 2>&1 || true
  stellar contract invoke --id "$USDC" --network "$NET" --source cf-usdc-issuer -- \
    mint --to "$addr" --amount $((1000 * UNIT)) >/dev/null
  echo "$n: $addr"
done
addr() { stellar keys address "cf-demo-$1"; }

PARAMS=$(cat <<JSON
{"installment":"$((100 * UNIT))","max_members":5,"period_secs":60,"grace_secs":30,
 "mode":"Standard","fee_bps":[400,200,0,0,0],"reward_weights":[0,0,0,1,2],
 "service_fee":"0","guarantor_share_bps":5000}
JSON
)
GID=$(inv cf-demo-ayse create_group --creator "$(addr ayse)" --params "$PARAMS" | tr -d '"')
echo "grup: $GID"
for n in mehmet zeynep can elif; do
  inv "cf-demo-$n" join --group_id "$GID" --member "$(addr $n)" >/dev/null
done

# Ayşe'ye kefiller
for n in zeynep can; do
  inv "cf-demo-$n" guarantee --group_id "$GID" --guarantor "$(addr $n)" \
    --borrower "$(addr ayse)" --amount $((150 * UNIT)) >/dev/null
done

i=0
for n in "${NAMES[@]}"; do
  inv "cf-demo-$n" choose_slot --group_id "$GID" --member "$(addr $n)" --slot $i >/dev/null
  i=$((i + 1))
done

inv cf-demo-ayse status --group_id "$GID" | python -c "import sys,json;g=json.load(sys.stdin);print('durum:',g['status'],'tur:',g['round'],'vault:',g['vault_principal'])"
echo "$GID" > deployments/demo-group.txt
echo "✓ demo grubu hazır: $GID"
