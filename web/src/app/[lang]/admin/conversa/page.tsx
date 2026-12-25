import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { type ReactNode, Suspense } from "react";
import { ChevronDown, CircleCheck, CircleDashed } from "lucide-react";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import {
  agruparVozes, AVISO_PCT, erroDaBase, erroDaFuncao, type EstadoConversa, type Falta, lerEstado, type Limite, LIMITES,
  LINGUAS_CONVERSA, LINGUAS_PRONTAS, type LinguaConversa, mostrarLimite, numeroDoPasso, oQueFalta, PAPEIS, type Papel, paraCampo,
  type Passo, passoAberto, percentagem,
} from "@/lib/conversa-admin";
import { pedirConversaAdmin } from "@/lib/conversa-admin-dados";
import { duracao, euros } from "@/lib/custos";
import type { ClienteConfirmado } from "@/lib/supabase-cliente";
import { listarVozes } from "@/lib/voz-admin";
import { Cartao } from "../../_painel/blocos";
import { TRACO } from "../../_painel/icones";
import {
  definirLigada, definirLimites, definirLinguas, definirQuem, definirSegredo, definirTreino, type ErroVozes,
} from "./acoes";
import { BotaoAplicar, EnsaioTexto, EscolhaVoz, FormVozes } from "./agente";

// Super Admin → Conversa por voz (docs/CHAMADA.md): preparar, ligar e vigiar a conversa do debrief.
// Um passo de cada vez, por ordem: abre-se sozinho o primeiro que falta. Lê e escreve só pelas
// funções da base de dados e pela função `chamada`. Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };
// "Aplicar o agente" são vários pedidos seguidos à ElevenLabs.
export const maxDuration = 60;

const FEITO: Record<string, string> = {
  treino: "Data guardada.",
  treino_apagado: "Data apagada. A conversa por voz deixou de funcionar até haver uma data nova.",
  chave: "Chave guardada.",
  segredo: "Segredo guardado. Aplica outra vez o agente (passo 4).",
  vozes: "Vozes guardadas. Falta aplicar o agente (passo 4) para passarem a valer.",
  agente: "Agente atualizado.",
  agente_criado: "Agente criado na ElevenLabs.",
  limites: "Limites guardados. Se mudaste a duração máxima, aplica outra vez o agente (passo 4).",
  linguas: "Línguas guardadas.",
  ligada: "Conversa por voz ligada.",
  desligada: "Conversa por voz desligada. As que estavam a decorrer acabam na resposta seguinte.",
  pilotos: "Guardado: os pilotos também a podem usar.",
  so_admin: "Guardado: só tu a vês.",
};
const ERROS: Record<string, string> = {
  quando: "Escreve o dia e a hora em que desligaste o treino. Não pode ser no futuro.",
  segredo: "Não foi guardado: não tem o formato certo. Copia-o outra vez, inteiro e sem espaços.",
  segredo_ligada: "Este segredo só se troca com a conversa por voz desligada. Desliga-a primeiro, no cartão do estado.",
  linguas: "Escolhe pelo menos uma língua.",
  lingua_por_preparar: "Essa língua ainda não está preparada no servidor. Tira o visto e guarda outra vez.",
  confirmar: "Para abrir aos pilotos, marca primeiro a confirmação.",
  falta: "Não foi ligada: ainda falta alguma coisa. Vê a lista no estado.",
  valor: "Não foi guardado: um dos valores não é aceite. Nada mudou.",
  sessao: "Não foi guardado: a tua sessão acabou. Entra outra vez e repete.",
  migracao: "A base de dados ainda não tem a conversa por voz. Pede ao Claude para aplicar a migração.",
  falhou: "Não foi guardado: a base de dados não respondeu. Tenta outra vez.",
  agente_tempo: "A ElevenLabs demorou demais e não se sabe se acabou. Espera dois minutos e carrega outra vez: continua onde parou.",
  agente_sessao: "Nada foi aplicado: a tua sessão acabou. Entra outra vez e repete.",
  agente_funcao: "Nada foi aplicado: a função «chamada» ainda não está publicada no Supabase. Pede ao Claude para a publicar.",
  agente_desligada: "Nada foi aplicado: falta a chave (passo 2) ou as vozes desta língua (passo 3).",
  agente_falhou: "A ElevenLabs recusou ou não respondeu. Vê se a chave (passo 2) está certa e tem as permissões, e carrega outra vez: continua onde parou.",
};
const ERROS_VOZES: Record<ErroVozes, string> = {
  voz: "Falta escolher alguma voz, ou um dos ids está errado. São precisas as quatro.",
  vozes_iguais: "Há duas vozes iguais. Cada uma tem de ser diferente, para se perceber quem fala.",
};
const FALTAS: Record<Falta, string> = {
  treino: "Dizer quando desligaste o treino",
  chave: "Guardar a chave da ElevenLabs",
  vozes: "Escolher as vozes",
  agente: "Aplicar o agente",
  espera: "Esperar até 5 minutos pelo primeiro acerto automático dos minutos gastos. Recarrega a página daqui a pouco. Se ao fim de meia hora ainda aqui estiver, pede ajuda ao Claude.",
  outro: "Uma coisa que esta página não conhece. Pede ajuda ao Claude.",
};
const PAPEL: Record<Papel, string> = {
  engenheiro: "Engenheiro (fala quase sempre)",
  voz1: "Performance, setup e sistemas",
  voz2: "Pneus e energia",
  voz3: "Estratega, diretor, spotter e meteorologia",
};
const LIMITE: Record<Limite, string> = {
  max_segundos: "Duração máxima (minutos)",
  max_respostas: "Respostas do engenheiro",
  minutos_piloto_mes: "Minutos de quem paga",
  minutos_beta_mes: "Minutos da beta e das ofertas",
  teto_eur_piloto: "Euros por piloto",
  teto_minutos_mes: "Minutos de todos",
  teto_eur_mes: "Euros de todos",
  creditos_reserva: "Créditos que ficam para o outro negócio",
};
const GRUPOS: { titulo: string; nota: string; campos: Limite[] }[] = [
  { titulo: "Cada conversa", nota: "Ao chegar ao máximo, o engenheiro despede-se.", campos: ["max_segundos", "max_respostas"] },
  { titulo: "Cada piloto, por mês", nota: "Pára no primeiro limite a que chegar.", campos: ["minutos_piloto_mes", "minutos_beta_mes", "teto_eur_piloto"] },
  { titulo: "Todos juntos, por mês", nota: `Aos ${AVISO_PCT}% recebes um aviso. Aos 100% ninguém começa outra conversa.`, campos: ["teto_minutos_mes", "teto_eur_mes"] },
  { titulo: "Conta da ElevenLabs", nota: "Quando o saldo chega a este valor, ninguém começa outra conversa.", campos: ["creditos_reserva"] },
];

const nomeLingua = new Intl.DisplayNames(["pt-PT"], { type: "language", languageDisplay: "standard" });
const NOME = (l: string) => {
  const n = nomeLingua.of(l) ?? l;
  return n.charAt(0).toLocaleUpperCase("pt-PT") + n.slice(1);
};
const nf = new Intl.NumberFormat("pt-PT");
const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeStyle: "short", timeZone: "Europe/Lisbon" });

const PRINCIPAL = "min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white";
const SECUNDARIO = "min-h-11 w-fit cursor-pointer rounded-lg border border-linha-forte px-4";
const CAMPO = "min-h-11 w-full rounded-lg border border-linha-forte bg-fundo px-3";
const NOTA = "rounded-lg border border-linha-forte bg-fundo p-3";
const rotulo = "text-sm text-texto-3";

/** Um passo: fechado mostra o número, o nome e se está feito. */
function PassoCartao({ passo, titulo, estado, aberto, children }: {
  passo: Passo; titulo: string; estado: "feito" | "falta" | "opcional"; aberto: Passo | null; children: ReactNode;
}) {
  const Icone = estado === "feito" ? CircleCheck : CircleDashed;
  return (
    <details id={`passo-${passo}`} open={aberto === passo} className="group scroll-mt-8 rounded-cartao border border-linha bg-superficie shadow-cartao">
      <summary className="flex min-h-14 cursor-pointer list-none items-center gap-3 px-4 py-3 sm:px-5 [&::-webkit-details-marker]:hidden">
        <h2 className="flex min-w-0 flex-1 gap-3 font-titulo text-xl leading-tight font-bold sm:text-2xl">
          <span className="w-5 shrink-0 tabular-nums">{numeroDoPasso(passo)}.</span>
          <span>{titulo}</span>
        </h2>
        {estado === "opcional" ? <span className="shrink-0 text-sm text-texto-3">Opcional</span> : (
          <span className={`flex shrink-0 items-center gap-1.5 text-sm ${estado === "feito" ? "text-verde" : "text-amarelo"}`}>
            <Icone aria-hidden size={18} strokeWidth={TRACO} />{estado === "feito" ? "Feito" : "Por fazer"}
          </span>
        )}
        <ChevronDown aria-hidden size={20} strokeWidth={TRACO} className="shrink-0 text-texto-3 group-open:rotate-180" />
      </summary>
      <div className="flex flex-col gap-4 border-t border-linha p-4 sm:p-5">{children}</div>
    </details>
  );
}

/** Quanto se gastou do teto, com um traço nos 70%. */
function Barra({ nome, usado, teto, texto }: { nome: string; usado: number; teto: number; texto: string }) {
  const pct = percentagem(usado, teto);
  const cor = pct >= 100 ? "bg-vermelho-dado" : pct >= AVISO_PCT ? "bg-amarelo" : "bg-verde";
  return (
    <div className="flex flex-col gap-2">
      <p className="flex flex-wrap justify-between gap-x-3 text-sm">
        <span>{nome}</span>
        <span className="tabular-nums">{texto} ({nf.format(pct)}%)</span>
      </p>
      <div role="meter" aria-label={nome} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.min(pct, 100)} aria-valuetext={`${texto}, ${pct}%`}
        className="relative h-3 bg-superficie-2">
        <div className={`h-full ${cor}`} style={{ width: `${Math.min(pct, 100)}%` }} />
        <div aria-hidden className="absolute -inset-y-1 w-0.5 bg-texto" style={{ left: `${AVISO_PCT}%` }} />
      </div>
    </div>
  );
}

const SALDO: Record<ReturnType<typeof erroDaFuncao>, string> = {
  desligada: "Aparece aqui depois de guardares a chave (passo 2).",
  funcao: "Ainda não se consegue ler: a função «chamada» não está publicada no Supabase.",
  sessao: "Não foi possível ler: entra outra vez.",
  tempo: "A ElevenLabs não respondeu. Recarrega a página daqui a pouco.",
  falhou: "A ElevenLabs recusou ou não respondeu. Se continuar, vê se a chave (passo 2) está certa.",
};
async function Saldo({ supabase }: { supabase: ClienteConfirmado }) {
  const r = await pedirConversaAdmin(supabase, { acao: "saldo" });
  const { creditos, reserva } = r.corpo ?? {};
  if (r.status !== 200 || typeof creditos !== "number" || typeof reserva !== "number") return <p className="text-texto-2">{SALDO[erroDaFuncao(r)]}</p>;
  const livres = creditos - reserva;
  return (
    <>
      <p className="font-titulo text-3xl leading-tight font-bold tabular-nums">{nf.format(creditos)} créditos</p>
      <p className={livres > 0 ? "text-texto-2" : "text-vermelho-dado"}>
        {livres > 0
          ? `${nf.format(reserva)} ficam para o outro negócio. Sobram ${nf.format(livres)} para as conversas.`
          : `Já chegou à reserva de ${nf.format(reserva)}: ninguém começa uma conversa até haver mais créditos.`}
      </p>
    </>
  );
}

/** As quatro vozes de cada língua, escolhidas pelo nome (a lista é a da conta da ElevenLabs). */
async function VozesPorLingua({ supabase, lang, estado }: { supabase: ClienteConfirmado; lang: string; estado: EstadoConversa }) {
  const lista = await listarVozes(supabase);
  // Ao browser vão só o id e o nome.
  const { propostas, outras } = agruparVozes((lista ?? []).map(({ id, nome }) => ({ id, nome })));
  return (
    <>
      {lista ? <p className={rotulo}>Podes ouvir cada uma antes de guardar. Ouvir gasta alguns créditos da conta.</p> : (
        <p role="alert" className={NOTA}>
          Não foi possível ler as vozes da conta. Vê se há chave em Super Admin, Voz. Entretanto podes colar os ids.
        </p>
      )}
      {estado.linguas.map((l) => (
        <FormVozes key={l} tituloId={`vozes-${l}`} erros={ERROS_VOZES}>
          <input type="hidden" name="lang" value={lang} />
          <input type="hidden" name="lingua" value={l} />
          <h3 id={`vozes-${l}`} className="font-titulo text-xl font-bold">{NOME(l)}</h3>
          {PAPEIS.map((p) => (lista ? (
            <EscolhaVoz key={p} lang={lang} lingua={l} papel={p} rotulo={PAPEL[p]} guardada={estado.vozes[l]?.[p]}
              grupos={[{ nome: "Propostas", vozes: propostas }, { nome: "Outras da conta", vozes: outras }]} />
          ) : (
            <label key={p} className="flex flex-col gap-1">
              <span className="text-sm">{PAPEL[p]}</span>
              <input name={p} defaultValue={estado.vozes[l]?.[p] ?? ""} required minLength={8} maxLength={64} pattern="[A-Za-z0-9]{8,64}"
                autoComplete="off" spellCheck={false} placeholder="Id da voz" className={CAMPO} />
            </label>
          )))}
          {lista && (
            <details>
              <summary className="flex min-h-11 w-fit cursor-pointer items-center underline">A voz que quero não está na lista</summary>
              <div className="flex flex-col gap-3 pt-2">
                <p className="text-sm text-texto-3">Cola o id da voz, que aparece na ElevenLabs. Vale mais do que o que escolheste na lista.</p>
                <div className="grid gap-3 sm:grid-cols-2">
                  {PAPEIS.map((p) => (
                    <label key={p} className="flex flex-col gap-1">
                      <span className={rotulo}>{PAPEL[p]}</span>
                      <input name={`${p}_id`} minLength={8} maxLength={64} pattern="[A-Za-z0-9]{8,64}" autoComplete="off" spellCheck={false} className={CAMPO} />
                    </label>
                  ))}
                </div>
              </div>
            </details>
          )}
        </FormVozes>
      ))}
    </>
  );
}

/** Escrever um segredo. Só entra: nada do que está guardado volta à página. */
function Segredo({ lang, nome, rotulo: r, min }: { lang: string; nome: string; rotulo: string; min: number }) {
  return (
    <form action={definirSegredo} className="flex flex-wrap items-end gap-3">
      <input type="hidden" name="lang" value={lang} />
      <input type="hidden" name="nome" value={nome} />
      <label className="flex flex-1 basis-64 flex-col gap-1 sm:max-w-sm">
        <span className={rotulo}>{r}</span>
        <input name="valor" type="password" autoComplete="new-password" required minLength={min} maxLength={200} className={CAMPO} />
      </label>
      <button type="submit" className={nome === "elevenlabs" ? PRINCIPAL : SECUNDARIO}>Guardar</button>
    </form>
  );
}

export default async function ConversaAdmin({ params, searchParams }: PageProps<"/[lang]/admin/conversa">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const q = await searchParams;
  const { data, error } = await supabase.rpc("admin_chamada");
  const e = error ? null : lerEstado(data);
  if (!e) {
    const migracao = erroDaBase(error?.code) === "migracao";
    return (
      <div className="mx-auto flex w-full max-w-4xl flex-col gap-6">
        <h1 className="font-titulo text-4xl font-bold">Conversa por voz</h1>
        <p role="alert">{migracao ? ERROS.migracao : "Não foi possível ler a configuração. Recarrega a página; se continuar, pede ajuda ao Claude."}</p>
      </div>
    );
  }
  const falta = oQueFalta(e);
  const aberto = passoAberto(q.passo, e);
  const feito = (p: Falta) => (falta.includes(p) ? "falta" : "feito");
  const ok = typeof q.ok === "string" && Object.hasOwn(FEITO, q.ok) ? FEITO[q.ok] : null;
  const campo = typeof q.campo === "string" && Object.hasOwn(LIMITES, q.campo) ? (q.campo as Limite) : null;
  const erro = q.erro === "limite" && campo
    ? `«${LIMITE[campo]}» tem de ser um número de ${nf.format(LIMITES[campo].min)} a ${nf.format(LIMITES[campo].max)}. Nada foi guardado.`
    : typeof q.erro === "string" ? (Object.hasOwn(ERROS, q.erro) ? ERROS[q.erro] : ERROS.falhou) : null;
  const linguaAgente = (l: LinguaConversa) => LINGUAS_PRONTAS.includes(l) && e.vozes[l] !== undefined && e.segredos.elevenlabs.guardado;
  const linguasPossiveis = LINGUAS_CONVERSA.filter((l) => LINGUAS_PRONTAS.includes(l) || e.linguas.includes(l));
  const porPreparar = LINGUAS_CONVERSA.filter((l) => !linguasPossiveis.includes(l));
  const teto = e.limites.teto_minutos_mes * 60;
  const oculto = <input type="hidden" name="lang" value={lang} />;
  const passoDaFalta = (f: Falta): Passo | null => (f === "espera" || f === "outro" ? null : f);

  return (
    <div className="mx-auto flex w-full max-w-4xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">Conversa por voz</h1>
      <p className="max-w-[70ch] text-texto-2">
        O piloto fala com o engenheiro no debrief, de viva voz. Segue os passos por ordem: a página abre sozinha o próximo que falta.
      </p>
      {ok && <p role="status" className="rounded-cartao border border-linha bg-superficie p-3">{ok}</p>}
      {erro && <p role="alert" className="rounded-cartao border border-vermelho-dado bg-superficie p-3">{erro}</p>}

      <div className="grid gap-5 md:grid-cols-2">
        <Cartao titulo={!e.ligada ? "Desligada" : e.soAdmin ? "Ligada só para ti" : "Ligada para os pilotos"} idTitulo="estado">
          <p className="text-texto-2">
            {!e.ligada ? "Os pilotos não veem nada." : e.soAdmin ? "Os pilotos ainda não veem nada."
              : "Veem-na os pilotos com plano pago e 18 anos ou mais."}
          </p>
          {falta.length > 0 ? (
            <>
              <p>{e.ligada ? "Mas falta isto, e sem isto pode não funcionar:" : "Para a ligares, falta:"}</p>
              <ul className="flex list-disc flex-col pl-5">
                {falta.map((f) => {
                  const passo = passoDaFalta(f);
                  return (
                    <li key={f} className="py-1">
                      {passo ? <a href={`/${lang}/admin/conversa?passo=${passo}#passo-${passo}`} className="inline-flex min-h-8 items-center underline">{FALTAS[f]} (passo {numeroDoPasso(passo)})</a> : FALTAS[f]}
                    </li>
                  );
                })}
              </ul>
            </>
          ) : !e.ligada && <p>Está tudo pronto. Liga-a no passo {numeroDoPasso("ligar")}.</p>}
          {e.ligada && (
            <form action={definirLigada} className="flex flex-col gap-2">
              {oculto}
              <input type="hidden" name="ligada" value="nao" />
              <button type="submit" className={SECUNDARIO}>Desligar já</button>
              <p className={rotulo}>As conversas a decorrer acabam na resposta seguinte.</p>
            </form>
          )}
        </Cartao>

        <Cartao titulo="Este mês" idTitulo="mes">
          <Barra nome="Minutos" usado={e.mes.segundos} teto={teto} texto={`${duracao(e.mes.segundos)} de ${duracao(teto)}`} />
          <Barra nome="Euros" usado={e.mes.eur} teto={e.limites.teto_eur_mes} texto={`${euros(e.mes.eur)} de ${euros(e.limites.teto_eur_mes)}`} />
          {(percentagem(e.mes.segundos, teto) >= 100 || percentagem(e.mes.eur, e.limites.teto_eur_mes) >= 100) && (
            <p>O teto está cheio: ninguém começa outra conversa até ao dia 1, ou até o subires no passo {numeroDoPasso("limites")}.</p>
          )}
          <p className={rotulo}>
            {e.mes.chamadas === 1 ? "1 conversa" : `${nf.format(e.mes.chamadas)} conversas`}. O traço marca os {AVISO_PCT}%: aí recebes um aviso.
            Conta também o tempo reservado para as conversas a decorrer.
          </p>
          <h3 className="border-t border-linha pt-3 font-titulo text-xl font-bold">Saldo da ElevenLabs</h3>
          <Suspense fallback={<p className="text-texto-2">A ler o saldo…</p>}><Saldo supabase={supabase} /></Suspense>
        </Cartao>
      </div>

      <PassoCartao passo="treino" titulo="Desligar o treino na ElevenLabs" estado={feito("treino")} aberto={aberto}>
        <p>Na ElevenLabs, em Terms and Privacy, Data use, desliga o uso dos conteúdos para treino. Depois escreve aqui quando o fizeste.</p>
        <p className={rotulo}>
          {e.treinoEm ? `Desligado em ${quando.format(new Date(e.treinoEm))}, dito por ti.` : "Sem esta data, a conversa não liga: a voz dos pilotos podia ser usada para treinar os modelos deles."}
        </p>
        <form action={definirTreino} className="flex flex-wrap items-end gap-3">
          {oculto}
          <label className="flex flex-col gap-1">
            <span className={rotulo}>Dia e hora (de Lisboa)</span>
            <input name="quando" type="datetime-local" required defaultValue={e.treinoEm ? paraCampo(new Date(e.treinoEm)) : undefined}
              className={`${CAMPO} [[data-theme=escuro]_&]:[color-scheme:dark]`} />
          </label>
          <button type="submit" className={PRINCIPAL}>Guardar a data</button>
        </form>
        {e.treinoEm && (
          <form action={definirTreino} className="flex flex-wrap items-center gap-3 border-t border-linha pt-4">
            {oculto}
            <input type="hidden" name="apagar" value="sim" />
            <p className="flex-1 basis-64 text-sm text-texto-2">Voltaste a ligar o treino? Apaga a data: a conversa pára para todos.</p>
            <button type="submit" className={SECUNDARIO}>Apagar a data</button>
          </form>
        )}
      </PassoCartao>

      <PassoCartao passo="chave" titulo="Guardar a chave da ElevenLabs" estado={feito("chave")} aberto={aberto}>
        <p className={NOTA}>
          Esta chave é de uma conta partilhada com outro negócio. O LapsMate só toca no agente que ele próprio criou (e no segredo e
          no aviso que o servem), e pára quando o saldo chega à reserva do passo {numeroDoPasso("limites")}.
        </p>
        <p>Cria a chave na ElevenLabs com permissão para agentes, webhooks e leitura da conta, e cola-a aqui.</p>
        <p className={rotulo}>
          {e.segredos.elevenlabs.guardado
            ? `Guardada${e.segredos.elevenlabs.em ? ` em ${quando.format(new Date(e.segredos.elevenlabs.em))}` : ""}. Nunca se mostra; para a mudar, cola a nova.`
            : "Ainda sem chave."}{" "}Fica cifrada e só o servidor a lê.
        </p>
        <Segredo lang={lang} nome="elevenlabs" rotulo="Chave da ElevenLabs" min={20} />
        <details>
          <summary className="flex min-h-11 w-fit cursor-pointer items-center underline">Os outros dois segredos</summary>
          <div className="flex flex-col gap-4 pt-2">
            <p className="text-sm text-texto-2">
              Não precisas de os escrever: o passo {numeroDoPasso("agente")} cria-os sozinho. Só os mudes se te pedirem, com a conversa desligada, e
              aplica depois o agente.
            </p>
            {(["modelo", "webhook"] as const).map((n) => (
              <div key={n} className="flex flex-col gap-2">
                <p className="text-sm">
                  {n === "modelo" ? "Segredo do modelo" : "Segredo do aviso do fim"}: {e.segredos[n].guardado
                    ? `guardado${e.segredos[n].em ? ` em ${quando.format(new Date(e.segredos[n].em))}` : ""}` : "por criar"}.
                </p>
                <Segredo lang={lang} nome={n} rotulo="Novo valor" min={n === "modelo" ? 43 : 16} />
              </div>
            ))}
          </div>
        </details>
      </PassoCartao>

      <PassoCartao passo="vozes" titulo="Escolher as vozes" estado={feito("vozes")} aberto={aberto}>
        <p>Escolhe quatro vozes diferentes: a do engenheiro e três para os especialistas, quando ele lhes passa a palavra.</p>
        <Suspense fallback={<p className="text-texto-2">A ler as vozes da conta…</p>}><VozesPorLingua supabase={supabase} lang={lang} estado={e} /></Suspense>
      </PassoCartao>

      <PassoCartao passo="agente" titulo="Aplicar o agente" estado={feito("agente")} aberto={aberto}>
        <p>Cria o agente do LapsMate na ElevenLabs, ou atualiza-o, com as vozes e a duração máxima desta página. Repetir não cria outro.</p>
        {e.agentePorAtualizar && <p className={NOTA}>O segredo do modelo mudou: aplica outra vez, senão o engenheiro não responde.</p>}
        {e.linguas.map((l) => (
          <div key={l} className="flex flex-col gap-2">
            <h3 className="font-titulo text-xl font-bold">{NOME(l)}</h3>
            <p className={rotulo}>{e.agentes.includes(l) ? `Já existe. Na ElevenLabs chama-se «LapsMate debrief ${l}».` : "Ainda não existe."}</p>
            {linguaAgente(l) ? <BotaoAplicar lang={lang} lingua={l} texto={e.agentes.includes(l) ? "Aplicar outra vez" : "Aplicar o agente"} />
              : <p>{LINGUAS_PRONTAS.includes(l) ? "Primeiro guarda a chave (passo 2) e as vozes (passo 3)." : "Esta língua ainda não está preparada no servidor."}</p>}
          </div>
        ))}
      </PassoCartao>

      <PassoCartao passo="ensaio" titulo="Ensaiar por texto" estado="opcional" aberto={aberto}>
        <p>Escreve como se fosses o piloto. O engenheiro responde com uma sessão inventada, só para o ensaio. Não gasta voz, gasta um pouco de IA.</p>
        <p className={rotulo}>Se ele disser que perdeu a ligação aos dados, a IA não respondeu: vê a chave em Super Admin, IA do debrief.</p>
        {e.segredos.modelo.guardado ? <EnsaioTexto lingua={e.linguas.find((l) => LINGUAS_PRONTAS.includes(l)) ?? "pt-PT"} /> : <p>Aplica primeiro o agente (passo 4).</p>}
      </PassoCartao>

      <PassoCartao passo="limites" titulo="Limites e reserva" estado="opcional" aberto={aberto}>
        <p>Já têm valores para começar. Muda-os só se precisares.</p>
        <form action={definirLimites} className="flex flex-col gap-5">
          {oculto}
          {GRUPOS.map((g) => (
            <fieldset key={g.titulo} className="flex flex-col gap-2">
              <legend className="font-titulo text-xl font-bold">{g.titulo}</legend>
              <p className={rotulo}>{g.nota}</p>
              <div className="grid items-end gap-3 sm:grid-cols-2 lg:grid-cols-3">
                {g.campos.map((c) => (
                  <label key={c} className="flex flex-col gap-1">
                    <span className="text-sm">{LIMITE[c]}</span>
                    <input name={c} type="number" required min={LIMITES[c].min} max={LIMITES[c].max} step={LIMITES[c].casas ? "any" : 1}
                      defaultValue={mostrarLimite(c, e.limites[c])} className={`${CAMPO} tabular-nums`} />
                  </label>
                ))}
              </div>
            </fieldset>
          ))}
          <button type="submit" className={PRINCIPAL}>Guardar os limites</button>
        </form>
      </PassoCartao>

      <PassoCartao passo="linguas" titulo="Línguas" estado="opcional" aberto={aberto}>
        <p>Começa em português de Portugal. As outras abrem uma a uma, cada uma com as suas vozes e o seu agente.</p>
        {/* Só com uma língua preparada não há nada para escolher. */}
        {linguasPossiveis.length > 1 ? (
          <form action={definirLinguas} className="flex flex-col gap-3">
            {oculto}
            {linguasPossiveis.map((l) => (
              <label key={l} className="flex min-h-11 items-center gap-3">
                <input type="checkbox" name="linguas" value={l} defaultChecked={e.linguas.includes(l)} className="size-5" />
                <span>{NOME(l)}{LINGUAS_PRONTAS.includes(l) ? "" : ": ainda não está preparada no servidor, tira o visto"}</span>
              </label>
            ))}
            <button type="submit" className={PRINCIPAL}>Guardar as línguas</button>
          </form>
        ) : <p>Agora: <strong>{linguasPossiveis.map(NOME).join(", ")}</strong>.</p>}
        {porPreparar.length > 0 && <p className={rotulo}>Ainda não estão preparadas no servidor: {porPreparar.map(NOME).join(", ")}.</p>}
      </PassoCartao>

      <PassoCartao passo="ligar" titulo="Ligar e escolher quem a vê" estado={e.ligada ? "feito" : "falta"} aberto={aberto}>
        {e.ligada ? <p>Está ligada. Para a desligares, usa o botão do estado, no cimo da página.</p>
          : falta.length > 0 ? <p>Ainda não se pode ligar: falta o que está na lista do estado, no cimo da página.</p> : (
            <form action={definirLigada} className="flex flex-col gap-2">
              {oculto}
              <input type="hidden" name="ligada" value="sim" />
              <button type="submit" className={PRINCIPAL}>{e.soAdmin ? "Ligar só para mim" : "Ligar para os pilotos"}</button>
              {e.soAdmin && <p className={rotulo}>Também precisas de plano pago e de 18 anos ou mais no teu perfil.</p>}
            </form>
          )}
        <form action={definirQuem} className="flex flex-col gap-3 border-t border-linha pt-4">
          {oculto}
          <h3 className="font-titulo text-xl font-bold">Quem a vê</h3>
          <p>{e.soAdmin ? "Agora: só tu. Experimenta primeiro com uma sessão tua." : "Agora: todos os pilotos com plano pago e 18 anos ou mais."}</p>
          <input type="hidden" name="quem" value={e.soAdmin ? "pilotos" : "admin"} />
          {e.soAdmin && (
            <label className="flex min-h-11 items-start gap-3">
              <input type="checkbox" name="confirmo" value="sim" required className="mt-1 size-5 shrink-0" />
              <span>Já ouvi uma conversa inteira, e os textos de privacidade novos já estão publicados.</span>
            </label>
          )}
          <button type="submit" className={SECUNDARIO}>{e.soAdmin ? "Abrir aos pilotos" : "Voltar a ser só para mim"}</button>
        </form>
      </PassoCartao>
    </div>
  );
}
