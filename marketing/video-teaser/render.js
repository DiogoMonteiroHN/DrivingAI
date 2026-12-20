// LapsMate — grava o teaser (Playwright) e monta o MP4 (ffmpeg).
// Uso: node render.js                    → MP4 final
//      node render.js --preview 1,6,12   → só imagens em out/ (sem vídeo por baixo)
// Camadas: [planos de corrida tratados] + [animação com motion blur] + grão/vinheta + áudio.
const { chromium } = require('playwright');
const { execSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const here = __dirname;
const FPS = 30;
const out = path.join(here, 'out'); const frames = path.join(out, 'frames');
const a = p => path.join(here, 'assets', p);
const clips = a('clips');
// servidor local (o logótipo SVG por file:// "suja" o canvas e impede ler os píxeis)
const http = require('node:http');
const MIME = { '.html': 'text/html', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.otf': 'font/otf', '.png': 'image/png' };
function serve() {
  return new Promise(res => {
    const srv = http.createServer((q, r) => {
      const f = path.join(here, decodeURIComponent(q.url.split('?')[0]));
      if (!f.startsWith(here) || !fs.existsSync(f)) { r.writeHead(404); return r.end(); }
      r.writeHead(200, { 'Content-Type': MIME[path.extname(f)] || 'application/octet-stream' }); fs.createReadStream(f).pipe(r);
    }).listen(0, '127.0.0.1', () => res(srv));
  });
}
const OUTFILE = path.join(here, 'lapsmate-teaser-9x16.mp4');

(async () => {
  fs.rmSync(frames, { recursive: true, force: true }); fs.mkdirSync(frames, { recursive: true });
  const preview = process.argv.indexOf('--preview');
  const useBg = preview < 0 && fs.existsSync(clips);
  const srv = await serve(); const base = `http://127.0.0.1:${srv.address().port}`;
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1080, height: 1920 }, deviceScaleFactor: 1 });
  await page.goto(base + '/teaser.html?render' + (useBg ? '&video' : ''));
  await page.evaluate(() => window.ready);
  if (preview > 0) {
    for (const t of (process.argv[preview + 1] || '1,7,12,17.5,21').split(',').map(Number)) {
      const d = await page.evaluate(t => { window.renderBlur(t); return document.getElementById('c').toDataURL('image/png'); }, t);
      fs.writeFileSync(path.join(out, `preview-${t}.png`), Buffer.from(d.split(',')[1], 'base64'));
    }
    await browser.close(); srv.close(); return;
  }
  const DUR = await page.evaluate(() => window.DUR);
  const CUES = await page.evaluate(() => window.CUES);
  const N = Math.round(DUR * FPS);
  for (let i = 0; i < N; i++) {
    const d = await page.evaluate(t => { window.renderBlur(t, 30, 4, 0.5); return document.getElementById('c').toDataURL('image/png'); }, i / FPS);
    fs.writeFileSync(path.join(frames, `f${String(i).padStart(4, '0')}.png`), Buffer.from(d.split(',')[1], 'base64'));
    if (i % 120 === 0) console.log('frame', i, '/', N);
  }
  await browser.close(); srv.close();

  // ---------- vídeo por baixo: cortes, cor, "punch-in", desfoque atrás dos gráficos ----------
  // [plano, início no plano, duração, desfoque (sigma), saturação, punch]
  const PLAN = [ // [plano, início, duração, desfoque, saturação, punch, zoom extra]
    ['flyby.mp4', 1.0, 1.35, 0, 0.85, 1, 1.0], ['brakes.mp4', 1.0, 1.00, 0, 0.25, 1, 1.45],
    ['onboard.mp4', 2.4, 1.25, 0, 0.85, 1, 1.1], ['flyby.mp4', 0.0, 1.32, 0, 0.85, 1, 1.0],   // gancho: 0–4.92
    ['flyby.mp4', 0.0, 5.04, 16, 0.8, 0, 1.0],    // ao vivo
    ['brakes.mp4', 0.5, 3.01, 16, 0.25, 0, 1.3],  // volta a volta
    ['rain.mp4', 0.5, 3.52, 16, 0.8, 0, 1.0],     // setup
    ['rain.mp4', 0.0, 3.51, 30, 0.5, 0, 1.0],     // logótipo (tapado pelo grafite)
    ['onboard.mp4', 2.0, DUR - 20.0, 10, 0.8, 0, 1.1], // CTA
  ];
  const nIn = PLAN.length;
  const bgIn = PLAN.map(([f]) => `-i ${path.join(clips, f)}`).join(' ');
  const len = f => parseFloat(execSync(`ffprobe -v error -show_entries format=duration -of csv=p=0 ${path.join(clips, f)}`).toString());
  const vf = PLAN.map(([f, ss, d, blur, sat, punch, zx], k) => {
    const slow = Math.max(1, d / Math.max(0.1, len(f) - ss - 0.05));
    const nfr = Math.round(d * FPS);
    // punch: entra com zoom 1.14→1.0 em 8 frames (como um corte "seco" de AE); sempre um push-in lento
    const z = (punch ? `if(lt(on,8),1.14-0.14*on/8,1)+0.0016*on` : `1+0.0010*on`) + `*1+${(zx - 1).toFixed(2)}`;
    return `[${k}:v]trim=start=${ss},setpts=(PTS-STARTPTS)*${slow.toFixed(3)},fps=${FPS},trim=end_frame=${nfr},setpts=PTS-STARTPTS,` +
      `scale=1350:2400:force_original_aspect_ratio=increase,crop=1350:2400,` +
      `zoompan=z='${z}':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=1:s=1080x1920:fps=${FPS},` +
      `eq=contrast=1.10:saturation=${sat}:brightness=-0.03:gamma=0.95,colorbalance=rs=0.05:bs=-0.06:rm=0.03:bm=-0.05,` +
      (blur ? `gblur=sigma=${blur},` : '') + `setsar=1,format=yuv420p[b${k}]`;
  }).join(';');
  const concat = PLAN.map((_, k) => `[b${k}]`).join('') + `concat=n=${nIn}:v=1:a=0[bg]`;
  const ui = `[${nIn}:v]format=rgba[ui]`;
  const comp = `[bg][ui]overlay=format=auto,noise=alls=7:allf=t+u,vignette=angle=PI/5,format=yuv420p[vout]`;

  // ---------- áudio: narração, música com ducking, rádio, whooshes, impacto ----------
  const sfx = [
    ...[0.0, ...CUES.msgs].map(t => ['radio.mp3', t, 0.35]),
    ...CUES.wipes.map(t => ['whoosh.mp3', t - 0.3, 0.55]),
    ...[1.35, 2.35, 3.67].map(t => ['whoosh.mp3', t - 0.25, 0.28]),
    ['impact.mp3', CUES.hit - 0.06, 0.9],
  ];
  const aBase = nIn + 1; // depois dos planos e dos frames
  const audIn = `-i ${a('vo.mp3')} -i ${a('music.mp3')} ` + sfx.map(([f]) => `-i ${a(f)}`).join(' ');
  const ms = t => Math.max(0, Math.round(t * 1000));
  const af = [
    `[${aBase}:a]adelay=250|250,asplit=2[vo][sc]`,
    `[${aBase + 1}:a]volume=0.55,afade=t=in:d=0.4,afade=t=out:st=${DUR - 1.2}:d=1.2[mu]`,
    `[mu][sc]sidechaincompress=threshold=0.04:ratio=6:attack=20:release=300[mud]`,
    ...sfx.map(([f, t, v], k) => `[${aBase + 2 + k}:a]volume=${v},adelay=${ms(t)}|${ms(t)}[s${k}]`),
    `[vo][mud]${sfx.map((_, k) => `[s${k}]`).join('')}amix=inputs=${2 + sfx.length}:normalize=0,loudnorm=I=-14:TP=-1.0:LRA=11[aout]`,
  ].join(';');

  const cmd = `ffmpeg -y -loglevel error ${bgIn} -framerate ${FPS} -i ${frames}/f%04d.png ${audIn} -filter_complex "${vf};${concat};${ui};${comp};${af}" ` +
    `-map "[vout]" -map "[aout]" -c:v libx264 -preset slow -crf 20 -pix_fmt yuv420p -r ${FPS} -c:a aac -b:a 192k -t ${DUR} -movflags +faststart ${OUTFILE}`;
  execSync(cmd, { stdio: 'inherit', maxBuffer: 1 << 26 });
  console.log('ok', N, 'frames →', OUTFILE);
})();
