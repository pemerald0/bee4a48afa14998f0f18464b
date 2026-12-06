// Browser-proof TLS termination for the real app on the same CI runner.
// Both endpoints are hard-pinned to loopback; this fixture is never deployed.
import { readFileSync } from 'node:fs';
import { request } from 'node:http';
import { createServer } from 'node:https';

const [keyPath, certPath] = process.argv.slice(2);
const origin = 'https://127.0.0.1:8443';
if (process.env.E2E_ACCOUNT_HTTPS_ORIGIN !== origin || !keyPath || !certPath) {
  throw new Error('The account proof requires its loopback origin and ephemeral TLS certificate');
}

const server = createServer({
  key: readFileSync(keyPath),
  cert: readFileSync(certPath),
  minVersion: 'TLSv1.2',
}, (incoming, outgoing) => {
  if (incoming.headers.host !== new URL(origin).host ||
      !incoming.url?.startsWith('/') || incoming.url.startsWith('//')) {
    outgoing.writeHead(400).end();
    return;
  }
  const upstream = request({
    hostname: '127.0.0.1',
    port: 8080,
    method: incoming.method,
    path: incoming.url,
    headers: { ...incoming.headers, 'x-forwarded-proto': 'https' },
  }, response => {
    // Keep all Set-Cookie values as separate headers.
    outgoing.writeHead(response.statusCode ?? 502, response.headers);
    response.pipe(outgoing);
  });
  upstream.on('error', () => {
    if (!outgoing.headersSent) outgoing.writeHead(502);
    outgoing.end();
  });
  incoming.on('aborted', () => upstream.destroy());
  incoming.pipe(upstream);
});
server.listen(8443, '127.0.0.1');
