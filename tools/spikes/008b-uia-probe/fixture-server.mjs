import http from 'node:http';
import crypto from 'node:crypto';

const token = crypto.randomBytes(16).toString('hex');
let latestTop = null;

function htmlMain(t) {
  return `<!doctype html><html><head><meta charset="utf-8"><title>008B-Main</title>
<style>html,body{margin:0;padding:0;background:#1e293b;color:#f8fafc;font:14px sans-serif}
.tall{height:300vh;padding:12px}iframe{width:240px;height:120px;border:1px solid #94a3b8}</style>
</head><body><div class="tall"><h1>008B Main</h1><iframe src="/${t}/frame"></iframe></div>
<script>
const post = () => fetch('/${t}/report', {
  method: 'POST', headers: {'Content-Type': 'application/json'},
  body: JSON.stringify({
    id: 'main', top: window === window.top,
    innerW: window.innerWidth, innerH: window.innerHeight,
    clientW: document.documentElement.clientWidth, clientH: document.documentElement.clientHeight,
    dpr: window.devicePixelRatio,
    scrollY: Math.round(window.scrollY), scrollH: document.documentElement.scrollHeight,
    vis: document.visibilityState
  })
}).catch(() => {});
let y = 0;
setInterval(() => { y = (y + 150) % 1050; window.scrollTo(0, y); post(); }, 350);
window.addEventListener('resize', post);
post();
</script></body></html>`;
}

const htmlFrame = `<!doctype html><html><head><meta charset="utf-8"><title>008B-Frame</title></head>
<body style="margin:0;background:#334155;color:#e2e8f0">Same-origin iframe</body></html>`;

const htmlBg = `<!doctype html><html><head><meta charset="utf-8"><title>008B-Bg</title></head>
<body style="margin:0;background:#0f172a;color:#cbd5e1">Background tab</body></html>`;

const server = http.createServer((req, res) => {
  res.setHeader('Cache-Control', 'no-store');
  const url = (req.url || '').split('?')[0];
  if (req.method === 'GET' && url === `/${token}/main`) {
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
    return res.end(htmlMain(token));
  }
  if (req.method === 'GET' && url === `/${token}/frame`) {
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
    return res.end(htmlFrame);
  }
  if (req.method === 'GET' && url === `/${token}/bg`) {
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
    return res.end(htmlBg);
  }
  if (req.method === 'GET' && url === `/${token}/state`) {
    res.writeHead(200, { 'Content-Type': 'application/json' });
    return res.end(JSON.stringify(latestTop));
  }
  if (req.method === 'POST' && url === `/${token}/report`) {
    let body = '';
    req.on('data', (c) => { if (body.length < 4096) body += c; });
    req.on('end', () => {
      try {
        const d = JSON.parse(body);
        if (d && d.top === true && d.vis === 'visible') {
          latestTop = {
            innerW: Number(d.innerW), innerH: Number(d.innerH),
            clientW: Number(d.clientW), clientH: Number(d.clientH),
            dpr: Number(d.dpr), scrollY: Number(d.scrollY), scrollH: Number(d.scrollH),
            ts: Date.now()
          };
        }
        res.writeHead(204);
        res.end();
      } catch {
        res.writeHead(400);
        res.end();
      }
    });
    return;
  }
  res.writeHead(404);
  res.end('not found');
});

server.listen(0, '127.0.0.1', () => {
  const { port } = server.address();
  process.stdout.write(JSON.stringify({ port, token }) + '\n');
});
