/** Perfil de estilo de condução e volta-alvo adaptável (passo 3.6; PLANO §4.6, §6C.3).
 *
 *  O estilo mede-se só nas voltas do próprio piloto (nunca de outros): como trava, como faz o
 *  meio das curvas, como volta ao acelerador e quão iguais são as voltas. Cada traço vem com
 *  o número que o sustenta. A comparação com "pilotos com o teu estilo" (PLANO §4.10) fica
 *  para quando houver pilotos suficientes (mínimo 20 por grupo): não está aqui.
 *
 *  ⚠️ Limites provisórios (escolhidos pelo Claude, 20/12), a afinar com voltas reais. */
import { trocosDaSessao, trocosDetetados, type MedidaTroco } from "./duelo.ts";
import { primeiroIndice, type Amostra } from "./volta-ficheiro.ts";

const TRAVAO = 0.1;
const ACEL_FUNDO = 0.9;
const VIRAR = 0.1;
/** Meio da curva: enquanto a velocidade está a menos disto da mínima (km/h). */
const MEIO_KMH = 5;

export type Troco = { curva: number; w0: number; w1: number };

/** O que se mede numa curva de uma volta. */
export type MedidaEstilo = {
  /** Tempo (ms) do travão a 10 % até chegar a 80 % do máximo dessa travagem. */
  ataqueMs: number | null;
  /** Metros a travar já a virar o volante (trail braking). */
  travarAVirarM: number | null;
  /** Metros perto da velocidade mínima (curva em V = pouco; em U = muito). */
  meioM: number;
  /** Tempo (ms) do acelerador a 10 % depois do ponto mais lento até ao fundo. */
  aceleracaoMs: number | null;
};

/** Mede o estilo numa curva (troço [w0, w1]). `null` se a volta não cobrir o troço ou se
 *  não houver travagem nele. */
export function medirEstilo(s: Amostra[], t: Troco): MedidaEstilo | null {
  if (s.length < 3 || s[0].d > t.w0 || s[s.length - 1].d < t.w1) return null;
  const lo = primeiroIndice(s, (x) => x.d >= t.w0);
  const hi = primeiroIndice(s, (x) => x.d > t.w1);
  if (hi - lo < 3) return null;
  let apice = lo;
  for (let i = lo; i < hi; i++) if (s[i].kmh < s[apice].kmh) apice = i;

  // Travagem: do primeiro travão no troço até ao ápice.
  let ataqueMs: number | null = null;
  let travarAVirarM: number | null = null;
  const ini = (() => { for (let i = lo; i <= apice; i++) if (s[i].trav >= TRAVAO) return i; return -1; })();
  // Sem travagem, é uma curva rápida (só a levantar o pé): não diz nada do estilo no meio da
  // curva nem no acelerador (puxava tudo para "U" e "suave"). Fica de fora.
  if (ini < 0) return null;
  // A travagem já vinha de antes do troço (curvas seguidas): não se sabe onde começou, por
  // isso o ataque e o travar a virar não se medem.
  const travagemInteira = ini > lo || s[lo].trav < TRAVAO;
  if (travagemInteira) {
    let max = 0;
    for (let i = ini; i <= apice; i++) max = Math.max(max, s[i].trav);
    for (let i = ini; i <= apice; i++) {
      if (s[i].trav >= 0.8 * max) { ataqueMs = s[i].t - s[ini].t; break; }
    }
    let m = 0;
    for (let i = ini + 1; i <= apice; i++) {
      if (s[i].trav >= TRAVAO && Math.abs(s[i].vol) >= VIRAR) m += s[i].d - s[i - 1].d;
    }
    travarAVirarM = Math.round(m);
  }

  // Meio da curva: metros seguidos à volta do ápice perto da velocidade mínima.
  const vmin = s[apice].kmh;
  let a = apice;
  while (a > lo && s[a - 1].kmh <= vmin + MEIO_KMH) a--;
  let b = apice;
  while (b + 1 < hi && s[b + 1].kmh <= vmin + MEIO_KMH) b++;
  const meioM = Math.round(s[b].d - s[a].d);

  // Acelerador: depois do ápice, de 10 % até ao fundo (tem de chegar ao fundo no troço).
  let aceleracaoMs: number | null = null;
  const p = (() => { for (let i = apice; i < hi; i++) if (s[i].acel >= TRAVAO) return i; return -1; })();
  if (p >= 0) {
    for (let i = p; i < hi; i++) if (s[i].acel >= ACEL_FUNDO) { aceleracaoMs = s[i].t - s[p].t; break; }
  }
  return { ataqueMs, travarAVirarM, meioM, aceleracaoMs };
}

/** O estilo em todas as curvas de uma volta. As curvas são as da sessão dela, como no Duelo: a melhor
 *  volta pode ter uma travagem mal medida (o troço começava já depois de travar) ou não ter medidas,
 *  e isso só se vê com as das outras voltas (`outras`). Sem nenhumas, procuram-se na própria volta. */
export function medidasEstilo(s: Amostra[], comprimentoM: number, { proprias, outras }: { proprias: MedidaTroco[]; outras: MedidaTroco[][] }): MedidaEstilo[] {
  const daSessao = trocosDaSessao(proprias, outras, comprimentoM);
  return (daSessao.length > 0 ? daSessao : trocosDetetados(s, comprimentoM)).flatMap((t) => medirEstilo(s, t) ?? []);
}

const mediana = (v: number[]): number | null => {
  if (v.length === 0) return null;
  const o = [...v].sort((x, y) => x - y);
  const m = o.length >> 1;
  return o.length % 2 ? o[m] : Math.round((o[m - 1] + o[m]) / 2);
};

export type Traco<T extends string> = { valor: T | null; numero: number | null; medidas: number };

export type Estilo = {
  travagem: Traco<"agressiva" | "progressiva" | "entre">;
  travarAVirar: Traco<"muito" | "pouco">;
  curvas: Traco<"v" | "u" | "entre">;
  acelerador: Traco<"suave" | "rapido" | "entre">;
  consistencia: { desvioMs: number | null; voltas: number };
};

/** As sessões que entram no mesmo perfil (da mais recente para a mais antiga, já só de um jogo).
 *  No F1 25, só as do carro da mais recente: um F2 e um F1 travam e saem das curvas de maneira
 *  diferente, e juntos davam um estilo que não é de nenhum. Nos outros jogos ficam todas. */
export function sessoesDoPerfil<S extends { carro: string }>(jogo: string | null, sessoes: S[]): S[] {
  return jogo === "f1-25" ? sessoes.filter((s) => s.carro === sessoes[0].carro) : sessoes;
}

/** Tempos para a consistência: os da sessão mais recente com 3 ou mais voltas que contam, no
 *  jogo do perfil e, no F1 25, com o carro dele (`carro` null: ainda não há perfil, serve
 *  qualquer um). Senão, a página dizia o carro do perfil com a consistência de outro. */
export function temposConsistencia(
  jogo: string | null, carro: string | null,
  sessoes: { jogo: string; carro: string; laps: { valida: boolean; tempo_ms: number | null }[] }[],
): number[] {
  return sessoes
    .filter((s) => s.jogo === jogo && (jogo !== "f1-25" || carro === null || s.carro === carro))
    .map((s) => s.laps.filter((l) => l.valida && l.tempo_ms && l.tempo_ms > 0).map((l) => l.tempo_ms as number))
    .find((t) => consistencia(t).desvioMs !== null) ?? [];
}

/** Junta as medidas de várias voltas (todas as curvas) num perfil. Com menos de 5 medidas,
 *  um traço fica sem valor (não se tira conclusões de 1 ou 2 curvas). */
export function perfilEstilo(medidas: MedidaEstilo[], temposVoltasMs: number[]): Estilo {
  const MIN = 5;
  const ataque = medidas.map((m) => m.ataqueMs).filter((x): x is number => x !== null);
  const virar = medidas.map((m) => m.travarAVirarM).filter((x): x is number => x !== null);
  const meio = medidas.map((m) => m.meioM);
  const acel = medidas.map((m) => m.aceleracaoMs).filter((x): x is number => x !== null);
  const at = mediana(ataque);
  const vi = mediana(virar);
  const me = mediana(meio);
  const ac = mediana(acel);
  return {
    travagem: {
      valor: ataque.length < MIN || at === null ? null : at <= 150 ? "agressiva" : at >= 400 ? "progressiva" : "entre",
      numero: at, medidas: ataque.length,
    },
    travarAVirar: { valor: virar.length < MIN || vi === null ? null : vi >= 20 ? "muito" : "pouco", numero: vi, medidas: virar.length },
    curvas: {
      valor: meio.length < MIN || me === null ? null : me <= 40 ? "v" : me >= 80 ? "u" : "entre",
      numero: me, medidas: meio.length,
    },
    acelerador: {
      valor: acel.length < MIN || ac === null ? null : ac >= 1000 ? "suave" : ac <= 400 ? "rapido" : "entre",
      numero: ac, medidas: acel.length,
    },
    consistencia: consistencia(temposVoltasMs),
  };
}

/** Desvio padrão (ms) das voltas válidas até 107 % da melhor (um pião não conta), com 3+. */
export function consistencia(tempos: number[]): { desvioMs: number | null; voltas: number } {
  const bons = tempos.filter((t) => Number.isFinite(t) && t > 0);
  if (bons.length === 0) return { desvioMs: null, voltas: 0 };
  const melhor = Math.min(...bons);
  const v = bons.filter((t) => t <= melhor * 1.07);
  if (v.length < 3) return { desvioMs: null, voltas: v.length };
  const m = v.reduce((a, b) => a + b, 0) / v.length;
  const d = Math.sqrt(v.reduce((a, b) => a + (b - m) ** 2, 0) / (v.length - 1));
  return { desvioMs: Math.round(d), voltas: v.length };
}

/** Quanto do caminho até à volta ideal entra no alvo, por nível da licença: quem começa
 *  sobe devagar e com folga; no topo, o alvo é a própria volta ideal (PLANO §4.6). */
export const FRACAO_ALVO: Record<string, number> = {
  kart: 0.4, iniciacao: 0.5, nacional: 0.6, "internacional-c": 0.7, "internacional-b": 0.8, "internacional-a": 0.9, elite: 1,
};

/** Volta-alvo: a melhor volta menos uma parte do que falta para a volta ideal (soma dos
 *  melhores microssetores). Quando o piloto bate o alvo, a melhor muda e o alvo sobe sozinho.
 *  `null` sem melhor; sem ideal mais rápida do que a melhor, o alvo é a melhor. */
export function voltaAlvo(melhorMs: number | null, idealMs: number | null, nivel: string | null): number | null {
  if (melhorMs === null || !(melhorMs > 0)) return null;
  if (idealMs === null || !(idealMs > 0) || idealMs >= melhorMs) return melhorMs;
  const f = FRACAO_ALVO[nivel ?? "kart"] ?? FRACAO_ALVO.kart;
  return Math.round(melhorMs - f * (melhorMs - idealMs));
}

/** Volta ideal de várias voltas com microssetores: só voltas com o mesmo número de pedaços
 *  (a mesma divisão da pista), soma dos melhores de cada um. */
export function idealDeVoltas(voltas: (number[] | null)[]): number | null {
  const com = voltas.filter((m): m is number[] => Array.isArray(m) && m.length > 0);
  if (com.length === 0) return null;
  // A divisão mais comum (normalmente todas iguais).
  const conta = new Map<number, number>();
  for (const m of com) conta.set(m.length, (conta.get(m.length) ?? 0) + 1);
  const n = [...conta.entries()].sort((a, b) => b[1] - a[1] || b[0] - a[0])[0][0];
  const iguais = com.filter((m) => m.length === n);
  let soma = 0;
  for (let i = 0; i < n; i++) soma += Math.min(...iguais.map((m) => m[i]));
  return soma;
}

export type SessaoAlvo = {
  jogo: string; pista: string; carro: string; condicoes: unknown;
  laps: { tempo_ms: number | null; valida: boolean; microsetores_ms: number[] | null }[];
};

export type Alvo = { jogo: string; pista: string; carro: string; condicao: string; melhorMs: number; idealMs: number | null; alvoMs: number; voltas: number };

/** A condição como a escreve a app (a mesma regra das comparações da equipa). Sem condição
 *  conhecida: `null` (não se mistura seco com chuva). */
export function condicaoDe(c: unknown): string | null {
  if (!c || typeof c !== "object" || Array.isArray(c)) return null;
  const o = c as Record<string, unknown>;
  const v = [o.condicao, o.inicio].find((x) => typeof x === "string" && x.trim() !== "") as string | undefined;
  return v ? v.toLowerCase().slice(0, 30) : null;
}

/** A volta-alvo de cada pista, carro, jogo e condição, com as minhas voltas válidas. */
export function alvos(sessoes: SessaoAlvo[], nivel: string | null): Alvo[] {
  const g = new Map<string, { s: SessaoAlvo; condicao: string; tempos: number[]; micro: (number[] | null)[] }>();
  for (const s of sessoes) {
    const condicao = condicaoDe(s.condicoes);
    if (!condicao) continue;
    const k = JSON.stringify([s.jogo, s.pista, s.carro, condicao]);
    const e = g.get(k) ?? { s, condicao, tempos: [], micro: [] };
    for (const l of s.laps) {
      if (!l.valida || !l.tempo_ms || l.tempo_ms <= 0) continue;
      e.tempos.push(l.tempo_ms);
      e.micro.push(l.microsetores_ms);
    }
    g.set(k, e);
  }
  const out: Alvo[] = [];
  for (const e of g.values()) {
    if (e.tempos.length === 0) continue;
    const melhorMs = Math.min(...e.tempos);
    const idealMs = idealDeVoltas(e.micro);
    out.push({
      jogo: e.s.jogo, pista: e.s.pista, carro: e.s.carro, condicao: e.condicao, melhorMs,
      // Uma "ideal" mais lenta do que a melhor (a melhor sem microssetores) não se mostra.
      idealMs: idealMs !== null && idealMs < melhorMs ? idealMs : null,
      alvoMs: voltaAlvo(melhorMs, idealMs, nivel) as number, voltas: e.tempos.length,
    });
  }
  return out.sort((a, b) => b.voltas - a.voltas || a.pista.localeCompare(b.pista));
}

/** Consumo de cada volta (tabela lap_consumo, só o dono lê): combustível (kg), subida do
 *  desgaste do pneu mais gasto (pontos %) e composto visual do jogo. */
export type ConsumoVolta = { combustivel_kg: number | null; desgaste_pct: number | null; composto: number | null };
export type SessaoPneus = { created_at: string; jogo: string; pista: string; carro: string; tipo_sessao?: string; laps: ConsumoVolta[] };

/** Pneus e combustível de uma pista, carro e composto: mediana por volta na sessão mais recente com
 *  esse composto e, para comparar com o próprio piloto, nas sessões anteriores. */
export type LinhaPneus = {
  jogo: string; pista: string; carro: string; composto: number; quando: string; voltas: number;
  desgaste: number | null; desgasteAntes: number | null; combustivel: number | null; combustivelAntes: number | null;
};

/** Voltas com medida precisas para uma mediana (menos do que isto não se mostra). */
export const MIN_VOLTAS_PNEUS = 3;
/** Linhas mostradas no máximo (as mais recentes). */
export const MAX_LINHAS_PNEUS = 10;

/** Medida que conta: número acima de 0 e dentro dos limites da tabela. O 0 fica de fora (desgaste
 *  desligado nas definições, depósito que não desce): não é uma medida da condução. */
const valor = (x: unknown, max: number): number | null =>
  typeof x === "number" && Number.isFinite(x) && x > 0 && x <= max ? x : null;
const medianaReal = (xs: number[]): number | null => {
  if (xs.length < MIN_VOLTAS_PNEUS) return null;
  const o = [...xs].sort((a, b) => a - b);
  const m = Math.floor(o.length / 2);
  return o.length % 2 ? o[m] : (o[m - 1] + o[m]) / 2;
};

/** As linhas de pneus e combustível, com as sessões por qualquer ordem. Só voltas com medida
 *  plausível (os limites da tabela) e composto conhecido, fora do contrarrelógio. A "última" é
 *  a sessão mais recente com pelo menos MIN_VOLTAS_PNEUS voltas medidas (numa das duas
 *  medidas); o "antes" junta as voltas das sessões mais antigas do que ela. A mais recente
 *  primeiro. */
export function pneusEstilo(sessoes: SessaoPneus[]): LinhaPneus[] {
  const porData = [...sessoes].sort((a, b) => b.created_at.localeCompare(a.created_at));
  type G = { jogo: string; pista: string; carro: string; composto: number; sessoes: { quando: string; kg: number[]; pct: number[] }[] };
  const g = new Map<string, G>();
  for (const s of porData) {
    if (s.tipo_sessao === "contra-relogio") continue;
    const doComposto = new Map<number, { kg: number[]; pct: number[] }>();
    for (const l of s.laps) {
      const c = typeof l.composto === "number" && Number.isInteger(l.composto) && l.composto >= 0 && l.composto <= 255 ? l.composto : null;
      const kg = valor(l.combustivel_kg, 10);
      const pct = valor(l.desgaste_pct, 25);
      if (c === null || (kg === null && pct === null)) continue;
      const e = doComposto.get(c) ?? { kg: [], pct: [] };
      if (kg !== null) e.kg.push(kg);
      if (pct !== null) e.pct.push(pct);
      doComposto.set(c, e);
    }
    for (const [c, e] of doComposto) {
      const k = JSON.stringify([s.jogo, s.pista, s.carro, c]);
      const x = g.get(k) ?? { jogo: s.jogo, pista: s.pista, carro: s.carro, composto: c, sessoes: [] };
      x.sessoes.push({ quando: s.created_at, ...e });
      g.set(k, x);
    }
  }
  const out: LinhaPneus[] = [];
  for (const x of g.values()) {
    const i = x.sessoes.findIndex((s) => s.kg.length >= MIN_VOLTAS_PNEUS || s.pct.length >= MIN_VOLTAS_PNEUS);
    if (i < 0) continue;
    const ultima = x.sessoes[i];
    const antes = x.sessoes.slice(i + 1);
    const linha: LinhaPneus = {
      jogo: x.jogo, pista: x.pista, carro: x.carro, composto: x.composto, quando: ultima.quando,
      voltas: Math.max(ultima.kg.length, ultima.pct.length),
      desgaste: medianaReal(ultima.pct), desgasteAntes: medianaReal(antes.flatMap((a) => a.pct)),
      combustivel: medianaReal(ultima.kg), combustivelAntes: medianaReal(antes.flatMap((a) => a.kg)),
    };
    if (linha.desgaste !== null || linha.combustivel !== null) out.push(linha);
  }
  return out.sort((a, b) => b.quando.localeCompare(a.quando)).slice(0, MAX_LINHAS_PNEUS);
}

/** Uma linha de `comparar_pilotos_parecidos()` (só agregados; os do grupo a null com menos de
 *  20 pilotos). */
export type LinhaParecidos = {
  jogo: string; pista: string;
  /** null sem a migração 20261220056000 (o grupo ainda junta os carros todos). */
  carro: string | null; condicao: string; nivel: string; minhaMelhorMs: number;
  pilotos: number | null; medianaMs: number | null; p25Ms: number | null; p75Ms: number | null;
};

/** Em que quarto do grupo fica a melhor volta do piloto (1 = o quarto mais rápido), pelos
 *  quartis do grupo; null sem grupo. A função da base de dados não dá a posição exata (deixava
 *  reconstruir os tempos dos outros mudando a própria volta). */
export function quarto(l: LinhaParecidos): 1 | 2 | 3 | 4 | null {
  if (l.p25Ms === null || l.medianaMs === null || l.p75Ms === null) return null;
  return l.minhaMelhorMs <= l.p25Ms ? 1 : l.minhaMelhorMs <= l.medianaMs ? 2 : l.minhaMelhorMs <= l.p75Ms ? 3 : 4;
}

/** Mínimo de pilotos no grupo (o mesmo da função da base de dados). */
export const MIN_PILOTOS_PARECIDOS = 20;

/** Lê o que a função devolve, sem confiar: uma linha estranha sai; um grupo com menos de 20
 *  ou com algum agregado em falta fica sem agregados (nunca meio grupo). */
export function lerParecidos(data: unknown): LinhaParecidos[] {
  if (!Array.isArray(data)) return [];
  const tempo = (x: unknown) => (typeof x === "number" && Number.isInteger(x) && x > 0 && x <= 3_600_000 ? x : null);
  const texto = (x: unknown) => (typeof x === "string" && x.length > 0 && x.length <= 60 ? x : null);
  const out: LinhaParecidos[] = [];
  for (const r of data) {
    if (!r || typeof r !== "object") continue;
    const o = r as Record<string, unknown>;
    const jogo = texto(o.jogo), pista = texto(o.pista), condicao = texto(o.condicao), nivel = texto(o.nivel);
    const minha = tempo(o.minha_melhor_ms);
    if (!jogo || !pista || !condicao || !nivel || minha === null) continue;
    const n = typeof o.pilotos === "number" && Number.isInteger(o.pilotos) && o.pilotos >= MIN_PILOTOS_PARECIDOS ? o.pilotos : null;
    const med = tempo(o.mediana_ms), q1 = tempo(o.p25_ms), q3 = tempo(o.p75_ms);
    // Quartis por ordem (q1 ≤ mediana ≤ q3); senão o grupo não se mostra.
    const completo = n !== null && med !== null && q1 !== null && q3 !== null && q1 <= med && med <= q3;
    out.push({
      jogo, pista, carro: texto(o.carro), condicao, nivel, minhaMelhorMs: minha,
      pilotos: completo ? n : null, medianaMs: completo ? med : null, p25Ms: completo ? q1 : null,
      p75Ms: completo ? q3 : null,
    });
  }
  return out;
}
