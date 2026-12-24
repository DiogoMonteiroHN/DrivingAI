import { notFound } from "next/navigation";
import { HTML_LANG, hasLocale, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import {
  type DesafioSemanal, janela, type LinhaClassificacao, lerNivel, lerPais, maiorMelhoria, segundaDe,
} from "@/lib/desafio-semanal";
import { NIVEIS } from "@/lib/licenca";
import { rotuloCarro } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { lerRegras, textoRegra } from "@/lib/recompensas";
import { segundosSemSinal, tempoVolta } from "@/lib/tempos";
import { Cartao } from "../../_painel/blocos";
import { entrarDesafio, sairDesafio } from "./acoes";

type MeuDesafio = {
  pista: string; carro: string; condicao: string; melhor_ms: number; ideal_ms: number | null;
  margem_ms: number | null; curva: number | null; curva_perda_ms: number | null;
};

const botao = "min-h-11 w-fit bg-botao px-6 font-titulo font-bold uppercase tracking-wider text-white";
const botao2 = "min-h-11 w-fit border border-linha-forte px-6 font-titulo font-bold uppercase tracking-wider";
const campo = "min-h-11 border border-linha-forte bg-superficie px-3";

// Desafio semanal da comunidade (passo 4.9, PLANO §4.23): a mesma pista, carro e condições
// para todos, durante uma semana. Só aparece na classificação quem entra; o país e a licença
// só se o piloto os mostra. Sem prémios por agora.
export default async function DesafioSemanalPagina({ params, searchParams }: PageProps<"/[lang]/conta/desafio-semanal">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const sp = await searchParams;
  const pais = lerPais(sp.pais);
  const nivel = lerNivel(sp.nivel, NIVEIS);
  const erro = sp.erro === "entrar" || sp.erro === "sair" ? sp.erro : null;
  const d = await getDictionary(lang);
  const t = d.conta.desafioSemanal;
  const sep = SEP_DECIMAL[lang];
  const conta = await exigirConta(lang, `/${lang}/conta/desafio-semanal`);
  // Prémio (dias de Pro grátis), só se o Super Admin o ligou (20261220047000).
  const regras = conta ? await conta.supabase.rpc("recompensas_publicas") : null;
  const premio = regras && !regras.error ? lerRegras(regras.data).desafio : undefined;
  const dataPremio = (v: string) => new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeStyle: "long", timeZone: "UTC" }).format(new Date(v));

  let falhou = false;
  let atual: DesafioSemanal | null = null;
  let passado: DesafioSemanal | null = null;
  let dentro: { mostrar_pais: boolean } | null = null;
  let linhas: LinhaClassificacao[] = [];
  let linhasPassado: LinhaClassificacao[] = [];
  let prep: MeuDesafio | null = null;
  let paisesVisiveis: string[] = [];
  // Segunda-feira desta semana (UTC): o Super Admin também lê os desafios futuros.
  const segunda = segundaDe(new Date());
  if (conta) {
    const [lista, idAtual] = await Promise.all([
      conta.supabase.from("desafios_semanais")
        .select("id, semana, jogo, pista, carro, condicao, tempo_minimo_ms")
        .lte("semana", segunda).order("semana", { ascending: false }).limit(2),
      conta.supabase.rpc("desafio_semanal_atual"),
    ]);
    falhou = !!lista.error || !!idAtual.error;
    const ds = (lista.data ?? []) as DesafioSemanal[];
    atual = ds.find((x) => x.id === idAtual.data) ?? null;
    // Só a semana imediatamente antes (se não houve desafio, não se mostra um mais antigo).
    const anterior = segundaDe(new Date(Date.parse(`${segunda}T00:00:00Z`) - 86_400_000));
    passado = ds.find((x) => x.semana === anterior) ?? null;
    const [part, cl, clp, meus, todos] = await Promise.all([
      atual
        ? conta.supabase.from("desafio_participantes").select("mostrar_pais").eq("desafio_id", atual.id).eq("user_id", conta.user.id).maybeSingle()
        : null,
      atual ? conta.supabase.rpc("classificacao_desafio_semanal", { p_desafio: atual.id, p_pais: pais, p_nivel: nivel }) : null,
      passado ? conta.supabase.rpc("classificacao_desafio_semanal", { p_desafio: passado.id }) : null,
      atual ? conta.supabase.rpc("meus_desafios") : null,
      // Com um país escolhido, a lista de países vem da classificação sem filtro.
      atual && pais ? conta.supabase.rpc("classificacao_desafio_semanal", { p_desafio: atual.id }) : null,
    ]);
    paisesVisiveis = [...new Set([...((todos?.data ?? cl?.data ?? []) as LinhaClassificacao[]).map((l) => l.pais), pais]
      .filter((c): c is string => !!c))].sort();
    falhou ||= !!part?.error || !!cl?.error || !!clp?.error || !!todos?.error;
    dentro = (part?.data as { mostrar_pais: boolean } | null) ?? null;
    linhas = (cl?.data ?? []) as LinhaClassificacao[];
    linhasPassado = (clp?.data ?? []) as LinhaClassificacao[];
    prep = atual
      ? ((meus?.data ?? []) as MeuDesafio[]).find((x) => x.pista === atual!.pista && x.carro === atual!.carro && x.condicao === atual!.condicao) ?? null
      : null;
  }

  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const niveis = d.conta.licenca.niveis as Record<string, string>;
  const pista = (p: string) => rotuloPista(p, d.conta.sessoes.pistaId, lang);
  const nomePais = new Intl.DisplayNames([HTML_LANG[lang]], { type: "region" });
  const fmtPais = (c: string | null) => {
    if (!c) return "—";
    try {
      return nomePais.of(c) ?? c;
    } catch {
      return c;
    }
  };
  const fimFmt = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "full", timeStyle: "short", timeZone: "UTC" });
  const segundos = (ms: number) => segundosSemSinal(ms, sep);
  const total = linhas[0]?.total ?? 0;
  const meuPassado = linhasPassado.find((l) => l.eu) ?? null;
  const melhoria = maiorMelhoria(linhasPassado);
  const filtrado = pais !== null || nivel !== null;

  const ficha = (x: DesafioSemanal) => (
    <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
      <dt className="text-texto-3">{t.pista}</dt><dd>{pista(x.pista)}</dd>
      <dt className="text-texto-3">{t.carro}</dt><dd>{rotuloCarro(x.carro, lang, x.jogo)}</dd>
      <dt className="text-texto-3">{t.condicao}</dt><dd>{condicoes[x.condicao] ?? x.condicao}</dd>
    </dl>
  );

  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="text-texto-2">{t.texto}</p>
      {!conta ? (
        <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
      ) : falhou ? (
        <p role="alert">{t.erro}</p>
      ) : (
        <>
          {erro && <p role="alert" className="text-vermelho-dado">{erro === "entrar" ? t.erroEntrar : t.erroSair}</p>}
          {!atual ? (
            <Cartao titulo={t.estaSemana} idTitulo="esta-semana">
              <p className="text-texto-2">{t.semDesafio}</p>
            </Cartao>
          ) : (
            <>
              <Cartao titulo={t.estaSemana} idTitulo="esta-semana">
                {ficha(atual)}
                <p className="text-texto-2">{t.ate.replace("{data}", fimFmt.format(janela(atual.semana).fim))}</p>
                <div id="participar" className="flex flex-col gap-3 border-t border-linha pt-3">
                  {dentro ? (
                    <>
                      <p className="text-lg">{t.dentro} {dentro.mostrar_pais ? t.dentroPais : t.dentroSemPais}</p>
                      <form action={entrarDesafio} className="flex flex-wrap items-center gap-3">
                        <input type="hidden" name="lang" value={lang} />
                        <input type="hidden" name="desafio" value={atual.id} />
                        <label className="flex min-h-11 items-center gap-2">
                          <input type="checkbox" name="mostrar_pais" value="1" defaultChecked={dentro.mostrar_pais} className="size-5" />
                          {t.mostrarPais}
                        </label>
                        <button type="submit" className={botao2}>{t.guardar}</button>
                      </form>
                      <form action={sairDesafio} className="flex flex-col gap-2">
                        <input type="hidden" name="lang" value={lang} />
                        <input type="hidden" name="desafio" value={atual.id} />
                        <p className="text-sm text-texto-3">{t.sairTexto}</p>
                        <button type="submit" className={botao2}>{t.sair}</button>
                      </form>
                    </>
                  ) : (
                    <form action={entrarDesafio} className="flex flex-col gap-3">
                      <input type="hidden" name="lang" value={lang} />
                      <input type="hidden" name="desafio" value={atual.id} />
                      <p className="text-texto-2">{t.entrarTexto}</p>
                      <label className="flex min-h-11 items-center gap-2">
                        <input type="checkbox" name="mostrar_pais" value="1" className="size-5" />
                        {t.mostrarPais}
                      </label>
                      <button type="submit" className={botao}>{t.entrar}</button>
                    </form>
                  )}
                </div>
              </Cartao>

              <Cartao titulo={t.preparacao} idTitulo="preparacao">
                {prep ? (
                  <>
                    <p>{t.prepMelhor.replace("{t}", tempoVolta(prep.melhor_ms, sep))}</p>
                    {prep.ideal_ms !== null && prep.margem_ms !== null && prep.margem_ms > 0 && (
                      <p>{t.prepIdeal.replace("{t}", tempoVolta(prep.ideal_ms, sep)).replace("{s}", segundos(prep.margem_ms))}</p>
                    )}
                    {prep.curva !== null && prep.curva_perda_ms !== null && (
                      <p>{t.prepCurva.replace("{n}", String(prep.curva)).replace("{s}", segundos(prep.curva_perda_ms))}</p>
                    )}
                  </>
                ) : (
                  <p className="text-texto-2">{t.prepNada}</p>
                )}
                <p className="text-sm text-texto-3">{t.prepVoz}</p>
              </Cartao>

              <Cartao titulo={t.classificacao} idTitulo="classificacao">
                <form method="get" className="flex flex-wrap items-end gap-3">
                  <label className="flex flex-col gap-1">
                    {t.filtroPais}
                    <select name="pais" defaultValue={pais ?? ""} className={campo}>
                      <option value="">{t.todos}</option>
                      {/* Só os países que alguém mostra (e o filtro atual). */}
                      {paisesVisiveis.map((c) => <option key={c} value={c}>{fmtPais(c)}</option>)}
                    </select>
                  </label>
                  <label className="flex flex-col gap-1">
                    {t.filtroNivel}
                    <select name="nivel" defaultValue={nivel ?? ""} className={campo}>
                      <option value="">{t.todos}</option>
                      {NIVEIS.map((n) => <option key={n} value={n}>{niveis[n] ?? n}</option>)}
                    </select>
                  </label>
                  <button type="submit" className={botao2}>{t.filtrar}</button>
                </form>
                {linhas.length === 0 ? (
                  <p className="text-texto-2">{filtrado ? t.vaziaFiltro : t.vazia}</p>
                ) : (
                  <>
                    <p className="text-texto-2">{total === 1 ? t.participantesUm : t.participantes.replace("{n}", String(total))}</p>
                    <div className="relative overflow-x-auto" tabIndex={0} role="region" aria-labelledby="classificacao">
                      <table className="w-full text-left">
                        <caption className="sr-only">{t.classificacao}</caption>
                        <thead>
                          <tr className="border-b border-linha-forte text-sm text-texto-3">
                            <th scope="col" className="p-2 text-right">{t.posicao}</th>
                            <th scope="col" className="p-2">{t.piloto}</th>
                            <th scope="col" className="p-2">{t.pais}</th>
                            <th scope="col" className="p-2">{t.licenca}</th>
                            <th scope="col" className="p-2 text-right">{t.melhor}</th>
                            <th scope="col" className="p-2 text-right">{t.voltas}</th>
                          </tr>
                        </thead>
                        <tbody>
                          {linhas.map((l) => (
                            <tr key={`${l.posicao}-${l.nome_publico}`} className={`border-b border-linha ${l.eu ? "bg-superficie-2 font-semibold" : ""}`}>
                              <td className="p-2 text-right font-titulo tabular-nums">{l.posicao}</td>
                              <th scope="row" className="p-2 font-normal">{l.nome_publico}{l.eu && <> {t.tu}</>}</th>
                              <td className="p-2">{fmtPais(l.pais)}</td>
                              <td className="p-2">{l.nivel ? niveis[l.nivel] ?? l.nivel : "—"}</td>
                              <td className={`p-2 text-right font-titulo tabular-nums ${l.posicao === 1 ? "text-roxo" : ""}`}>{tempoVolta(l.melhor_ms, sep)}</td>
                              <td className="p-2 text-right tabular-nums">{l.voltas}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  </>
                )}
              </Cartao>
            </>
          )}

          {passado && (
            <Cartao titulo={t.semanaPassada} idTitulo="semana-passada">
              {ficha(passado)}
              {meuPassado ? (
                <p className="text-lg">
                  {t.resultado.replace("{pos}", String(meuPassado.posicao)).replace("{total}", String(meuPassado.total))
                    .replace("{t}", tempoVolta(meuPassado.melhor_ms, sep))}
                </p>
              ) : (
                <p className="text-texto-2">{t.naoParticipaste}</p>
              )}
              {linhasPassado.length > 0 && (
                <>
                  <h3 className="font-semibold">{t.podio}</h3>
                  <ol className="flex flex-col gap-1">
                    {linhasPassado.filter((l) => l.posicao <= 3).map((l) => (
                      <li key={l.posicao} className="flex gap-3">
                        <span className="w-6 text-right font-titulo tabular-nums">{l.posicao}</span>
                        <span>{l.nome_publico}</span>
                        <span className="font-titulo tabular-nums">{tempoVolta(l.melhor_ms, sep)}</span>
                      </li>
                    ))}
                  </ol>
                  {melhoria && (
                    <p>{t.maiorMelhoria.replace("{nome}", melhoria.nome_publico).replace("{s}", segundos(melhoria.melhoria_ms))}</p>
                  )}
                </>
              )}
              {meuPassado && (
                <div className="flex flex-col gap-2 border-t border-linha pt-3">
                  <h3 className="font-semibold">{t.cartao}</h3>
                  <p className="text-texto-2">{t.cartaoTexto}</p>
                  {/* eslint-disable-next-line @next/next/no-img-element -- imagem gerada pelo servidor, privada */}
                  <img src={`/${lang}/conta/desafio-semanal/cartao/${passado.id}`} alt={t.alt} width={216} height={270}
                    className="rounded-lg border border-linha" />
                  <a href={`/${lang}/conta/desafio-semanal/cartao/${passado.id}`} download={`lapsmate-desafio-${passado.semana}.png`}
                    className={`${botao2} inline-flex items-center`}>
                    {t.descarregar}
                  </a>
                </div>
              )}
            </Cartao>
          )}
        </>
      )}
      <p className="text-sm text-texto-3">{t.nota}</p>
      <p className="text-sm text-texto-3">
        {premio ? textoRegra(premio, { convite: "", campeonato: "", desafio: t.premiosRegra }, dataPremio(premio.ligadoDesde)) : t.premios}
      </p>
    </div>
  );
}
