const { chromium } = require('playwright');
(async () => {
const fs = require('fs');
const [,, src, out, w, h] = process.argv;
let html = fs.readFileSync(src, 'utf8');
const shim = fs.readFileSync(__dirname + '/shim.js', 'utf8');
html = html.replace('<script src="./support.js"></script>', '<script>' + shim + '</script>');
html = html.replace(/<sc-for\s+list="([^"]*)"\s+as="([^"]*)"[^>]*>/g, '<template data-for data-for-list="$1" data-for-as="$2">').replace(/<\/sc-for>/g, '</template>');
html = html.replace(/<sc-if\s+value="([^"]*)"[^>]*>/g, '<template data-if data-if-value="$1">').replace(/<\/sc-if>/g, '</template>');
html = html.replace(/\/_blob\/([0-9a-f]{32})/g, (m, id) => { const f = __dirname + '/blobs/' + id; if (!fs.existsSync(f)) return m; const b = fs.readFileSync(f); const t = b[0] === 0xFF ? 'jpeg' : 'png'; return 'data:image/' + t + ';base64,' + b.toString('base64'); });
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: +w, height: +h }, deviceScaleFactor: 2 });
await page.setContent(html, { waitUntil: 'networkidle', timeout: 30000 }).catch(() => {});
await page.waitForSelector('body[data-ready]', { timeout: 10000 });
await page.waitForTimeout(800);
await page.screenshot({ path: out, fullPage: false });
await browser.close();
})();
