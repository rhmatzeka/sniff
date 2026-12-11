#!/usr/bin/env bash
# Isi kunci Paymenku ke /opt/cek-agent/.env di srv lewat dialog, lalu restart layanan.
# Kunci tidak muncul di chat, riwayat shell, maupun argumen proses (dikirim lewat stdin ssh).
# Pakai: scripts/set-paymenku-keys.sh   (DEPLOY_HOST=srv bawaan)
set -euo pipefail

HOST="${DEPLOY_HOST:-srv}"
SITUS="${SITUS:-https://sniff.rahmateka.my.id}"

KEY=$(zenity --password --title="Paymenku: API key (sk_test_… atau sk_live_…)") || exit 1
case "$KEY" in
  sk_test_*|sk_live_*) ;;
  *) zenity --error --text="API key harus diawali sk_test_ atau sk_live_." ; exit 1 ;;
esac
SECRET=$(zenity --password --title="Paymenku: webhook secret") || exit 1
[ -n "$SECRET" ] || { zenity --error --text="Webhook secret kosong."; exit 1; }

{
  printf 'k=%q\ns=%q\n' "$KEY" "$SECRET"
  cat <<'REMOTE'
set -euo pipefail
f=/opt/cek-agent/.env
cp -p "$f" "$f.sebelum-paymenku-$(date +%Y%m%d%H%M%S)"
sed -i '/^PAYMENKU_API_KEY=/d;/^PAYMENKU_WEBHOOK_SECRET=/d' "$f"
printf 'PAYMENKU_API_KEY=%s\nPAYMENKU_WEBHOOK_SECRET=%s\n' "$k" "$s" >> "$f"
chown cekagent:cekagent "$f"
chmod 600 "$f"
systemctl restart cek-agent
sleep 2
systemctl is-active cek-agent
REMOTE
} | ssh "$HOST" bash -s
unset KEY SECRET

sleep 2
HASIL=$(curl -fsS "$SITUS/api/owner/price")
echo "$HASIL"
case "$HASIL" in
  *'"enabled":true'*) echo "Pembayaran AKTIF." ;;
  *) echo "Pembayaran belum aktif, cek log: ssh $HOST journalctl -u cek-agent -n 30" >&2; exit 1 ;;
esac
