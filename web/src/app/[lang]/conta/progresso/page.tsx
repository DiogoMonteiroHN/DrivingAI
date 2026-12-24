import { notFound } from "next/navigation";
import { hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { dizerCarro } from "@/lib/carros";
import { lerCategoriaCerta } from "@/lib/carros-dados";
import { exigirConta } from "@/lib/conta";
import { inicioAtual } from "@/lib/equipa";
import { Flag, MapPin, TrendingUp } from "lucide-react";
import { Cartao, CartaoResumo, Resumo as GrelhaResumo, Separadores } from "../../_painel/blocos";
import { linhasProgresso, PERIODOS, periodoValido, type Resumo } from "@/lib/progresso";
import { TabelaProgresso } from "./tabela";

// O progresso do piloto: em cada pista, o período mais recente face ao anterior.
export default async function Progresso({ params, searchParams }: PageProps<"/[lang]/conta/progresso">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const periodo = periodoValido((await searchParams).periodo);
  const d = await getDictionary(lang);
  const t = d.conta.progresso;
  const conta = await exigirConta(lang, `/${lang}/conta/progresso?periodo=${periodo}`);
  let resumos: Resumo[] = [];
  let falhou = false;
  let atrasado = false;
  if (conta) {
    // Voltas novas entram nos resumos agora (só recalcula se faltar alguma).
    const { error: e1 } = await conta.supabase.rpc("atualizar_meu_progresso");
    // Os dois períodos mais recentes de cada pista, carro e condição.
    const { data, error } = await conta.supabase.rpc("meu_progresso", { p_periodo: periodo });
    atrasado = !!e1;
    falhou = !!error;
    resumos = (data ?? []) as Resumo[];
  }
  const linhas = linhasProgresso(resumos);
  // Só se diz o carro com mais do que um (ou só com F2): só aí é preciso saber se a categoria é certa.
  const certa = conta && dizerCarro(linhas.map((l) => l.carro)) ? await lerCategoriaCerta(conta.supabase, { userId: conta.user.id }) : () => false;
  const num = new Intl.NumberFormat(HTML_LANG[lang]);
  // O resumo conta só o período escolhido que está a decorrer (a tabela mostra também o
  // último período de pistas onde não andaste agora).
  const estas = linhas.filter((l) => l.atual.inicio === inicioAtual(periodo, new Date()));
  const pistasDe = (ls: typeof linhas) => new Set(ls.map((l) => l.pista)).size;
  return (
    <>
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
        <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <p className="text-texto-2">{t.texto}</p>
        <Separadores rotulo={t.periodoRotulo}
          itens={PERIODOS.map((p) => ({ href: `/${lang}/conta/progresso?periodo=${p}`, texto: t.periodos[p], atual: p === periodo }))} />
        {!conta ? (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        ) : falhou ? (
          <p role="alert">{t.erro}</p>
        ) : linhas.length === 0 && !atrasado ? (
          <p className="text-lg text-texto-2">{t.nenhum}</p>
        ) : (
          <>
            {estas.length > 0 && (
              <GrelhaResumo>
                <CartaoResumo icone={MapPin} cor="cobre" rotulo={t.resumo.pistas} valor={num.format(pistasDe(estas))} />
                <CartaoResumo icone={Flag} cor="texto-2" rotulo={t.resumo.voltas} valor={num.format(estas.reduce((n, l) => n + l.atual.voltas, 0))} />
                <CartaoResumo icone={TrendingUp} cor="verde" rotulo={t.resumo.melhoraste}
                  valor={num.format(pistasDe(estas.filter((l) => l.diferenca !== null && l.diferenca < 0)))} />
              </GrelhaResumo>
            )}
            {atrasado && <p role="status" className="text-texto-2">{t.atrasado}</p>}
            {linhas.length > 0 && (
              <Cartao>
                <TabelaProgresso linhas={linhas} certa={certa} periodo={periodo} lang={lang} d={d} />
              </Cartao>
            )}
          </>
        )}
        <p className="text-sm text-texto-3">{t.nota}</p>
      </div>
    </>
  );
}
