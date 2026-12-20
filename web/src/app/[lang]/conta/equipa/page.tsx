import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { idValido, inicioAtual, type LinhaEquipa } from "@/lib/equipa";
import { PERIODOS, periodoValido } from "@/lib/progresso";
import { Cabecalho } from "../../cabecalho";
import { NavConta } from "../navegacao";
import { TabelaEquipa } from "./tabela";

type Equipa = { id: string; nome: string };

// Comparações da equipa: em cada pista, os colegas pela melhor volta do período atual.
export default async function EquipaPage({ params, searchParams }: PageProps<"/[lang]/conta/equipa">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const sp = await searchParams;
  const periodo = periodoValido(sp.periodo);
  const pedida = idValido(sp.equipa);
  const d = await getDictionary(lang);
  const t = d.conta.equipa;
  const aqui = `/${lang}/conta/equipa?periodo=${periodo}${pedida ? `&equipa=${pedida}` : ""}`;
  const conta = await exigirConta(lang, aqui);
  let equipas: Equipa[] = [];
  let linhas: LinhaEquipa[] = [];
  let falhou = false;
  let incompleta = false;
  let equipa: Equipa | null = null;
  const inicio = inicioAtual(periodo, new Date());
  if (conta) {
    // As equipas de que é membro agora (a RLS só deixa ver essas).
    const { data: membro, error: e1 } = await conta.supabase
      .from("team_members")
      .select("team_id, teams(id, nome)")
      .eq("user_id", conta.user.id)
      .is("left_at", null);
    falhou = !!e1;
    equipas = ((membro ?? []) as unknown as { teams: Equipa | null }[])
      .map((m) => m.teams)
      .filter((e): e is Equipa => !!e)
      .sort((a, b) => a.nome.localeCompare(b.nome));
    equipa = equipas.find((e) => e.id === pedida) ?? equipas[0] ?? null;
    if (equipa) {
      const { data, error } = await conta.supabase.rpc("comparar_equipa", {
        team: equipa.id,
        p_periodo: periodo,
        p_inicio: inicio,
      });
      falhou ||= !!error;
      linhas = (data ?? []) as LinhaEquipa[];
      // A função devolve no máximo 2001: com tantas, mostram-se 2000 e avisa-se.
      incompleta = linhas.length > 2000;
      linhas = linhas.slice(0, 2000);
    }
  }
  const link = (p: string, e: string | undefined) => `/${lang}/conta/equipa?periodo=${p}${e ? `&equipa=${e}` : ""}`;
  return (
    <>
      <Cabecalho lang={lang} d={d} atual="conta" />
      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-5 py-14">
        <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <NavConta lang={lang} atual="equipa" t={d.conta.nav} />
        {!conta ? (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        ) : falhou ? (
          <p role="alert">{t.erro}</p>
        ) : !equipa ? (
          <p className="text-lg text-texto-2">{t.semEquipa}</p>
        ) : (
          <>
            <p className="text-texto-2">{t.texto}</p>
            {equipas.length > 1 && (
              <nav aria-label={t.equipaRotulo} className="flex flex-wrap gap-2">
                {equipas.map((e) => (
                  <Link key={e.id} href={link(periodo, e.id)} aria-current={e.id === equipa?.id ? "page" : undefined}
                    className={`min-h-11 rounded-full border px-4 py-2.5 text-sm ${e.id === equipa?.id ? "border-texto bg-texto text-fundo" : "border-linha text-texto-2 hover:text-texto"}`}>
                    {e.nome}
                  </Link>
                ))}
              </nav>
            )}
            <nav aria-label={d.conta.progresso.periodoRotulo} className="flex flex-wrap gap-2">
              {PERIODOS.map((p) => (
                <Link key={p} href={link(p, equipa?.id)} aria-current={p === periodo ? "page" : undefined}
                  className={`min-h-11 rounded-full border px-4 py-2.5 text-sm ${p === periodo ? "border-texto bg-texto text-fundo" : "border-linha text-texto-2 hover:text-texto"}`}>
                  {t.periodos[p]}
                </Link>
              ))}
            </nav>
            <h2 className="font-titulo text-2xl font-bold">{equipa.nome}</h2>
            {incompleta && <p role="status" className="text-texto-2">{t.incompleta}</p>}
            <TabelaEquipa linhas={linhas} periodo={periodo} inicio={inicio} lang={lang} d={d} />
          </>
        )}
        <p className="text-sm text-texto-3">{t.nota}</p>
      </main>
    </>
  );
}
