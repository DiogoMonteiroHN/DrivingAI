import { notFound, redirect } from "next/navigation";
import { FUSO, hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { supabaseServidor } from "@/lib/supabase";
import { Cabecalho } from "../../cabecalho";
import { NavConta } from "../navegacao";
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
  let falhou = false;
  if (supabase) {
    const { data: u } = await supabase.auth.getUser();
    if (!u.user) redirect(`/${lang}/entrar?seguinte=/${lang}/conta/pcs`);
    // Quem tem 2FA faz a verificação antes de ver ou desligar PCs (a base de dados também exige).
    const { data: nivel } = await supabase.auth.mfa.getAuthenticatorAssuranceLevel();
    if (nivel?.currentLevel === "aal1" && nivel.nextLevel === "aal2") {
      redirect(`/${lang}/entrar/2fa?seguinte=/${lang}/conta/pcs`);
    }
    const { data: lista, error } = await supabase
      .from("app_dispositivos")
      .select("id, pais, versao_app, ligado_em")
      .order("ligado_em", { ascending: false })
      .limit(50);
    falhou = !!error;
    pcs = (lista ?? []) as Pc[];
  }
  const loc = HTML_LANG[lang];
  const fmtData = new Intl.DateTimeFormat(loc, {
    dateStyle: "long",
    timeStyle: "short",
    timeZone: FUSO[lang],
  });
  const paises = new Intl.DisplayNames([loc], { type: "region" });
  return (
    <>
      <Cabecalho lang={lang} d={d} />
      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-5 py-14">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <NavConta lang={lang} atual="pcs" t={d.conta.nav} />
        {!supabase ? (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        ) : (
          <>
            <p className="text-lg text-texto-2">{t.texto}</p>
            <p role="status" className="text-texto-2">
              {q.desligado ? t.desligado : q.erro ? t.erro : ""}
            </p>
            {falhou ? (
              <p role="alert">{t.erroLista}</p>
            ) : pcs.length === 0 ? (
              <p>{t.nenhum}</p>
            ) : (
              <ul className="flex flex-col gap-px border border-linha bg-linha">
                {pcs.map((pc) => {
                  const quando = fmtData.format(new Date(pc.ligado_em));
                  const onde = [pc.pais ? paises.of(pc.pais) : null, pc.versao_app ? `LapsMate ${pc.versao_app}` : null]
                    .filter(Boolean)
                    .join(" · ");
                  return (
                  <li key={pc.id} className="flex flex-wrap items-center justify-between gap-3 bg-superficie p-4">
                    <div>
                      <p className="font-titulo text-xl">{t.pc.replace("{data}", quando)}</p>
                      <p className="text-sm text-texto-2">{onde}</p>
                    </div>
                    <form action={desligarPc}>
                      <input type="hidden" name="lang" value={lang} />
                      <input type="hidden" name="id" value={pc.id} />
                      <button type="submit" aria-label={t.desligarEste.replace("{data}", quando)}
                        className="min-h-11 border border-linha-forte px-4 font-titulo font-bold uppercase tracking-wider">
                        {t.desligar}
                      </button>
                    </form>
                  </li>
                  );
                })}
              </ul>
            )}
            <p className="text-sm text-texto-3">{t.nota}</p>
          </>
        )}
      </main>
    </>
  );
}
