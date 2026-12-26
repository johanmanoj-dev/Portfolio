import assert from 'node:assert/strict';
import { once } from 'node:events';
const root = process.argv[2] || 'http://127.0.0.1:8797';
const api = root + '/api/activity';
const local = root === 'http://127.0.0.1:8797';
const token = local ? 'localtestingonly' : process.env.PUBLISH_TOKEN;
assert.ok(token);
const put = (body, key = token) => fetch(api, {
  method:'PUT', headers:{Authorization:'Bearer '+key}, body, redirect:'error'
});
const status = async () => (await fetch(api)).json();
const timeout = setTimeout(()=>process.exit(1), 18000);
for (const path of ['/', '/resume']) {
  const res = await fetch(root+path, {redirect:'manual'});
  assert.equal(res.status, 302);
  assert.equal(res.headers.get('location'), 'https://johan-p-manoj-portfolio.pages.dev'+path);
}
assert.equal((await put('VS Code|1','invalid')).status,401);
assert.equal((await put('private|9')).status,400);
assert.equal((await put('offline')).status,204);
const ws = new WebSocket(api.replace(/^http/, 'ws'));
const next = async () => JSON.parse((await once(ws,'message'))[0].data);
try {
  assert.equal((await next()).app,null);
  const update = next();
  assert.equal((await put('VS Code|90')).status,204);
  const live = await update;
  assert.equal(live.app,'VS Code');
  assert.ok(live.seconds>=90 && live.ttl>0 && live.ttl<=45000);
  assert.equal((await status()).app,'VS Code');
  const cleared = next();
  assert.equal((await put('offline')).status,204);
  assert.equal((await cleared).app,null);
  assert.equal((await status()).app,null);
  console.log('Passed: Pages redirects, authentication, allowlist, live read, WebSocket push and clearing.');
} finally {
  await put('offline');
  ws.close();
  clearTimeout(timeout);
}
