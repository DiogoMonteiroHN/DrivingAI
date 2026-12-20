#!/usr/bin/env python3
"""Monta o teaser "LapsMate 2027" (16:9 e 9:16) sem custos de geração.

Entradas: planos/p1-escuro.mp4 (Veo, MuAPI), vozes/*.mp3 (Gemini TTS, MuAPI),
logótipo docs/marca/logo/lapsmate-logo-escuro.png, letras Barlow em ferramentas/fontes/.
Ruído de rádio, estalidos e pancada final: sintetizados aqui (sem gravações de terceiros).
Uso: montar.py [16x9|9x16 ...]   (sem argumentos faz os dois)
"""
import os, subprocess, sys
from PIL import Image, ImageDraw, ImageFont

AQUI = os.path.dirname(os.path.abspath(__file__))
RAIZ = os.path.dirname(AQUI)
REPO = os.path.dirname(os.path.dirname(RAIZ))
LOGO = os.path.join(REPO, "docs/marca/logo/lapsmate-logo-escuro.png")
FONTE_N = os.path.join(AQUI, "fontes/BarlowCondensed-SemiBold.ttf")
FONTE_I = os.path.join(AQUI, "fontes/BarlowSemiCondensed-BoldItalic.ttf")
PLANO = os.path.join(RAIZ, "planos/p1-escuro.mp4")
VOZ = lambda n: os.path.join(RAIZ, "vozes", n + ".mp3")
OUT = os.path.join(RAIZ, "montagem")

GRAFITE = (42, 39, 36)       # #2A2724
TEXTO = (244, 239, 230)      # #F4EFE6
TEXTO3 = (175, 166, 152)     # #AFA698
VERMELHO = (205, 30, 38)     # #CD1E26

DUR = 18.5
V_INI, V_FIM = 2.0, 10.0     # plano Veo (8 s) entre estes instantes
USO = 4.9                    # s do plano Veo usados (depois os raios da jante desaparecem)
CARTAO = 12.8                # entra o logótipo (com a pancada)

# (ficheiro, início em s, rádio?, volume)
FALAS = [
    ("01-eng", 0.5, True, 1.0),       # no escuro, só rádio
    ("02-piloto", 2.1, True, 0.95),
    ("03-eng", 3.4, True, 0.9),
    ("04-piloto", 5.0, True, 0.95),
    ("05-eng", 7.1, True, 1.0),
    ("06-piloto", 9.35, True, 0.95),
    ("07-eng", 9.95, True, 0.75),     # já a negro, a perder-se no chiado
    ("08-eng", 11.75, False, 1.15),   # perto, sem rádio: "Prepara-te."
    ("09-eng", 14.1, False, 1.15),    # sobre o logótipo: "Dois mil e vinte e sete."
]


def cartao(w, h, caminho):
    """Fecho: logótipo, 2027 e assinatura sobre grafite (sem azul, sem branco puro)."""
    im = Image.new("RGB", (w, h), GRAFITE)
    logo = Image.open(LOGO).convert("RGBA")
    lw = int(w * (0.30 if w > h else 0.58))
    logo = logo.resize((lw, int(logo.height * lw / logo.width)), Image.LANCZOS)
    cy = int(h * (0.40 if w > h else 0.42))
    im.paste(logo, ((w - lw) // 2, cy - logo.height // 2), logo)
    d = ImageDraw.Draw(im)
    s = min(w, h)
    f_ano = ImageFont.truetype(FONTE_N, int(s * 0.10))
    f_ass = ImageFont.truetype(FONTE_I, int(s * 0.034))
    y = cy + logo.height // 2 + int(s * 0.05)
    # linha fina vermelho corretor por cima do ano
    lx = int(s * 0.05)
    d.rectangle([w // 2 - lx, y, w // 2 + lx, y + max(3, s // 270)], fill=VERMELHO)
    y += int(s * 0.03)
    d.text((w // 2, y), "2027", font=f_ano, fill=TEXTO, anchor="mt")
    y += int(s * 0.13)
    d.text((w // 2, y), "O teu engenheiro de corrida. Por voz.", font=f_ass, fill=TEXTO3, anchor="mt")
    im.save(caminho)


def montar(fmt):
    w, h = (1920, 1080) if fmt == "16x9" else (1080, 1920)
    os.makedirs(OUT, exist_ok=True)
    png = os.path.join(OUT, f"fecho-{fmt}.png")
    cartao(w, h, png)
    saida = os.path.join(OUT, f"lapsmate-teaser-2027-pt-PT-{fmt}.mp4")

    if fmt == "16x9":
        enq = f"crop=1046:588:117:66,scale={w}:{h}:flags=lanczos"
    else:  # recorte ao centro (as rodas e a faixa ficam ao centro)
        enq = f"crop=331:588:555:66,scale={w}:{h}:flags=lanczos"

    vd = V_FIM - V_INI
    entradas = ["-f", "lavfi", "-t", str(DUR), "-i", f"color=c=0x2A2724:s={w}x{h}:r=30",  # 0 fundo
                "-i", PLANO,                                                             # 1
                "-loop", "1", "-t", str(DUR - CARTAO), "-i", png]                        # 2
    for n, *_ in FALAS:
        entradas += ["-i", VOZ(n)]
    k = 3 + len(FALAS)
    entradas += ["-f", "lavfi", "-t", str(DUR), "-i", "anoisesrc=c=pink:a=0.5:r=48000",          # k ruído
                 "-f", "lavfi", "-t", "2.5", "-i",
                 "aevalsrc='0.9*sin(2*PI*(38+30*exp(-4*t))*t)*exp(-1.6*t)':s=48000"]              # k+1 pancada

    fc = []
    # imagem: plano escurecido, quente, grão; entra e sai a negro; mergulhos breves a negro
    # Só os primeiros USO s do plano: a partir dos ≈ 5,0 s o Veo tira os raios da jante
    # (e põe "letras" na pinça). Esse troço passa em câmara lenta para encher os 8 s
    # e o plano corta para negro no clarão da chama.
    lento = vd / USO
    fc.append(f"[1:v]trim=0:{USO},setpts={lento:.4f}*(PTS-STARTPTS),"
              f"minterpolate=fps=30:mi_mode=mci:mc_mode=aobmc:me_mode=bidir:vsbmc=1,"
              f"{enq},eq=brightness=-0.06:contrast=1.12:saturation=0.9,"
              f"noise=alls=6:allf=t,vignette=PI/4.5,"
              f"fade=t=in:st=0:d=0.8,fade=t=out:st={vd-0.25}:d=0.25,"
              f"setpts=PTS-STARTPTS+{V_INI}/TB[pl]")
    fc.append("[0:v][pl]overlay=eof_action=pass:enable='between(t,%s,%s)'[v1]" % (V_INI, V_FIM))
    # cartão: entra com a pancada, aproximação lenta
    fc.append(f"[2:v]scale={int(w*1.06)}:-1,zoompan=z='1+0.0016*on':x='iw/2-(iw/zoom/2)':"
              f"y='ih/2-(ih/zoom/2)':d=1:s={w}x{h}:fps=30,"
              f"fade=t=in:st=0:d=0.35,fade=t=out:st={DUR-CARTAO-1.2}:d=1.2,"
              f"setpts=PTS-STARTPTS+{CARTAO}/TB[ct]")
    fc.append(f"[v1][ct]overlay=eof_action=pass:enable='gte(t,{CARTAO})',format=yuv420p[v]")

    # som: motor do plano Veo, mais baixo quando há falas
    fc.append(f"[1:a]volume=0.75,afade=t=in:st=0:d=0.6,afade=t=out:st={vd-1.0}:d=1.0,"
              f"adelay={int(V_INI*1000)}:all=1[motor]")
    mix = ["[motor]"]
    for i, (n, t0, radio, vol) in enumerate(FALAS):
        cad = (f"[{3+i}:a]aresample=48000,silenceremove=start_periods=1:start_threshold=-45dB,"
               "areverse,silenceremove=start_periods=1:start_threshold=-45dB,areverse,"
               "apad=pad_dur=0.6,loudnorm=I=-18:TP=-3:LRA=7,aresample=48000,")
        if radio:
            cad += ("highpass=f=320,lowpass=f=3300,acompressor=threshold=0.1:ratio=6:makeup=3,"
                    "acrusher=bits=10:mix=0.25,")
        else:
            cad += "aecho=0.8:0.7:60|140:0.25|0.15,"
        cad += f"volume={vol},adelay={int(t0*1000)}:all=1[f{i}]"
        fc.append(cad)
        mix.append(f"[f{i}]")
    # chiado de rádio: baixo de fundo, picos curtos no início de cada fala por rádio
    picos = "+".join(f"between(t,{t0-0.12:.2f},{t0+0.05:.2f})*0.9" for _, t0, r, _ in FALAS if r)
    fc.append(f"[{k}:a]highpass=f=900,lowpass=f=5200,"
              f"volume='0.035+{picos}':eval=frame,"
              f"afade=t=out:st=11.0:d=0.7[ruido]")
    mix.append("[ruido]")
    fc.append(f"[{k+1}:a]lowpass=f=160,volume=0.75,adelay={int(CARTAO*1000)}:all=1[pancada]")
    mix.append("[pancada]")
    fc.append("".join(mix) + f"amix=inputs={len(mix)}:normalize=0:duration=longest,"
              f"atrim=0:{DUR},alimiter=limit=0.89,afade=t=out:st={DUR-1.0}:d=1.0[a]")

    cmd = ["ffmpeg", "-v", "error", "-y", *entradas, "-filter_complex", ";".join(fc),
           "-map", "[v]", "-map", "[a]", "-t", str(DUR), "-r", "30",
           "-c:v", "libx264", "-crf", "21", "-preset", "slow", "-pix_fmt", "yuv420p",
           "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", saida]
    subprocess.run(cmd, check=True)
    print(saida)


if __name__ == "__main__":
    for f in (sys.argv[1:] or ["16x9", "9x16"]):
        montar(f)
