import Link from "next/link";
import { notFound } from "next/navigation";
import { HTML_LANG, hasLocale, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import {
  type Campeonato, estadoCampeonato, lerMotivo, type LinhaCampeonato, type LinhaPais, type LinhaRonda, MINIMO_REGIONAL,
  type Regiao, type Ronda,
} from "@/lib/campeonatos";
import { exigirConta } from "@/lib/conta";
import { rotuloCarro } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { lerRegras, textoRegra } from "@/lib/recompensas";
import { tempoVolta } from "@/lib/tempos";
import { Cartao } from "../../_painel/blocos";
import { entrarCampeonato, sairCampeonato } from "./acoes";

const botao = "min-h-11 w-fit bg-botao px-6 font-titulo font-bold uppercase tracking-wider text-white";
const botao2 = "min-h-11 w-fit border border-linha-forte px-6 font-titulo font-bold uppercase tracking-wider";

// Campeonatos por país, entre países e por região (passo 4.8, PLANO §4.22): o calendário,
// entrar (só com a morada num dos países e, nos regionais, na região), a classificação dos pilotos, a das seleções e cada ronda. Só no
// painel; só aparece quem entra. Sem prémios por agora.
export default async function Campeonatos({ params, searchParams }: PageProps<"/[lang]/conta/campeonatos">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const sp = await searchParams;
  const id = typeof sp.id === "string" && /^\d{1,18}$/.test(sp.id) ? Number(sp.id) : null;
  const numRonda = typeof sp.ronda === "string" && /^\d{1,2}$/.test(sp.ronda) ? Number(sp.ronda) : null;
  const motivo = lerMotivo(sp.motivo);
  const erro = sp.erro === "entrar" || sp.erro === "sair" ? sp.erro : null;
  const d = await getDictionary(lang);
  const t = d.conta.campeonatos;
  const sep = SEP_DECIMAL[lang];
  const conta = await exigirConta(lang, id ? `/${lang}/conta/campeonatos?id=${id}` : `/${lang}/conta/campeonatos`);
  // Prémio (dias de Pro grátis), só se o Super Admin o ligou (20261220047000).
  const regras = conta ? await conta.supabase.rpc("recompensas_publicas") : null;
  const premio = regras && !regras.error ? lerRegras(regras.data).campeonato : undefined;
  const dataPremio = (v: string) => new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeStyle: "long", timeZone: "UTC" }).format(new Date(v));
  const agora = new Date();

  let falhou = false;
  let lista: Campeonato[] = [];
  let rondas: Ronda[] = [];
  let meus = new Set<number>();
  let linhas: LinhaCampeonato[] = [];
  let selecoes: LinhaPais[] = [];
  let ronda: LinhaRonda[] = [];
  let regioes: Regiao[] = [];
  let minha: Regiao | null = null;
  if (conta) {
    const [c, r, p, rg, mr] = await Promise.all([
      conta.supabase.from("campeonatos")
        .select("id, nome, jogo, carro, paises, nivel, seguranca_minima, pontos, pilotos_por_pais, regiao")
        .order("id", { ascending: false }).limit(50),
      conta.supabase.from("campeonato_rondas").select("campeonato_id, numero, pista, condicao, inicio, fim, tempo_minimo_ms")
        .order("numero").limit(1000),
      conta.supabase.from("campeonato_participantes").select("campeonato_id").eq("user_id", conta.user.id).is("saiu_em", null),
      conta.supabase.from("regioes").select("pais, codigo, nome").limit(500),
      conta.supabase.rpc("minha_regiao"),
    ]);
    falhou = !!c.error || !!r.error || !!p.error || !!rg.error || !!mr.error;
    regioes = (rg.data ?? []) as Regiao[];
    minha = ((mr.data ?? []) as Regiao[])[0] ?? null;
    lista = (c.data ?? []) as Campeonato[];
    // Um campeonato mais antigo do que os 50 da lista também se abre pelo endereço.
    if (id !== null && !lista.some((x) => x.id === id)) {
      const um = await conta.supabase.from("campeonatos")
        .select("id, nome, jogo, carro, paises, nivel, seguranca_minima, pontos, pilotos_por_pais, regiao").eq("id", id).maybeSingle();
      falhou ||= !!um.error;
      if (um.data) lista = [...lista, um.data as Campeonato];
    }
    rondas = (r.data ?? []) as Ronda[];
    meus = new Set(((p.data ?? []) as { campeonato_id: number }[]).map((x) => x.campeonato_id));
    if (id !== null && lista.some((x) => x.id === id)) {
      const [cl, sel, ro] = await Promise.all([
        conta.supabase.rpc("classificacao_campeonato", { p_id: id }),
        conta.supabase.rpc("classificacao_campeonato_paises", { p_id: id }),
        numRonda !== null ? conta.supabase.rpc("resultado_ronda_campeonato", { p_id: id, p_numero: numRonda }) : null,
      ]);
      falhou ||= !!cl.error || !!sel.error || !!ro?.error;
      linhas = (cl.data ?? []) as LinhaCampeonato[];
      selecoes = (sel.data ?? []) as LinhaPais[];
      ronda = (ro?.data ?? []) as LinhaRonda[];
    }
  }

  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const niveis = d.conta.licenca.niveis as Record<string, string>;
  const estados = t.estados as Record<string, string>;
  const motivos = t.motivos as Record<string, string>;
  const pista = (p: string) => rotuloPista(p, d.conta.sessoes.pistaId, lang);
  const nomePais = new Intl.DisplayNames([HTML_LANG[lang]], { type: "region" });
  const fmtPais = (c: string) => {
    try {
      return nomePais.of(c) ?? c;
    } catch {
      return c;
    }
  };
  const dataFmt = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "medium", timeStyle: "short", timeZone: "UTC" });
  const rondasDe = (cid: number) => rondas.filter((r) => r.campeonato_id === cid);
  const atual = id !== null ? lista.find((x) => x.id === id) ?? null : null;
  const nomeRegiao = (c: Campeonato) =>
    c.regiao ? regioes.find((x) => x.pais === c.paises[0] && x.codigo === c.regiao)?.nome ?? c.regiao : null;
  const lugar = (c: Campeonato) => c.regiao ? `${nomeRegiao(c)} (${fmtPais(c.paises[0])})` : c.paises.map(fmtPais).join(", ");
  // Regional com poucos participantes: a classificação só traz a linha do próprio (e nada a
  // quem não entrou, por isso uma lista vazia num regional não quer dizer "ninguém entrou").
  const poucos = !!atual?.regiao && (linhas[0]?.total ?? 0) < MINIMO_REGIONAL;
  const avisoPoucos = (linhas.length > 0 ? t.poucosPilotos : t.poucosPilotosFora).replace("{n}", String(MINIMO_REGIONAL));

  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{atual ? atual.nome : t.titulo}</h1>
      {!conta ? (
        <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
      ) : falhou ? (
        <p role="alert">{t.erro} <Link href={`/${lang}/conta/campeonatos${id !== null ? `?id=${id}` : ""}`} className="underline">{t.tentarOutraVez}</Link></p>
      ) : !atual ? (
        <>
          <p className="text-texto-2">{t.texto}</p>
          {id !== null && <p role="alert">{t.naoExiste}</p>}
          {lista.length === 0 ? (
            <p className="text-lg text-texto-2">{t.nenhum}</p>
          ) : (
            <ul className="flex flex-col gap-3">
              {lista.map((c) => (
                <li key={c.id}>
                  <Cartao>
                    <h2 className="font-titulo text-2xl font-bold">
                      <Link href={`/${lang}/conta/campeonatos?id=${c.id}`} className="underline">{c.nome}</Link>
                    </h2>
                    <p className="text-texto-2">
                      {estados[estadoCampeonato(rondasDe(c.id), agora)]} · {lugar(c)}
                      {c.nivel && <> · {niveis[c.nivel] ?? c.nivel}</>}
                      {meus.has(c.id) && <> · {t.estasDentro}</>}
                    </p>
                  </Cartao>
                </li>
              ))}
            </ul>
          )}
        </>
      ) : (
        <>
          <p><Link href={`/${lang}/conta/campeonatos`} className="underline">{t.voltar}</Link></p>
          {erro && <p role="alert" className="text-vermelho-dado">{erro === "entrar" ? t.erroEntrar : t.erroSair}</p>}

          <Cartao titulo={t.regras} idTitulo="regras">
            <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
              <dt className="text-texto-3">{t.paises}</dt><dd>{atual.paises.map(fmtPais).join(", ")}</dd>
              {atual.regiao && (<><dt className="text-texto-3">{t.regiao}</dt><dd>{nomeRegiao(atual)}</dd></>)}
              <dt className="text-texto-3">{t.carro}</dt><dd>{rotuloCarro(atual.carro, lang, atual.jogo)}</dd>
              <dt className="text-texto-3">{t.nivel}</dt><dd>{atual.nivel ? niveis[atual.nivel] ?? atual.nivel : t.todosNiveis}</dd>
              {atual.seguranca_minima !== null && (<><dt className="text-texto-3">{t.seguranca}</dt><dd>{atual.seguranca_minima}</dd></>)}
              <dt className="text-texto-3">{t.pontos}</dt><dd className="tabular-nums">{atual.pontos.join(" · ")}</dd>
              {atual.paises.length > 1 && (<><dt className="text-texto-3">{t.selecao}</dt><dd>{t.selecaoTexto.replace("{n}", String(atual.pilotos_por_pais))}</dd></>)}
            </dl>
            <div id="participar" className="flex flex-col gap-3 border-t border-linha pt-3">
              {motivo && motivo !== "ok" && <p role="alert" className="text-vermelho-dado">{motivos[motivo]}</p>}
              {meus.has(atual.id) ? (
                <form action={sairCampeonato} className="flex flex-col gap-2">
                  <input type="hidden" name="lang" value={lang} />
                  <input type="hidden" name="campeonato" value={atual.id} />
                  <p className="text-lg">{t.estasDentro}</p>
                  <p className="text-sm text-texto-3">{t.sairTexto}</p>
                  <button type="submit" className={botao2}>{t.sair}</button>
                </form>
              ) : rondasDe(atual.id).length === 0 ? (
                <p className="text-texto-2">{motivos.semRondas}</p>
              ) : estadoCampeonato(rondasDe(atual.id), agora) === "acabado" ? (
                <p className="text-texto-2">{motivos.fechado}</p>
              ) : (
                <form action={entrarCampeonato} className="flex flex-col gap-3">
                  <input type="hidden" name="lang" value={lang} />
                  <input type="hidden" name="campeonato" value={atual.id} />
                  <p className="text-texto-2">{atual.regiao ? t.entrarTextoRegiao : t.entrarTexto}</p>
                  {atual.regiao && (
                    <p className="text-sm text-texto-3">
                      {minha ? t.tuaRegiao.replace("{regiao}", `${minha.nome} (${fmtPais(minha.pais)})`) : t.regiaoNaoReconhecida}
                    </p>
                  )}
                  <button type="submit" className={botao}>{t.entrar}</button>
                </form>
              )}
            </div>
          </Cartao>

          <Cartao titulo={t.calendario} idTitulo="calendario">
            {rondasDe(atual.id).length === 0 ? (
              <p className="text-texto-2">{t.semCalendario}</p>
            ) : (
              <ol className="flex flex-col gap-2">
                {rondasDe(atual.id).map((r) => {
                  const comecou = Date.parse(r.inicio) <= agora.getTime();
                  return (
                    <li key={r.numero} className="flex flex-wrap gap-x-3">
                      <span className="font-titulo tabular-nums">{t.ronda.replace("{n}", String(r.numero))}</span>
                      <span>{pista(r.pista)} · {condicoes[r.condicao] ?? r.condicao}</span>
                      <span className="text-texto-2">{dataFmt.format(new Date(r.inicio))} – {dataFmt.format(new Date(r.fim))} UTC</span>
                      {comecou && (
                        <Link href={`/${lang}/conta/campeonatos?id=${atual.id}&ronda=${r.numero}#ronda`} className="underline">{t.verRonda}</Link>
                      )}
                    </li>
                  );
                })}
              </ol>
            )}
          </Cartao>

          <Cartao titulo={t.classificacao} idTitulo="classificacao">
            {linhas.some((l) => l.eu && l.fora === "seguranca") && <p role="alert" className="text-vermelho-dado">{t.desqualificado}</p>}
            {linhas.some((l) => l.eu && l.fora === "morada") && <p role="alert" className="text-vermelho-dado">{atual.regiao ? t.foraRegiao : t.foraMorada}</p>}
            {poucos && <p className="text-texto-2">{avisoPoucos}</p>}
            {linhas.length === 0 ? (
              poucos ? null :
              <p className="text-texto-2">{t.vazia}</p>
            ) : (
              <div className="relative overflow-x-auto" tabIndex={0} role="region" aria-labelledby="classificacao">
                <table className="w-full text-left">
                  <caption className="sr-only">{t.classificacao}</caption>
                  <thead>
                    <tr className="border-b border-linha-forte text-sm text-texto-3">
                      <th scope="col" className="p-2 text-right">{t.posicao}</th>
                      <th scope="col" className="p-2">{t.piloto}</th>
                      <th scope="col" className="p-2">{t.pais}</th>
                      <th scope="col" className="p-2 text-right">{t.pontos}</th>
                      <th scope="col" className="p-2 text-right">{t.vitorias}</th>
                      <th scope="col" className="p-2 text-right">{t.rondas}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {linhas.map((l) => (
                      <tr key={`${l.posicao}-${l.nome_publico}`} className={`border-b border-linha ${l.eu ? "bg-superficie-2 font-semibold" : ""}`}>
                        <td className="p-2 text-right font-titulo tabular-nums">{l.posicao}</td>
                        <th scope="row" className="p-2 font-normal">{l.nome_publico}{l.eu && <> {t.tu}</>}</th>
                        <td className="p-2">{fmtPais(l.pais)}</td>
                        <td className="p-2 text-right font-titulo tabular-nums">{l.pontos}</td>
                        <td className="p-2 text-right tabular-nums">{l.vitorias}</td>
                        <td className="p-2 text-right tabular-nums">{l.rondas}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </Cartao>

          {atual.paises.length > 1 && (
            <Cartao titulo={t.selecoes} idTitulo="selecoes">
              <ol className="flex flex-col gap-1">
                {selecoes.map((s) => (
                  <li key={s.pais} className="flex gap-3">
                    <span className="w-6 text-right font-titulo tabular-nums">{s.posicao}</span>
                    <span className="min-w-32">{fmtPais(s.pais)}</span>
                    <span className="font-titulo tabular-nums">{t.pontosN.replace("{n}", String(s.pontos))}</span>
                    <span className="text-texto-2">{s.pilotos === 1 ? t.pilotosUm : t.pilotosN.replace("{n}", String(s.pilotos))}</span>
                  </li>
                ))}
              </ol>
            </Cartao>
          )}

          {numRonda !== null && (
            <Cartao titulo={t.ronda.replace("{n}", String(numRonda))} idTitulo="ronda">
              {poucos && <p className="text-texto-2">{avisoPoucos}</p>}
              {ronda.length === 0 ? (
                poucos ? null :
                <p className="text-texto-2">{t.rondaVazia}</p>
              ) : (
                <>
                <p className="text-sm text-texto-3">{t.rondaLugares}</p>
                <ol className="flex flex-col gap-1">
                  {ronda.map((l) => (
                    <li key={l.posicao} className={`flex flex-wrap gap-3 ${l.eu ? "font-semibold" : ""}`}>
                      <span className="w-6 text-right font-titulo tabular-nums">{l.posicao}</span>
                      <span>{l.nome_publico}{l.eu && <> {t.tu}</>}</span>
                      <span className="text-texto-2">{fmtPais(l.pais)}</span>
                      <span className="font-titulo tabular-nums">{tempoVolta(l.melhor_ms, sep)}</span>
                      <span className="tabular-nums">{t.pontosN.replace("{n}", String(l.pontos))}</span>
                    </li>
                  ))}
                </ol>
                </>
              )}
            </Cartao>
          )}
        </>
      )}
      <p className="text-sm text-texto-3">{t.nota}</p>
      {premio ? (
        <>
          <p className="text-sm text-texto-3">{textoRegra(premio, { convite: "", campeonato: t.premiosRegra, desafio: "" }, dataPremio(premio.ligadoDesde))}</p>
          <p className="text-sm text-texto-3">{t.regioes}</p>
        </>
      ) : <p className="text-sm text-texto-3">{t.emPreparacao}</p>}
    </div>
  );
}
