import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { ondeMaisPerco } from "@/lib/duelo";
import { carregarDuelo, type Duelo, type OpcaoDuelo } from "@/lib/duelo-dados";
import { idValido } from "@/lib/equipa";
import { tracadoDaPista } from "@/lib/pista-real";
import { nomeCarroCerto } from "@/lib/carros";
import { voltasDeCategoriaCerta } from "@/lib/carros-dados";
import { rotuloPista } from "@/lib/pistas";
import { idPista, tempoVolta } from "@/lib/tempos";
import pistasOsm from "../../../../../../public/dados/pistas-osm.json";
import { Cartao, Separadores } from "../../../_painel/blocos";
import { mudarPartilhaDuelo } from "./acoes";
import { fraseResumo, GraficoTracos, MapaDuelo, TabelaDuelo } from "./vistas";

type Equipa = { id: string; nome: string };

// Duelo com um colega de equipa, curva a curva (passo 3.12, PLANO §4.20).
export default async function DueloPage({ params, searchParams }: PageProps<"/[lang]/conta/equipa/duelo">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const sp = await searchParams;
  const pedida = idValido(sp.equipa);
  const [a, b] = [idValido(sp.a), idValido(sp.b)];
  const d = await getDictionary(lang);
  const t = d.conta.duelo as unknown as Record<string, string>;
  const sep = SEP_DECIMAL[lang];
  const aqui = `/${lang}/conta/equipa/duelo${pedida ? `?equipa=${pedida}` : ""}`;
  const conta = await exigirConta(lang, aqui);
  let equipas: Equipa[] = [];
  let equipa: Equipa | null = null;
  let partilho = false;
  let opcoes: OpcaoDuelo[] = [];
  let falhou = false;
  let escolhida: OpcaoDuelo | null = null;
  let duelo: Duelo | null = null;
  let certas = new Set<string>();
  if (conta) {
    const { data: membro, error: e1 } = await conta.supabase
      .from("team_members")
      .select("team_id, teams(id, nome)")
      .eq("user_id", conta.user.id)
      .is("left_at", null);
    falhou = !!e1;
    equipas = ((membro ?? []) as unknown as { teams: Equipa | null }[])
      .map((m) => m.teams)
      .filter((e): e is Equipa => !!e)
      .sort((x, y) => x.nome.localeCompare(y.nome));
    equipa = equipas.find((e) => e.id === pedida) ?? equipas[0] ?? null;
    if (equipa) {
      const [p, o] = await Promise.all([
        conta.supabase.rpc("duelo_partilho", { team: equipa.id }),
        conta.supabase.rpc("duelo_opcoes", { team: equipa.id }),
      ]);
      falhou ||= !!p.error || !!o.error;
      partilho = p.data === true;
      opcoes = (o.data ?? []) as OpcaoDuelo[];
      // Só um par que a função devolveu; sem escolha, o primeiro.
      escolhida = opcoes.find((x) => x.minha_volta === a && x.volta_colega === b) ?? opcoes[0] ?? null;
      // A função não diz se a categoria do carro é certa: vê-se nas sessões das voltas de F1.
      const deF1 = opcoes.filter((x) => x.jogo === "f1-25" && x.carro === "f1").flatMap((x) => [x.minha_volta, x.volta_colega]);
      [duelo, certas] = await Promise.all([
        escolhida && carregarDuelo(conta.supabase, escolhida),
        voltasDeCategoriaCerta(conta.supabase, deF1),
      ]);
    }
  }
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  // "F1 2026" só com a categoria confirmada em todas as voltas de que se fala.
  const carro = (o: OpcaoDuelo, os: OpcaoDuelo[]) =>
    nomeCarroCerto(o.carro, os.every((x) => certas.has(x.minha_volta) && certas.has(x.volta_colega)), lang, o.jogo) ?? o.carro;
  const tituloGrupo = (o: OpcaoDuelo, os = [o]) =>
    [rotuloPista(o.pista, d.conta.sessoes.pistaId, lang, o.jogo), carro(o, os), condicoes[o.condicao] ?? o.condicao].join(" · ");
  const link = (o: OpcaoDuelo) =>
    `/${lang}/conta/equipa/duelo?equipa=${equipa?.id}&a=${o.minha_volta}&b=${o.volta_colega}`;
  // Agrupado pelo jogo, pista, carro e condição (não pelo título: dois jogos podem dar o mesmo).
  const chave = (o: OpcaoDuelo) => JSON.stringify([o.jogo, o.pista, o.carro, o.condicao]);
  const porChave = new Map<string, OpcaoDuelo[]>();
  for (const o of opcoes) porChave.set(chave(o), [...(porChave.get(chave(o)) ?? []), o]);
  const grupos = [...porChave.values()];
  const curvaLonga = d.conta.sessoes.curvas.curvaLonga;
  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      {!conta ? (
        <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
      ) : falhou ? (
        <p role="alert">{t.erro}</p>
      ) : !equipa ? (
        <p className="text-lg text-texto-2">{d.conta.equipa.semEquipa}</p>
      ) : (
        <>
          <p className="text-texto-2">{t.texto}</p>
          {equipas.length > 1 && (
            <Separadores rotulo={d.conta.equipa.equipaRotulo}
              itens={equipas.map((e) => ({ href: `/${lang}/conta/equipa/duelo?equipa=${e.id}`, texto: e.nome, atual: e.id === equipa?.id }))} />
          )}
          {sp.erro === "1" && <p role="alert">{t.erroGuardar}</p>}
          {sp.guardado === "1" && <p role="status" className="text-texto-2">{t.guardado}</p>}
          <Cartao titulo={t.partilhaTitulo} idTitulo="duelo-partilha">
            <p>{partilho ? t.partilhaSim : t.partilhaNao}</p>
            <p className="text-texto-2">{t.partilhaExplica}</p>
            <form action={mudarPartilhaDuelo}>
              <input type="hidden" name="lang" value={lang} />
              <input type="hidden" name="equipa" value={equipa.id} />
              <input type="hidden" name="partilhar" value={partilho ? "nao" : "sim"} />
              <button type="submit" className={partilho
                ? "min-h-11 cursor-pointer rounded-lg border border-linha-forte px-4 font-semibold"
                : "min-h-11 cursor-pointer rounded-lg bg-botao px-4 font-semibold text-white"}>
                {partilho ? t.desligar : t.ligar}
              </button>
            </form>
          </Cartao>
          {partilho && opcoes.length === 0 && <p className="text-lg text-texto-2">{t.nenhum}</p>}
          {grupos.length > 0 && (
            <nav aria-labelledby="duelo-escolher" className="flex flex-col gap-3">
              <h2 id="duelo-escolher" className="font-titulo text-2xl font-bold">{t.escolher}</h2>
              <ul className="flex flex-col gap-3">
                {grupos.map((os) => (
                  <li key={chave(os[0])} className="flex flex-col gap-1">
                    <span className="text-sm text-texto-3">{tituloGrupo(os[0], os)}</span>
                    <ul className="flex flex-wrap gap-2">
                      {os.map((o) => {
                        const atual = o === escolhida;
                        return (
                          <li key={o.volta_colega}>
                            <Link href={link(o)} scroll={false} aria-current={atual ? "page" : undefined}
                              className={`flex min-h-11 items-center rounded-lg border px-4 text-sm ${
                                atual ? "border-linha-forte bg-superficie font-semibold" : "border-linha text-texto-2 hover:text-texto"}`}>
                              {t.contra.replace("{colega}", o.colega)}
                            </Link>
                          </li>
                        );
                      })}
                    </ul>
                  </li>
                ))}
              </ul>
            </nav>
          )}
          {escolhida && !duelo && <p role="alert">{t.indisponivel}</p>}
          {escolhida && duelo && (
            <>
              <Cartao titulo={tituloGrupo(escolhida)} idTitulo="duelo-resumo">
                <p className="text-lg">{fraseResumo(ondeMaisPerco(duelo.curvas), duelo.curvas.filter((c) => c.perdaMs !== null).length, escolhida.colega, sep, t)}</p>
                <dl className="grid grid-cols-2 gap-3 tabular-nums">
                  <div>
                    <dt className="text-sm text-texto-3">{t.tu}</dt>
                    <dd className="font-titulo text-3xl font-bold">{tempoVolta(escolhida.meu_ms, sep)}</dd>
                  </div>
                  <div>
                    <dt className="text-sm text-texto-3">{escolhida.colega}</dt>
                    <dd className="font-titulo text-3xl font-bold text-cobre">{tempoVolta(escolhida.colega_ms, sep)}</dd>
                  </div>
                </dl>
              </Cartao>
              <Cartao titulo={t.tracosTitulo} idTitulo="duelo-tracos">
                <GraficoTracos pontos={duelo.pontos} curvas={duelo.curvas} comprimentoM={duelo.comprimentoM}
                  colega={escolhida.colega} t={t} curvaCurta={d.conta.sessoes.curvas.curva} />
              </Cartao>
              {duelo.mapa && (
                <Cartao titulo={t.mapaTitulo} idTitulo="duelo-mapa">
                  <MapaDuelo mapa={duelo.mapa.mapa} curvas={duelo.curvas} colega={escolhida.colega} sep={sep} t={t} curvaLonga={curvaLonga} oficiais={duelo.oficiais}
                    real={tracadoDaPista(pistasOsm, escolhida.jogo, idPista(escolhida.pista))} osm={d.conta.sessoes.mapa.real} />
                </Cartao>
              )}
              <Cartao titulo={t.tabelaTitulo} idTitulo="duelo-tabela">
                {duelo.curvas.length === 0 ? <p className="text-texto-2">{t.semCurvas}</p> : (
                  <TabelaDuelo curvas={duelo.curvas} colega={escolhida.colega} sep={sep} t={t} curvaLonga={curvaLonga} />
                )}
                <p className="text-sm text-texto-3">{duelo.numeracaoDaSessao ? t.numeracao : t.numeracaoPropria}</p>
              </Cartao>
            </>
          )}
        </>
      )}
      <p className="text-sm text-texto-3">{t.nota}</p>
    </div>
  );
}
