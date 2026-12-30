# Relay MCP Xelo

Memberi HP alamat internet (https) supaya AI di luar Wi-Fi bisa tersambung.

## Pasang (sekali saja, bisa dari HP)

1. Buat akun gratis di cloudflare.com, buka menu Workers & Pages sekali (memilih nama `*.workers.dev`).
2. Cloudflare > My Profile > API Tokens > Create Token > template "Edit Cloudflare Workers".
3. GitHub > Settings > Secrets and variables > Actions > secret `CLOUDFLARE_API_TOKEN`.
4. Tab Actions > "Pasang Relay" > Run workflow. Alamat relay tampil di log.
5. Di tab Variables buat `XELO_RELAY` berisi alamat itu, lalu jalankan "Build APK".

Cek batas paket gratis Cloudflare sebelum dipakai banyak orang.

## Keamanan

- Relay melihat isi pesan yang lewat (tidak menyimpannya).
- URL berisi sesi acak dan token (diperiksa di HP). Siapa pun yang punya URL bisa mengubah proyek: jangan dibagikan.
- Sesi hanya bisa dilayani perangkat pertama yang memakainya.
