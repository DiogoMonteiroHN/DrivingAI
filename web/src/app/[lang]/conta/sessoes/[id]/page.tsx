import Link from "next/link";
import { Suspense } from "react";
import { notFound } from "next/navigation";
import { cookies } from "next/headers";
import { analiseValida, COOKIE_ANALISE, FUSO, hasLocale, HTML_LANG, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { CircleCheck, Flag, Trophy } from "lucide-react";
import { Cartao, CartaoResumo, Resumo } from "../../../_painel/blocos";
import { condicaoDaSessao, temperaturaDaSessao, tipoDaSessao } from "@/lib/biblioteca";
import { ondeAnulada, textoAnulada, zonasDaSessao } from "@/lib/anulada";
import { lerAnuladas } from "@/lib/anulada-dados";
import { escolherMapa, numerosOficiais } from "@/lib/mapa";
import { emPreparacao, tracadoDaPista } from "@/lib/pista-real";
import pistasOsm from "../../../../../../public/dados/pistas-osm.json";
import { grelhaMicrosetores } from "@/lib/microsetores";
import { nomeCarroDaSessao } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { diferenca, idPista, melhorVolta, tempoVolta } from "@/lib/tempos";
import { separarTravagens } from "@/lib/travagens";
import { PedaisVolante } from "./pedais";
import { AbrirVoltas } from "./abrir-voltas";
import { EquipaSessao } from "./equipa";
import { type Medida, TabelaCurvas } from "./curvas";
import { MapaPista } from "./mapa";
import { GrelhaMicrosetores } from "./microsetores";
import { PartilharSetup, type VoltaComSetup } from "./partilhar";
import { ExportarSetup } from "./exportar";
import { importavel } from "@/lib/setup-ficheiro";
import { setupsDoPiloto } from "@/lib/equipa-factos";
import { Debrief } from "./debrief";
import { PARAMETRO_FALAR } from "@/lib/conversa-pagina";
import { lerDebrief } from "@/lib/debrief-dados";
import { lerResultado, SETUP_IA_ABERTO } from "@/lib/setup-ia";
import { SetupIa } from "./setup-ia";
import { SetupRecomendado } from "./recomendado";
import { AreaAnalise, Interruptor, PainelAvancado, SoNoSimples } from "./modo";

type Volta = {
  id: string;
  numero: number;
  tempo_ms: number | null;
  valida: boolean;
  s1_ms: number | null;
  s3_ms: number | null;
  microsetores_ms: number[] | null;
  mapa: unknown;
  ficheiro_storage: string | null;
  partilhada?: boolean;
  corner_metrics: Medida[];
};
type Sessao = {
  id: string; created_at: string; jogo: string; pista: string; carro: string; tipo_sessao: string; condicoes: unknown; laps: Volta[];
};

const JOGOS: Record<string, string> = { "f1-25": "F1 25", iracing: "iRacing", acc: "ACC", lmu: "Le Mans Ultimate" };
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

// O debrief chama a IA numa server action desta página: até 60 s (pedido e uma repetição).
export const maxDuration = 60;

// Uma sessão: as voltas, com a melhor marcada e a diferença de cada uma para ela.
export default async function SessaoDetalhe({ params, searchParams }: PageProps<"/[lang]/conta/sessoes/[id]">) {
  const { lang, id: idPedido } = await params;
  const q = await searchParams;
  const id = idPedido.toLowerCase();
  if (!hasLocale(lang) || !UUID.test(id)) notFound();
  const d = await getDictionary(lang);
  const sep = SEP_DECIMAL[lang];
  const t = d.conta.sessoes;
  const conta = await exigirConta(lang, `/${lang}/conta/sessoes/${id}`);
  if (!conta) notFound();
  const { data, error } = await conta.supabase
    .from("sessions")
    .select("id, created_at, jogo, pista, carro, tipo_sessao, condicoes, laps(id, numero, tempo_ms, valida, s1_ms, s3_ms, microsetores_ms, mapa, ficheiro_storage, partilhada, corner_metrics(curva, delta_ms, travagem_m, vmin_kmh, aceleracao_m))")
    .eq("id", id)
    .eq("user_id", conta.user.id)
    .maybeSingle();
  if (error) {
    return (
      <>
        <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
          <p role="alert">{t.erro}</p>
        </div>
      </>
    );
  }
  if (!data) notFound();
  const s = data as Sessao;
  // Sem a conversa (erro a ler), a página mostra-se na mesma, sem o debrief.
  const [debrief, { data: comPlano }, anuladas] = await Promise.all([
    lerDebrief(conta.supabase, id),
    conta.supabase.rpc("tenho_debrief"),
    lerAnuladas(conta.supabase, id),
  ]);
  // A última sugestão de setup desta sessão (só o dono a lê; erro a ler: começa vazia).
  const { data: sugestao } = await conta.supabase
    .from("setup_sugestoes")
    .select("resposta, created_at")
    .eq("session_id", id)
    .maybeSingle();
  const voltas = [...s.laps].sort((a, b) => a.numero - b.numero);
  const melhor = melhorVolta(voltas);
  // Empate: a melhor é a primeira a fazer o tempo (como na F1).
  const nMelhor = voltas.find((v) => v.valida && melhor !== null && v.tempo_ms === melhor)?.numero ?? null;
  const pid = idPista(s.pista);
  // A categoria no F1 25 (F1 2026, F2…), quando se sabe; nos outros jogos o carro é um código e não
  // se mostra.
  const carro = nomeCarroDaSessao(s, lang);
  const fmtData = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeStyle: "short", timeZone: FUSO[lang] });
  const tipos = t.tipos as Record<string, string>;
  // Pedais e volante (3.14): se a leitura falhar, a sessão mostra-se sem o cartão.
  const comSetup = await voltasComSetup(conta.supabase, voltas, s);
  const mapa = escolherMapa(voltas);
  // As travagens da volta do mapa: uma muito longe das outras voltas não se desenha.
  const medidas = (daVolta: boolean) => voltas.filter((v) => (v.numero === mapa?.volta) === daVolta).map((v) => v.corner_metrics ?? []);
  const travagens = separarTravagens(medidas(true).flat(), medidas(false));
  const oficiais = numerosOficiais(s.jogo, s.condicoes);
  // Onde cada volta foi anulada, com a mesma numeração das curvas do mapa e das medidas.
  const zonas = zonasDaSessao(voltas);
  const onde = new Map(voltas.filter((v) => !v.valida).map((v) => [v.numero, ondeAnulada(anuladas.get(v.numero), zonas)]));
  const tiposOnde = new Set([...onde.values()].map((o) => o?.tipo));
  const { idade, tentativas, limite_piloto, teto } = t.conversa.erros;
  // Simples ou avançado (modo.tsx): o avançado só se carrega a quem o liga.
  const analise = analiseValida((await cookies()).get(COOKIE_ANALISE)?.value);
  return (
    <>
      <AreaAnalise inicial={analise} lang={lang} sessao={s.id} t={d.conta.avancado.modo}>
        <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
          <h1 id="titulo" className="font-titulo text-4xl font-bold">
            {JOGOS[s.jogo] ?? s.jogo} · {pid === null ? t.pistaDesconhecida : rotuloPista(s.pista, t.pistaId, lang, s.jogo)}{carro && ` · ${carro}`}
          </h1>
          {voltas.length > 0 && <Interruptor />}
        </div>
        <Link href={`/${lang}/conta/sessoes`} className="inline-flex min-h-11 w-fit items-center underline">{t.voltar}</Link>
        <p className="text-texto-2">
          {tipos[s.tipo_sessao] ?? s.tipo_sessao} · {t.quando}: {fmtData.format(new Date(s.created_at))}
        </p>
        <Resumo>
          <CartaoResumo icone={Trophy} cor="roxo" rotulo={t.melhor} valor={tempoVolta(melhor, sep)} valorNaCor />
          <CartaoResumo icone={Flag} cor="texto-2" rotulo={t.resumo.voltas} valor={String(voltas.length)} />
          <CartaoResumo icone={CircleCheck} cor="verde" rotulo={t.resumo.validas} valor={String(voltas.filter((v) => v.valida).length)} />
        </Resumo>
        {voltas.length > 0 && <PainelAvancado />}
        {/* A tua equipa (3.5) e o debrief, colados e logo no topo: são estes os factos que o
            engenheiro recebe. A página espera por eles (leituras curtas): a entrar depois,
            empurravam o resto para baixo. */}
        <EquipaSessao supabase={conta.supabase} userId={conta.user.id} sessao={s} voltas={voltas.map((v) => ({ ...v, anulada_m: anuladas.get(v.numero) }))}
          codigo={HTML_LANG[lang]} sep={sep} t={t.equipa} aChegar={d.conta.avancado.aChegar} compostos={d.conta.estilo.compostos} campos={d.biblioteca.nomesValores} />
        {debrief && (
          <Cartao titulo={t.debrief.titulo} idTitulo="debrief-titulo">
            {/* Sem nenhuma volta com tempo não há de que falar: nem se mostra o botão da conversa por voz. */}
            <Debrief lang={lang} sessao={id} inicial={debrief} semPlano={comPlano === false} t={t.debrief} nomes={t.equipa.nomes}
              comDados={voltas.some((v) => v.tempo_ms)}
              conversa={{ falar: t.conversa.falar, motivos: { idade, tentativas, limite_piloto, teto }, aberta: q[PARAMETRO_FALAR] === "1" ? t.conversa : null }} />
          </Cartao>
        )}
        {voltas.length === 0 ? (
          <p>{t.semVoltas}</p>
        ) : (
          <Cartao>
          <div className="relative overflow-x-auto" tabIndex={0} role="region" aria-labelledby="titulo">
            <table className="w-full text-left">
              <caption className="sr-only">{t.voltas}</caption>
              <thead>
                <tr className="border-b border-linha-forte text-sm text-texto-3">
                  <th scope="col" className="p-2">{t.volta}</th>
                  <th scope="col" className="p-2 text-right">{t.tempo}</th>
                  <th scope="col" className="p-2 text-right">{t.paraMelhor}</th>
                  <th scope="col" className="p-2">{t.estado}</th>
                </tr>
              </thead>
              <tbody>
                {voltas.map((v) => {
                  const eMelhor = v.numero === nMelhor;
                  return (
                    <tr key={v.numero} className="border-b border-linha">
                      <th scope="row" className="p-2 font-normal">{v.numero}</th>
                      <td className={`p-2 text-right font-titulo tabular-nums ${eMelhor ? "text-roxo" : ""}`}>
                        {tempoVolta(v.tempo_ms, sep)}
                      </td>
                      <td className="p-2 text-right tabular-nums">{v.valida ? diferenca(v.tempo_ms, melhor, sep) : "—"}</td>
                      <td className="p-2">
                        {eMelhor ? t.aMelhor : v.valida ? (v.tempo_ms ? t.valida : t.semTempo) : textoAnulada(onde.get(v.numero), t.anulada, sep) ?? t.invalida}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          {tiposOnde.has("curva") && <p className="text-sm text-texto-3">{t.anulada.notaCurva}</p>}
          {tiposOnde.has("inicio") && <p className="text-sm text-texto-3">{t.anulada.notaInicio}</p>}
          </Cartao>
        )}
        <SoNoSimples o="mapa">
        <MapaPista escolhido={mapa} real={tracadoDaPista(pistasOsm, s.jogo, pid)} preparar={emPreparacao(pistasOsm, s.jogo, pid)}
          travagens={travagens.certas} duvidosas={travagens.duvidosas}
          oficiais={oficiais ? new Set(voltas.flatMap((v) => (v.corner_metrics ?? []).map((m) => m.curva))) : null} t={t.mapa} />
        </SoNoSimples>
        <GrelhaMicrosetores g={grelhaMicrosetores(voltas)} t={t.microsetores} sep={sep} />
        <SoNoSimples o="curvas">
        <TabelaCurvas voltas={voltas.map((v) => ({ ...v, corner_metrics: v.corner_metrics ?? [] }))} t={t.curvas} sep={sep} />
        </SoNoSimples>
        {/* Pedais e volante (3.14): à parte, a página não espera pelos downloads. */}
        <Suspense fallback={<p className="text-texto-3" role="status">{t.pedais.aCarregar}</p>}>
          <PedaisVolante supabase={conta.supabase} voltas={voltas} oficiais={oficiais} t={t.pedais as unknown as Record<string, string>}
            chuva={/chuva/.test(condicaoTexto(s.condicoes))} lang={HTML_LANG[lang]} sep={sep} />
        </Suspense>
        {/* Voltas abertas para estudar (2.8): só válidas, com tempo e com a telemetria enviada. */}
        <AbrirVoltas lang={lang} sessao={s.id} sep={sep} t={t.abrir}
          voltas={voltas.filter((v) => v.valida && v.tempo_ms && v.ficheiro_storage)
            .map((v) => ({ id: v.id, numero: v.numero, tempo_ms: v.tempo_ms as number, partilhada: v.partilhada === true }))}
          erro={q.erro === "abrir"} estado={q.aberta === "1" || q.aberta === "0" ? q.aberta : null} />
        <PartilharSetup
          lang={lang}
          sessao={s.id}
          voltas={comSetup.map((v) => ({ numero: v.numero, tempo_ms: v.tempo_ms, partilhado: v.partilhado }))}
          melhor={nMelhor}
          condicao={condicaoDaSessao(s.condicoes)}
          tipo={tipoDaSessao(s.tipo_sessao)}
          temperatura={temperaturaDaSessao(s.condicoes)}
          erro={q.erro === "partilhar" || q.erro === "regras" || q.erro === "limite" ? q.erro : null}
          t={d.biblioteca.partilhar}
          condicoes={d.conta.progresso.condicoes as Record<string, string>}
          tipos={d.biblioteca.tipos as Record<string, string>}
          sep={sep}
        />
        {/* O setup de uma volta num ficheiro .json (2.8): só no browser, com o que já está na página. */}
        {importavel(s) && <ExportarSetup
          sessao={{ jogo: s.jogo, carro: s.carro, pista: s.pista }}
          voltas={comSetup.filter((v) => !v.trocado).map((v) => ({ numero: v.numero, tempo_ms: v.tempo_ms, setup: v.setup }))}
          melhor={nMelhor}
          condicao={condicaoDaSessao(s.condicoes)}
          tipo={tipoDaSessao(s.tipo_sessao)}
          temperatura={temperaturaDaSessao(s.condicoes)}
          lang={lang}
          t={d.biblioteca.ficheiro}
          tPartilhar={d.biblioteca.partilhar}
          condicoes={d.conta.progresso.condicoes as Record<string, string>}
          tipos={d.biblioteca.tipos as Record<string, string>}
          sep={sep}
        />}
        <Cartao titulo={SETUP_IA_ABERTO ? t.setupIa.titulo : `${t.setupIa.titulo} (${d.painel.emBreve})`} idTitulo="setup-ia-titulo">
          <SetupIa
            lang={lang}
            sessao={id}
            inicial={lerResultado((sugestao as { resposta?: unknown } | null)?.resposta)}
            criada={(() => {
              const c = (sugestao as { created_at?: unknown } | null)?.created_at;
              return typeof c === "string" && !Number.isNaN(Date.parse(c)) ? fmtData.format(new Date(c)) : null;
            })()}
            semPlano={comPlano === false}
            aberto={SETUP_IA_ABERTO}
            semSetupNoJogo={s.jogo === "lmu"}
            t={t.setupIa}
            nomes={d.biblioteca.nomesValores as Record<string, string>}
            sep={sep}
          />
        </Cartao>
        {/* Setup da biblioteca recomendado pelo engenheiro (2.8): à parte, como os pedais. */}
        <Suspense fallback={null}>
          <SetupRecomendado supabase={conta.supabase} sessao={id} jogo={s.jogo} pista={s.pista} condicoes={s.condicoes}
            lang={lang} sep={sep} t={t.recomendado} ver={d.biblioteca.ver} semTempo={d.biblioteca.semTempo}
            niveis={d.conta.licenca.niveis as Record<string, string>} />
        </Suspense>
        <p className="text-sm text-texto-3">{oficiais ? t.notaDetalheOficial : t.notaDetalhe}</p>
      </AreaAnalise>
    </>
  );
}

type Supabase = NonNullable<Awaited<ReturnType<typeof exigirConta>>>["supabase"];

/** Voltas válidas com tempo que têm o setup guardado (só o dono o lê), e se já foram
 *  partilhadas. Consultas à parte: se falharem (por exemplo, a tabela ainda não existe),
 *  a sessão mostra-se sem a secção de partilhar. */
async function voltasComSetup(supabase: Supabase, voltas: Volta[], s: { jogo: string; tipo_sessao: string }): Promise<(VoltaComSetup & { trocado: boolean })[]> {
  if (!voltas.some((v) => v.valida && v.tempo_ms)) return [];
  const ids = voltas.map((v) => v.id);
  const [{ data: setups, error }, { data: publicos }] = await Promise.all([
    supabase.from("lap_setups").select("lap_id, setup").in("lap_id", ids),
    supabase.rpc("meus_setups_partilhados", { p_laps: ids }),
  ]);
  if (error || !setups) return [];
  const temSetup = new Map(setups.map((x) => [x.lap_id as string, x.setup as unknown]));
  const meus = (publicos ?? []) as { lap_id: string; id: string }[];
  const partilhado = new Map(meus.map((x) => [x.lap_id, x.id]));
  // Contam as voltas todas para saber qual é o do piloto; um que não o seja só se mostra se já estiver
  // partilhado (para o poder retirar).
  const lidas = voltas.filter((v) => temSetup.has(v.id)).map((v) => ({ ...v, setup: temSetup.get(v.id) }));
  const dele = new Set(setupsDoPiloto(lidas, s).map((v) => v.id));
  return lidas
    .filter((v) => v.valida && v.tempo_ms && (dele.has(v.id) || partilhado.has(v.id)))
    .map((v) => ({ numero: v.numero, tempo_ms: v.tempo_ms as number, partilhado: partilhado.get(v.id) ?? null, setup: v.setup, trocado: !dele.has(v.id) }));
}

/** A condição da sessão em texto (para saber se choveu), ou "". */
function condicaoTexto(c: unknown): string {
  if (!c || typeof c !== "object" || Array.isArray(c)) return "";
  const o = c as Record<string, unknown>;
  return [o.condicao, o.inicio, o.fim].filter((x) => typeof x === "string").join(" ").toLowerCase();
}
