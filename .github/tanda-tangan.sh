#!/usr/bin/env bash
# Menandatangani APK dengan kunci tetap Xelo, supaya versi baru bisa dipasang
# di atas versi lama tanpa menghapus proyek pengguna.
# Pakai: tanda-tangan.sh APK_MASUK APK_KELUAR
# Butuh env KEYSTORE_BASE64 dan KEYSTORE_PASSWORD (GitHub Secrets).
set -euo pipefail

# Sidik jari sertifikat (bukan rahasia). Menolak bila kuncinya tertukar.
SIDIK="c68aa6081b202351fa4e3f77e6fa75e770beed879105732733ec92d1a598ceab"

alat() {
  command -v "$1" || ls -d "${ANDROID_HOME:?ANDROID_HOME kosong}"/build-tools/*/"$1" | sort -V | tail -1
}
APKSIGNER=$(alat apksigner)
ZIPALIGN=$(alat zipalign)

kerja=$(mktemp -d)
trap 'rm -rf "$kerja"' EXIT
# Spasi atau baris baru yang ikut tersalin dari HP dibuang.
printf '%s' "$KEYSTORE_BASE64" | tr -d '[:space:]' | base64 -d > "$kerja/kunci.p12"
KS_PASS=$(printf '%s' "$KEYSTORE_PASSWORD" | tr -d '[:space:]')
export KS_PASS

mkdir -p "$(dirname "$2")"
"$ZIPALIGN" -f 4 "$1" "$kerja/rata.apk"
"$APKSIGNER" sign --ks "$kerja/kunci.p12" --ks-type PKCS12 --ks-key-alias xelo \
  --ks-pass env:KS_PASS --key-pass env:KS_PASS --out "$2" "$kerja/rata.apk"

hasil=$("$APKSIGNER" verify --print-certs "$2" | awk '/certificate SHA-256 digest:/{print $NF; exit}')
if [ "$hasil" != "$SIDIK" ]; then
  echo "Kunci di Secrets bukan kunci Xelo (sidik: $hasil)" >&2
  rm -f "$2"
  exit 1
fi
echo "APK ditandatangani dengan kunci Xelo: $2"
