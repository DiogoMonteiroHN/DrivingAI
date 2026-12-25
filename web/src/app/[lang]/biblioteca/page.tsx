import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { CONDICOES, lerFiltros, lerNivel, ORDENS, TIPOS } from "@/lib/biblioteca";
import { nomeCarro } from "@/lib/carros";
import { pistasF1, rotuloPista } from "@/lib/pistas";
import { sessaoDoPedido } from "@/lib/conta";
import { ondeEntrar, type Sessao } from "@/lib/segundo-passo";
import { criarClienteAnonimo } from "@/lib/supabase-cliente";
import { tempoVolta } from "@/lib/tempos";

// Biblioteca de setups da comunidade (passo 2.8, PLANO §4.12): página pública, sem conta.
// O autor aparece só pelo nome público; o tempo vem sempre da volta ligada.
type Linha = {
  id: string; autor: string; carro?: string; pista: string; condicao: string; temperatura_pista: number | null;
  tipo: string; tempo_ms: number | null; avaliacao_media: number | string; avaliacoes: number; copias: number;
  /** Só com a migração 20261220022000: de onde vem a temperatura e a licença do autor (se pública). */
  temperatura_origem?: string | null; autor_licenca?: string | null;
};

export async function generateMetadata({ params }: PageProps<"/[lang]/biblioteca">): Promise<Metadata> {
  const { lang } = await params;
  if (!hasLocale(lang)) return {};
  const d = await getDictionary(lang);
  return { title: d.biblioteca.titulo, description: d.biblioteca.intro };
}

export default async function Biblioteca({ params, searchParams }: PageProps<"/[lang]/biblioteca">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.biblioteca;
  const q = await searchParams;
  const f = lerFiltros(q);
  const supabase = criarClienteAnonimo();
  // "Do meu nível": o nível da licença de quem está a ver (só com sessão iniciada).
  // "sem-conta" / "sem-licenca": o filtro não se aplica e a página diz porquê.
  let nivel: string | null = null;
  let semNivel: "sem-conta" | "sem-licenca" | null = null;
  let sessao: Sessao | null = null;
  if (f.meuNivel && supabase) {
    sessao = await sessaoDoPedido();
    if (!sessao || sessao.falta) semNivel = "sem-conta";
    else {
      const { data: lic } = await sessao.supabase.from("licenses").select("nivel").eq("user_id", sessao.user.id).maybeSingle();
      nivel = lerNivel((lic as { nivel?: unknown } | null)?.nivel);
      if (!nivel) semNivel = "sem-licenca";
    }
  }
  const { data, error } = supabase
    ? await supabase.rpc("biblioteca_setups", {
      p_jogo: "f1-25", p_pista: f.pista, p_condicao: f.condicao, p_tipo: f.tipo, p_ordem: f.ordem, p_limite: 50,
      // Só com intervalo (sem ele a chamada é a mesma de antes da migração 20261220022000).
      ...(f.tmin !== null || f.tmax !== null ? { p_temp_min: f.tmin, p_temp_max: f.tmax } : {}),
      // Só com o filtro do nível (precisa da migração 20261220034000).
      ...(nivel ? { p_nivel: nivel } : {}),
    })
    : { data: null, error: true };
  const linhas = (data ?? []) as Linha[];
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const sep = SEP_DECIMAL[lang];
  const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";
  const pistaAtual = f.pista ? f.pista.slice("pista:".length) : "";
  const niveis = d.conta.licenca.niveis as Record<string, string>;
  return (
    <main className="mx-auto flex w-full max-w-6xl flex-col gap-5 p-6">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="text-texto-2">{t.intro}</p>
      <div className="flex flex-wrap gap-x-6 gap-y-2">
        <Link href={`/${lang}/biblioteca/voltas`} className="w-fit underline">{t.verVoltas}</Link>
        <Link href={`/${lang}/biblioteca/ficheiro`} className="w-fit underline">{t.ficheiro.link}</Link>
      </div>
      {q.retirado === "1" && <p role="status" className="text-verde">{t.retirado}</p>}
      <form method="get" className="flex flex-wrap items-end gap-3">
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{t.pista}</span>
          <select name="pista" defaultValue={pistaAtual} className={campo}>
            <option value="">{t.todas}</option>
            {pistasF1(lang).map((p) => <option key={p.id} value={p.id}>{p.nome}</option>)}
          </select>
        </label>
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{t.condicao}</span>
          <select name="condicao" defaultValue={f.condicao ?? ""} className={campo}>
            <option value="">{t.todas}</option>
            {CONDICOES.map((c) => <option key={c} value={c}>{condicoes[c]}</option>)}
          </select>
        </label>
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{t.tipo}</span>
          <select name="tipo" defaultValue={f.tipo ?? ""} className={campo}>
            <option value="">{t.todas}</option>
            {TIPOS.map((c) => <option key={c} value={c}>{t.tipos[c]}</option>)}
          </select>
        </label>
        <fieldset className="flex flex-col gap-1">
          <legend className="text-sm text-texto-3">{t.temperaturaFiltro}</legend>
          <div className="flex items-center gap-2">
            <label className="flex items-center gap-1">
              <span className="text-sm">{t.de}</span>
              <input type="number" name="tmin" min={-10} max={70} step={1} defaultValue={f.tmin ?? ""} className={`${campo} w-20`} />
            </label>
            <label className="flex items-center gap-1">
              <span className="text-sm">{t.ate}</span>
              <input type="number" name="tmax" min={-10} max={70} step={1} defaultValue={f.tmax ?? ""} className={`${campo} w-20`} />
            </label>
          </div>
        </fieldset>
        <label className="flex min-h-11 items-center gap-2 self-end">
          <input type="checkbox" name="nivel" value="meu" defaultChecked={f.meuNivel} className="size-5" />
          <span>{t.meuNivel}</span>
        </label>
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{t.ordem}</span>
          <select name="ordem" defaultValue={f.ordem} className={campo}>
            {ORDENS.map((o) => <option key={o} value={o}>{t.ordens[o]}</option>)}
          </select>
        </label>
        <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">{t.filtrar}</button>
      </form>
      {nivel && <p className="text-sm text-texto-3">{t.meuNivelNota.replace("{nivel}", niveis[nivel] ?? nivel)}</p>}
      {semNivel === "sem-conta" && (
        <p role="status" className="border-l-4 border-cobre p-3">
          {t.meuNivelSemConta} <Link href={ondeEntrar(lang, sessao, `/${lang}/biblioteca`)} className="underline">{t.meuNivelEntrar}</Link>
        </p>
      )}
      {semNivel === "sem-licenca" && <p role="status" className="border-l-4 border-cobre p-3">{t.meuNivelSemLicenca}</p>}
      {error && <p role="alert" className="text-vermelho-dado">{d.conta.indisponivel}</p>}
      {error ? null : linhas.length === 0 ? (
        <p className="text-texto-2">{t.vazio}</p>
      ) : (
        <div className="overflow-x-auto rounded-cartao border border-linha bg-superficie p-4 shadow-cartao" tabIndex={0} role="region" aria-labelledby="titulo">
          <table className="w-full text-left text-sm">
            <thead>
              <tr className="border-b border-linha-forte">
                <th scope="col" className="p-2">{t.pista}</th>
                <th scope="col" className="p-2">{t.condicao}</th>
                <th scope="col" className="p-2">{t.tipo}</th>
                <th scope="col" className="p-2 text-right">{t.temperaturaFiltro}</th>
                <th scope="col" className="p-2 text-right">{t.tempo}</th>
                <th scope="col" className="p-2">{t.autor}</th>
                <th scope="col" className="p-2">{t.licenca}</th>
                <th scope="col" className="p-2 text-right">{t.avaliacao}</th>
                <th scope="col" className="p-2 text-right">{t.copias}</th>
              </tr>
            </thead>
            <tbody>
              {linhas.map((l) => (
                <tr key={l.id} className="border-b border-linha">
                  <th scope="row" className="p-2 font-normal">
                    <Link href={`/${lang}/biblioteca/${l.id}`} className="underline">{rotuloPista(l.pista, d.conta.sessoes.pistaId, lang)}</Link>
                    {/* Só as categorias conhecidas: o carro é texto da app e a página é pública. */}
                    {l.carro && nomeCarro(l.carro, lang) && <span className="text-texto-3"> · {nomeCarro(l.carro, lang)}</span>}
                  </th>
                  <td className="p-2">{condicoes[l.condicao] ?? l.condicao}</td>
                  <td className="p-2">{t.tipos[l.tipo as keyof typeof t.tipos] ?? l.tipo}</td>
                  <td className="p-2 text-right tabular-nums">
                    {l.temperatura_pista !== null ? `${t.temperaturaCurta.replace("{t}", String(l.temperatura_pista))}${l.temperatura_origem === "piloto" ? "*" : ""}` : "—"}
                  </td>
                  <td className="p-2 text-right tabular-nums">{l.tempo_ms ? tempoVolta(l.tempo_ms, sep) : t.semTempo}</td>
                  <td className="p-2">{l.autor}</td>
                  <td className="p-2">{l.autor_licenca && Object.hasOwn(niveis, l.autor_licenca) ? niveis[l.autor_licenca] : "—"}</td>
                  <td className="p-2 text-right tabular-nums">
                    {l.avaliacoes > 0 ? Number(l.avaliacao_media).toFixed(1).replace(".", sep) : "—"}
                  </td>
                  <td className="p-2 text-right tabular-nums">{l.copias}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {linhas.some((l) => l.temperatura_origem === "piloto") && <p className="mt-2 text-sm text-texto-3">{t.notaTemperatura}</p>}
        </div>
      )}
    </main>
  );
}
