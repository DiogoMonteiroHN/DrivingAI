"""Gera as versões -claro/-escuro do logótipo e do ícone a partir do original (corretor branco opaco).
Uso: python3 gerar-versoes.py (de qualquer pasta). Requer: numpy, Pillow."""
import os
import numpy as np
from PIL import Image, ImageFilter
src = Image.open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'lapsmate-logo-original.png')).convert('RGB')
a = np.asarray(src).astype(float)
bg = np.median(a.reshape(-1,3), axis=0)
diff = np.abs(a - bg).max(axis=2)
r,g,b = a[...,0],a[...,1],a[...,2]
red = (r > 150) & (g < 90) & (b < 90)
# white kerb: very bright pixels near red pixels
redimg = Image.fromarray((red*255).astype('uint8')).filter(ImageFilter.MaxFilter(25))
near = np.asarray(redimg) > 0
white = near & (a.min(axis=2) > 244)
alpha = np.clip((diff - 6) / 150, 0, 1)
alpha[red] = 1; alpha[white] = 1
ys, xs = np.where(alpha > 0.15)
y0,y1,x0,x1 = ys.min()-8, ys.max()+9, xs.min()-8, xs.max()+9
def build(stroke, name, crop=None):
    out = np.zeros(a.shape[:2]+(4,), dtype=np.uint8)
    dark = ~red & ~white
    col = np.zeros_like(a)
    col[dark] = stroke
    col[red] = [205,30,38]
    col[white] = [255,255,255]
    out[...,:3] = col.astype(np.uint8)
    out[...,3] = (alpha*255).astype(np.uint8)
    im = Image.fromarray(out, 'RGBA').crop((x0,y0,x1,y1) if crop is None else crop)
    im.save(name); print(name, im.size)
build([36,35,31], os.path.join(os.path.dirname(os.path.abspath(__file__)), 'lapsmate-logo-claro.png'))
build([244,239,230], os.path.join(os.path.dirname(os.path.abspath(__file__)), 'lapsmate-logo-escuro.png'))
# icon only: rows above the wordmark gap
rows = (alpha[y0:y1, x0:x1] > 0.15).any(axis=1)
gap = None
for i in range(len(rows)//3, len(rows)):
    if not rows[i]: gap = i; break
if gap is None:
    raise SystemExit('Não encontrei o espaço entre o monograma e o nome: o original mudou?')
iy1 = y0 + gap
build([36,35,31], os.path.join(os.path.dirname(os.path.abspath(__file__)), 'lapsmate-icone-claro.png'), (x0,y0,x1,iy1+4))
build([244,239,230], os.path.join(os.path.dirname(os.path.abspath(__file__)), 'lapsmate-icone-escuro.png'), (x0,y0,x1,iy1+4))
