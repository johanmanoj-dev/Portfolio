const pc = document.querySelector<HTMLElement>('.computer')!;
const mode = pc.querySelector('.activity-mode span')!;
const app = pc.querySelector<HTMLElement>('.activity-app')!;
const duration = pc.querySelector('.activity-project')!;
// Pages and custom domains share the Worker that accepts updates from the tray.
const endpoint = new URL('/api/activity', import.meta.env.PUBLIC_ACTIVITY_ORIGIN ||
  'https://johan-p-manoj-portfolio.johan-manojp.workers.dev');
endpoint.protocol = endpoint.protocol === 'https:' ? 'wss:' : 'ws:';

let socket: WebSocket | undefined;
let retry = 1000;
let reconnect = 0;
let expiry = 0;

function offline() {
  window.clearTimeout(expiry);
  pc.removeAttribute('data-live');
  mode.textContent = 'OFFLINE';
  app.textContent = 'Away';
  duration.textContent = 'z z z';
  pc.setAttribute('aria-label', 'Activity offline');
}

function connect() {
  if (document.hidden || socket) return;
  const client = socket = new WebSocket(endpoint);
  client.onmessage = ({data}) => {
    if (client !== socket) return;
    retry = 1000;
    const state = JSON.parse(data);
    if (!state.app || !(state.ttl > 0)) return offline();
    const mins = Math.floor(state.seconds / 60);
    const elapsed = mins < 1 ? '<1 min' : mins < 60 ? mins + ' min' :
      Math.floor(mins / 60) + 'h ' + mins % 60 + 'm';
    pc.toggleAttribute('data-live', true);
    mode.textContent = 'LIVE';
    app.textContent = state.app;
    app.style.fontSize = state.app.length > 8 ? '4.8cqw' : '';
    duration.textContent = elapsed;
    pc.setAttribute('aria-label', state.app + ' · ' + elapsed);
    window.clearTimeout(expiry);
    expiry = window.setTimeout(offline, state.ttl);
  };
  client.onclose = () => {
    if (client !== socket) return;
    socket = undefined;
    offline();
    reconnect = window.setTimeout(connect, retry);
    retry = Math.min(retry * 2, 30000);
  };
}
function disconnect() {
  window.clearTimeout(reconnect);
  socket?.close();
  socket = undefined;
  offline();
}
window.addEventListener('pagehide', disconnect);
window.addEventListener('pageshow', connect);
document.addEventListener('visibilitychange', () => document.hidden ? disconnect() : connect());
connect();
