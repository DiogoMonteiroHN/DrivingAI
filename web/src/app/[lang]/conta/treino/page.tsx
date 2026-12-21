import Link from "next/link";
import { notFound } from "next/navigation";
import { FUSO, hasLocale, HTML_LANG, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { grelhaMicrosetores } from "@/lib/microsetores";
import { rotuloPista } from "@/lib/pistas";
import { AVALIADOS, type Detalhe, type Estado, estadoProgramas, PONTOS_PROGRAMA, proximoPrograma } from "@/lib/programas";
import { programasDaBase, pontosDosProgramas, sessoesParaProgramas } from "@/lib/programas-dados";
import { segundosSemSinal } from "@/lib/tempos";
import { Cartao } from "../../_painel/blocos";

const UUID = /^[0-9a-f-]{36}$/;

// Programas de treinos livres (PLANO §6D): o que já está feito, com o que ficou medido, e
// o próximo a fazer. Nada é dado como feito sem voltas que o provem.
export default async function Treino({ params }: PageProps<"/[lang]/conta/treino">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.treino;
  const sep = SEP_DECIMAL[lang];
  const conta = await exigirConta(lang, `/${lang}/conta/treino`);
  const [sessoes, daBase, pontos] = conta
    ? await Promise.all([
      sessoesParaProgramas(conta.supabase, conta.user.id),
      programasDaBase(conta.supabase),
      pontosDosProgramas(conta.supabase),
    ])
    : [null, [], new Map<string, number>()];
  const estados: Estado[] | null = sessoes ? estadoProgramas(sessoes, grelhaMicrosetores, daBase) : null;
  const itens = d.biblioteca.nomesValores as Record<string, string>;
  const proximo = estados ? proximoPrograma(estados, AVALIADOS) : null;
  const fmtData = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeZone: FUSO[lang] });
  const programas = t.programas as Record<string, { nome: string; objetivo: string; aprende: string }>;
  const s = (ms: number) => segundosSemSinal(ms, sep);
  const detalhe = (x: Detalhe) => {
    const dt = t.detalhe;
    switch (x.tipo) {
      case "voltas": return dt.voltas.replace("{n}", String(x.n));
      case "seguidas": return dt.seguidas.replace("{de}", String(x.de)).replace("{ate}", String(x.ate));
      case "variacao": return dt.variacao.replace("{de}", String(x.de)).replace("{ate}", String(x.ate)).replace("{s}", s(x.maxMs));
      case "ideal": return dt.ideal.replace("{volta}", String(x.volta)).replace("{s}", s(x.faltaMs));
      case "ritmo": {
        const base = x.quedaMs === 0 ? dt.ritmo : x.quedaMs > 0 ? dt.ritmoQueda : dt.ritmoGanho;
        return base.replace("{de}", String(x.de)).replace("{ate}", String(x.ate)).replace("{s}", s(Math.abs(x.quedaMs)));
      }
      case "poupanca": {
        const base = x.combustivelPct !== null && x.desgastePct !== null ? dt.poupancaAmbos
          : x.combustivelPct !== null ? dt.poupancaCombustivel : dt.poupancaDesgaste;
        return base.replace("{de}", String(x.de)).replace("{ate}", String(x.ate))
          .replace("{c}", String(x.combustivelPct ?? "")).replace("{g}", String(x.desgastePct ?? ""));
      }
      case "travagem": return dt.travagem.replace("{curva}", String(x.curva)).replace("{m}", String(x.ganhoM).replace(".", sep));
      case "setupAB": return dt.setupAB.replace("{item}", itens[x.item] ?? x.item).replace("{a}", String(x.voltasA)).replace("{b}", String(x.voltasB));
      case "chuva": return dt.chuva.replace("{n}", String(x.n));
    }
  };

  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="text-texto-2">{t.texto}</p>
      {!conta ? (
        <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
      ) : !estados ? (
        <p role="alert">{t.erro}</p>
      ) : (
        <>
          <section aria-labelledby="proximo" className="rounded-cartao border border-linha bg-superficie p-4 shadow-cartao sm:p-5">
            <h2 id="proximo" className="text-texto-3">{t.proximo}</h2>
            {proximo ? (
              <>
                <p className="mt-1 font-titulo text-2xl font-bold">{programas[proximo].nome}</p>
                <p className="text-lg">{programas[proximo].objetivo}</p>
              </>
            ) : (
              <p className="mt-1 text-lg">{t.todosFeitos}</p>
            )}
          </section>
          <ul className="grid gap-4 sm:grid-cols-2">
            {estados.map((e) => {
              const p = programas[e.id];
              const rotulo = !e.avaliado ? t.emPreparacao : e.feito ? t.feito : t.porFazer;
              const cor = !e.avaliado ? "text-texto-3" : e.feito ? "text-verde" : "text-cobre";
              return (
                <li key={e.id}>
                  <Cartao>
                    <div className="flex items-baseline justify-between gap-3">
                      <h2 className="font-titulo text-xl font-bold">{p.nome}</h2>
                      <span className={`shrink-0 text-sm font-semibold ${cor}`}>{rotulo}</span>
                    </div>
                    <p><span className="text-texto-3">{t.objetivo}:</span> {p.objetivo}</p>
                    <p><span className="text-texto-3">{t.aprende}:</span> {p.aprende}</p>
                    {e.feito && (
                      <p className="text-texto-2">
                        {t.feitoEm
                          .replace("{data}", fmtData.format(new Date(e.feito.quando)))
                          .replace("{pista}", rotuloPista(e.feito.pista, d.conta.sessoes.pistaId, lang, e.feito.jogo))}{" "}
                        {detalhe(e.feito.detalhe)}{" "}
                        {UUID.test(e.feito.sessao) && (
                          <Link href={`/${lang}/conta/sessoes/${e.feito.sessao}`} className="underline">{t.verSessao}</Link>
                        )}
                      </p>
                    )}
                    {pontos.has(e.id) && (
                      <p className="font-semibold text-verde">{t.pontosDados.replace("{n}", String(pontos.get(e.id)))}</p>
                    )}
                  </Cartao>
                </li>
              );
            })}
          </ul>
        </>
      )}
      <p className="text-sm text-texto-3">{t.notaPontos.replace("{n}", String(PONTOS_PROGRAMA))}</p>
      <p className="text-sm text-texto-3">{t.nota}</p>
    </div>
  );
}
