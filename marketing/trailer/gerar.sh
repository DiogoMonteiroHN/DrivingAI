#!/usr/bin/env bash
# Trailer LapsMate — 15 s, 1080x1920 (Reels/Stories), 30 fps. Segue docs/marca/BRAND-BOOK.md
# (modo escuro grafite, sem azul, sem preto puro, Barlow + Inter, uma faixa de corretor).
# Uso: ./gerar.sh [clip_de_jogo.mp4] [musica.mp3]   (INICIO=12 para começar no segundo 12)
#  - clip: gravação NOSSA do F1 25 (16:9). Sem clip, usa fundo grafite liso.
#  - música: opcional e livre de direitos. Sem música, sai sem som.
set -euo pipefail
cd "$(dirname "$0")"
CLIP="${1:-}"; MUSICA="${2:-}"
mkdir -p out
TIT=fontes/BarlowSemiCondensed-BoldItalic.ttf   # títulos de marketing
ETQ=/usr/share/fonts/opentype/inter/Inter-SemiBold.otf  # etiquetas
TXT=/usr/share/fonts/opentype/inter/Inter-Medium.otf    # texto
GRAF=0x2A2724; SUP=0x322F2B; LIN=0x47423B
TEXTO=0xF4EFE6; TEXTO3=0xAFA698; CORRETOR=0xCD1E26

if [[ -n "$CLIP" ]]; then
  IN=(-ss "${INICIO:-0}" -t 15 -i "$CLIP")
  BASE="[0:v]scale=-2:1920,crop=1080:1920,fps=30,setsar=1,drawbox=x=0:y=0:w=iw:h=ih:color=$GRAF@0.35:t=fill"
else
  IN=(-f lavfi -t 15 -i "color=c=$GRAF:s=1080x1920:r=30")
  BASE="[0:v]setsar=1"
fi
IN+=(-loop 1 -t 15 -i marca/lapsmate-logo-escuro.png -loop 1 -t 15 -i marca/faixa-corretor.png)

fade(){ echo "if(lt(t,$1),0,if(lt(t,$1+0.3),(t-$1)/0.3,if(lt(t,$2-0.3),1,if(lt(t,$2),($2-t)/0.3,0))))"; }
aviso(){ # caixa do engenheiro: cantos retos, linha fina, barra vermelha
  local a=$1 b=$2 f=$3 e="enable='between(t,$1,$2)'"
  echo "drawbox=x=80:y=1180:w=920:h=160:color=$SUP@0.92:t=fill:$e,
drawbox=x=80:y=1180:w=920:h=160:color=$LIN:t=2:$e,
drawbox=x=80:y=1180:w=10:h=160:color=$CORRETOR:t=fill:$e,
drawtext=fontfile=$ETQ:text='ENGENHEIRO':fontsize=28:fontcolor=$TEXTO3:x=130:y=1206:$e,
drawtext=fontfile=$TXT:textfile=textos/$f:fontsize=50:fontcolor=$TEXTO:x=130:y=1256:alpha='$(fade $a $b)',"; }

F="$BASE,
drawtext=fontfile=$TIT:textfile=textos/01.txt:fontsize=120:fontcolor=$TEXTO:line_spacing=4:x=80:y=h*0.36:alpha='$(fade 0.2 5.0)',
drawtext=fontfile=$TIT:textfile=textos/02.txt:fontsize=120:fontcolor=$TEXTO:x=80:y=h*0.36+290:alpha='$(fade 1.6 5.0)',
$(aviso 5.0 7.8 03.txt)
$(aviso 7.8 10.6 04.txt)
drawtext=fontfile=$ETQ:textfile=textos/05.txt:fontsize=26:fontcolor=$TEXTO:x=(w-tw)/2:y=h*0.80:alpha='$(fade 6.0 10.6)',
drawbox=x=0:y=0:w=iw:h=ih:color=$GRAF:t=fill:enable='gte(t,10.6)'[b];
[1:v]scale=640:-1:flags=lanczos,format=rgba,fade=t=in:st=10.8:d=0.4:alpha=1[logo];
[2:v]format=rgba,fade=t=in:st=11.2:d=0.4:alpha=1[faixa];
[b][logo]overlay=(W-w)/2:560:enable='gte(t,10.6)'[c];
[c][faixa]overlay=0:1480:enable='gte(t,10.6)',
drawtext=fontfile=$ETQ:textfile=textos/07.txt:fontsize=40:fontcolor=$TEXTO:x=(w-tw)/2:y=1110:alpha='$(fade 11.4 15.4)',
drawtext=fontfile=$TXT:textfile=textos/08.txt:fontsize=24:fontcolor=$TEXTO3:line_spacing=8:x=(w-tw)/2:y=h-170:enable='gte(t,10.8)',
fade=t=in:st=0:d=0.3:color=$GRAF,fade=t=out:st=14.6:d=0.4:color=$GRAF,format=yuv420p[v]"
F=$(echo "$F" | tr -d '\n')

MAP=(-map "[v]" -an); AUD=()
if [[ -n "$MUSICA" ]]; then
  AUD=(-i "$MUSICA")
  MAP=(-map "[v]" -map "3:a" -af "afade=t=in:d=0.5,afade=t=out:st=14:d=1" -c:a aac -b:a 192k)
fi
ffmpeg -y -hide_banner -loglevel error "${IN[@]}" "${AUD[@]}" -filter_complex "$F" "${MAP[@]}" \
  -t 15 -c:v libx264 -preset slow -crf 18 -r 30 -movflags +faststart out/trailer-15s.mp4
echo "Feito: $(pwd)/out/trailer-15s.mp4"
