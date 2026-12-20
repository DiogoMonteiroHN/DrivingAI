#!/usr/bin/env python3
"""Montagem v5 do trailer (9 planos: entra pelo ecrã do simulador para o cockpit, travão, rasante)

Baseada na v4 (9:16, 1080x1920): mais ritmo, transições e desenho de som.

Mantém o texto aprovado (só "Liga o som" e o fecho) e as falas nos mesmos instantes da v3.
Novidades face à v3 (montar_v3.py):
- transições entre planos (entrar no ecrã do simulador, passagens rápidas com desfocagem, mergulho a negro);
- o som do plano seguinte entra antes do corte (cruzamento de som), sopro de ar em cada passagem;
- estalido de rádio antes e depois de cada fala do engenheiro; pancada grave quando aparece o logótipo;
- cor uniforme (contraste, vinheta), nitidez depois de ampliar e grão de filme leve;
- fecho com aproximação lenta.
Todos os efeitos sonoros são sintetizados aqui (ruído e ondas), sem gravações de terceiros.
Uso: montar_v5.py <lingua: pt-PT|es-ES|en-GB> <saida.mp4>
"""
import os, subprocess, sys, tempfile
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import montar_v3 as V3  # textos, cartões "Liga o som" e fecho, falas

VIDEO = V3.VIDEO
W, H = V3.W, V3.H
FPS = 30
# (plano, duração visível no tempo final, transição PARA o plano seguinte, duração da transição)
# (ficheiro em relação a marketing/video, início no clip, duração visível, transição de saída, duração)
# n1 entra aos 2,45 s: antes disso o monitor mostra um carro que pode lembrar um modelo real.
PLANOS = [("planos-seedance/p1-sala", 0.0, 2.0, "zoomin", 0.45),
          ("planos-seedance26/n1-entrada", 2.45, 2.25, "hblur", 0.30),
          ("planos-seedance26/n2-travao", 0.0, 2.4, "hblur", 0.30),
          ("planos-seedance/p2-formula-monza", 1.0, 2.8, "hblur", 0.30),
          ("planos-seedance/p3-hipercarro-spa", 0.0, 1.8, "hblur", 0.25),
          ("planos-seedance26/n3-rasante", 0.8, 2.2, "fadeblack", 0.30),
          ("planos-seedance/p4-gt3-cidade", 0.0, 2.4, "hblur", 0.30),
          ("planos-seedance/p5-gt2-portimao", 0.0, 2.0, "smoothleft", 0.30),
          ("planos-seedance/p6-hipercarro-suzuka", 0.0, 2.4, "fadeblack", 0.40)]
FALAS = [("01-piloto", 0.4, False), ("02-eng", 2.2, True), ("03-eng", 4.5, True), ("04-piloto", 7.7, False),
         ("05-eng", 13.8, True), ("06-piloto", 18.2, False), ("07-eng", 20.6, True)]
# ES-ES e EN-GB: a 1.ª fala do piloto é mais longa e encavalitava a 2.ª; o PT-PT fica igual.
AJUSTES = {"es-ES": {"01-piloto": 0.1, "02-eng": 2.4}, "en-GB": {"01-piloto": 0.1, "02-eng": 2.4}}
FECHO = 6.0
GRADE = ("eq=contrast=1.07:saturation=1.10:gamma=0.98,vignette=angle=PI/5,"
         "unsharp=5:5:0.6:5:5:0.0,noise=alls=5:allf=t+u")


def run(args):
    subprocess.run(["ffmpeg", "-v", "error", "-y", *args], check=True)


def dur(path):
    out = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", path],
                         capture_output=True, text=True, check=True).stdout.strip()
    return float(out)


def main():
    lingua, saida = sys.argv[1], os.path.abspath(sys.argv[2])
    tx = V3.TEXTOS[lingua]
    tmp = tempfile.mkdtemp()
    V3.cartao_som(tx["som"]).save(f"{tmp}/som.png")
    V3.cartao_fecho(tx).save(f"{tmp}/fecho.png")

    # cortes no tempo final (início de cada plano) e duração total
    inicios, t = [], 0.0
    for _, _, L, _, _ in PLANOS:
        inicios.append(t)
        t += L
    inicio_fecho = t
    total = t + FECHO

    # 1) planos: cada um com a duração visível + a transição de saída (o plano seguinte entra por cima)
    clips = []
    for i, (n, ss, L, _, d) in enumerate(PLANOS):
        run(["-ss", f"{ss:.3f}", "-t", f"{L + d:.3f}", "-i", f"{VIDEO}/{n}.mp4",
             "-vf", f"scale={W}:{H}:flags=lanczos,fps={FPS},{GRADE},format=yuv420p", "-an",
             "-c:v", "libx264", "-preset", "medium", "-crf", "17", f"{tmp}/v{i}.mp4"])
        clips.append(f"{tmp}/v{i}.mp4")
    # fecho: aproximação lenta (1,00 → 1,05)
    frames = int(FECHO * FPS)
    run(["-loop", "1", "-t", str(FECHO), "-i", f"{tmp}/fecho.png",
         "-vf", f"scale={W * 2}:{H * 2},zoompan=z='1+0.05*on/{frames}':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)'"
                f":d={frames}:s={W}x{H}:fps={FPS},format=yuv420p",
         "-c:v", "libx264", "-preset", "medium", "-crf", "17", f"{tmp}/vf.mp4"])
    clips.append(f"{tmp}/vf.mp4")
    ent, fil, prev = [], [], "[0:v]"
    for c in clips:
        ent += ["-i", c]
    for i, (_, _, _, tipo, d) in enumerate(PLANOS):
        off = inicios[i] + PLANOS[i][2]  # o plano seguinte começa no corte
        out = f"[x{i}]"
        fil.append(f"{prev}[{i + 1}:v]xfade=transition={tipo}:duration={d}:offset={off:.3f}{out}")
        prev = out
    fil.append(f"{prev}[{len(clips)}:v]overlay=0:0:enable='between(t,0,1.5)'[v]")
    ent += ["-loop", "1", "-t", str(total), "-i", f"{tmp}/som.png"]
    run([*ent, "-filter_complex", ";".join(fil), "-map", "[v]", "-t", f"{total:.3f}",
         "-c:v", "libx264", "-preset", "medium", "-crf", "17", "-pix_fmt", "yuv420p", f"{tmp}/imagem.mp4"])

    # 2) som de ambiente: cada plano entra 0,35 s antes do corte (cruzamento), fecho a esvair-se
    ent, fil = [], []
    for i, (n, ss, L, _, d) in enumerate(PLANOS):
        pre = min(0.35, ss) if i > 0 else 0.0
        run(["-ss", f"{ss - pre:.3f}", "-t", f"{L + 0.35 + pre:.3f}", "-i", f"{VIDEO}/{n}.mp4", "-vn",
             "-af", f"aresample=48000,aformat=channel_layouts=stereo,afade=t=in:d={max(pre, 0.05)}",
             "-c:a", "pcm_s16le", f"{tmp}/a{i}.wav"])
        ms = int(max(inicios[i] - pre, 0) * 1000)
        ent += ["-i", f"{tmp}/a{i}.wav"]
        fil.append(f"[{i}:a]afade=t=out:st={L + pre:.3f}:d=0.35,adelay={ms}|{ms}[m{i}]")
    k = len(PLANOS)
    fil.append("".join(f"[m{i}]" for i in range(k)) + f"amix=inputs={k}:normalize=0,"
               f"afade=t=out:st={inicio_fecho:.3f}:d=1.2,apad=whole_dur={total}[amb]")
    run([*ent, "-filter_complex", ";".join(fil), "-map", "[amb]", "-c:a", "pcm_s16le", f"{tmp}/ambiente.wav"])

    # 3) efeitos sintetizados
    run(["-f", "lavfi", "-i", "anoisesrc=color=pink:duration=0.7:amplitude=0.9:seed=7",
         "-af", "highpass=f=400,lowpass=f=6000,afade=t=in:d=0.45:curve=exp,afade=t=out:st=0.45:d=0.25,"
                "aformat=channel_layouts=stereo,aresample=48000", f"{tmp}/sopro.wav"])
    run(["-f", "lavfi", "-i", "anoisesrc=color=white:duration=0.09:amplitude=0.6:seed=3",
         "-af", "bandpass=f=2200:width_type=h:w=1800,afade=t=out:st=0.04:d=0.05,"
                "aformat=channel_layouts=stereo,aresample=48000", f"{tmp}/clique.wav"])
    run(["-f", "lavfi", "-i", "aevalsrc='0.9*sin(2*PI*48*t)*exp(-2.2*t)+0.25*sin(2*PI*96*t)*exp(-4*t)':s=48000:d=2.2",
         "-af", "lowpass=f=180,aformat=channel_layouts=stereo", f"{tmp}/pancada.wav"])

    # 4) falas + estalidos de rádio
    ent = ["-i", f"{tmp}/ambiente.wav"]
    fil, idx, mix = [], 1, []
    for n, t0, eng in FALAS:
        t0 = AJUSTES.get(lingua, {}).get(n, t0)
        src = f"{VIDEO}/vozes/{lingua}/{n}.mp3"
        run(["-i", src, "-af", "silenceremove=start_periods=1:start_threshold=-45dB,areverse,"
                               "silenceremove=start_periods=1:start_threshold=-45dB,areverse",
             f"{tmp}/{n}.wav"])
        dv = dur(f"{tmp}/{n}.wav")
        radio = ("highpass=f=350,lowpass=f=3200,acompressor=threshold=-20dB:ratio=4,volume=1.6"
                 if eng else "highpass=f=180,lowpass=f=6000,volume=1.3")
        ent += ["-i", f"{tmp}/{n}.wav"]
        ms = int(t0 * 1000)
        fil.append(f"[{idx}:a]aresample=48000,aformat=channel_layouts=stereo,{radio},adelay={ms}|{ms}[f{idx}]")
        mix.append(f"[f{idx}]")
        idx += 1
        if eng:
            for tc in (t0 - 0.12, t0 + dv + 0.03):
                ent += ["-i", f"{tmp}/clique.wav"]
                m = int(max(tc, 0) * 1000)
                fil.append(f"[{idx}:a]volume=0.5,adelay={m}|{m}[f{idx}]")
                mix.append(f"[f{idx}]")
                idx += 1
    fil.append("".join(mix) + f"amix=inputs={len(mix)}:normalize=0,apad=whole_dur={total}[voz]")
    # sopros nas passagens rápidas e pancada no logótipo
    efeitos = []
    for i, (_, _, L, tipo, d) in enumerate(PLANOS):
        if tipo in ("hblur", "smoothleft", "zoomin"):
            ent += ["-i", f"{tmp}/sopro.wav"]
            m = int(max(inicios[i] + L - 0.45, 0) * 1000)
            fil.append(f"[{idx}:a]volume=0.35,adelay={m}|{m}[e{idx}]")
            efeitos.append(f"[e{idx}]")
            idx += 1
    ent += ["-i", f"{tmp}/pancada.wav"]
    m = int((inicio_fecho + 0.1) * 1000)
    fil.append(f"[{idx}:a]volume=1.0,adelay={m}|{m}[e{idx}]")
    efeitos.append(f"[e{idx}]")
    fil.append("".join(efeitos) + f"amix=inputs={len(efeitos)}:normalize=0,apad=whole_dur={total}[efx]")
    fil.append("[voz]asplit=2[voz1][voz2]")
    fil.append("[0:a]volume=0.6[amb];[amb][voz1]sidechaincompress=threshold=0.02:ratio=8:attack=20:release=300[duck]")
    fil.append(f"[duck][efx][voz2]amix=inputs=3:normalize=0,alimiter=limit=0.95,atrim=0:{total}[saida]")
    run([*ent, "-filter_complex", ";".join(fil), "-map", "[saida]", "-c:a", "pcm_s16le", f"{tmp}/som.wav"])

    # 5) juntar
    run(["-i", f"{tmp}/imagem.mp4", "-i", f"{tmp}/som.wav", "-map", "0:v", "-map", "1:a",
         "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", "-t", f"{total:.3f}", saida])
    print("ok", saida, f"{total:.1f} s")


if __name__ == "__main__":
    main()
