import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { type CategoriaCerta, dizerCarro } from "@/lib/carros";
import { lerCategoriaCerta } from "@/lib/carros-dados";
import { exigirConta } from "@/lib/conta";
import { Cartao, Separadores } from "../../_painel/blocos";
import { idValido, inicioAtual, type LinhaEquipa } from "@/lib/equipa";
import { PERIODOS, periodoValido } from "@/lib/progresso";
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
  let certa: CategoriaCerta = () => false;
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
      // As sessões da equipa neste período, as mesmas que a função juntou.
      if (dizerCarro(linhas.map((l) => l.carro))) certa = await lerCategoriaCerta(conta.supabase, { desde: inicio });
    }
  }
  const link = (p: string, e: string | undefined) => `/${lang}/conta/equipa?periodo=${p}${e ? `&equipa=${e}` : ""}`;
  return (
    <>
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
        <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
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
              <Separadores rotulo={t.equipaRotulo}
                itens={equipas.map((e) => ({ href: link(periodo, e.id), texto: e.nome, atual: e.id === equipa?.id }))} />
            )}
            <Separadores rotulo={d.conta.progresso.periodoRotulo}
              itens={PERIODOS.map((p) => ({ href: link(p, equipa?.id), texto: t.periodos[p], atual: p === periodo }))} />
            {incompleta && <p role="status" className="text-texto-2">{t.incompleta}</p>}
            <Cartao titulo={equipa.nome} idTitulo="equipa-nome">
              <TabelaEquipa linhas={linhas} certa={certa} periodo={periodo} inicio={inicio} lang={lang} d={d} />
            </Cartao>
          </>
        )}
        <p className="text-sm text-texto-3">{t.nota}</p>
      </div>
    </>
  );
}
