// Gera um teste SQL que confere que `meu_programa_do_dia()` (migrações 20261220017200 e
// 20261220019100, com o programa de pneus) dá o mesmo que o site (web/src/lib/programas.ts)
// para sessões geradas ao acaso, com consumo por volta (combustível, desgaste, composto) em
// valores exatos em `real` (múltiplos de 1/8 kg e 1/4 %), para as contas serem as mesmas. Escreve o SQL
// para a saída; scripts/test-supabase.sh corre-o no Postgres local.
// Uso: node --experimental-strip-types scripts/programas_equivalencia.ts [pilotos] [semente]
import { grelhaMicrosetores } from "../web/src/lib/microsetores.ts";
import { type Estado, estadoProgramas, proximoPrograma, type SessaoPrograma, type VoltaPrograma } from "../web/src/lib/programas.ts";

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
  // Consumo: metade das sessões tem (como uma app nova); compostos por troços; às vezes um
  // stint a poupar combustível ou pneus, às vezes uma volta sem medida.
  const comConsumo = aleatorio() < 0.5;
  const poupaDe = inteiro(0, 10);
  const poupaAte = poupaDe + inteiro(3, 7);
  let composto = [16, 17, 18][inteiro(0, 2)];
  for (let i = 0; i < nVoltas; i++) {
    if (aleatorio() < 0.1) composto = [16, 17, 18][inteiro(0, 2)];
    numero += aleatorio() < 0.08 ? 2 : 1;
    const semTempo = aleatorio() < 0.04;
    const tempo = 90_000 + inteiro(-ruido, ruido);
    const valida = aleatorio() < 0.88;
    const comMicro = aleatorio() < 0.93;
    const outraContagem = aleatorio() < 0.08;
    const b = outraContagem ? Array.from({ length: contagem + 1 }, () => Math.round(90_000 / (contagem + 1))) : base;
    const poupa = i >= poupaDe && i < poupaAte;
    const consumo = comConsumo && aleatorio() < 0.93
      ? {
        combustivel_kg: aleatorio() < 0.9 ? (poupa ? inteiro(12, 15) : inteiro(14, 17)) / 8 : null,
        desgaste_pct: aleatorio() < 0.9 ? (poupa ? inteiro(5, 8) : inteiro(7, 10)) / 4 : null,
        composto,
      }
      : { combustivel_kg: null, desgaste_pct: null, composto: null };
    if (consumo.combustivel_kg === null && consumo.desgaste_pct === null) consumo.composto = null;
    // A poupar, às vezes mais lento (até 1,3 s: uns passam o limite de 1 s, outros não).
    const t = tempo + (poupa ? inteiro(0, 1300) : 0);
    voltas.push({
      numero,
      tempo_ms: semTempo ? null : t,
      valida,
      microsetores_ms: semTempo || !comMicro ? null : microsetores(t, b),
      ...consumo,
    });
  }
  const quando = new Date(Date.UTC(2026, 11, 20) - dias * 86_400_000).toISOString();
  return { id, created_at: quando, pista: "pista:5", jogo: "f1-25", laps: voltas };
}

/** Casos fixos nos limites que o acaso quase nunca dá (revisão do 3.4): desvio de 300 ms
 *  exatos, empate de grelhas (3 contra 4 microssetores, nos dois sentidos), o limite das 100
 *  sessões, buracos na numeração, volta 0, voltas sem microssetores, datas iguais. */
function casosFixos(): [string, SessaoPrograma[]][] {
  let n = 0;
  const v = (numero: number, tempo: number | null, valida = true, micro: number[] | null | "auto" = "auto"): VoltaPrograma => {
    let m: number[] | null = null;
    if (micro === "auto" && tempo) {
      const b = Math.floor(tempo / 3);
      m = [b, b, tempo - 2 * b];
    } else if (Array.isArray(micro)) m = micro;
    return { numero, tempo_ms: tempo, valida, microsetores_ms: m };
  };
  const ses = (laps: VoltaPrograma[], dias = 0, iso?: string): SessaoPrograma => ({
    id: uuid(0xf2, ++n),
    created_at: iso ?? new Date(Date.UTC(2026, 11, 20) - dias * 86_400_000).toISOString(),
    pista: "pista:5",
    jogo: "f1-25",
    laps,
  });
  const cinco = (ts: number[]) => ses(ts.map((t, i) => v(i + 1, t)));
  /** 10 voltas para o limite de 1 s: 1–5 com macios (90 000 ms, 2 kg), 6–10 com médios a
   *  `t` ms e 1,5 kg, e a base com médios (2 kg, 90 000 ms) nas voltas 12–14. */
  const limite = (t: number) => [
    ...dez((k) => (k > 5 ? [t, 1.5, null, 17] : [90000, 2, null, 16])),
    ...[12, 13, 14].map((k) => ({ ...v(k, 90000), combustivel_kg: 2, desgaste_pct: null, composto: 17 })),
  ];
  /** 10 voltas seguidas que contam, cada uma com [tempo, kg, % de desgaste, composto]. */
  const dez = (f: (k: number) => [number, number | null, number | null, number]) =>
    Array.from({ length: 10 }, (_, i) => {
      const [t, kg, pct, comp] = f(i + 1);
      return { ...v(i + 1, t), combustivel_kg: kg, desgaste_pct: pct, composto: kg === null && pct === null ? null : comp };
    });
  const prefixo = () =>
    ses([
      v(1, 90000, true, [30000, 30000, 30000]),
      v(2, 90000, true, [29000, 31000, 30000]),
      v(3, 90000, true, [31000, 29000, 30000]),
      v(4, 90000, true, [30000, 30000, 30000]),
      v(5, 90000, true, [30000, 30000, 30000]),
    ], 5);
  return [
    ["consistência com desvio de 300 ms exatos", [cinco([90000, 90000, 90000, 90000, 90375])]],
    ["consistência com desvio de 299,8 ms", [cinco([90000, 90000, 90000, 90000, 90374])]],
    ["buraco na numeração", [ses([1, 2, 3, 5, 6, 7, 8].map((k) => v(k, 90000)))]],
    ["só o prefixo", [prefixo()]],
    ["empate de grelhas (3 contra 4)", [prefixo(), ses([
      v(1, 90000, true, [30000, 30000, 30000]), v(2, 90000, true, [29000, 31000, 30000]), v(3, 90000, true, [30000, 29000, 31000]),
      v(4, 90000, true, null),
      v(5, 90000, true, [22500, 22500, 22500, 22500]), v(6, 90100, true, [22525, 22525, 22525, 22525]), v(7, 90200, true, [22550, 22550, 22550, 22550]),
    ])]],
    ["empate de grelhas (4 contra 3)", [prefixo(), ses([
      v(1, 90000, true, [22500, 22500, 22500, 22500]), v(2, 90000, true, [22000, 23000, 22500, 22500]), v(3, 90000, true, [23000, 22000, 22500, 22500]),
      v(5, 90000, true, [30000, 30000, 30000]), v(6, 90100, true, [30033, 30033, 30034]), v(7, 90200, true, [30066, 30067, 30067]),
    ])]],
    ["qualificação a 300 ms exatos da ideal", [prefixo(), ses([
      // A ideal soma 90000 (30000 em cada microssetor) e a melhor volta é 90300.
      v(1, 90300, true, [30000, 30150, 30150]), v(2, 90300, true, [30150, 30000, 30150]), v(3, 90300, true, [30150, 30150, 30000]),
    ])]],
    ["101 sessões, feito só na mais antiga", [ses([1, 2, 3].map((k) => v(k, 90000)), 200), ...Array.from({ length: 100 }, (_, i) => ses([v(1, 90000, false)], i))]],
    ["100 sessões e uma sem voltas", [ses([1, 2, 3].map((k) => v(k, 90000)), 200), ...Array.from({ length: 99 }, (_, i) => ses([v(1, 90000, false)], i)), ses([], 0)]],
    ["voltas sem microssetores", [ses([1, 2, 3, 4].map((k) => v(k, 90000, true, null)))]],
    ["volta 0", [ses([0, 1, 2, 3, 4].map((k) => v(k, 90000)))]],
    ["simulação com uma sem tempo", [ses([...[1, 2, 3, 4, 5, 6, 7, 8].map((k) => v(k, 90000)), v(9, 90000, false), v(10, 90000, false), v(11, null, true, null), ...[12, 13].map((k) => v(k, 90000))])]],
    ["simulação com 8 válidas em 10", [ses([...[1, 2, 3, 4, 5, 6, 7, 8].map((k) => v(k, 90000)), v(9, 90000, false), v(10, 90000, false)])]],
    ["datas iguais", [ses([1, 2, 3].map((k) => v(k, 90000)), 0, "2026-12-20T00:00:00.000Z"), ses([v(1, 90000)], 0, "2026-12-20T00:00:00.000Z")]],
    // Pneus e combustível: 10 voltas que cumprem os outros 5; o consumo decide.
    ["pneus com 5 % exatos", [ses(dez((k) => [90000, k >= 4 && k <= 8 ? 2.375 : 2.5, 2, 17]))]],
    // Só a janela 6–10 pode cumprir: 1–5 com outro composto e a base (17) em voltas à parte.
    ["pneus a perder 1000 ms exatos", [ses(limite(91000))]],
    ["pneus a perder 1001 ms", [ses(limite(91001))]],
    // Valores que não são exatos em real (o site lê-os pelo JSON: 2.85, não 2.8499999).
    ["pneus com 3 kg contra 2,85 kg", [ses(dez((k) => [90000, k > 5 ? 2.85 : 3, null, 17]))]],
    ["pneus com desgaste 2 contra 1,8", [ses(dez((k) => [90000, null, k > 5 ? 1.8 : 2, 17]))]],
    ["sem consumo nenhum (ex.: ACC)", [ses(dez(() => [90000, null, null, 17]))]],
    ["pneus com 10 % exatos de desgaste", [ses(dez((k) => [90000, 2, k > 5 ? 2.25 : 2.5, 17]))]],
    ["pneus com compostos diferentes", [ses(dez((k) => [90000, k > 5 ? 1.5 : 2, k > 5 ? 1 : 3, k > 5 ? 18 : 16]))]],
    ["pneus com uma volta sem medida no stint", [ses(dez((k) => [90000, k === 7 ? null : k > 5 ? 1.5 : 2, null, 17]))]],
  ];
}

const sql: string[] = [
  "-- Gerado por scripts/programas_equivalencia.ts: o programa do dia igual ao do site.",
  "\\set ON_ERROR_STOP on",
  "begin;",
];
const esperado: [string, string, string][] = [];
const contagens = new Map<string, number>();
let p = 0;
function piloto(nome: string, sessoes: SessaoPrograma[]) {
  const user = uuid(0xf0, ++p);
  sql.push(`insert into auth.users (id) values ('${user}');`);
  sql.push(`insert into public.profiles (id, nome, apelido, data_nascimento, nome_publico) values ('${user}', 'P', 'X', '1990-01-01', 'prog_${p}');`);
  for (const se of sessoes) {
    sql.push(`insert into public.sessions (id, user_id, jogo, ano_regras, pista, carro, tipo_sessao, created_at) values ('${se.id}', '${user}', 'f1-25', 2026, 'pista:5', 'f1', 'treino', '${se.created_at}');`);
    for (const v of se.laps) {
      const m = v.microsetores_ms ? `'{${v.microsetores_ms.join(",")}}'` : "null";
      const x = (n: number | null | undefined) => (n === null || n === undefined ? "null" : String(n));
      sql.push(`insert into public.laps (session_id, user_id, numero, tempo_ms, valida, microsetores_ms, combustivel_kg, desgaste_pct, composto) values ('${se.id}', '${user}', ${v.numero}, ${v.tempo_ms ?? "null"}, ${v.valida}, ${m}, ${x(v.combustivel_kg)}, ${x(v.desgaste_pct)}, ${x(v.composto)});`);
    }
  }
  // Como o site (sessoesParaProgramas): só sessões com voltas, as 100 mais recentes.
  const doSite = sessoes
    .filter((x) => x.laps.length > 0)
    .sort((a, b) => b.created_at.localeCompare(a.created_at))
    .slice(0, 100);
  // Travagem, setup A/B e chuva (medidos só na base de dados, migração 20261220031000): estes
  // pilotos não têm pontos de travagem nem setups; a chuva fica disponível a quem tem consumo
  // medido e nunca feita (só compostos secos e sem condição de chuva).
  const comConsumo = doSite.some((x) => x.laps.some((v) => v.combustivel_kg != null || v.desgaste_pct != null));
  const daBase: Estado[] = [
    { id: "travagem", avaliado: false, feito: null },
    { id: "setupAB", avaliado: false, feito: null },
    { id: "chuva", avaliado: comConsumo, feito: null },
  ];
  const prog = proximoPrograma(estadoProgramas(doSite, grelhaMicrosetores, daBase)) ?? "feitos";
  esperado.push([nome, user, prog]);
  contagens.set(prog, (contagens.get(prog) ?? 0) + 1);
}
for (const [nome, sessoes] of casosFixos()) piloto(nome, sessoes);
let s = 0;
for (let k = 1; k <= PILOTOS; k++) {
  const sessoes: SessaoPrograma[] = [];
  const nSessoes = inteiro(0, 4);
  for (let j = 0; j < nSessoes; j++) sessoes.push(sessao(uuid(0xf1, ++s), inteiro(0, 60)));
  piloto(`ao acaso ${k}`, sessoes);
}
sql.push("set local role authenticated;");
for (const [nome, user, prog] of esperado) {
  sql.push(`select set_config('request.jwt.claim.sub', '${user}', true), set_config('request.jwt.claims', '{"sub":"${user}"}', true) \\g /dev/null`);
  sql.push(`do $$ begin assert public.meu_programa_do_dia() is not distinct from '${prog}', '${nome}: esperado ${prog}, deu ' || coalesce(public.meu_programa_do_dia(), 'null'); end $$;`);
}
sql.push("reset role;", "rollback;");
const resumo = [...contagens].sort().map(([k, n]) => `${k}=${n}`).join(" ");
sql.push(`select 'Programa do dia igual ao do site em ${esperado.length} pilotos (${resumo})' as resultado;`);
console.log(sql.join("\n"));
