# Relay MCP Xelo

Memberi HP alamat internet (https) supaya AI di luar Wi-Fi bisa tersambung.

## Pasang (sekali saja, di komputer atau Termux dengan Node.js)

1. Buat akun gratis di cloudflare.com.
2. Di folder `relay`: `npx wrangler login`, lalu `npx wrangler deploy`.
3. Salin alamat yang muncul (`https://xelo-relay.NAMA.workers.dev`).
4. Di Xelo: File > Server MCP (AI) > Sambungkan > Tempel relay, lalu nyalakan server.

Cek batas paket gratis Cloudflare sebelum dipakai banyak orang.

## Keamanan

- Relay melihat isi pesan yang lewat (tidak menyimpannya).
- Alamat sesi acak; token diperiksa di HP. Jangan bagikan keduanya.
- Sesi hanya bisa dilayani perangkat pertama yang memakainya.
