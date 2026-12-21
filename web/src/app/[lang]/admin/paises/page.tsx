import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { FUSO, hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirSuperAdmin } from "@/lib/admin";
import { ESTADOS_PAIS } from "@/lib/admin-paises-utilizadores";
import { Cartao } from "../../_painel/blocos";
import { guardarNotas, mudarEstado } from "./acoes";

// Super Admin → Países (PLANO §4.21 "Abrir países no Super Admin"): todos os países com o
// estado, a língua por defeito, a moeda, quantos esperam e as notas fiscais; mudar o estado à
// mão (país a país fora da UE, ou a zona inteira). Os países nunca abrem sozinhos.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Pais = {
  code: string; nome: string; zona: string; zona_nome: string; ue: boolean; estado: string;
  lingua: string; lingua_nome: string | null; lingua_estado: string | null; moeda: string;
  a_espera: number; por_avisar: number; notas_fiscais: string | null; aberto_em: string | null;
};
type Mudanca = { alvo: string; estado: string; paises: string[]; feito_em: string; feito_por_nome: string | null };

const COR_ESTADO: Record<string, string> = {
  aberto: "border-verde text-verde",
  espera: "border-cobre text-cobre",
  fechado: "border-linha-forte text-texto-3",
};

export default async function Paises({ params, searchParams }: PageProps<"/[lang]/admin/paises">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const t = (await getDictionary(lang)).admin.paises;
  const q = await searchParams;
  const [{ data, error }, { data: dh, error: eh }] = await Promise.all([
    supabase.rpc("admin_paises"),
    supabase.rpc("admin_paises_historico", { p_limite: 20 }),
  ]);
  const paises = (data ?? []) as Pais[];
  const historico = (dh ?? []) as Mudanca[];
  const zonas = [...new Map(paises.map((p) => [p.zona, p.zona_nome])).entries()];
  const erro = typeof q.erro === "string" && Object.hasOwn(t.erros, q.erro) ? t.erros[q.erro as keyof typeof t.erros] : null;
  const ok = typeof q.ok === "string" && Object.hasOwn(t.ok, q.ok) ? t.ok[q.ok as keyof typeof t.ok] : null;
  const loc = HTML_LANG[lang];
  const quando = new Intl.DateTimeFormat(loc, { dateStyle: "short", timeStyle: "short", timeZone: FUSO[lang] });
  const num = new Intl.NumberFormat(loc);
  const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";
  const botao = "min-h-11 cursor-pointer rounded-lg border border-linha-forte px-4 hover:bg-superficie-2";
  const total = (e: string) => paises.filter((p) => p.estado === e).length;

  // Formulário de mudança de estado (país ou zona). Abrir pede a confirmação da lista.
  const formEstado = (alvo: string, nome: string, atual: string | null) => (
    <form action={mudarEstado} className="flex flex-wrap items-end gap-2">
      <input type="hidden" name="lang" value={lang} />
      <input type="hidden" name="alvo" value={alvo} />
      <label className="flex flex-col gap-1">
        <span className="text-sm text-texto-3">{t.novoEstado.replace("{nome}", nome)}</span>
        <select name="estado" defaultValue={atual ?? "fechado"} className={campo}>
          {ESTADOS_PAIS.map((e) => <option key={e} value={e}>{t.estados[e]}</option>)}
        </select>
      </label>
      <label className="flex max-w-md items-start gap-2 text-sm text-texto-2">
        <input type="checkbox" name="confirmo" value="1" className="mt-1 size-5 shrink-0" />
        <span>{t.confirmar}</span>
      </label>
      <button type="submit" className={botao}>{t.guardar}</button>
    </form>
  );

  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="text-texto-2">{t.intro}</p>
      {erro && <p role="alert" className="text-vermelho-dado">{erro}</p>}
      {ok && <p role="status" className="rounded-cartao border border-linha bg-superficie p-3">{ok}</p>}
      {error ? (
        <p role="alert" className="text-vermelho-dado">{t.erros.geral}</p>
      ) : (
        <>
          <dl className="grid grid-cols-2 gap-2 sm:grid-cols-4">
            {[...ESTADOS_PAIS.map((e) => [t.estados[e], total(e)] as const),
              [t.aEspera, paises.reduce((s, p) => s + Number(p.a_espera), 0)] as const].map(([r, v]) => (
              <div key={r} className="rounded-cartao border border-linha bg-superficie p-3">
                <dt className="text-sm text-texto-3">{r}</dt>
                <dd className="font-titulo text-3xl font-bold tabular-nums">{num.format(v)}</dd>
              </div>
            ))}
          </dl>

          {zonas.map(([zona, zonaNome]) => {
            const lista = paises.filter((p) => p.zona === zona);
            const estados = new Set(lista.map((p) => p.estado));
            const eUe = lista.some((p) => p.ue);
            return (
              <section key={zona} aria-labelledby={`zona-${zona}`} className="flex flex-col gap-3">
                <h2 id={`zona-${zona}`} className="font-titulo text-2xl font-bold">{zonaNome}</h2>
                <Cartao>
                  <div className="flex flex-col gap-2">
                    <h3 className="font-semibold">{t.zonaInteira}</h3>
                    {eUe && <p className="text-sm text-texto-2">{t.zonaUe}</p>}
                    {formEstado(zona, zonaNome, estados.size === 1 ? [...estados][0] : null)}
                  </div>
                </Cartao>
                <Cartao>
                  <ul className="flex flex-col divide-y divide-linha">
                    {lista.map((p) => (
                      <li key={p.code} className="flex flex-col gap-3 py-3">
                        <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
                          <span className="font-semibold">
                            {p.nome} <span className="font-normal text-texto-3">{p.code}{p.ue && ` · ${t.ue}`}</span>
                          </span>
                          <span className={`rounded-full border px-2 text-sm ${COR_ESTADO[p.estado] ?? ""}`}>
                            {t.estados[p.estado as keyof typeof t.estados] ?? p.estado}
                          </span>
                        </div>
                        <dl className="grid grid-cols-1 gap-x-6 gap-y-1 text-sm sm:grid-cols-3">
                          <div className="flex gap-2">
                            <dt className="text-texto-3">{t.colunas.lingua}</dt>
                            <dd lang={p.lingua}>
                              {p.lingua_nome ?? p.lingua}
                              {p.lingua_estado && p.lingua_estado !== "ativa" && (
                                <span className="text-cobre"> ({t.linguaEstados[p.lingua_estado as keyof typeof t.linguaEstados] ?? p.lingua_estado})</span>
                              )}
                            </dd>
                          </div>
                          <div className="flex gap-2"><dt className="text-texto-3">{t.colunas.moeda}</dt><dd>{p.moeda}</dd></div>
                          <div className="flex gap-2">
                            <dt className="text-texto-3">{t.colunas.aEspera}</dt>
                            <dd className="tabular-nums">
                              {num.format(Number(p.a_espera))}
                              {Number(p.por_avisar) > 0 && <> · {t.porAvisar.replace("{n}", num.format(Number(p.por_avisar)))}</>}
                            </dd>
                          </div>
                        </dl>
                        <div className="text-sm">
                          <span className="text-texto-3">{t.colunas.notas}: </span>
                          <span className="whitespace-pre-line">{p.notas_fiscais ?? t.semNotas}</span>
                        </div>
                        <div className="flex flex-col gap-3">
                          {p.ue ? <p className="text-sm text-texto-3">{t.soZona}</p> : formEstado(p.code, p.nome, p.estado)}
                          <details>
                            <summary className="inline-flex min-h-11 cursor-pointer items-center underline">{t.editarNotas}</summary>
                            <form action={guardarNotas} className="mt-2 flex flex-col gap-2">
                              <input type="hidden" name="lang" value={lang} />
                              <input type="hidden" name="code" value={p.code} />
                              <label className="flex flex-col gap-1">
                                <span className="text-sm text-texto-3">{t.notas.replace("{nome}", p.nome)}</span>
                                <textarea name="notas" maxLength={2000} rows={3} defaultValue={p.notas_fiscais ?? ""}
                                  className="rounded-lg border border-linha-forte bg-fundo p-3" />
                              </label>
                              <span className="text-sm text-texto-3">{t.notasAjuda}</span>
                              <button type="submit" className={`${botao} self-start`}>{t.guardarNotas}</button>
                            </form>
                          </details>
                        </div>
                      </li>
                    ))}
                  </ul>
                </Cartao>
              </section>
            );
          })}
        </>
      )}

      <section aria-labelledby="historico" className="flex flex-col gap-3">
        <h2 id="historico" className="font-titulo text-2xl font-bold">{t.historico}</h2>
        {eh ? (
          <p role="alert" className="text-vermelho-dado">{t.erros.geral}</p>
        ) : historico.length === 0 ? (
          <p className="text-texto-2">{t.semHistorico}</p>
        ) : (
          <Cartao>
            <ul className="flex flex-col divide-y divide-linha text-sm">
              {historico.map((h, i) => (
                <li key={i} className="flex flex-wrap justify-between gap-2 py-2">
                  <span>
                    <strong>{h.alvo}</strong> → {t.estados[h.estado as keyof typeof t.estados] ?? h.estado}
                    <span className="text-texto-3"> ({h.paises.join(", ")})</span>
                  </span>
                  <span className="text-texto-3">
                    {quando.format(new Date(h.feito_em))}
                    {h.feito_por_nome && <> · {t.por.replace("{quem}", h.feito_por_nome)}</>}
                  </span>
                </li>
              ))}
            </ul>
          </Cartao>
        )}
      </section>
    </div>
  );
}
