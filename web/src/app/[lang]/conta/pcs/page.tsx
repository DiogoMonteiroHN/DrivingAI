import Link from "next/link";
import { notFound } from "next/navigation";
import { FUSO, hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import type { ClienteConfirmado } from "@/lib/supabase-cliente";
import { Download, Monitor, MonitorOff } from "lucide-react";
import { versaoPublicadaApp } from "@/lib/app-download";
import { COR_MODULO, TRACO } from "../../_painel/icones";
import { desligarPc } from "./acoes";

type Pc = { id: number; pais: string | null; versao_app: string | null; ligado_em: string; ligado: boolean; visto_em?: string };

/** Os PCs do piloto e se ainda estão ligados: a sessão de um PC pode ter acabado sem ele carregar em
 *  "Desligar" (docs/PC-LIGADO-COM-2FA.md). null se não se conseguiu ler. */
async function lerPcs(supabase: ClienteConfirmado): Promise<Pc[] | null> {
  const { data, error } = await supabase.rpc("meus_pcs");
  if (!error) return (data ?? []) as Pc[];
  // Só enquanto a migração 20261220061000 não estiver aplicada (a função ainda não existe): a lista de sempre.
  if (error.code !== "PGRST202") return null;
  const antiga = await supabase
    .from("app_dispositivos")
    .select("id, pais, versao_app, ligado_em")
    .order("ligado_em", { ascending: false })
    .limit(50);
  return antiga.error ? null : (antiga.data ?? []).map((pc) => ({ ...(pc as Omit<Pc, "ligado" | "visto_em">), ligado: true }));
}

// Os PCs ligados à conta (PLANO §4.35), com "Desligar" (apaga a sessão desse PC). Os que já não estão
// ligados dizem-no, e tiram-se da lista com o mesmo botão.
export default async function MeusPcs({ params, searchParams }: PageProps<"/[lang]/conta/pcs">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.pcs;
  const q = await searchParams;
  // Sessão iniciada e 2FA (a base de dados também o exige para os PCs).
  const conta = await exigirConta(lang, `/${lang}/conta/pcs`);
  const supabase = conta?.supabase ?? null;
  // A última versão publicada da app (GitHub Releases), pedida ao mesmo tempo que os PCs;
  // sem nenhuma, "em preparação".
  const appPedido = conta ? versaoPublicadaApp() : Promise.resolve(null);
  const lidos = conta ? await lerPcs(conta.supabase) : [];
  const falhou = lidos === null;
  const pcs = lidos ?? [];
  const app = await appPedido;
  const loc = HTML_LANG[lang];
  const fmtData = new Intl.DateTimeFormat(loc, {
    dateStyle: "long",
    timeStyle: "short",
    timeZone: FUSO[lang],
  });
  // Só o dia: com o PC aberto, a app só se mostra ao servidor de vez em quando.
  const fmtDia = new Intl.DateTimeFormat(loc, { dateStyle: "long", timeZone: FUSO[lang] });
  const paises = new Intl.DisplayNames([loc], { type: "region" });
  return (
    <>
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        {!supabase ? (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        ) : (
          <>
            <p className="text-lg text-texto-2">{t.texto}</p>
            <section aria-labelledby="descarregar-app" className="flex flex-wrap items-center justify-between gap-4 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao">
              <div className="flex items-center gap-3">
                <span aria-hidden className={`grid size-10 shrink-0 place-items-center rounded-full ${COR_MODULO.verde.fundo} ${COR_MODULO.verde.texto}`}>
                  <Download size={20} strokeWidth={TRACO} />
                </span>
                <div>
                  <h2 id="descarregar-app" className="font-titulo text-xl">{t.app.titulo}</h2>
                  <p className="text-sm text-texto-2">
                    {app ? t.app.versao.replace("{versao}", app.versao) : t.app.emPreparacao}
                  </p>
                </div>
              </div>
              {app ? (
                <a href={app.url} rel="noopener noreferrer"
                  className="inline-flex min-h-11 items-center gap-2 rounded-lg bg-botao px-4 font-titulo font-bold uppercase tracking-wider text-white">
                  {t.app.descarregar}
                </a>
              ) : null}
              {app ? <p className="w-full text-sm text-texto-3">{t.app.nota}</p> : null}
              <Link href={`/${lang}/primeiros-passos`} className="inline-flex min-h-11 items-center underline underline-offset-4">
                {d.footer.primeirosPassos}
              </Link>
            </section>
            <p role="status" className="text-texto-2">
              {q.desligado ? t.desligado : q.tirado ? t.tirado : q.erro ? t.erro : ""}
            </p>
            {falhou ? (
              <p role="alert">{t.erroLista}</p>
            ) : pcs.length === 0 ? (
              <p>{t.nenhum}</p>
            ) : (
              <ul className="flex flex-col divide-y divide-linha rounded-cartao border border-linha bg-superficie shadow-cartao">
                {pcs.map((pc) => {
                  const quando = fmtData.format(new Date(pc.ligado_em));
                  const onde = [pc.pais ? paises.of(pc.pais) : null, pc.versao_app ? `LapsMate ${pc.versao_app}` : null]
                    .filter(Boolean)
                    .join(" · ");
                  return (
                  <li key={pc.id} className="flex flex-wrap items-center justify-between gap-3 p-4">
                    <div className="flex items-center gap-3">
                      <span aria-hidden className={`grid size-10 shrink-0 place-items-center rounded-full ${pc.ligado ? `${COR_MODULO.verde.fundo} ${COR_MODULO.verde.texto}` : "bg-superficie-2 text-texto-3"}`}>
                        {pc.ligado ? <Monitor size={20} strokeWidth={TRACO} /> : <MonitorOff size={20} strokeWidth={TRACO} />}
                      </span>
                      <div>
                      <p className={`font-titulo text-xl ${pc.ligado ? "" : "text-texto-2"}`}>{t.pc.replace("{data}", quando)}</p>
                      <p className="text-sm text-texto-2">{onde}</p>
                      {!pc.ligado ? (
                        <p className="mt-1">{t.semSessao}</p>
                      ) : pc.visto_em ? (
                        <p className="text-sm text-texto-2">{t.visto.replace("{data}", fmtDia.format(new Date(pc.visto_em)))}</p>
                      ) : null}
                      </div>
                    </div>
                    <form action={desligarPc}>
                      <input type="hidden" name="lang" value={lang} />
                      <input type="hidden" name="id" value={pc.id} />
                      {pc.ligado ? null : <input type="hidden" name="tirar" value="1" />}
                      <button type="submit" aria-label={(pc.ligado ? t.desligarEste : t.tirarEste).replace("{data}", quando)}
                        className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-4 font-titulo font-bold uppercase tracking-wider hover:bg-superficie-2">
                        {pc.ligado ? t.desligar : t.tirar}
                      </button>
                    </form>
                  </li>
                  );
                })}
              </ul>
            )}
            {pcs.some((pc) => pc.ligado) ? <p className="text-texto-2">{t.pedeOutraVez}</p> : null}
            <p className="text-sm text-texto-3">{t.nota}</p>
          </>
        )}
      </div>
    </>
  );
}
