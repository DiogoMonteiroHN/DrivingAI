import { notFound, redirect } from "next/navigation";
import { hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { supabaseServidor } from "@/lib/supabase";
import { Cabecalho } from "../../cabecalho";
import { desligarPc } from "./acoes";

type Pc = { id: number; pais: string | null; versao_app: string | null; ligado_em: string };

// Os PCs ligados à conta (PLANO §4.35), com "Desligar" (apaga a sessão desse PC).
export default async function MeusPcs({ params, searchParams }: PageProps<"/[lang]/conta/pcs">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.pcs;
  const q = await searchParams;
  const supabase = await supabaseServidor();
  let pcs: Pc[] = [];
  if (supabase) {
    const { data: u } = await supabase.auth.getUser();
    if (!u.user) redirect(`/${lang}/entrar?seguinte=/${lang}/conta/pcs`);
    const { data } = await supabase
      .from("app_dispositivos")
      .select("id, pais, versao_app, ligado_em")
      .order("ligado_em", { ascending: false })
      .limit(50);
    pcs = (data ?? []) as Pc[];
  }
  const loc = HTML_LANG[lang];
  const data = new Intl.DateTimeFormat(loc, { dateStyle: "long", timeStyle: "short" });
  const paises = new Intl.DisplayNames([loc], { type: "region" });
  return (
    <>
      <Cabecalho lang={lang} d={d} />
      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-5 py-14">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        {!supabase ? (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        ) : (
          <>
            <p className="text-lg text-texto-2">{t.texto}</p>
            <p role="status" className="text-texto-2">
              {q.desligado ? t.desligado : q.erro ? t.erro : ""}
            </p>
            {pcs.length === 0 ? (
              <p>{t.nenhum}</p>
            ) : (
              <ul className="flex flex-col gap-px border border-linha bg-linha">
                {pcs.map((pc) => (
                  <li key={pc.id} className="flex flex-wrap items-center justify-between gap-3 bg-superficie p-4">
                    <div>
                      <p className="font-titulo text-xl">{t.pc.replace("{data}", data.format(new Date(pc.ligado_em)))}</p>
                      <p className="text-sm text-texto-2">
                        {[pc.pais ? paises.of(pc.pais) : null, pc.versao_app ? `LapsMate ${pc.versao_app}` : null]
                          .filter(Boolean)
                          .join(" · ")}
                      </p>
                    </div>
                    <form action={desligarPc}>
                      <input type="hidden" name="lang" value={lang} />
                      <input type="hidden" name="id" value={pc.id} />
                      <button type="submit" className="min-h-11 border border-linha-forte px-4 font-titulo font-bold uppercase tracking-wider">
                        {t.desligar}
                      </button>
                    </form>
                  </li>
                ))}
              </ul>
            )}
            <p className="text-sm text-texto-3">{t.nota}</p>
          </>
        )}
      </main>
    </>
  );
}
