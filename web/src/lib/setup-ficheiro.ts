// Setups em ficheiro .json (passo 2.8). Formato documentado em docs/formatos/setup-json.md.
//
// O F1 25 não lê ficheiros de setup externos: o ficheiro serve para guardar, partilhar e ver
// lado a lado; o piloto mete os valores à mão no jogo. Aqui só se monta o ficheiro e se faz a
// primeira triagem de um ficheiro vindo de fora (tamanho e JSON); quem decide se um ficheiro
// serve é o servidor (`setup_ficheiro_ler` na base de dados, que recusa o resto).

import { CONDICOES, TIPOS } from "./biblioteca.ts";

export const FORMATO = "lapsmate-setup";
export const VERSAO = 1;
/** Tamanho máximo de um ficheiro (bytes), igual ao da base de dados. */
export const TAMANHO_MAX = 16384;

export type Valor = number | boolean | Record<string, number | boolean>;

export type FicheiroSetup = {
  formato: typeof FORMATO;
  versao: typeof VERSAO;
  jogo: string;
  carro: string;
  pista: string;
  condicao: (typeof CONDICOES)[number];
  tipo: (typeof TIPOS)[number] | null;
  temperatura_pista: number | null;
  valores: Record<string, Valor>;
};

/** O ficheiro de um setup, com as chaves por esta ordem (as do formato, versão 1). */
export function ficheiroDoSetup(s: {
  jogo: string; carro: string; pista: string; condicao: string; tipo?: string | null;
  temperatura_pista?: number | null; valores: unknown;
}): FicheiroSetup | null {
  const condicao = (CONDICOES as readonly string[]).includes(s.condicao) ? (s.condicao as FicheiroSetup["condicao"]) : null;
  const tipo = s.tipo && (TIPOS as readonly string[]).includes(s.tipo) ? (s.tipo as FicheiroSetup["tipo"]) : null;
  const valores = s.valores;
  if (!condicao || !valores || typeof valores !== "object" || Array.isArray(valores)) return null;
  const t = s.temperatura_pista;
  return {
    formato: FORMATO,
    versao: VERSAO,
    jogo: s.jogo,
    carro: s.carro,
    pista: s.pista,
    condicao,
    tipo,
    temperatura_pista: typeof t === "number" && Number.isInteger(t) ? t : null,
    valores: valores as Record<string, Valor>,
  };
}

/** O texto do ficheiro (JSON legível, com nova linha no fim). */
export function textoDoFicheiro(f: FicheiroSetup): string {
  return `${JSON.stringify(f, null, 2)}\n`;
}

/** Se um ficheiro de uma volta se pode voltar a importar: só F1 25, com a pista da app e o F1 de
 *  2026 (`setup_ficheiro_ler` recusa a F2 e as outras categorias: não há regras para elas). */
export function importavel(s: { jogo: string; carro: string; pista: string }): boolean {
  return s.jogo === "f1-25" && s.carro === "f1" && /^pista:(0|[1-9][0-9]{0,2})$/.test(s.pista);
}

/** Se a biblioteca oferece o ficheiro deste setup: no F1 25, só o que o servidor volta a aceitar
 *  (um ficheiro da F2 não se podia importar nem comparar); nos outros jogos, como sempre. */
export function descarregavel(s: { jogo: string; carro: string; pista: string }): boolean {
  return s.jogo !== "f1-25" || importavel(s);
}

/** Nome do ficheiro: só letras, números e hífenes (ex.: lapsmate-setup-f1-25-pista-9-seco.json). */
export function nomeDoFicheiro(f: Pick<FicheiroSetup, "jogo" | "pista" | "condicao">, extra?: string): string {
  const limpo = (x: string) =>
    x.normalize("NFKD").replace(/\p{M}+/gu, "").replace(/[^A-Za-z0-9]+/g, "-").replace(/^-+|-+$/g, "").toLowerCase().slice(0, 40);
  const partes = [FORMATO, f.jogo, f.pista, f.condicao, extra ?? ""].map(limpo).filter(Boolean);
  return `${partes.join("-")}.json`;
}

export type Triagem = { ok: true; json: unknown } | { ok: false; erro: "vazio" | "grande" | "json" | "sto" };

/**
 * Se o nome é de um ficheiro de setup do iRacing (.sto). O formato .sto é do iRacing e não
 * está documentado publicamente (só a telemetria do SDK oficial o está): não se lê nem se faz
 * engenharia inversa dele. Recusa-se com uma mensagem própria, para o piloto perceber porquê.
 */
export function ehSto(nome: unknown): boolean {
  return typeof nome === "string" && /\.sto\s*$/i.test(nome);
}

/** Primeira triagem de um ficheiro vindo de fora (no servidor do site, antes da base de dados). */
export async function triarFicheiro(f: unknown): Promise<Triagem> {
  if (!f || typeof f !== "object" || !("size" in f) || !("arrayBuffer" in f)) return { ok: false, erro: "vazio" };
  if ("name" in f && ehSto(f.name)) return { ok: false, erro: "sto" };
  const ficheiro = f as Blob;
  if (ficheiro.size === 0) return { ok: false, erro: "vazio" };
  if (ficheiro.size > TAMANHO_MAX) return { ok: false, erro: "grande" };
  const bytes = new Uint8Array(await ficheiro.arrayBuffer());
  return triarTexto(bytes);
}

/** Triagem dos bytes: tamanho, UTF-8 e JSON. */
export function triarTexto(bytes: Uint8Array): Triagem {
  if (bytes.length === 0) return { ok: false, erro: "vazio" };
  if (bytes.length > TAMANHO_MAX) return { ok: false, erro: "grande" };
  let texto: string;
  try {
    texto = new TextDecoder("utf-8", { fatal: true, ignoreBOM: false }).decode(bytes);
  } catch {
    return { ok: false, erro: "json" };
  }
  try {
    return { ok: true, json: JSON.parse(texto) };
  } catch {
    return { ok: false, erro: "json" };
  }
}

export type Linha = { chave: string; sub: string | null; a: number | boolean | null; b: number | boolean | null; diferente: boolean };

/** Valores de dois setups lado a lado: as chaves de A pela ordem, depois as que só B tem. */
export function ladoALado(a: unknown, b: unknown): Linha[] {
  const plano = (v: unknown): Map<string, number | boolean> => {
    const m = new Map<string, number | boolean>();
    if (!v || typeof v !== "object" || Array.isArray(v)) return m;
    for (const [k, x] of Object.entries(v as Record<string, unknown>)) {
      if (typeof x === "number" || typeof x === "boolean") m.set(k, x);
      else if (x && typeof x === "object" && !Array.isArray(x)) {
        for (const [k2, y] of Object.entries(x as Record<string, unknown>)) {
          if (typeof y === "number" || typeof y === "boolean") m.set(`${k}\u0000${k2}`, y);
        }
      }
    }
    return m;
  };
  const ma = plano(a);
  const mb = plano(b);
  const chaves = [...ma.keys(), ...[...mb.keys()].filter((k) => !ma.has(k))];
  return chaves.map((k) => {
    const [chave, sub] = k.split("\u0000");
    const va = ma.has(k) ? (ma.get(k) as number | boolean) : null;
    const vb = mb.has(k) ? (mb.get(k) as number | boolean) : null;
    return { chave, sub: sub ?? null, a: va, b: vb, diferente: va !== vb };
  });
}

/** Códigos de erro do servidor para a mensagem a mostrar. */
export function erroDoServidor(code: string | undefined): "formato" | "jogo" | "regras" | "limite" | "erro" {
  // SF001 e os erros do Postgres a ler um JSON que ele não aceita (\u0000, metade de um par UTF-16).
  if (code === "SF001" || code === "22P05" || code === "22P02" || code === "22023") return "formato";
  if (code === "SF002") return "jogo";
  if (code === "SR001") return "regras";
  if (code === "SL001") return "limite";
  return "erro";
}
