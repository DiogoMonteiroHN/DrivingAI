// Gera um teste SQL que confere que `meu_programa_do_dia()` (migração 20261220017200) dá o
// mesmo que o site (web/src/lib/programas.ts) para sessões geradas ao acaso. Escreve o SQL
// para a saída; scripts/test-supabase.sh corre-o no Postgres local.
// Uso: node --experimental-strip-types scripts/programas_equivalencia.ts [pilotos] [semente]
import { grelhaMicrosetores } from "../web/src/lib/microsetores.ts";
import { estadoProgramas, proximoPrograma, type SessaoPrograma, type VoltaPrograma } from "../web/src/lib/programas.ts";

const PILOTOS = Number(process.argv[2] ?? 150);
let semente = Number(process.argv[3] ?? 20261221) >>> 0;
/** Gerador determinístico (mulberry32): o mesmo teste em todas as corridas. */
function aleatorio(): number {
  semente = (semente + 0x6d2b79f5) >>> 0;
  let t = semente;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const inteiro = (a: number, b: number) => a + Math.floor(aleatorio() * (b - a + 1));
const uuid = (tipo: number, n: number) => `00000000-0000-0000-${tipo.toString(16).padStart(4, "0")}-${n.toString(16).padStart(12, "0")}`;

/** Microssetores que somam `tempo` (a base de dados recusa os que não somam), à volta de
 *  `base`. */
function microsetores(tempo: number, base: number[]): number[] {
  const pesos = base.map((b) => b + inteiro(-150, 150));
  const total = pesos.reduce((a, b) => a + b, 0);
  const partes = pesos.map((p) => Math.floor((tempo * p) / total));
  partes[partes.length - 1] += tempo - partes.reduce((a, b) => a + b, 0);
  return partes;
}

function sessao(id: string, dias: number): SessaoPrograma {
  const voltas: VoltaPrograma[] = [];
  const nVoltas = aleatorio() < 0.1 ? 0 : inteiro(1, 16);
  const ruido = [40, 150, 280, 320, 600][inteiro(0, 4)];
  const contagem = aleatorio() < 0.8 ? 3 : 4;
  const base = Array.from({ length: contagem }, () => 30_000);
  let numero = inteiro(0, 2);
  for (let i = 0; i < nVoltas; i++) {
    numero += aleatorio() < 0.08 ? 2 : 1;
    const semTempo = aleatorio() < 0.04;
    const tempo = 90_000 + inteiro(-ruido, ruido);
    const valida = aleatorio() < 0.88;
    const comMicro = aleatorio() < 0.93;
    const outraContagem = aleatorio() < 0.08;
    const b = outraContagem ? Array.from({ length: contagem + 1 }, () => Math.round(90_000 / (contagem + 1))) : base;
    voltas.push({
      numero,
      tempo_ms: semTempo ? null : tempo,
      valida,
      microsetores_ms: semTempo || !comMicro ? null : microsetores(tempo, b),
    });
  }
  const quando = new Date(Date.UTC(2026, 11, 20) - dias * 86_400_000).toISOString();
  return { id, created_at: quando, pista: "pista:5", jogo: "f1-25", laps: voltas };
}

const sql: string[] = [
  "-- Gerado por scripts/programas_equivalencia.ts: o programa do dia igual ao do site.",
  "\\set ON_ERROR_STOP on",
  "begin;",
];
const esperado: [string, string][] = [];
let s = 0;
const contagens = new Map<string, number>();
for (let p = 1; p <= PILOTOS; p++) {
  const user = uuid(0xf0, p);
  sql.push(`insert into auth.users (id) values ('${user}');`);
  sql.push(`insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values ('${user}', 'P', 'X', '1990-01-01', 'prog_${p}');`);
  const sessoes: SessaoPrograma[] = [];
  for (let k = 0; k < inteiro(0, 4); k++) {
    const se = sessao(uuid(0xf1, ++s), inteiro(0, 60));
    sessoes.push(se);
    sql.push(`insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, created_at) values ('${se.id}', '${user}', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '${se.created_at}');`);
    for (const v of se.laps) {
      const m = v.microsetores_ms ? `'{${v.microsetores_ms.join(",")}}'` : "null";
      sql.push(`insert into public.laps (session_id, user_id, numero, tempo_ms, valida, microsetores_ms) values ('${se.id}', '${user}', ${v.numero}, ${v.tempo_ms ?? "null"}, ${v.valida}, ${m});`);
    }
  }
  // Como o site: só sessões com voltas.
  const comVoltas = sessoes.filter((x) => x.laps.length > 0);
  const prog = proximoPrograma(estadoProgramas(comVoltas, grelhaMicrosetores)) ?? "feitos";
  esperado.push([user, prog]);
  contagens.set(prog, (contagens.get(prog) ?? 0) + 1);
}
sql.push("set local role authenticated;");
for (const [user, prog] of esperado) {
  sql.push(`select set_config('request.jwt.claim.sub', '${user}', true), set_config('request.jwt.claims', '{"sub":"${user}"}', true) \\g /dev/null`);
  sql.push(`do $$ begin assert public.meu_programa_do_dia() is not distinct from '${prog}', '${user}: esperado ${prog}, deu ' || coalesce(public.meu_programa_do_dia(), 'null'); end $$;`);
}
sql.push("reset role;", "rollback;");
const resumo = [...contagens].sort().map(([k, n]) => `${k}=${n}`).join(" ");
sql.push(`select 'Programa do dia igual ao do site em ${PILOTOS} pilotos (${resumo})' as resultado;`);
console.log(sql.join("\n"));
