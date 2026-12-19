#!/usr/bin/env python3
"""Monta o vídeo de lançamento v3 (9:16, 1080x1920) numa língua.

Entradas: planos Seedance (planos-seedance/), falas (vozes/<lingua>/), logótipo (docs/marca/logo/).
Texto no ecrã só o aprovado (GUIAO.md): "Liga o som" no início; no fecho logótipo, "Em breve",
"Disponível para Windows 11" e avisos legais. Sem música.
Uso: montar_v3.py <lingua: pt-PT|es-ES|en-GB> <saida.mp4>
"""
import os, subprocess, sys, tempfile
from PIL import Image, ImageDraw

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cartoes as C  # cores, letras e faixa de corretor da marca

AQUI = os.path.dirname(os.path.abspath(__file__))
VIDEO = os.path.abspath(os.path.join(AQUI, ".."))
W, H = 1080, 1920

TEXTOS = {
    "pt-PT": {"som": "Liga o som", "breve": "EM BREVE", "win": "Disponível para Windows 11",
              "comp": "Compatível com EA SPORTS F1® 25",
              "afil": "Não afiliado à Formula One Group, FIA ou EA."},
    "es-ES": {"som": "Activa el sonido", "breve": "MUY PRONTO", "win": "Disponible para Windows 11",
              "comp": "Compatible con EA SPORTS F1® 25",
              "afil": "No afiliado a Formula One Group, la FIA ni EA."},
    "en-GB": {"som": "Sound on", "breve": "COMING SOON", "win": "Available for Windows 11",
              "comp": "Compatible with EA SPORTS F1® 25",
              "afil": "Not affiliated with Formula One Group, the FIA or EA."},
}

# Planos: (ficheiro, início no clip, duração). Tempos do GUIAO.md v3, alargados para caberem as falas.
PLANOS = [("p1-sala", 0.0, 4.2), ("p2-formula-monza", 0.0, 4.0), ("p3-hipercarro-spa", 0.0, 2.2),
          ("p4-gt3-cidade", 0.0, 2.4), ("p5-gt2-portimao", 0.0, 2.2), ("p6-hipercarro-suzuka", 0.0, 2.4)]
FECHO = 6.0
# Falas: (ficheiro, instante de entrada em s, é engenheiro?)
FALAS = [("01-piloto", 0.5, False), ("02-eng", 2.0, True), ("03-eng", 4.4, True), ("04-piloto", 7.3, False),
         ("05-eng", 10.6, True), ("06-piloto", 15.3, False), ("07-eng", 17.3, True)]


def cartao_som(t):
    """Etiqueta "Liga o som" com ícone de altifalante, fundo grafite translúcido (sem sombras)."""
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    f = C.f_titulo(84)
    tw = d.textlength(t, font=f)
    icon = 90
    bw, bh = tw + icon + 150, 150
    x0, y0 = (W - bw) / 2, H * 0.42
    d.rounded_rectangle([x0, y0, x0 + bw, y0 + bh], radius=bh // 2, fill=C.GRAFITE_MARCA + (225,))
    ix, iy = x0 + 60, y0 + (bh - icon) / 2
    # altifalante: caixa + cone + duas ondas
    d.rectangle([ix, iy + icon * 0.33, ix + icon * 0.25, iy + icon * 0.67], fill=C.TEXTO)
    d.polygon([(ix + icon * 0.25, iy + icon * 0.33), (ix + icon * 0.55, iy + icon * 0.1),
               (ix + icon * 0.55, iy + icon * 0.9), (ix + icon * 0.25, iy + icon * 0.67)], fill=C.TEXTO)
    for r in (0.22, 0.38):
        c = (ix + icon * 0.55, iy + icon * 0.5)
        d.arc([c[0] - icon * r, c[1] - icon * r, c[0] + icon * r, c[1] + icon * r], -50, 50,
              fill=C.VERMELHO, width=8)
    d.text((ix + icon + 30, y0 + (bh - 84 * 1.2) / 2), t, font=f, fill=C.TEXTO)
    return im


def cartao_fecho(tx):
    """Fecho: logótipo, EM BREVE, Windows 11, faixa de corretor e avisos (fora das zonas da interface do Instagram)."""
    im = Image.new("RGB", (W, H), C.GRAFITE_MARCA)
    d = ImageDraw.Draw(im)
    logo = Image.open(C.LOGO).convert("RGBA")
    lw = 560
    logo = logo.resize((lw, int(logo.height * lw / logo.width)), Image.LANCZOS)
    y = 420
    im.paste(logo, ((W - lw) // 2, y), logo)
    y += logo.height + 120
    ef = C.f_titulo(76)
    et = tx["breve"]
    d.text(((W - d.textlength(et, font=ef)) / 2, y), et, font=ef, fill=(238, 106, 82))
    y += 130
    wf = C.f_inter(50, "SemiBold")
    d.text(((W - d.textlength(tx["win"], font=wf)) / 2, y), tx["win"], font=wf, fill=C.TEXTO)
    fy = H - 700
    C.faixa_corretor(d, 0, fy, W, 56)
    comp, leg = C.f_inter(32, "Medium"), C.f_inter(26, "Regular")
    yb = fy + 110
    d.text(((W - d.textlength(tx["comp"], font=comp)) / 2, yb), tx["comp"], font=comp, fill=C.TEXTO)
    d.text(((W - d.textlength(tx["afil"], font=leg)) / 2, yb + 52), tx["afil"], font=leg, fill=C.TEXTO3)
    return im


def run(args):
    subprocess.run(["ffmpeg", "-v", "error", "-y", *args], check=True)


def main():
    lingua, saida = sys.argv[1], os.path.abspath(sys.argv[2])
    tx = TEXTOS[lingua]
    tmp = tempfile.mkdtemp()
    cartao_som(tx["som"]).save(f"{tmp}/som.png")
    cartao_fecho(tx).save(f"{tmp}/fecho.png")
    # 1) imagem: planos escalados para 1080x1920 + fecho; "Liga o som" de 0 a 1,5 s
    partes = []
    for i, (n, ss, dur) in enumerate(PLANOS):
        run(["-ss", str(ss), "-t", str(dur), "-i", f"{VIDEO}/planos-seedance/{n}.mp4",
             "-vf", f"scale={W}:{H}:flags=lanczos,fps=30,format=yuv420p", "-an",
             "-c:v", "libx264", "-preset", "medium", "-crf", "18", f"{tmp}/v{i}.mp4"])
        partes.append(f"{tmp}/v{i}.mp4")
    run(["-loop", "1", "-t", str(FECHO), "-i", f"{tmp}/fecho.png", "-vf", "fps=30,format=yuv420p",
         "-c:v", "libx264", "-preset", "medium", "-crf", "18", f"{tmp}/vf.mp4"])
    partes.append(f"{tmp}/vf.mp4")
    with open(f"{tmp}/lista.txt", "w") as f:
        f.writelines(f"file '{p}'\n" for p in partes)
    entradas_v = []
    for p in partes:
        entradas_v += ["-i", p]
    run([*entradas_v, "-filter_complex",
         "".join(f"[{i}:v]" for i in range(len(partes))) + f"concat=n={len(partes)}:v=1:a=0[v]",
         "-map", "[v]", "-c:v", "libx264", "-preset", "medium", "-crf", "18", f"{tmp}/imagem.mp4"])
    total = sum(d for _, _, d in PLANOS) + FECHO
    # 2) som dos planos (motor e pista), seguido, com fade no fecho
    sons = []
    for i, (n, ss, dur) in enumerate(PLANOS):
        run(["-ss", str(ss), "-t", str(dur), "-i", f"{VIDEO}/planos-seedance/{n}.mp4", "-vn",
             "-af", "aresample=48000,aformat=channel_layouts=stereo", "-c:a", "pcm_s16le", f"{tmp}/a{i}.wav"])
        sons.append(f"{tmp}/a{i}.wav")
    with open(f"{tmp}/lista_a.txt", "w") as f:
        f.writelines(f"file '{p}'\n" for p in sons)
    run(["-f", "concat", "-safe", "0", "-i", f"{tmp}/lista_a.txt",
         "-af", f"apad=whole_dur={total},afade=t=out:st={total - FECHO}:d=1.5", "-c:a", "pcm_s16le",
         f"{tmp}/ambiente.wav"])
    # 3) falas: cortar silêncio, filtro de rádio (engenheiro mais forte), pôr no instante certo
    entradas, filtros = ["-i", f"{tmp}/ambiente.wav"], []
    for k, (n, t0, eng) in enumerate(FALAS, start=1):
        entradas += ["-i", f"{VIDEO}/vozes/{lingua}/{n}.mp3"]
        radio = ("highpass=f=350,lowpass=f=3200,acompressor=threshold=-20dB:ratio=4,volume=1.6"
                 if eng else "highpass=f=180,lowpass=f=6000,volume=1.3")
        filtros.append(
            f"[{k}:a]aresample=48000,aformat=channel_layouts=stereo,"
            "silenceremove=start_periods=1:start_threshold=-45dB,areverse,"
            "silenceremove=start_periods=1:start_threshold=-45dB,areverse,"
            f"{radio},adelay={int(t0 * 1000)}|{int(t0 * 1000)}[f{k}]")
    n = len(FALAS)
    filtros.append("".join(f"[f{k}]" for k in range(1, n + 1)) + f"amix=inputs={n}:normalize=0,apad=whole_dur={total}[voz]")
    # motor baixa quando há fala (sidechain) e fica sempre por baixo das vozes
    filtros.append("[voz]asplit=2[voz1][voz2]")
    filtros.append("[0:a]volume=0.55[amb];[amb][voz1]sidechaincompress=threshold=0.02:ratio=8:attack=20:release=300[ducked]")
    filtros.append(f"[ducked][voz2]amix=inputs=2:normalize=0,alimiter=limit=0.95,atrim=0:{total}[saida]")
    run([*entradas, "-filter_complex", ";".join(filtros), "-map", "[saida]", "-c:a", "pcm_s16le",
         f"{tmp}/som.wav"])
    # 4) juntar imagem + som + "Liga o som"
    run(["-i", f"{tmp}/imagem.mp4", "-i", f"{tmp}/som.wav", "-i", f"{tmp}/som.png",
         "-filter_complex", "[0:v][2:v]overlay=0:0:enable='between(t,0,1.5)'[v]",
         "-map", "[v]", "-map", "1:a", "-c:v", "libx264", "-preset", "medium", "-crf", "18",
         "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", "-shortest", saida])
    for nome in ("som", "fecho"):
        Image.open(f"{tmp}/{nome}.png").save(os.path.join(os.path.dirname(saida), f"{lingua}-{nome}.png"))
    print("ok", saida, f"{total:.1f} s")


if __name__ == "__main__":
    main()
