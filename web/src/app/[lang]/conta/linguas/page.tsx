import { notFound } from "next/navigation";
import { hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { LINGUAS_PEDIDO, nomes, PAISES_PEDIDO } from "@/lib/linguas-pedidas";
import { Cartao } from "../../_painel/blocos";
import { pedirLingua, retirarLingua } from "./acoes";

// Pedir uma língua nova (PLANO §4.32, passo 6.7): língua, país e comentário; um voto por
// língua e país. O Super Admin vê a soma em Super Admin → Línguas pedidas.
type Meu = { id: number; lingua: string; pais: string; comentario: string | null };

export default async function Linguas({ params, searchParams }: PageProps<"/[lang]/conta/linguas">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.linguas;
  const q = await searchParams;
  const conta = await exigirConta(lang, `/${lang}/conta/linguas`);
  let meus: Meu[] = [];
  if (conta) {
    const { data } = await conta.supabase
      .from("language_requests")
      .select("id, lingua, pais, comentario")
      .eq("user_id", conta.user.id)
      .order("created_at", { ascending: false });
    meus = (data ?? []) as Meu[];
  }
  const n = nomes(HTML_LANG[lang]);
  const ordenar = (a: { nome: string }, b: { nome: string }) => a.nome.localeCompare(b.nome, HTML_LANG[lang]);
  const linguas = LINGUAS_PEDIDO.map((c) => ({ c, nome: n.lingua(c) })).sort(ordenar);
  const paises = PAISES_PEDIDO.map((c) => ({ c, nome: n.pais(c) })).sort(ordenar);
  const erro = typeof q.erro === "string" && q.erro in t.erros ? t.erros[q.erro as keyof typeof t.erros] : null;
  const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";
  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="text-texto-2">{t.intro}</p>
      {!conta ? (
        <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
      ) : (
        <>
          {q.ok === "1" && <p role="status" className="rounded-cartao border border-linha bg-superficie p-3">{t.ok}</p>}
          {erro && <p role="alert" className="text-vermelho-dado">{erro}</p>}
          <Cartao>
            <form action={pedirLingua} className="flex flex-col gap-4">
              <input type="hidden" name="lang" value={lang} />
              <div className="flex flex-wrap gap-3">
                <label className="flex flex-col gap-1">
                  <span className="text-sm text-texto-3">{t.lingua}</span>
                  <select name="lingua" required defaultValue="" className={campo}>
                    <option value="" disabled>{t.escolher}</option>
                    {linguas.map((l) => <option key={l.c} value={l.c}>{l.nome}</option>)}
                  </select>
                </label>
                <label className="flex flex-col gap-1">
                  <span className="text-sm text-texto-3">{t.pais}</span>
                  <select name="pais" required defaultValue="" className={campo}>
                    <option value="" disabled>{t.escolher}</option>
                    {paises.map((p) => <option key={p.c} value={p.c}>{p.nome}</option>)}
                  </select>
                </label>
              </div>
              <label className="flex flex-col gap-1">
                <span className="text-sm text-texto-3">{t.comentario}</span>
                <textarea name="comentario" maxLength={500} rows={3} className="rounded-lg border border-linha-forte bg-fundo p-3" />
              </label>
              <button type="submit" className="min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white">{t.pedir}</button>
            </form>
          </Cartao>
          <Cartao titulo={t.meus} idTitulo="meus">
            {meus.length === 0 ? (
              <p className="text-texto-2">{t.nenhum}</p>
            ) : (
              <ul className="flex flex-col gap-2">
                {meus.map((m) => (
                  <li key={m.id} className="flex flex-wrap items-center justify-between gap-3 border-b border-linha pb-2">
                    <span>
                      {n.lingua(m.lingua)} ({n.pais(m.pais)})
                      {m.comentario && <span className="block text-sm text-texto-3">{m.comentario}</span>}
                    </span>
                    <form action={retirarLingua}>
                      <input type="hidden" name="lang" value={lang} />
                      <input type="hidden" name="id" value={m.id} />
                      <button type="submit" className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-3">{t.retirar}</button>
                    </form>
                  </li>
                ))}
              </ul>
            )}
          </Cartao>
        </>
      )}
    </div>
  );
}
