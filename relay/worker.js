// Relay MCP Xelo untuk Cloudflare Workers.
// AI  -> POST /mcp/<sesi>/<token>              (menunggu balasan dari HP)
// HP  -> POST /poll/<sesi>                     (mengambil pekerjaan)
// HP  -> POST /reply/<sesi>/<nomor>/<status>   (mengirim balasan)
// Relay tidak menyimpan proyek. Token dari AI diteruskan dan diperiksa oleh HP.

const MAX_REQUEST = 1024 * 1024;
const MAX_REPLY = 2 * 1024 * 1024;
const POLL_MS = 20000;
const WAIT_MS = 60000;

const plain = (status, text = "") =>
  new Response(status === 202 || status === 204 ? null : text, {
    status,
    headers: { "Content-Type": "application/json" },
  });

export default {
  async fetch(request, env) {
    const [, route, session] = new URL(request.url).pathname.split("/");
    if (!["mcp", "poll", "reply"].includes(route) || !/^[0-9a-f]{16,32}$/.test(session || ""))
      return plain(404);
    if (request.method !== "POST") return plain(405);
    return env.SESSIONS.get(env.SESSIONS.idFromName(session)).fetch(request);
  },
};

export class Session {
  constructor(state) {
    this.state = state;
    this.queue = []; // pekerjaan yang belum diambil HP
    this.waiting = new Map(); // nomor -> penyelesai permintaan AI
    this.poller = null;
    this.next = 1;
  }

  async fetch(request) {
    const [, route, , number, status] = new URL(request.url).pathname.split("/");
    // Untuk /mcp bagian ketiga adalah token: Claude hanya menerima URL, tanpa header.
    const limit = route === "reply" ? MAX_REPLY : MAX_REQUEST;
    if (Number(request.headers.get("Content-Length") || 0) > limit) return plain(413);
    const body = await request.text();
    if (body.length > limit) return plain(413);

    if (route === "mcp") return this.ask(request.headers.get("Authorization") || (number ? `Bearer ${number}` : ""), body);

    // Hanya HP pemilik sesi: rahasia pertama yang datang disimpan.
    const secret = request.headers.get("X-Device-Secret") || "";
    if (secret.length < 32) return plain(403);
    const owner = await this.state.storage.get("secret");
    if (!owner) await this.state.storage.put("secret", secret);
    else if (owner !== secret) return plain(403);

    if (route === "poll") return body === "hello" ? plain(204) : this.poll();
    const done = this.waiting.get(Number(number));
    if (done) done(plain([200, 202, 401].includes(Number(status)) ? Number(status) : 502, body));
    return plain(204);
  }

  ask(auth, body) {
    if (this.queue.length >= 16) return plain(429);
    const n = this.next++;
    return new Promise((resolve) => {
      const timer = setTimeout(() => finish(plain(504, '{"error":"Buka aplikasi Xelo dan nyalakan MCP"}')), WAIT_MS);
      const finish = (response) => {
        clearTimeout(timer);
        this.waiting.delete(n);
        this.queue = this.queue.filter((job) => job.n !== n);
        resolve(response);
      };
      this.waiting.set(n, finish);
      this.queue.push({ n, auth, body });
      if (this.poller) this.poller();
    });
  }

  poll() {
    if (this.poller) this.poller(); // lepaskan permintaan lama
    return new Promise((resolve) => {
      let timer;
      const give = () => {
        clearTimeout(timer);
        this.poller = null;
        const job = this.queue.shift();
        resolve(job ? plain(200, JSON.stringify(job)) : plain(204));
      };
      if (this.queue.length) return give();
      timer = setTimeout(give, POLL_MS);
      this.poller = give;
    });
  }
}
