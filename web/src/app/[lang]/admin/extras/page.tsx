import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { HTML_LANG, hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirSuperAdmin } from "@/lib/admin";
import { AVISO_PCT, megas, ocupado, type EspacoExtras } from "@/lib/admin-extras";
import { Cartao } from "../../_painel/blocos";
import { mudarConcorrentes } from "./acoes";

// Super Admin → Extras da volta (docs/formatos/EXTRAS-DA-VOLTA.md): o espaço que já ocupam e o
// interruptor dos dados dos outros carros, que nasce desligado.
export const metadata: Metadata = { robots: { index: false, follow: false } };

export default async function AdminExtras({ params, searchParams }: PageProps<"/[lang]/admin/extras">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const t = (await getDictionary(lang)).adminExtras;
  const [{ data }, q] = await Promise.all([supabase.rpc("admin_extras"), searchParams]);
  const e = data as EspacoExtras | null;
  const nf = new Intl.NumberFormat(HTML_LANG[lang]);
  const mb = (b: number) => megas(b, HTML_LANG[lang]);
  const erro = q.erro === "falta" ? t.falta : q.erro === "mudar" ? t.naoMudou : null;
  const pct = e ? ocupado(e) : 0;
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="max-w-prose text-texto-2">{t.intro}</p>
      {q.ok === "mudar" && <p role="status" className="rounded-cartao border border-linha bg-superficie p-3">{t.mudou}</p>}
      {erro && <p role="alert" className="rounded-cartao border border-linha-forte bg-superficie p-3">{erro}</p>}
      {!e ? <p role="alert" className="text-vermelho-dado">{t.erro}</p> : (
        <>
          <Cartao titulo={t.espaco} idTitulo="espaco">
            <p className="font-titulo text-3xl font-bold tabular-nums">{t.valor.replace("{x}", mb(e.bytes)).replace("{y}", mb(e.teto))}</p>
            {/* A marca é o ponto em que se avisa. */}
            <div aria-hidden className="relative h-3 w-full max-w-xl overflow-hidden rounded-full bg-superficie-2">
              <div className={`h-full ${pct >= AVISO_PCT ? "bg-amarelo" : "bg-cobre"}`} style={{ width: `${Math.min(pct, 100)}%` }} />
              <span className="absolute inset-y-0 w-0.5 bg-texto" style={{ left: `${AVISO_PCT}%` }} />
            </div>
            <p className="text-sm text-texto-3">{t.folga.replace("{p}", String(AVISO_PCT))}</p>
            <dl className="flex flex-wrap gap-x-10 gap-y-2">
              {[[t.ficheiros, e.ficheiros], [t.quadros, e.quadros]].map(([nome, n]) => (
                <div key={nome}><dt className="text-sm text-texto-3">{nome}</dt><dd className="font-titulo text-2xl font-bold tabular-nums">{nf.format(Number(n))}</dd></div>
              ))}
            </dl>
          </Cartao>
          <Cartao titulo={t.concorrentes} idTitulo="concorrentes">
            <p className="max-w-prose text-texto-2">{t.explica}</p>
            <p className="font-semibold">{e.concorrentes ? t.ligado : t.desligado}</p>
            <form action={mudarConcorrentes} className="flex flex-col items-start gap-3">
              <input type="hidden" name="lang" value={lang} />
              <input type="hidden" name="ligar" value={e.concorrentes ? "0" : "1"} />
              {e.concorrentes ? <p className="max-w-prose text-sm text-texto-3">{t.aoDesligar}</p> : (
                <label className="flex min-h-11 cursor-pointer items-center gap-3">
                  <input type="checkbox" name="confirmo" value="1" required className="size-5 shrink-0" />
                  <span>{t.confirmo}</span>
                </label>
              )}
              <button type="submit" className={`min-h-11 cursor-pointer rounded-lg px-5 ${e.concorrentes ? "border border-linha-forte hover:bg-superficie-2" : "bg-botao text-white"}`}>
                {e.concorrentes ? t.desligar : t.ligar}
              </button>
            </form>
          </Cartao>
        </>
      )}
    </div>
  );
}
