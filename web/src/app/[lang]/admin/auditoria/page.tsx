import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { HTML_LANG, hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirSuperAdmin } from "@/lib/admin";
import { ACOES, AREAS, argumentos, consulta, lerFiltros, mudancas } from "@/lib/admin-auditoria";
import { Cartao } from "../../_painel/blocos";

// Super Admin → Auditoria (PLANO §7E, Segurança): cada alteração feita no Super Admin, só
// leitura. A base de dados regista (triggers) e só deixa ler ao Super Admin com 2FA
// (admin_auditoria_lista); aqui só se mostra.
export const metadata: Metadata = { robots: { index: false, follow: false } };

const POR_PAGINA = 50;

type Linha = {
  id: number; feito_em: string; feito_por_nome: string | null; pelo_servidor: boolean; acao: string; area: string;
  alvo: string | null; antes: unknown; depois: unknown; contas: number;
};

export default async function Auditoria({ params, searchParams }: PageProps<"/[lang]/admin/auditoria">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const d = await getDictionary(lang);
  const t = d.adminAuditoria;
  const f = lerFiltros(await searchParams);
  const { data, error } = await supabase.rpc("admin_auditoria_lista", argumentos(f, POR_PAGINA + 1));
  const todas = (data ?? []) as Linha[];
  const linhas = todas.slice(0, POR_PAGINA);
  const haMais = todas.length > POR_PAGINA;
  const quando = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "short", timeStyle: "medium", timeZone: "UTC" });
  const base = `/${lang}/admin/auditoria`;
  const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-2";
  const nomeArea = (a: string) => (t.areas as Record<string, string>)[a] ?? a;
  const nomeAcao = (a: string) => (t.acoes as Record<string, string>)[a] ?? a;
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="max-w-[70ch] text-texto-2">{t.intro}</p>

      <Cartao titulo={t.filtros} idTitulo="filtros">
        <form method="get" action={base} className="flex flex-wrap items-end gap-3">
          <label className="flex flex-col gap-1">
            <span className="text-sm text-texto-3">{t.area}</span>
            <select name="area" defaultValue={f.area ?? ""} className={campo}>
              <option value="">{t.todas}</option>
              {AREAS.map((a) => <option key={a} value={a}>{nomeArea(a)}</option>)}
            </select>
          </label>
          <label className="flex flex-col gap-1">
            <span className="text-sm text-texto-3">{t.acao}</span>
            <select name="acao" defaultValue={f.acao ?? ""} className={campo}>
              <option value="">{t.todas}</option>
              {ACOES.map((a) => <option key={a} value={a}>{nomeAcao(a)}</option>)}
            </select>
          </label>
          <label className="flex flex-col gap-1">
            <span className="text-sm text-texto-3">{t.desde}</span>
            <input type="date" name="desde" defaultValue={f.desde ?? ""} className={campo} />
          </label>
          <label className="flex flex-col gap-1">
            <span className="text-sm text-texto-3">{t.ate}</span>
            <input type="date" name="ate" defaultValue={f.ate ?? ""} className={campo} />
          </label>
          <label className="flex min-h-11 items-center gap-2">
            <input type="checkbox" name="meu" value="1" defaultChecked={f.soMeu} className="size-5" />
            <span>{t.soMeu}</span>
          </label>
          <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">{t.aplicar}</button>
          {consulta(f) && <Link href={base} className="inline-flex min-h-11 items-center underline">{t.limpar}</Link>}
        </form>
      </Cartao>

      {error && <p role="alert" className="text-vermelho-dado">{t.erro}</p>}
      {!error && linhas.length === 0 && <p>{t.vazio}</p>}
      {linhas.length > 0 && (
        <Cartao>
          <div className="relative overflow-x-auto" tabIndex={0} role="region" aria-labelledby="titulo">
            <table className="w-full text-left text-sm" aria-labelledby="titulo">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">{t.quando}</th>
                  <th scope="col" className="p-2">{t.quem}</th>
                  <th scope="col" className="p-2">{t.oQue}</th>
                  <th scope="col" className="p-2">{t.mudou}</th>
                </tr>
              </thead>
              <tbody>
                {linhas.map((l) => {
                  const m = mudancas(l.antes, l.depois);
                  return (
                    <tr key={l.id} className="border-b border-linha align-top">
                      <td className="p-2 whitespace-nowrap tabular-nums">
                        <time dateTime={l.feito_em}>{quando.format(new Date(l.feito_em))}</time>
                      </td>
                      <td className="p-2">{l.pelo_servidor ? t.servidor : l.feito_por_nome ?? t.contaApagada}</td>
                      <td className="p-2">
                        <span className="font-semibold">{nomeAcao(l.acao)}</span> · {nomeArea(l.area)}
                        {l.alvo && <> · <span className="tabular-nums">{l.alvo}</span></>}
                        {l.contas > 0 && <span className="block text-texto-3">{t.contas.replace("{n}", String(l.contas))}</span>}
                      </td>
                      <td className="p-2">
                        {m.length === 0 ? (
                          <span className="text-texto-3">{t.semDetalhe}</span>
                        ) : (
                          <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1">
                            {m.map((x) => (
                              <div key={x.campo} className="contents">
                                <dt className="text-texto-3">{x.campo}</dt>
                                <dd className="break-words">
                                  <span className="sr-only">{t.antes}: </span><span className="text-texto-2 line-through decoration-texto-3">{x.antes}</span>
                                  <span aria-hidden> → </span>
                                  <span className="sr-only">, {t.depois}: </span><span>{x.depois}</span>
                                </dd>
                              </div>
                            ))}
                          </dl>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </Cartao>
      )}
      <nav aria-label={t.registo} className="flex flex-wrap gap-4">
        {f.antesDe && <Link href={`${base}${consulta(f, { antesDe: null })}`} className="inline-flex min-h-11 items-center underline">{t.inicio}</Link>}
        {haMais && (
          <Link href={`${base}${consulta(f, { antesDe: linhas[linhas.length - 1].id })}`} className="inline-flex min-h-11 items-center underline">
            {t.mais}
          </Link>
        )}
      </nav>
    </div>
  );
}
