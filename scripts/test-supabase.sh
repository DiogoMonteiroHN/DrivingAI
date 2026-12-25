#!/usr/bin/env bash
# Testa as migrações do Supabase e a RLS num Postgres local temporário (nada na cloud).
# Precisa do Postgres instalado (initdb, pg_ctl, psql). Uso: ./scripts/test-supabase.sh
set -euo pipefail
cd "$(dirname "$0")/.."

BIN="$(ls -d /usr/lib/postgresql/*/bin 2>/dev/null | sort -V | tail -1 || true)"
[ -n "$BIN" ] && export PATH="$BIN:$PATH"
command -v initdb >/dev/null || { echo "Falta o Postgres (initdb)."; exit 1; }

DIR="$(mktemp -d)"
PORT=55432
RUN=()
# O Postgres não arranca como root: usa o utilizador postgres se for preciso.
if [ "$(id -u)" = 0 ]; then
  chown postgres "$DIR"
  RUN=(runuser -u postgres --)
fi
cleanup() { "${RUN[@]}" pg_ctl -D "$DIR/db" -m immediate stop >/dev/null 2>&1 || true; rm -rf "$DIR"; }
trap cleanup EXIT

# UTF8, como no Supabase (as regras de texto comportam-se de outra forma em SQL_ASCII).
"${RUN[@]}" initdb -D "$DIR/db" -U postgres -A trust -E UTF8 --locale=C.UTF-8 >/dev/null
"${RUN[@]}" pg_ctl -D "$DIR/db" -o "-p $PORT -k $DIR -c listen_addresses=''" -l "$DIR/log" -w start >/dev/null

PSQL=("${RUN[@]}" psql -h "$DIR" -p "$PORT" -U postgres -d postgres -v ON_ERROR_STOP=1 -q -X)
"${PSQL[@]}" < supabase/tests/00_stub_supabase.sql
for f in supabase/migrations/*.sql; do
  echo "migração: $f"
  "${PSQL[@]}" < "$f"
done
"${PSQL[@]}" < supabase/tests/01_sessoes_2fa.sql
# Uma cópia limpa, só com as migrações, para o ensaio da conversa por voz (ao fundo).
"${RUN[@]}" createdb -h "$DIR" -p "$PORT" -U postgres -T postgres ensaio
for f in supabase/tests/[1-9b]*.sql; do
  echo "teste: $f"
  "${PSQL[@]}" -t < "$f"
done

# Extras da volta: os JSON que a app escreve (exemplos sintéticos dos testes dela) passam nos
# validadores da base de dados. O outro exemplo, o ficheiro, lê-o o teste do site.
echo "teste: extras da volta como a app os escreve"
DADOS=agent/crates/extras/tests/dados
printf "do \$t\$ begin
  assert public.extras_carro_ok(\$j\$%s\$j\$::jsonb), 'a linha do carro';
  assert public.sessao_concorrentes_ok(\$j\$%s\$j\$::jsonb), 'o quadro dos concorrentes';
end \$t\$;\n" "$(cat $DADOS/carro-sintetico.json)" "$(cat $DADOS/concorrentes-sintetico.json)" | "${PSQL[@]}" -t

# Programa do dia (3.4): a função da base de dados dá o mesmo que o site (sessões ao acaso).
# Sem node falha (não salta sem aviso: a função podia divergir do site sem se dar por isso).
command -v node >/dev/null || { echo "Falta o node (para o teste do programa do dia)."; exit 1; }
echo "teste: programa do dia igual ao do site"
node --experimental-strip-types --no-warnings scripts/programas_equivalencia.ts > "$DIR/programas.sql"
chmod a+r "$DIR/programas.sql"
"${PSQL[@]}" -t < "$DIR/programas.sql"

# Regras (rules/*.yaml): válidas e iguais ao que as funções usam (regras_dados.ts).
# Sem python3 falha (antes saltava sem aviso e o gerado podia ficar desatualizado).
command -v python3 >/dev/null || { echo "Falta o python3 (para verificar rules/*.yaml)."; exit 1; }
echo "regras: rules/*.yaml"
python3 scripts/regras.py --verificar

# Prontidão das línguas (6.7): web/src/i18n/prontidao.json igual ao que o repositório dá hoje
# (textos, páginas legais, biblioteca de voz). Correr python3 scripts/prontidao-linguas.py depois
# de mudar textos ou vozes.
echo "línguas: prontidão"
python3 scripts/prontidao-linguas.py --verificar

# Validadores das funções do servidor (TypeScript; o mesmo código corre no Deno).
if command -v node >/dev/null; then
  echo "teste: supabase/functions/_shared/*.test.ts"
  node --experimental-strip-types --no-warnings --test supabase/functions/_shared/*.test.ts supabase/functions/*/*.test.ts | grep -E "^# (pass|fail)"
fi
# Com o Deno (o das funções do Supabase): tipos de tudo, incluindo os index.ts.
if command -v deno >/dev/null; then
  echo "deno check: supabase/functions"
  deno check supabase/functions/*/index.ts supabase/functions/_shared/*.ts supabase/tests/ensaio_chamada/*.ts >/dev/null
  # Uma conversa por voz do princípio ao fim: funções, base de dados e fornecedores a fingir.
  echo "ensaio: conversa por voz (docs/CHAMADA.md)"
  PGHOST="$DIR" PGPORT=$PORT PGUSER=postgres PGDATABASE=ensaio \
    node --experimental-strip-types --no-warnings --test supabase/tests/ensaio_chamada/ensaio.ts
else
  echo "SALTADO (falta o Deno): deno check e ensaio da conversa por voz"
fi
