import { DurableObject } from 'cloudflare:workers';

const allowed = new Set([
  'VS Code', 'Cursor', 'Android Studio', 'IntelliJ IDEA', 'RustRover',
  'Visual Studio', 'Windows Terminal', 'Figma', 'Blender', 'VALORANT', 'Spotify'
]);
const ttl = 45000;
const offline = { app: null };
const headers = { 'Cache-Control': 'no-store' };

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    // Preserve old portfolio and résumé links without hosting a second website.
    if (!url.pathname.startsWith('/api/') && ['GET', 'HEAD'].includes(request.method)) {
      const page = new URL('https://johan-p-manoj-portfolio.pages.dev');
      page.pathname = url.pathname;
      page.search = url.search;
      return Response.redirect(page.href, 302);
    }
    if (url.pathname !== '/api/activity') return new Response('Not found', { status: 404 });
    if (request.method === 'PUT') {
      const auth = request.headers.get('Authorization');
      if (!env.PUBLISH_TOKEN || auth !== 'Bearer ' + env.PUBLISH_TOKEN) {
        return new Response(null, { status: 401 });
      }
      const length = Number(request.headers.get('Content-Length'));
      if (!length || length > 64) return new Response(null, { status: 400 });
    } else if (request.method !== 'GET') {
      return new Response(null, { status: 405, headers: { Allow: 'GET, PUT' } });
    }
    return env.PRESENCE.getByName('desktop').fetch(request);
  }
};

export class Presence extends DurableObject {
  snapshot() {
    const state = this.ctx.storage.kv.get('current');
    const left = state && state.expires - Date.now();
    if (!state || left <= 0) return offline;
    return {app: state.app, seconds: state.seconds + Math.floor((ttl-left)/1000), ttl: left};
  }

  broadcast() {
    const data = JSON.stringify(this.snapshot());
    for (const socket of this.ctx.getWebSockets()) {
      try { socket.send(data); } catch { /* disconnected viewer */ }
    }
  }

  async fetch(request) {
    if (request.method === 'PUT') {
      const body = await request.text();
      if (body === 'offline') {
        this.ctx.storage.kv.delete('current');
      } else {
        const parts = body.split('|');
        if (parts.length !== 2 || !allowed.has(parts[0]) || !/^[0-9]{1,8}$/.test(parts[1])) {
          return new Response(null, {status: 400});
        }
        const expires = Date.now() + ttl;
        this.ctx.storage.kv.put('current', {app:parts[0], seconds:Number(parts[1]), expires});
        await this.ctx.storage.setAlarm(expires);
      }
      this.broadcast();
      return new Response(null, {status:204});
    }
    if (request.headers.get('Upgrade')?.toLowerCase() === 'websocket') {
      const [client, server] = Object.values(new WebSocketPair());
      this.ctx.acceptWebSocket(server);
      server.send(JSON.stringify(this.snapshot()));
      return new Response(null, {status:101, webSocket:client});
    }
    return Response.json(this.snapshot(), {headers});
  }

  async alarm() {
    const current = this.ctx.storage.kv.get('current');
    if (!current) return;
    if (current.expires > Date.now()) return this.ctx.storage.setAlarm(current.expires);
    this.ctx.storage.kv.delete('current');
    this.broadcast();
  }

  webSocketMessage(socket) { socket.close(1008, 'Read only'); }
  webSocketClose(socket, code) {
    if (code !== 1006) socket.close(1000);
  }
}
