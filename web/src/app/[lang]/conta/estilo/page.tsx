import { notFound } from "next/navigation";
import { FUSO, hasLocale, HTML_LANG, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { quarto } from "@/lib/estilo";
import { carregarEstilo, type DadosEstilo, MAX_VOLTAS_ESTILO } from "@/lib/estilo-dados";
import { nomeCarroCerto } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { segundosSemSinal, tempoVolta } from "@/lib/tempos";
import { Cartao } from "../../_painel/blocos";

type T = Record<string, string>;
const troca = (s: string, v: Record<string, string | number>) =>
  Object.entries(v).reduce((a, [k, x]) => a.replaceAll(`{${k}}`, String(x)), s);

// Perfil de estilo e volta-alvo adaptável (passo 3.6; PLANO §4.6, §6C.3). Só com as voltas
// do próprio piloto: nunca dados de outro piloto.
export default async function EstiloPage({ params }: PageProps<"/[lang]/conta/estilo">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.estilo as unknown as T;
  const sep = SEP_DECIMAL[lang];
  const conta = await exigirConta(lang, `/${lang}/conta/estilo`);
  let dados: DadosEstilo | null = null;
  let falhou = false;
  if (conta) {
    dados = await carregarEstilo(conta.supabase, conta.user.id).catch(() => null);
    falhou = !dados;
  }
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const niveis = d.conta.licenca.niveis as Record<string, string>;
  const e = dados?.estilo;
  const s = (ms: number) => segundosSemSinal(ms, sep);
  const tracos = e ? [
    { titulo: t.travagem, valor: e.travagem.valor ? t[`travagem_${e.travagem.valor}`] : null,
      numero: e.travagem.numero === null ? null : troca(t.travagemNum, { s: s(e.travagem.numero) }), n: e.travagem.medidas },
    { titulo: t.travarAVirar, valor: e.travarAVirar.valor ? t[`travarAVirar_${e.travarAVirar.valor}`] : null,
      numero: e.travarAVirar.numero === null ? null : troca(t.travarAVirarNum, { m: e.travarAVirar.numero }), n: e.travarAVirar.medidas },
    { titulo: t.curvas, valor: e.curvas.valor ? t[`curvas_${e.curvas.valor}`] : null,
      numero: e.curvas.numero === null ? null : troca(t.curvasNum, { m: e.curvas.numero }), n: e.curvas.medidas },
    { titulo: t.acelerador, valor: e.acelerador.valor ? t[`acelerador_${e.acelerador.valor}`] : null,
      numero: e.acelerador.numero === null ? null : troca(t.aceleradorNum, { s: s(e.acelerador.numero) }), n: e.acelerador.medidas },
    { titulo: t.consistencia, valor: e.consistencia.desvioMs === null ? null : troca(t.consistenciaValor, { s: s(e.consistencia.desvioMs) }),
      numero: e.consistencia.desvioMs === null ? null : troca(t.consistenciaNum, { n: e.consistencia.voltas }), n: e.consistencia.voltas,
      vazio: t.poucasVoltas },
  ] : [];
  const compostos = (d.conta.estilo as unknown as { compostos: Record<string, string> }).compostos;
  // Combustível com 2 casas (as diferenças típicas são de centésimas), desgaste com 1.
  const dec = (x: number, casas: number) => x.toFixed(casas).replace(".", sep);
  const comAntes = (agora: number | null, antes: number | null, un: string, casas: number) =>
    agora === null ? "—" : antes === null ? `${dec(agora, casas)} ${un}`
      : troca(t.pneusAntes, { v: `${dec(agora, casas)} ${un}`, a: `${dec(antes, casas)} ${un}` });
  const fmtDia = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "medium", timeZone: FUSO[lang] });
  // De que carro é o perfil (só no F1 25: nos outros jogos junta todos os carros).
  const carroPerfil = dados?.carro && dados.jogo ? nomeCarroCerto(dados.carro, dados.carroCerto, lang, dados.jogo) : null;
  // Só os compostos com nome (F1 25); um código desconhecido do jogo não diz nada ao piloto.
  const linhasPneus = (dados?.pneus ?? []).filter((p) => compostos[String(p.composto)]);
  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      {!conta ? (
        <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
      ) : falhou || !dados || !e ? (
        <p role="alert">{t.erro}</p>
      ) : (
        <>
          <p className="text-texto-2">{troca(t.texto, { n: dados.voltasLidas, max: MAX_VOLTAS_ESTILO })}</p>
          <Cartao titulo={t.perfilTitulo} idTitulo="estilo-perfil">
            {dados.voltasEscolhidas === 0 && <p className="text-texto-2">{t.semVoltas}</p>}
            {dados.voltasEscolhidas > 0 && dados.voltasLidas === 0 && <p role="alert">{t.falhouLeitura}</p>}
            {carroPerfil && <p className="font-semibold">{carroPerfil}</p>}
            <ul className="flex flex-col">
              {tracos.map((x) => (
                <li key={x.titulo} className="grid gap-1 border-b border-linha py-3 sm:grid-cols-[14rem_1fr] sm:gap-4">
                  <span className="font-semibold">{x.titulo}</span>
                  <span>
                    {x.valor ? <>{x.valor}{x.numero && <span className="text-texto-3"> · {x.numero}</span>}</>
                      : <span className="text-texto-3">{x.vazio ?? t.poucasMedidas}</span>}
                  </span>
                </li>
              ))}
            </ul>
            <p className="text-sm text-texto-3">{t.notaPerfil}</p>
          </Cartao>
          <Cartao titulo={t.pneus} idTitulo="estilo-pneus">
            {dados.pneus === null ? <p role="alert">{t.pneusErro}</p>
              : linhasPneus.length === 0 ? <p className="text-texto-2">{t.emPreparacao}</p> : (
                <div className="relative overflow-x-auto" tabIndex={0} role="region" aria-labelledby="estilo-pneus">
                  <table className="w-full text-left tabular-nums">
                    <caption className="sr-only">{t.pneus}</caption>
                    <thead>
                      <tr className="border-b border-linha-forte text-sm text-texto-3">
                        <th scope="col" className="p-2">{t.pista}</th>
                        <th scope="col" className="p-2 text-right">{t.pneusDesgaste}</th>
                        <th scope="col" className="p-2 text-right">{t.pneusCombustivel}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {linhasPneus.map((p) => (
                        <tr key={`${p.jogo}|${p.pista}|${p.carro}|${p.composto}`} className="border-b border-linha">
                          <th scope="row" className="p-2 font-normal">
                            {[rotuloPista(p.pista, d.conta.sessoes.pistaId, lang, p.jogo), nomeCarroCerto(p.carro, dados.certa({ jogo: p.jogo, pista: p.pista, carro: p.carro }), lang, p.jogo), compostos[String(p.composto)]].filter(Boolean).join(" · ")}
                            <span className="block text-sm text-texto-3">
                              {troca(t.pneusSessao, { n: p.voltas, data: fmtDia.format(new Date(p.quando)) })}
                            </span>
                          </th>
                          <td className="p-2 text-right">{comAntes(p.desgaste, p.desgasteAntes, "%", 1)}</td>
                          <td className="p-2 text-right">{comAntes(p.combustivel, p.combustivelAntes, "kg", 2)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            <p className="text-sm text-texto-3">{t.notaPneus}</p>
          </Cartao>
          <Cartao titulo={t.alvoTitulo} idTitulo="estilo-alvo">
            <p className="text-texto-2">{dados.nivel && niveis[dados.nivel]
              ? troca(t.alvoTexto, { nivel: niveis[dados.nivel] }) : t.alvoTextoSemNivel}</p>
            {dados.alvos.length === 0 ? <p className="text-texto-2">{t.alvoNenhum}</p> : (
              <div className="relative overflow-x-auto" tabIndex={0} role="region" aria-labelledby="estilo-alvo">
                <table className="w-full text-left tabular-nums">
                  <caption className="sr-only">{t.alvoTitulo}</caption>
                  <thead>
                    <tr className="border-b border-linha-forte text-sm text-texto-3">
                      <th scope="col" className="p-2">{t.pista}</th>
                      <th scope="col" className="p-2 text-right">{t.melhor}</th>
                      <th scope="col" className="p-2 text-right">{t.ideal}</th>
                      <th scope="col" className="p-2 text-right">{t.alvo}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {dados.alvos.slice(0, 30).map((a) => (
                      <tr key={`${a.jogo}|${a.pista}|${a.carro}|${a.condicao}`} className="border-b border-linha">
                        <th scope="row" className="p-2 font-normal">
                          {[rotuloPista(a.pista, d.conta.sessoes.pistaId, lang, a.jogo), nomeCarroCerto(a.carro, dados.certa(a), lang, a.jogo) ?? a.carro, condicoes[a.condicao] ?? a.condicao].join(" · ")}
                        </th>
                        <td className="p-2 text-right font-titulo">{tempoVolta(a.melhorMs, sep)}</td>
                        <td className="p-2 text-right font-titulo text-roxo">{tempoVolta(a.idealMs, sep)}</td>
                        <td className="p-2 text-right font-titulo font-bold">{tempoVolta(a.alvoMs, sep)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
            {dados.alvos.length > 30 && <p className="text-sm text-texto-3">{troca(t.alvoMais, { n: dados.alvos.length })}</p>}
            <p className="text-sm text-texto-3">{t.notaAlvo}</p>
          </Cartao>
          <Cartao titulo={t.parecidosTitulo} idTitulo="estilo-parecidos">
            {dados.parecidos === null ? <p role="alert">{t.parecidosErro}</p>
              : !dados.nivel ? <p className="text-texto-2">{t.parecidosSemLicenca}</p>
              : dados.parecidos.length === 0 ? <p className="text-texto-2">{t.parecidosNenhuma}</p> : (
                <>
                  <p className="text-texto-2">{troca(t.parecidosTexto, { nivel: niveis[dados.nivel] ?? dados.nivel })}</p>
                  <div className="relative overflow-x-auto" tabIndex={0} role="region" aria-labelledby="estilo-parecidos">
                    <table className="w-full text-left tabular-nums">
                      <caption className="sr-only">{t.parecidosTitulo}</caption>
                      <thead>
                        <tr className="border-b border-linha-forte text-sm text-texto-3">
                          <th scope="col" className="p-2">{t.pista}</th>
                          <th scope="col" className="p-2 text-right">{t.melhor}</th>
                          <th scope="col" className="p-2">{t.parecidosGrupo}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {/* As voltas dos outros são anónimas: não se sabe se são da mesma categoria. */}
                        {dados.parecidos.map((p) => (
                          <tr key={`${p.jogo}|${p.pista}|${p.carro}|${p.condicao}`} className="border-b border-linha">
                            <th scope="row" className="p-2 font-normal">
                              {[rotuloPista(p.pista, d.conta.sessoes.pistaId, lang, p.jogo), p.carro && nomeCarroCerto(p.carro, false, lang, p.jogo), condicoes[p.condicao] ?? p.condicao].filter(Boolean).join(" · ")}
                            </th>
                            <td className="p-2 text-right font-titulo">{tempoVolta(p.minhaMelhorMs, sep)}</td>
                            <td className="p-2">
                              {p.medianaMs === null || p.p25Ms === null || p.p75Ms === null || p.pilotos === null
                                ? <span className="text-texto-3">{t.parecidosPoucos}</span>
                                : <>
                                  {troca(t.parecidosValor, {
                                    mediana: tempoVolta(p.medianaMs, sep), q1: tempoVolta(p.p25Ms, sep), q3: tempoVolta(p.p75Ms, sep), n: p.pilotos,
                                  })}
                                  <span className="block text-sm text-texto-3">{t[`parecidosQuarto${quarto(p)}`]}</span>
                                </>}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </>
              )}
            <p className="text-sm text-texto-3">{t.notaParecidos}</p>
          </Cartao>
        </>
      )}
    </div>
  );
}
