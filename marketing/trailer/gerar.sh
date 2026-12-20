#!/usr/bin/env bash
# Trailer LapsMate — 15 s, 1080x1920 (Reels/Stories), 30 fps. Segue docs/marca/BRAND-BOOK.md.
# Tudo por voz (rádio piloto/engenheiro); no ecrã só o fecho com logótipo, data e aviso legal.
# Uso: ./gerar.sh clips/f1-25.mp4      (INICIO=2 para começar no segundo 2 do clip)
# Vozes: vozes/*.wav, geradas com vozes/gerar-vozes.py (muapi, Gemini 2.5 Pro TTS).
set -euo pipefail
cd "$(dirname "$0")"
CLIP="${1:?indica o clip de jogo}"
DRONE="${DRONE:-clips/drone-ia.mp4}"   # plano de perseguição gerado por IA (já em 9:16, asa sem marcas)
DRONE_IN=4.4                           # entra depois da travagem, fica até ao fecho
mkdir -p out
ETQ=/usr/share/fonts/opentype/inter/Inter-SemiBold.otf
TXT=/usr/share/fonts/opentype/inter/Inter-Medium.otf
GRAF=0x2A2724; LIN=0x47423B; TEXTO=0xF4EFE6; TEXTO3=0xAFA698
FECHO=9.0          # início do ecrã final
F2=9.2; F6=9.6; FM=8.4
PAINEL_Y=1440      # painel grafite em baixo: tapa o HUD do jogo e as luvas com patrocinadores

# 1) Pista de vozes: rádio (piloto e engenheiro) + fecho limpo
RADIO="highpass=f=320,lowpass=f=3400,acompressor=threshold=-18dB:ratio=4,volume=1.6"
ffmpeg -y -v error -i vozes/pil1.wav -i vozes/eng1.wav -i vozes/eng2.wav -i vozes/pil2.wav -i vozes/fecho1.wav -i vozes/fecho2.wav -filter_complex "
[0]$RADIO,adelay=500:all=1[a];
[1]$RADIO,adelay=1700:all=1[b];
[2]$RADIO,adelay=6400:all=1[c];
[3]$RADIO,adelay=8550:all=1[d];
[4]atempo=1.05,volume=1.3,adelay=9300:all=1[e];
[5]volume=1.3,adelay=12850:all=1[f];
[a][b][c][d][e][f]amix=inputs=6:normalize=0,apad,atrim=0:15[v]" -map "[v]" -ar 48000 -ac 2 out/vozes.wav

fade(){ echo "if(lt(t,$1),0,if(lt(t,$1+0.3),(t-$1)/0.3,if(lt(t,$2-0.3),1,if(lt(t,$2),($2-t)/0.3,0))))"; }

F="[0:v]scale=-2:1920,crop=1080:1920,fps=30,setsar=1,tpad=stop_mode=clone:stop_duration=6,trim=duration=15[cam];
[4:v]fps=30,setsar=1,setpts=PTS-STARTPTS+$DRONE_IN/TB[dr];
[cam][dr]overlay=0:0:eof_action=pass:enable='between(t,$DRONE_IN,$FECHO)',
drawbox=x=0:y=$PAINEL_Y:w=iw:h=ih-$PAINEL_Y:color=$GRAF:t=fill,
drawbox=x=0:y=$PAINEL_Y:w=iw:h=2:color=$LIN:t=fill[jogo];
[3:a]atrim=0:$FECHO,showwaves=s=920x260:mode=cline:rate=30:colors=$TEXTO:scale=sqrt,format=rgba,tpad=stop_duration=7[ondas];
[jogo][ondas]overlay=80:$PAINEL_Y+110:enable='lt(t,$FECHO)',
drawbox=x=0:y=0:w=iw:h=ih:color=$GRAF:t=fill:enable='gte(t,$FECHO)'[b];
[1:v]scale=640:-1:flags=lanczos,format=rgba,fade=t=in:st=$F2:d=0.4:alpha=1[logo];
[2:v]format=rgba,fade=t=in:st=$F6:d=0.4:alpha=1[faixa];
[b][logo]overlay=(W-w)/2:560:enable='gte(t,$FECHO)'[c];
[c][faixa]overlay=0:1480:enable='gte(t,$FECHO)',
drawtext=fontfile=$ETQ:textfile=textos/07.txt:fontsize=44:fontcolor=$TEXTO:x=(w-tw)/2:y=1110:alpha='$(fade 12.85 15.4)',
drawtext=fontfile=$TXT:textfile=textos/08.txt:fontsize=24:fontcolor=$TEXTO3:line_spacing=8:x=(w-tw)/2:y=h-170:enable='gte(t,$F2)',
fade=t=in:st=0:d=0.3:color=$GRAF,fade=t=out:st=14.85:d=0.15:color=$GRAF,format=yuv420p[v];
[0:a]volume=0.45,afade=t=in:d=0.3,afade=t=out:st=$FM:d=0.6,apad,atrim=0:15[motor];
[motor][3:a]amix=inputs=2:normalize=0,alimiter=limit=0.9,atrim=0:15[a]"
F=$(echo "$F" | tr -d '\n')

ffmpeg -y -hide_banner -loglevel error -ss "${INICIO:-0}" -i "$CLIP" \
  -loop 1 -t 15 -i marca/lapsmate-logo-escuro.png -loop 1 -t 15 -i marca/faixa-corretor.png -i out/vozes.wav -i "$DRONE" \
  -filter_complex "$F" -map "[v]" -map "[a]" -t 15 -c:v libx264 -preset slow -crf 18 -r 30 \
  -c:a aac -b:a 192k -movflags +faststart out/trailer-15s.mp4
echo "Feito: $(pwd)/out/trailer-15s.mp4"
