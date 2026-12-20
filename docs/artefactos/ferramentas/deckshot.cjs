const { chromium } = require('playwright'); const fs = require('fs');
(async () => {
  const dir = process.argv[2], out = process.argv[3], ids = process.argv.slice(4);
  const css = fs.readFileSync(dir + '/deck.css', 'utf8');
  const b = await chromium.launch(); const pg = await b.newPage({ viewport: { width: 1920, height: 1080 } });
  for (const id of ids) {
    let h = fs.readFileSync(dir + '/slides/' + id + '.html', 'utf8');
    h = h.replace(/\/_blob\/([0-9a-f]{32})/g, (m, x) => { const f = __dirname + '/blobs/' + x; if (!fs.existsSync(f)) return m; const d = fs.readFileSync(f); return 'data:image/' + (d[0] === 0xFF ? 'jpeg' : 'png') + ';base64,' + d.toString('base64'); });
    await pg.setContent(`<html><head><link href="https://fonts.googleapis.com/css2?family=Fraunces:wght@300..700&family=Inter:wght@400;600&display=swap" rel="stylesheet"><style>body{margin:0}section{width:1920px;height:1080px}aside{display:none}*{animation:none!important}${css}</style></head><body>${h}</body></html>`, { waitUntil: 'networkidle' });
    await pg.waitForTimeout(300); await pg.screenshot({ path: `${out}/${id}.png` });
  }
  await b.close();
})();
