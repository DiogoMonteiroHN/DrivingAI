// Grava o teaser frame a frame (Playwright) e monta o MP4 com áudio (ffmpeg).
// Uso: node render.js [--preview 1,5,11,14.5,18.5,22]
const { chromium } = require('playwright');
const { execSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const here = __dirname;
(async () => {
const FPS = 30;
const out = path.join(here, 'out'); const frames = path.join(out, 'frames');
fs.mkdirSync(frames, { recursive: true });
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1080, height: 1920 }, deviceScaleFactor: 1 });
await page.goto('file://' + path.join(here, 'teaser.html') + '?render');
await page.evaluate(() => window.ready);
const canvas = await page.$('canvas');
const pi = process.argv.indexOf('--preview');
if (pi > 0) {
  for (const t of process.argv[pi + 1].split(',').map(Number)) {
    await page.evaluate(t => window.render(t), t);
    await canvas.screenshot({ path: path.join(out, `preview-${t}.png`) });
  }
  await browser.close(); return;
}
const DUR = await page.evaluate(() => window.DUR);
const N = Math.round(DUR * FPS);
for (let i = 0; i < N; i++) {
  const data = await page.evaluate(t => { window.render(t); return document.getElementById('c').toDataURL('image/png'); }, i / FPS);
  fs.writeFileSync(path.join(frames, `f${String(i).padStart(4, '0')}.png`), Buffer.from(data.split(',')[1], 'base64'));
}
await browser.close();
// Áudio: narração + música (baixa, com ducking) + clique de rádio nas mensagens do engenheiro
const a = p => path.join(here, 'assets', p);
const radioAt = [0.0, 5.5, 6.9, 8.3];
const radioIn = radioAt.map(() => `-i ${a('radio.mp3')}`).join(' ');
const radioF = radioAt.map((t, k) => `[${3 + k}:a]volume=0.35,adelay=${Math.round(t * 1000)}|${Math.round(t * 1000)}[r${k}]`).join(';');
const radioMix = radioAt.map((_, k) => `[r${k}]`).join('');
execSync(`ffmpeg -y -loglevel error -framerate ${FPS} -i ${frames}/f%04d.png -i ${a('vo.mp3')} -i ${a('music.mp3')} ${radioIn} -filter_complex "` +
  `[1:a]adelay=250|250,volume=1.0,asplit=2[vo][sc];` +
  `[2:a]volume=0.55,afade=t=in:d=0.5,afade=t=out:st=${DUR - 1.2}:d=1.2[mu];` +
  `[mu][sc]sidechaincompress=threshold=0.04:ratio=6:attack=20:release=300[mud];` +
  `${radioF};[vo][mud]${radioMix}amix=inputs=${2 + radioAt.length}:normalize=0,loudnorm=I=-14:TP=-1.0:LRA=11[aout]" ` +
  `-map 0:v -map "[aout]" -c:v libx264 -preset slow -crf 18 -pix_fmt yuv420p -r ${FPS} -c:a aac -b:a 192k -t ${DUR} -movflags +faststart ${path.join(here, 'labsmate-teaser-9x16.mp4')}`, { stdio: 'inherit' });
console.log('ok', N, 'frames');
})();
