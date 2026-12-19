#!/usr/bin/env bash
# Trailer DrivingAI — 15 s, 1080x1920 (Reels/Stories), 30 fps.
# Uso: ./gerar.sh [clip_de_jogo.mp4] [musica.mp3]
#  - clip: gravação NOSSA do F1 25 (16:9). Sem clip, usa um fundo provisório.
#  - música: opcional; tem de ser livre de direitos. Sem música, sai sem som.
set -euo pipefail
cd "$(dirname "$0")"
CLIP="${1:-}"; MUSICA="${2:-}"
mkdir -p out
B=/usr/share/fonts/opentype/inter/InterDisplay-Bold.otf
M=/usr/share/fonts/opentype/inter/InterDisplay-Medium.otf
R=/usr/share/fonts/opentype/inter/Inter-Regular.otf
ACC=0xE10600   # vermelho de cronometragem

if [[ -n "$CLIP" ]]; then
  IN=(-ss "${INICIO:-0}" -t 15 -i "$CLIP")
  BASE="[0:v]scale=-2:1920,crop=1080:1920,fps=30,setsar=1,eq=brightness=-0.06:saturation=1.1"
else
  IN=(-f lavfi -t 15 -i "gradients=s=1080x1920:c0=0x0b0d12:c1=0x1b2130:speed=0.02:r=30")
  BASE="[0:v]setsar=1"
fi

fade(){ # alpha com entrada/saída de 0,3 s entre $1 e $2
  echo "if(lt(t,$1),0,if(lt(t,$1+0.3),(t-$1)/0.3,if(lt(t,$2-0.3),1,if(lt(t,$2),($2-t)/0.3,0))))"; }

F="$BASE,
drawbox=x=0:y=0:w=iw:h=ih:color=black@0.25:t=fill,
drawtext=fontfile=$B:textfile=textos/01.txt:fontsize=104:fontcolor=white:line_spacing=10:x=(w-tw)/2:y=h*0.40:alpha='$(fade 0.2 3.0)',
drawtext=fontfile=$M:textfile=textos/02.txt:fontsize=72:fontcolor=white:line_spacing=12:x=(w-tw)/2:y=h*0.42:alpha='$(fade 3.0 5.2)',
drawbox=x=80:y=1180:w=920:h=150:color=black@0.65:t=fill:enable='between(t,5.2,8.0)',
drawbox=x=80:y=1180:w=12:h=150:color=$ACC:t=fill:enable='between(t,5.2,8.0)',
drawtext=fontfile=$R:text='ENGENHEIRO':fontsize=30:fontcolor=0xE10600:x=130:y=1200:enable='between(t,5.2,8.0)',
drawtext=fontfile=$M:textfile=textos/03.txt:fontsize=50:fontcolor=white:x=130:y=1250:alpha='$(fade 5.2 8.0)',
drawbox=x=80:y=1180:w=920:h=150:color=black@0.65:t=fill:enable='between(t,8.0,10.6)',
drawbox=x=80:y=1180:w=12:h=150:color=$ACC:t=fill:enable='between(t,8.0,10.6)',
drawtext=fontfile=$R:text='ENGENHEIRO':fontsize=30:fontcolor=0xE10600:x=130:y=1200:enable='between(t,8.0,10.6)',
drawtext=fontfile=$M:textfile=textos/04.txt:fontsize=50:fontcolor=white:x=130:y=1250:alpha='$(fade 8.0 10.6)',
drawtext=fontfile=$M:textfile=textos/05.txt:fontsize=36:fontcolor=white:x=(w-tw)/2:y=h*0.80:alpha='$(fade 8.4 10.6)',
drawbox=x=0:y=0:w=iw:h=ih:color=black@0.75:t=fill:enable='gte(t,10.6)',
drawtext=fontfile=$B:textfile=textos/06.txt:fontsize=150:fontcolor=white:x=(w-tw)/2:y=h*0.40:alpha='$(fade 10.8 15.4)',
drawbox=x=390:y=ih*0.40+200:w=300:h=8:color=$ACC:t=fill:enable='gte(t,11.0)',
drawtext=fontfile=$M:textfile=textos/07.txt:fontsize=48:fontcolor=0xE10600:x=(w-tw)/2:y=h*0.40+250:alpha='$(fade 11.2 15.4)',
drawtext=fontfile=$R:textfile=textos/08.txt:fontsize=24:fontcolor=white@0.7:line_spacing=8:x=(w-tw)/2:y=h-170:enable='gte(t,10.8)',
fade=t=in:st=0:d=0.3,fade=t=out:st=14.6:d=0.4,format=yuv420p[v]"
F=$(echo "$F" | tr -d '\n')

AUD=(); MAP=(-map "[v]" -an)
if [[ -n "$MUSICA" ]]; then
  AUD=(-i "$MUSICA"); N=1
  MAP=(-map "[v]" -map "$N:a" -af "afade=t=in:d=0.5,afade=t=out:st=14:d=1" -c:a aac -b:a 192k -shortest)
fi
ffmpeg -y -hide_banner -loglevel error "${IN[@]}" "${AUD[@]}" -filter_complex "$F" "${MAP[@]}" \
  -t 15 -c:v libx264 -preset slow -crf 18 -r 30 -movflags +faststart out/trailer-15s.mp4
echo "Feito: $(pwd)/out/trailer-15s.mp4"
