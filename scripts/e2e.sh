#!/usr/bin/env bash
# Testes ponta a ponta do site, tudo local (nada na cloud, nenhum dado real).
#
#   ./scripts/e2e.sh            monta o ambiente, corre os testes e desliga tudo
#   ./scripts/e2e.sh --manter   igual, mas deixa o ambiente ligado no fim (para ver à mão)
#   ./scripts/e2e.sh --parar    desliga um ambiente deixado ligado
#   ./scripts/e2e.sh --testes   só volta a correr os testes num ambiente deixado ligado
#   E2E_MIGRACOES_ATE=20261220057000 ./scripts/e2e.sh
#                               a base de dados só com as migrações até essa (inclusive): prova o
#                               site novo contra uma base de dados que ainda não as tem todas
#
# O que monta (tudo em .e2e/, fora do git):
#   - Supabase local em Docker (supabase CLI): Postgres com as migrações do repositório, Auth
#     (GoTrue, com e-mails apanhados pelo Mailpit), REST (PostgREST) e Storage.
#   - As funções do Supabase a correr no Deno do PC (o Edge Runtime em Docker não chega aos
#     pacotes npm: neste tipo de ambiente). Sem acesso à internet: ViaCEP/Photon, Stripe,
#     ElevenLabs e Anthropic ficam "indisponíveis", como quando falham em produção.
#   - Só para falar com o engenheiro: uma ElevenLabs e uma IA a fingir em 127.0.0.1
#     (web/e2e/nuvem.mjs, aberta pelo passo que a usa). Nenhum pedido sai para as verdadeiras.
#   - HTTPS local (certificado gerado na hora) à frente do site e do Supabase: o site exige-o.
#   - O site em modo produção (next build + next start).
# Depois corre web/e2e/testes.mjs (Playwright, Chromium) com contas de teste criadas na hora.
# Capturas (2x) e relatório: .e2e/resultados/ (relatorio.html).
#
# Precisa de: Docker (no Linux como root arranca o dockerd se não estiver a correr), node, npm,
# openssl, Playwright com Chromium (require('playwright')). O supabase CLI e o Deno são
# instalados em .e2e/ferramentas na primeira vez (npm).
set -euo pipefail
cd "$(dirname "$0")/.."
RAIZ="$PWD"
E2E="$RAIZ/.e2e"
FERR="$E2E/ferramentas"
PROJ="$E2E/projeto"
LOGS="$E2E/logs"
RES="$E2E/resultados"
SUPABASE_VERSAO="2.122.1"
DENO_VERSAO="2.9.9"
PORTA_SITE_HTTP=3100
PORTA_SITE=3443
PORTA_SB=55443
PORTA_SB_HTTP=55421
PORTA_MAIL=55424
FUNCOES=(registo site-servidor primeiro-admin apagar-conta corrigir-morada pagamentos pagamentos-referencia faturacao setup-engenheiro volta-aberta voz voz-admin ligar-app relatorio resumo-sessao clips)
# A conversa por voz (docs/CHAMADA.md): servidas à parte, com a ElevenLabs e a IA a fingir.
FUNCOES_CONVERSA=(chamada chamada-modelo chamada-fim)
FUNCOES+=("${FUNCOES_CONVERSA[@]}")
PORTA_FN=56000
PORTA_NUVEM=56100
# A chave de IA a fingir do debrief escrito: é a que a nuvem a fingir aceita.
CHAVE_IA="chave-sintetica-da-ia"

mkdir -p "$E2E" "$LOGS" "$RES"
SB="$FERR/node_modules/.bin/supabase"
DENO="$FERR/node_modules/.bin/deno"
# O CLI escreve uma cache (supabase/.temp) na pasta onde corre: corre sempre dentro de .e2e/.
sb() { (cd "$E2E" && "$SB" "$@"); }

parar() {
  if [ -f "$E2E/pids" ]; then
    # Cada processo arrancou no seu grupo (setsid): mata-se o grupo (o next start tem filhos).
    # Só se o processo ainda for um dos nossos (depois de reiniciar o PC o número pode ser de outro).
    while read -r p; do
      grep -qaE "proxy-tls\.mjs|next|supabase/functions" "/proc/$p/cmdline" 2>/dev/null || continue
      kill -- "-$p" 2>/dev/null || kill "$p" 2>/dev/null || true
    done < "$E2E/pids"
    rm -f "$E2E/pids"
  fi
  if [ -x "$SB" ] && [ -d "$PROJ/supabase" ]; then
    sb stop --no-backup --workdir "$PROJ" >/dev/null 2>&1 || true
  fi
  rm -f "$E2E/ambiente.env"
}

correr_testes() {
  echo "a correr os testes (Playwright)"
  set +e
  # shellcheck disable=SC1091
  ( set -a; . "$E2E/ambiente.env"; set +a; node --experimental-strip-types --no-warnings "$RAIZ/web/e2e/testes.mjs" )
  r=$?
  set -e
  echo "relatório: $RES/relatorio.html"
}

if [ "${1:-}" = "--parar" ]; then parar; echo "ambiente desligado"; exit 0; fi
if [ "${1:-}" = "--testes" ]; then
  [ -f "$E2E/ambiente.env" ] || { echo "Não há ambiente ligado (./scripts/e2e.sh --manter)."; exit 1; }
  correr_testes
  exit "$r"
fi
MANTER=0
[ "${1:-}" = "--manter" ] && MANTER=1

# --- Ferramentas -------------------------------------------------------------------------
# O next carrega web/.env*: com um ficheiro destes os testes podiam usar chaves ou pixels reais.
for f in "$RAIZ"/web/.env "$RAIZ"/web/.env.*; do
  [ -e "$f" ] && { echo "Existe $f: os testes não correm com variáveis locais do site (tira-o primeiro)."; exit 1; }
done
for c in node npm openssl docker; do
  command -v "$c" >/dev/null || { echo "Falta: $c"; exit 1; }
done
if [ ! -x "$SB" ] || [ ! -x "$DENO" ] || ! sb --version | grep -qx "$SUPABASE_VERSAO"; then
  echo "a instalar supabase CLI $SUPABASE_VERSAO e Deno $DENO_VERSAO em .e2e/ferramentas"
  mkdir -p "$FERR"
  ( cd "$FERR" && [ -f package.json ] || echo '{"private":true}' > package.json
    npm i --no-audit --no-fund "supabase@$SUPABASE_VERSAO" "deno@$DENO_VERSAO" >/dev/null )
fi
node -e "require('playwright')" 2>/dev/null || { echo "Falta o Playwright (require('playwright'))."; exit 1; }

# --- Docker ------------------------------------------------------------------------------
if ! docker info >/dev/null 2>&1; then
  if [ "$(id -u)" = 0 ] && command -v dockerd >/dev/null; then
    echo "a arrancar o dockerd"
    (dockerd >"$LOGS/dockerd.log" 2>&1 &)
    for _ in $(seq 1 30); do docker info >/dev/null 2>&1 && break; sleep 1; done
  fi
  docker info >/dev/null 2>&1 || { echo "O Docker não está a correr."; exit 1; }
fi

parar
# Portas ocupadas (ex.: um ambiente antigo que ficou ligado) dariam testes contra o servidor errado.
for p in "$PORTA_SITE_HTTP" "$PORTA_SITE" "$PORTA_SB" "$PORTA_NUVEM" $(seq "$PORTA_FN" $((PORTA_FN + ${#FUNCOES[@]} - 1))); do
  if (exec 3<>"/dev/tcp/127.0.0.1/$p") 2>/dev/null; then echo "A porta $p já está ocupada."; exit 1; fi
done
trap '[ "$MANTER" = 1 ] || parar' EXIT
: > "$E2E/pids"

# --- Supabase local ----------------------------------------------------------------------
rm -rf "$PROJ"
mkdir -p "$PROJ/supabase"
cp "$RAIZ/web/e2e/supabase/config.toml" "$PROJ/supabase/config.toml"
cp -r "$RAIZ/web/e2e/supabase/templates" "$PROJ/supabase/templates"
# Cópia (não ligação): o CLI escreve ficheiros ao lado das migrações.
cp -r "$RAIZ/supabase/migrations" "$PROJ/supabase/migrations"
if [ -n "${E2E_MIGRACOES_ATE:-}" ]; then
  [ -n "$(compgen -G "$RAIZ/supabase/migrations/${E2E_MIGRACOES_ATE}_*.sql")" ] || { echo "Não há migração $E2E_MIGRACOES_ATE."; exit 1; }
  for m in "$PROJ"/supabase/migrations/*.sql; do
    n="$(basename "$m")"
    [[ "${n%%_*}" > "$E2E_MIGRACOES_ATE" ]] && { rm "$m"; echo "sem a migração $n"; }
  done
fi
echo "a arrancar o Supabase local (migrações do repositório)"
sb start --workdir "$PROJ" \
  -x studio,imgproxy,logflare,vector,realtime,edge-runtime,postgres-meta,supavisor \
  >"$LOGS/supabase.log" 2>&1 || { tail -30 "$LOGS/supabase.log"; exit 1; }
eval "$(sb status --workdir "$PROJ" -o env 2>/dev/null | grep -E '^(ANON_KEY|SERVICE_ROLE_KEY|DB_URL)=')"

# --- Segredos só destes testes (gerados em cada corrida) ---------------------------------
aleatorio() { openssl rand -hex 24; }
IP_HASH_SECRET="$(aleatorio)"
SITE_SERVIDOR_TOKEN="$(aleatorio)"
PRIMEIRO_ADMIN_CODIGO="$(aleatorio)"

# --- HTTPS local -------------------------------------------------------------------------
TLS="$E2E/tls"
mkdir -p "$TLS"
# CA:FALSE: o Deno recusa como certificado de um servidor um que seja de autoridade.
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj "/CN=localhost" \
  -addext "subjectAltName=DNS:localhost,IP:127.0.0.1" -addext "basicConstraints=critical,CA:FALSE" \
  -keyout "$TLS/chave.pem" -out "$TLS/cert.pem" >/dev/null 2>&1
# O node do site confia no certificado local (mais o que já confiava).
cat "$TLS/cert.pem" > "$TLS/confianca.pem"
[ -n "${NODE_EXTRA_CA_CERTS:-}" ] && [ -f "$NODE_EXTRA_CA_CERTS" ] && cat "$NODE_EXTRA_CA_CERTS" >> "$TLS/confianca.pem"
# E o Deno das funções da conversa, que falam com o Supabase por HTTPS.
cat "$TLS/cert.pem" > "$TLS/confianca-deno.pem"
[ -n "${DENO_CERT:-}" ] && [ -f "$DENO_CERT" ] && cat "$DENO_CERT" >> "$TLS/confianca-deno.pem"

# --- Funções do Supabase (Deno) ----------------------------------------------------------
echo "{" > "$E2E/funcoes.json"
i=0
for f in "${FUNCOES[@]}"; do
  porta=$((PORTA_FN + i))
  [ "$i" -gt 0 ] && echo "," >> "$E2E/funcoes.json"
  printf '"%s": %d' "$f" "$porta" >> "$E2E/funcoes.json"
  url="http://127.0.0.1:$PORTA_SB_HTTP"
  extra=()
  if [[ " ${FUNCOES_CONVERSA[*]} " == *" $f "* ]]; then
    # Estas dizem à ElevenLabs o seu endereço público: tem de ser o https, como em produção.
    url="https://localhost:$PORTA_SB"
    extra=(--preload "$RAIZ/web/e2e/desvio.mjs")
  fi
  # Rede só local: nada de chamadas a serviços externos a partir dos testes.
  env -u ANTHROPIC_BASE_URL -u ANTHROPIC_CUSTOM_HEADERS -u ANTHROPIC_AUTH_TOKEN \
    SUPABASE_URL="$url" SUPABASE_ANON_KEY="$ANON_KEY" \
    DENO_CERT="$TLS/confianca-deno.pem" E2E_NUVEM="http://127.0.0.1:$PORTA_NUVEM" \
    SUPABASE_SERVICE_ROLE_KEY="$SERVICE_ROLE_KEY" ORIGENS_PERMITIDAS="https://localhost:$PORTA_SITE" \
    SITE_URL="https://localhost:$PORTA_SITE" IP_HASH_SECRET="$IP_HASH_SECRET" \
    SITE_SERVIDOR_TOKEN="$SITE_SERVIDOR_TOKEN" PRIMEIRO_ADMIN_CODIGO="$PRIMEIRO_ADMIN_CODIGO" \
    DENO_SERVE_ADDRESS="tcp:127.0.0.1:$porta" \
    setsid "$DENO" run --quiet --allow-env --allow-read --allow-net=127.0.0.1,localhost "${extra[@]}" \
    "$RAIZ/supabase/functions/$f/index.ts" >"$LOGS/funcao-$f.log" 2>&1 &
  echo $! >> "$E2E/pids"
  i=$((i + 1))
done
echo "}" >> "$E2E/funcoes.json"

setsid node "$RAIZ/web/e2e/proxy-tls.mjs" "$TLS/cert.pem" "$TLS/chave.pem" "$PORTA_SB" \
  "http://127.0.0.1:$PORTA_SB_HTTP" "$E2E/funcoes.json" >"$LOGS/proxy-supabase.log" 2>&1 &
echo $! >> "$E2E/pids"
setsid node "$RAIZ/web/e2e/proxy-tls.mjs" "$TLS/cert.pem" "$TLS/chave.pem" "$PORTA_SITE" \
  "http://127.0.0.1:$PORTA_SITE_HTTP" >"$LOGS/proxy-site.log" 2>&1 &
echo $! >> "$E2E/pids"

# --- Site (modo produção) ----------------------------------------------------------------
cd "$RAIZ/web"
[ -d node_modules ] || npm ci --no-audit --no-fund >/dev/null
echo "a compilar o site (next build)"
# CONVERSA_SIMULADA: a conversa por voz com uma voz a fingir (o next.config.ts recusa-a na Vercel).
env -u GOOGLE_TAG_ID -u META_PIXEL_ID -u TIKTOK_PIXEL_ID -u VERCEL CONVERSA_SIMULADA=1 npm run build >"$LOGS/build.log" 2>&1 || { tail -30 "$LOGS/build.log"; exit 1; }
# PROTECAO_LINK=desligada: sem CAPTCHA (não há Turnstile local); os limites por IP/e-mail
# ficam ligados (IP_HASH_SECRET + site-servidor).
# Sem chaves nem pixels do ambiente de quem corre (nada sai para serviços reais): a IA do debrief é
# a que os testes fingem, com uma chave inventada.
env -u ANTHROPIC_AUTH_TOKEN -u ANTHROPIC_CUSTOM_HEADERS -u DEBRIEF_SERVIDOR_TOKEN -u DEBRIEF_MODELO -u GOOGLE_TAG_ID -u META_PIXEL_ID \
  -u TIKTOK_PIXEL_ID -u TURNSTILE_SITE_KEY -u VERCEL -u VERCEL_ENV \
  SUPABASE_URL="https://localhost:$PORTA_SB" SUPABASE_ANON_KEY="$ANON_KEY" \
  SITE_URL="https://localhost:$PORTA_SITE" SITE_SERVIDOR_TOKEN="$SITE_SERVIDOR_TOKEN" \
  ANTHROPIC_API_KEY="$CHAVE_IA" ANTHROPIC_BASE_URL="http://127.0.0.1:$PORTA_NUVEM/api.anthropic.com" \
  IP_HASH_SECRET="$IP_HASH_SECRET" PROTECAO_LINK=desligada NODE_EXTRA_CA_CERTS="$TLS/confianca.pem" \
  setsid npx next start -p "$PORTA_SITE_HTTP" -H 127.0.0.1 >"$LOGS/site.log" 2>&1 &
echo $! >> "$E2E/pids"
cd "$RAIZ"

espera() { # url
  for _ in $(seq 1 120); do
    # 000 = ninguém escuta; 502 = o proxy já escuta mas o destino ainda não.
    c="$(curl -sk -o /dev/null -w '%{http_code}' --max-time 2 "$1" || true)"
    [ "$c" != 000 ] && [ "$c" != 502 ] && return 0
    sleep 1
  done
  echo "sem resposta: $1"; return 1
}
espera "https://localhost:$PORTA_SITE/pt"
for f in "${FUNCOES[@]}"; do
  # As funções descarregam os pacotes npm: na primeira vez (pode demorar).
  espera "https://localhost:$PORTA_SB/functions/v1/$f" || { tail -20 "$LOGS/funcao-$f.log"; exit 1; }
done

# --- Testes ------------------------------------------------------------------------------
cat > "$E2E/ambiente.env" <<FIM
E2E_SITE=https://localhost:$PORTA_SITE
E2E_SUPABASE=https://localhost:$PORTA_SB
E2E_MAILPIT=http://127.0.0.1:$PORTA_MAIL
E2E_ANON_KEY=$ANON_KEY
E2E_SERVICE_ROLE_KEY=$SERVICE_ROLE_KEY
E2E_PRIMEIRO_ADMIN_CODIGO=$PRIMEIRO_ADMIN_CODIGO
E2E_RESULTADOS=$RES
E2E_LOGS=$LOGS
E2E_PORTA_NUVEM=$PORTA_NUVEM
E2E_SITE_SERVIDOR_TOKEN=$SITE_SERVIDOR_TOKEN
NODE_EXTRA_CA_CERTS=$TLS/confianca.pem
FIM
rm -f "$RES"/*.png
correr_testes
if [ "$MANTER" = 1 ]; then
  echo "ambiente ligado: site https://localhost:$PORTA_SITE · Mailpit http://127.0.0.1:$PORTA_MAIL"
  echo "desligar: ./scripts/e2e.sh --parar"
fi
exit "$r"
