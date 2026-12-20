import Link from "next/link";
import { notFound, redirect } from "next/navigation";
import { FUSO, hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { supabaseServidor } from "@/lib/supabase";
import { idPista, melhorVolta, tempoVolta } from "@/lib/tempos";
import { Cabecalho } from "../../cabecalho";
import { NavConta } from "../navegacao";

type Volta = { numero: number; tempo_ms: number | null; valida: boolean };
type Sessao = { id: string; created_at: string; jogo: string; pista: string; tipo_sessao: string; laps: Volta[] };

const JOGOS: Record<string, string> = { "f1-25": "F1 25", iracing: "iRacing" };

// As sessões do piloto que já chegaram à cloud (passo 2.3, parte 1), com as voltas.
export default async function Sessoes({ params }: PageProps<"/[lang]/conta/sessoes">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.sessoes;
  const supabase = await supabaseServidor();
  let sessoes: Sessao[] = [];
  let falhou = false;
  if (supabase) {
    const { data: u } = await supabase.auth.getUser();
    if (!u.user) redirect(`/${lang}/entrar?seguinte=/${lang}/conta/sessoes`);
    // Como em "Os meus PCs": quem tem 2FA faz a verificação antes de ver a área da conta.
    const { data: nivel } = await supabase.auth.mfa.getAuthenticatorAssuranceLevel();
    if (nivel?.currentLevel === "aal1" && nivel.nextLevel === "aal2") {
      redirect(`/${lang}/entrar/2fa?seguinte=/${lang}/conta/sessoes`);
    }
    // Só as do próprio (a RLS também deixa ver as dos colegas de equipa: essas vão noutra página).
    const { data, error } = await supabase
      .from("sessions")
      .select("id, created_at, jogo, pista, tipo_sessao, laps(numero, tempo_ms, valida)")
      .eq("user_id", u.user.id)
      .order("created_at", { ascending: false })
      .limit(50);
    falhou = !!error;
    sessoes = (data ?? []) as Sessao[];
  }
  const fmtData = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "medium", timeStyle: "short", timeZone: FUSO[lang] });
  const tipos = t.tipos as Record<string, string>;
  return (
    <>
      <Cabecalho lang={lang} d={d} />
      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-5 py-14">
        <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <NavConta lang={lang} atual="sessoes" t={d.conta.nav} />
        {!supabase ? (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        ) : falhou ? (
          <p role="alert">{t.erro}</p>
        ) : sessoes.length === 0 ? (
          <p className="text-lg text-texto-2">{t.nenhuma}</p>
        ) : (
          <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="titulo">
            <table className="w-full text-left">
              <thead>
                <tr className="border-b border-linha-forte text-sm text-texto-3">
                  <th scope="col" className="p-2">{t.quando}</th>
                  <th scope="col" className="p-2">{t.pista}</th>
                  <th scope="col" className="p-2">{t.tipo}</th>
                  <th scope="col" className="p-2 text-right">{t.voltas}</th>
                  <th scope="col" className="p-2 text-right">{t.melhor}</th>
                </tr>
              </thead>
              <tbody>
                {sessoes.map((s) => {
                  const id = idPista(s.pista);
                  const validas = s.laps.filter((v) => v.valida).length;
                  return (
                    <tr key={s.id} className="border-b border-linha">
                      <td className="p-2 whitespace-nowrap">
                        <Link href={`/${lang}/conta/sessoes/${s.id}`} className="underline">{fmtData.format(new Date(s.created_at))}</Link>
                      </td>
                      <td className="p-2">
                        {JOGOS[s.jogo] ?? s.jogo} · {id === null ? t.pistaDesconhecida : t.pistaId.replace("{id}", String(id))}
                      </td>
                      <td className="p-2">{tipos[s.tipo_sessao] ?? s.tipo_sessao}</td>
                      <td className="p-2 text-right tabular-nums">
                        {t.voltasValidas.replace("{validas}", String(validas)).replace("{total}", String(s.laps.length))}
                      </td>
                      <td className="p-2 text-right font-titulo tabular-nums">{tempoVolta(melhorVolta(s.laps))}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
        <p className="text-sm text-texto-3">{t.nota}</p>
      </main>
    </>
  );
}
