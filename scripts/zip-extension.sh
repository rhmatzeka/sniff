#!/usr/bin/env bash
# Bungkus folder extension/ jadi web/public/sniff-ekstensi.zip (diunduh dari /ekstensi).
set -euo pipefail
cd "$(dirname "$0")/.."
rm -f web/public/sniff-ekstensi.zip
python3 - <<'PY'
import os, zipfile
with zipfile.ZipFile('web/public/sniff-ekstensi.zip', 'w', zipfile.ZIP_DEFLATED) as z:
    for root, _, files in os.walk('extension'):
        for f in sorted(files):
            p = os.path.join(root, f)
            z.write(p, os.path.join('sniff-ekstensi', os.path.relpath(p, 'extension')))
PY
echo "web/public/sniff-ekstensi.zip"
