import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { NOME_JOGO, type Jogo } from "@/lib/pagina-publica";
import { rotuloPista } from "@/lib/pistas";
import { Cartao } from "../../_painel/blocos";
import { guardarPaginaPublica } from "./acoes";

// Definições da página pública (passo 4.5): o piloto escolhe, item a item, o que mostra.
// Tudo desligado por defeito.
type Def = { mostrar_melhor_volta: boolean; mostrar_ultima_volta: boolean; mostrar_licenca: boolean;
  mostrar_datas: boolean; mostrar_pais: boolean; todas_pistas: boolean; pistas_visiveis: string[] };

export default async function PaginaPublica({ params, searchParams }: PageProps<"/[lang]/conta/pagina-publica">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.paginaPublica;
  const q = await searchParams;
  const conta = await exigirConta(lang, `/${lang}/conta/pagina-publica`);
  let def: Def | null = null;
  let nome: string | null = null;
  let pistas: { jogo: string; pista: string }[] = [];
  let falhou = false;
  if (conta) {
    const [a, b, c] = await Promise.all([
      conta.supabase.from("public_profile_settings")
        .select("mostrar_melhor_volta, mostrar_ultima_volta, mostrar_licenca, mostrar_datas, mostrar_pais, todas_pistas, pistas_visiveis")
        .eq("user_id", conta.user.id).maybeSingle(),
      conta.supabase.from("profiles").select("nome_publico").eq("id", conta.user.id).maybeSingle(),
      conta.supabase.rpc("minhas_pistas"),
    ]);
    falhou = !!a.error || !!c.error;
    def = (a.data as Def | null) ?? { mostrar_melhor_volta: false, mostrar_ultima_volta: false, mostrar_licenca: false,
      mostrar_datas: false, mostrar_pais: false, todas_pistas: false, pistas_visiveis: [] };
    nome = (b.data?.nome_publico as string | undefined) ?? null;
    pistas = (c.data ?? []) as { jogo: string; pista: string }[];
  }
  const caixas: [string, keyof Def, string][] = [
    ["melhor", "mostrar_melhor_volta", t.melhorVolta],
    ["ultima", "mostrar_ultima_volta", t.ultimaVolta],
    ["datas", "mostrar_datas", t.datas],
    ["licenca", "mostrar_licenca", t.licenca],
    ["pais", "mostrar_pais", t.pais],
  ];
  const visiveis = new Set(def?.pistas_visiveis ?? []);
  const unicas = [...new Map(pistas.filter((p) => p.jogo === "f1-25").map((p) => [p.pista, p])).values()]
    .map((p) => ({ ...p, nome: rotuloPista(p.pista, d.conta.sessoes.pistaId, lang, p.jogo) }))
    .sort((a, b) => a.nome.localeCompare(b.nome, HTML_LANG[lang]));
  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      {!conta ? (
        <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
      ) : falhou || !def ? (
        <p role="alert">{t.erro}</p>
      ) : (
        <>
          <p className="text-texto-2">{t.intro}</p>
          {q.guardado === "1" && <p role="status" className="text-verde">{t.guardado}</p>}
          {q.erro === "1" && <p role="alert" className="text-vermelho-dado">{t.erro}</p>}
          <form action={guardarPaginaPublica} className="flex flex-col gap-5">
            <input type="hidden" name="lang" value={lang} />
            <Cartao titulo={t.oQueMostro} idTitulo="mostro">
              <ul className="flex flex-col gap-2">
                {caixas.map(([nomeCampo, chave, rotulo]) => (
                  <li key={nomeCampo}>
                    <label className="flex min-h-11 items-center gap-3">
                      <input type="checkbox" name={nomeCampo} value="1" defaultChecked={def[chave] === true} className="size-5" />
                      <span>{rotulo}</span>
                    </label>
                  </li>
                ))}
              </ul>
              <p className="text-sm text-texto-3">{t.nunca}</p>
            </Cartao>
            <Cartao titulo={t.pistas} idTitulo="pistas">
              <p className="text-texto-2">{t.pistasTexto}</p>
              <label className="flex min-h-11 items-center gap-3">
                <input type="checkbox" name="todas" value="1" defaultChecked={def.todas_pistas} className="size-5" />
                <span>{t.todas}</span>
              </label>
              {unicas.length === 0 ? (
                <p className="text-texto-2">{t.semPistas}</p>
              ) : (
                <fieldset className="grid gap-1 sm:grid-cols-2">
                  <legend className="sr-only">{t.pistas}</legend>
                  {unicas.map((p) => (
                    <label key={p.pista} className="flex min-h-11 items-center gap-3">
                      <input type="checkbox" name="pista" value={p.pista} defaultChecked={visiveis.has(p.pista)} className="size-5" />
                      <span>{p.nome} <span className="text-texto-3">· {NOME_JOGO[p.jogo as Jogo] ?? p.jogo}</span></span>
                    </label>
                  ))}
                </fieldset>
              )}
            </Cartao>
            <button type="submit" className="min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white">{t.guardar}</button>
          </form>
          {nome && (
            <p><Link href={`/${lang}/piloto/${encodeURIComponent(nome)}`} className="underline">{t.ver}</Link></p>
          )}
        </>
      )}
    </div>
  );
}
