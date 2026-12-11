#!/usr/bin/env bash
# Build dan deploy Cek Agent ke container srv (ssh srv, root). Idempotent.
# Pakai: scripts/deploy-srv.sh [--dry-run] [--skip-build]
set -euo pipefail

HOST="${DEPLOY_HOST:-srv}"
DEST=/opt/cek-agent
TARGET=x86_64-unknown-linux-musl
UNITS=(cek-agent cek-agent-demo)
# Layanan Telegram sudah dihapus; dimatikan dan dibuang dari srv kalau masih ada.
OLD_UNITS=(cek-agent-bot cek-agent-demo-tg)
DRY=0
SKIP_BUILD=0
for a in "$@"; do
  case "$a" in
    --dry-run) DRY=1 ;;
    --skip-build) SKIP_BUILD=1 ;;
    -h|--help) sed -n '2,3p' "$0"; exit 0 ;;
    *) echo "argumen tidak dikenal: $a" >&2; exit 2 ;;
  esac
done

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

# Jalankan perintah, atau hanya cetak saat --dry-run.
run() {
  if [ "$DRY" = 1 ]; then printf '[dry-run] %s\n' "$*"; else "$@"; fi
}
remote() {
  # `set -e` di sisi remote: rantai perintah berhenti di kegagalan pertama, tidak ada yang tertelan.
  if [ "$DRY" = 1 ]; then printf '[dry-run] ssh %s set -e; %s\n' "$HOST" "$1"; else ssh "$HOST" "set -e; $1"; fi
}

if [ "$SKIP_BUILD" = 0 ]; then
  echo "== build biner statis musl =="
  run env CC_x86_64_unknown_linux_musl=musl-gcc cargo build --release --target "$TARGET" --manifest-path server/Cargo.toml
  echo "== build web =="
  run npm --prefix web ci
  run scripts/zip-extension.sh
  run npm --prefix web run build
fi
BIN="server/target/$TARGET/release/cek-agent"
if [ "$DRY" = 0 ]; then
  [ -f "$BIN" ] || { echo "biner tidak ada: $BIN (jalankan tanpa --skip-build)" >&2; exit 1; }
  [ -d web/dist ] || { echo "web/dist tidak ada" >&2; exit 1; }
fi

echo "== siapkan user dan direktori di $HOST =="
remote "id cekagent >/dev/null 2>&1 || useradd --system --home-dir $DEST --shell /usr/sbin/nologin cekagent
mkdir -p $DEST/web $DEST/data
chown cekagent:cekagent $DEST/data
chmod 750 $DEST/data"

echo "== kirim file (tidak menyentuh $DEST/.env maupun $DEST/data) =="
# Migrasi database sudah tertanam di biner (sqlx::migrate!), jadi tidak perlu dikirim.
run rsync -az "$BIN" "$HOST:$DEST/cek-agent.new"
run rsync -az --delete web/dist/ "$HOST:$DEST/web/dist/"
run rsync -az deploy/cek-agent.service deploy/cek-agent-demo.service "$HOST:/etc/systemd/system/"

echo "== buang layanan Telegram lama =="
remote "for u in ${OLD_UNITS[*]}; do systemctl disable --now \$u 2>/dev/null || true; systemctl reset-failed \$u 2>/dev/null || true; rm -f /etc/systemd/system/\$u.service; done"

echo "== cek .env =="
HAS_ENV=1
if [ "$DRY" = 1 ]; then
  echo "[dry-run] ssh $HOST test -f $DEST/.env"
elif ! ssh "$HOST" "test -f $DEST/.env"; then
  HAS_ENV=0
fi

echo "== pasang biner (biner lama disimpan sebagai cek-agent.prev) =="
remote "chmod 755 $DEST/cek-agent.new
if [ -f $DEST/cek-agent ]; then cp -p $DEST/cek-agent $DEST/cek-agent.prev; fi
mv -f $DEST/cek-agent.new $DEST/cek-agent
chown -R root:root $DEST/cek-agent $DEST/web
if [ -f $DEST/cek-agent.prev ]; then chown root:root $DEST/cek-agent.prev; fi
systemctl daemon-reload"

if [ "$HAS_ENV" = 0 ]; then
  echo "PERHATIAN: $DEST/.env belum ada di $HOST, layanan TIDAK diaktifkan/direstart." >&2
  echo "Buat dulu (lihat deploy/README.md, bagian setup pertama), lalu jalankan skrip ini lagi." >&2
  exit 1
fi

echo "== izin .env (cekagent, 600) =="
remote "chown cekagent:cekagent $DEST/.env && chmod 600 $DEST/.env"

echo "== aktifkan dan restart layanan =="
remote "systemctl enable ${UNITS[*]} && systemctl restart ${UNITS[*]}"

echo "== status =="
remote "systemctl --no-pager is-active ${UNITS[*]} || true"
