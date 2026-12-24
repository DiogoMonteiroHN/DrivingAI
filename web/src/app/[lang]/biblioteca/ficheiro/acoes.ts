"use server";

import { redirect } from "next/navigation";
import { hasLocale, type Locale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { lerTipo } from "@/lib/biblioteca";
import { exigirConta } from "@/lib/conta";
import { rotuloCarro } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { ehSto, erroDoServidor, ficheiroDoSetup, TAMANHO_MAX, textoDoFicheiro, triarFicheiro, triarTexto } from "@/lib/setup-ficheiro";

// Setups em ficheiro .json (2.8): importar um ficheiro para comparar ou partilhar. Um ficheiro
// vem de fora: aqui só se faz a triagem (tamanho, UTF-8, JSON); quem confere tudo e recusa o
// resto é a base de dados (`setup_ficheiro_ler`). Partilhar passa pela mesma função e pelas
// regras de qualquer partilha (RLS, limite de 10 em 24 h, regras do jogo).

const lingua = (dados: FormData): Locale => {
  const l = String(dados.get("lang") ?? "");
  return hasLocale(l) ? l : "pt";
};

export type Lido = {
  nome: string;
  descricao: string;
  jogo: string;
  tipo: string | null;
  verificacao: string;
  valores: unknown;
  /** O ficheiro normalizado (o que o servidor aceitou), para o partilhar sem o voltar a escolher. */
  texto: string;
};

export type ErroFicheiro = "vazio" | "grande" | "json" | "sto" | "formato" | "jogo" | "regras" | "limite" | "erro";

export type EstadoImportar =
  | { estado: "inicio" }
  | { estado: "erro"; qual: "a" | "b"; erro: ErroFicheiro }
  | { estado: "ok"; a: Lido; b: Lido | null };

type Linha = {
  jogo: string; carro: string; pista: string; condicao: string; tipo: string | null;
  temperatura_pista: number | null; valores: unknown; verificacao: string;
};

/** Nome do ficheiro escolhido, para mostrar (curto e só com carateres seguros). */
function nomeSeguro(f: unknown): string {
  const n = f && typeof f === "object" && "name" in f && typeof f.name === "string" ? f.name : "";
  return n.replace(/[^\p{L}\p{N} ._()-]/gu, "").slice(0, 60) || "—";
}

async function lerUm(
  supabase: NonNullable<Awaited<ReturnType<typeof exigirConta>>>["supabase"],
  json: unknown,
  nome: string,
  lang: Locale,
): Promise<{ ok: true; lido: Lido } | { ok: false; erro: ErroFicheiro }> {
  const { data, error } = await supabase.rpc("setup_ficheiro_ler", { p: json }).maybeSingle();
  if (error || !data) return { ok: false, erro: erroDoServidor(error?.code) };
  const r = data as Linha;
  const f = ficheiroDoSetup(r);
  if (!f) return { ok: false, erro: "formato" };
  const d = await getDictionary(lang);
  const t = d.biblioteca;
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const descricao = [
    rotuloCarro(r.carro, lang, r.jogo),
    rotuloPista(r.pista, d.conta.sessoes.pistaId, lang, r.jogo),
    condicoes[r.condicao] ?? r.condicao,
    r.tipo ? (t.tipos as Record<string, string>)[r.tipo] ?? r.tipo : null,
    r.temperatura_pista !== null ? t.temperatura.replace("{t}", String(r.temperatura_pista)) : null,
  ].filter(Boolean).join(" · ");
  return {
    ok: true,
    lido: { nome, descricao, jogo: r.jogo, tipo: r.tipo, verificacao: r.verificacao, valores: r.valores, texto: textoDoFicheiro(f) },
  };
}

/** Ler um ou dois ficheiros (o segundo é opcional, para os ver lado a lado). */
export async function importarFicheiros(_antes: EstadoImportar, dados: FormData): Promise<EstadoImportar> {
  const lang = lingua(dados);
  const conta = await exigirConta(lang, `/${lang}/biblioteca/ficheiro`);
  if (!conta) return { estado: "erro", qual: "a", erro: "erro" };
  const fa = dados.get("a");
  const fb = dados.get("b");
  const ta = await triarFicheiro(fa);
  if (!ta.ok) return { estado: "erro", qual: "a", erro: ta.erro };
  const ra = await lerUm(conta.supabase, ta.json, nomeSeguro(fa), lang);
  if (!ra.ok) return { estado: "erro", qual: "a", erro: ra.erro };
  // Segundo ficheiro: só se foi escolhido (um campo vazio chega como ficheiro de 0 bytes; um
  // .sto, mesmo vazio, dá a mensagem própria).
  if (fb && typeof fb === "object" && "size" in fb && ((fb as Blob).size > 0 || ("name" in fb && ehSto(fb.name)))) {
    const tb = await triarFicheiro(fb);
    if (!tb.ok) return { estado: "erro", qual: "b", erro: tb.erro };
    const rb = await lerUm(conta.supabase, tb.json, nomeSeguro(fb), lang);
    if (!rb.ok) return { estado: "erro", qual: "b", erro: rb.erro };
    return { estado: "ok", a: ra.lido, b: rb.lido };
  }
  return { estado: "ok", a: ra.lido, b: null };
}

/** Partilhar na biblioteca o ficheiro já lido (volta a ser conferido todo no servidor). */
export async function partilharFicheiro(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const aqui = `/${lang}/biblioteca/ficheiro`;
  const texto = dados.get("ficheiro");
  if (typeof texto !== "string") redirect(`${aqui}?erro=formato#importar`);
  const bytes = new TextEncoder().encode(texto);
  if (bytes.length > TAMANHO_MAX) redirect(`${aqui}?erro=grande#importar`);
  const t = triarTexto(bytes);
  if (!t.ok) redirect(`${aqui}?erro=${t.erro}#importar`);
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=erro#importar`);
  const { data, error } = await conta.supabase.rpc("partilhar_setup_ficheiro", {
    p: t.json,
    p_tipo: lerTipo(dados.get("tipo")),
  });
  if (error || typeof data !== "string") redirect(`${aqui}?erro=${erroDoServidor(error?.code)}#importar`);
  redirect(`/${lang}/biblioteca/${data}?partilhado=1`);
}
