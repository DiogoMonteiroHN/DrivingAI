"use client";

import { AudioLines, Ellipsis, Headset, type LucideIcon, Mic, MicOff, WifiOff } from "lucide-react";
import { type FormEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { HTML_LANG, type Locale } from "@/i18n/config";
import type { Dictionary } from "@/i18n/dictionaries";
import { type Conversa, criarConversa, type EstadoLigacao } from "@/lib/conversa-ligacao";
import { pedidos } from "@/lib/conversa-pedidos";
import { type DisponibilidadeConversa, linguaConversa } from "@/lib/conversa-tipos";
import type { IdEspecialista } from "@/lib/equipa-sessao";
import { TRACO } from "../../../../_painel/icones";
import { ICONE_ESPECIALISTA } from "../icones-equipa";

export type TextosConversa = Dictionary["conta"]["sessoes"]["conversa"];

/** O SDK só vem quando se começa a falar. A conversa a fingir só existe no site compilado para os
 *  testes: sem CONVERSA_SIMULADA (next.config.ts) esta linha e o ficheiro dela desaparecem. */
const carregarVoz = () =>
  process.env.CONVERSA_SIMULADA === "1"
    ? import("@/lib/conversa-simulada").then((m) => m.ligarSimulada)
    : import("@/lib/conversa-elevenlabs").then((m) => m.ligarElevenLabs);

export type NesteSeparador = {
  conversa: Conversa;
  /** Fecha tudo (sair da página ou do cartão). */
  largar(): void;
  /** Aquela conversa ainda está aberta e é desta sessão? (A rota só mostra as da sua sessão.) */
  estaSessao(chamada: string): Promise<boolean>;
};
export function criar(lang: string, rota: string): NesteSeparador {
  const p = pedidos(rota);
  const lingua = HTML_LANG[lang as Locale];
  const canal = "BroadcastChannel" in window ? new BroadcastChannel("lapsmate-conversa") : null;
  const conversa = criarConversa({
    lingua: linguaConversa(lingua) ? lingua : "pt-PT",
    voz: carregarVoz,
    async microfone() {
      const som = await navigator.mediaDevices.getUserMedia({ audio: true });
      return () => som.getTracks().forEach((t) => t.stop());
    },
    pedir: p.pedir,
    ler: p.estado,
    agora: () => performance.now(),
    daqui(ms, f) {
      const r = setTimeout(f, ms);
      return () => clearTimeout(r);
    },
    avisar: (chamada) => canal?.postMessage(chamada),
  });
  if (canal) canal.onmessage = (e: MessageEvent<unknown>) => typeof e.data === "string" && conversa.tomada(e.data);
  // Mudar de página, fechar o separador ou recarregar: fecha já, sem esperar por resposta.
  addEventListener("pagehide", conversa.largar);
  return {
    conversa,
    async estaSessao(chamada) {
      const s = await p.estado(chamada);
      return s !== null && (s.estado === "a_tocar" || s.estado === "aberta");
    },
    largar() {
      removeEventListener("pagehide", conversa.largar);
      conversa.largar();
      canal?.close();
    },
  };
}

const principal = "min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white";
const secundario = "min-h-11 w-fit cursor-pointer rounded-lg border border-linha-forte px-4";
/** Erros em que tentar já outra vez não serve de nada. */
const SEM_VOLTA = new Set(["sessao", "sem_permissao", "plano", "idade", "sem_dados", "tentativas", "limite_piloto", "teto", "sem_creditos", "desligada"]);
const RECARREGAR = new Set(["aviso", "pedido"]);

function Alerta({ children }: { children: ReactNode }) {
  return <p role="alert" className="border-l-4 border-vermelho-dado p-3">{children}</p>;
}

/** Quem está na conversa, com o nome de quem fala aceso. */
function Fila({ e, t, nomes, engenheiro }: { e: EstadoLigacao; t: TextosConversa; nomes: Record<string, string>; engenheiro: string }) {
  const todos: (IdEspecialista | null)[] = [null, ...e.participantes];
  return (
    <ul aria-label={t.equipa} className="flex flex-wrap gap-2">
      {todos.map((id) => {
        const Icone = id ? ICONE_ESPECIALISTA[id] : Headset;
        const aceso = e.vez === "falar" && e.quem === id;
        return (
          <li key={id ?? "engenheiro"} data-aceso={aceso || undefined}
            className={`inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-sm ${
              aceso ? "border-texto bg-texto font-semibold text-superficie" : "border-linha text-texto-3"
            }`}>
            <Icone aria-hidden size={16} strokeWidth={TRACO} />
            {id ? nomes[id] ?? id : engenheiro}
          </li>
        );
      })}
    </ul>
  );
}

/** Mantém à vista o que se vai dizendo: se o piloto estava no fim, o fio sobe com cada fala nova. */
function useAcompanhar(painel: React.RefObject<HTMLElement | null>, quantas: number, ativo: boolean) {
  const noFim = useRef(true);
  useEffect(() => {
    if (!ativo) return;
    const tapado = () => {
      const p = painel.current;
      const antes = p?.previousElementSibling;
      return p && antes ? antes.getBoundingClientRect().bottom - p.getBoundingClientRect().top : 0;
    };
    if (noFim.current && tapado() > 0) scrollBy({ top: tapado() + 16, behavior: "instant" });
    const ver = () => void (noFim.current = tapado() < 24);
    ver();
    addEventListener("scroll", ver, { passive: true });
    return () => removeEventListener("scroll", ver);
  }, [painel, quantas, ativo]);
}

/** A conversa por voz dentro do debrief: o aviso, a conversa e o fim. O fio das falas é o do debrief. */
export function Painel({ conversa: c, estado: e, disponivel, estaSessao, t, nomes, engenheiro, preferirEscrever, aoEscrever }: {
  conversa: Conversa; estado: EstadoLigacao; disponivel: DisponibilidadeConversa; estaSessao: NesteSeparador["estaSessao"];
  t: TextosConversa; nomes: Record<string, string>; engenheiro: string; preferirEscrever: () => void;
  /** O que está escrito aqui e por enviar: se a conversa acabar, segue para a caixa do debrief. */
  aoEscrever: (texto: string) => void;
}) {
  const caixa = useRef<HTMLElement>(null);
  const [texto, setTexto] = useState("");
  // A que ficou aberta: a que a última tentativa encontrou ou, ao abrir a página, a do servidor.
  const [resolvida, setResolvida] = useState(false);
  const outra = e.outra ?? (resolvida ? null : disponivel.chamada_por_terminar ?? null);
  const [daqui, setDaqui] = useState<string | null>(null);
  useEffect(() => {
    if (!outra) return;
    let vale = true;
    void estaSessao(outra).then((sim) => vale && setDaqui(sim ? outra : null));
    return () => void (vale = false);
  }, [outra, estaSessao]);

  // O botão que se carregou desaparece a cada mudança: o foco fica na conversa e não se perde.
  useEffect(() => {
    if (document.activeElement === document.body || document.activeElement === null) caixa.current?.focus({ preventScroll: e.fase === "aberta" });
  }, [e.fase]);
  const aberta = e.fase === "aberta";
  useAcompanhar(caixa, e.falas.length, aberta);

  const agir = (f: () => void) => () => {
    setResolvida(true);
    f();
  };
  const escrever = (x: string) => {
    setTexto(x);
    aoEscrever(x);
  };
  const enviar = (ev: FormEvent) => {
    ev.preventDefault();
    if (c.escrever(texto)) escrever("");
  };
  const erro = e.erro && !(e.erro === "em_curso" && outra) ? t.erros[e.erro] : null;
  const anuncio = e.fase === "a_abrir" ? (e.demora ? t.demora : t.aAbrir)
    : aberta ? (e.semRede ? t.semRede : e.resta_s !== null ? t.falta : t.comecou)
    : e.fase === "a_acabar" ? t.aGuardar
    : "";

  let corpo: ReactNode;
  if (e.fase === "parada") {
    corpo = (
      <>
        <h3 className="font-titulo text-xl font-bold">{t.titulo}</h3>
        <p className="font-semibold">{t.aviso.ia}</p>
        <ul className="flex max-w-prose list-disc flex-col gap-1 pl-5">
          <li>{t.aviso.voz}</li>
          <li>{t.aviso.texto}</li>
          <li>{t.aviso.nos}</li>
          <li>{t.aviso.pessoais}</li>
        </ul>
        {disponivel.disponivel && (
          <p className="tabular-nums">
            {t.minutos.replace("{m}", String(Math.floor(disponivel.max_s / 60))).replace("{n}", String(disponivel.minutos_restantes))}
          </p>
        )}
        {erro && <Alerta>{erro}</Alerta>}
        {outra && <p role="alert" className="border-l-4 border-cobre p-3">{t.emCurso}</p>}
        <div className="flex flex-wrap gap-3">
          {outra ? (
            <>
              {daqui === outra && <button type="button" onClick={agir(() => c.religar(outra))} className={principal}>{t.continuarEssa}</button>}
              <button type="button" onClick={agir(() => c.ligar(outra))} className={daqui === outra ? secundario : principal}>{t.terminarEssa}</button>
            </>
          ) : e.erro && RECARREGAR.has(e.erro) ? (
            <button type="button" onClick={() => location.reload()} className={principal}>{t.recarregar}</button>
          ) : e.erro && SEM_VOLTA.has(e.erro) ? null : (
            <button type="button" onClick={agir(() => c.ligar())} className={principal}>{t.comecar}</button>
          )}
          <button type="button" onClick={preferirEscrever} className={secundario}>{t.escrever}</button>
        </div>
        {!erro && !outra && <p className="text-sm text-texto-3">{t.microfone}</p>}
      </>
    );
  } else if (e.fase === "a_abrir") {
    corpo = (
      <>
        <p className="font-semibold">{t.aAbrir}</p>
        {e.demora && <p className="text-texto-2">{t.demora}</p>}
        <button type="button" onClick={() => c.terminar()} className={secundario}>{t.cancelar}</button>
      </>
    );
  } else if (aberta) {
    const [Icone, estado, dica]: [LucideIcon, string, string] = e.semRede ? [WifiOff, t.semRede, t.semRedeDica]
      : e.vez === "falar"
      ? [AudioLines, t.aFalar.replace("{nome}", e.quem ? nomes[e.quem] ?? e.quem : engenheiro), t.falarDica]
      : e.vez === "pensar" ? [Ellipsis, t.pensar, t.pensarDica]
      : e.silenciado ? [MicOff, t.mudo, t.mudoDica]
      : [Mic, t.ouvir, t.ouvirDica];
    // No telemóvel só cabe "Silenciar" ao lado de "Terminar conversa".
    const mic = e.silenciado ? t.ativar : t.silenciar;
    const [acao, ...resto] = mic.split(" ");
    corpo = (
      <>
        <div className="flex items-start gap-3">
          <Icone aria-hidden size={24} strokeWidth={TRACO}
            className={`mt-0.5 shrink-0 ${e.vez === "ouvir" && !e.silenciado && !e.semRede ? "animate-pulse text-verde" : "text-texto-2"}`} />
          <div className="min-w-0 flex-1">
            <p className="font-semibold">{estado}</p>
            <p className="text-sm text-texto-3">{dica}</p>
          </div>
          {e.resta_s !== null && <p className="font-semibold tabular-nums">{t.faltam.replace("{s}", String(e.resta_s))}</p>}
        </div>
        <Fila e={e} t={t} nomes={nomes} engenheiro={engenheiro} />
        <form onSubmit={enviar} className="flex gap-3">
          <input type="text" value={texto} maxLength={1000} autoComplete="off" aria-label={t.mensagem} placeholder={t.mensagem}
            onChange={(ev) => {
              escrever(ev.target.value);
              c.aEscrever();
            }}
            className="min-h-11 w-full min-w-0 rounded-lg border border-linha-forte bg-fundo px-3" />
          <button type="submit" disabled={e.semRede} className={`${secundario} disabled:cursor-wait disabled:opacity-60`}>{t.enviar}</button>
        </form>
        <div className="flex flex-wrap gap-3">
          <button type="button" onClick={() => c.terminar()} className={principal}>{t.terminar}</button>
          <button type="button" onClick={() => c.silenciar(!e.silenciado)} aria-label={mic} className={secundario}>
            {acao}<span className="max-sm:hidden"> {resto.join(" ")}</span>
          </button>
        </div>
      </>
    );
  } else if (e.fase === "caiu") {
    corpo = (
      <>
        <Alerta>{t.caiu}</Alerta>
        {erro && <p role="alert" className="text-texto-2">{erro}</p>}
        <div className="flex flex-wrap gap-3">
          <button type="button" onClick={() => c.religar()} className={principal}>{t.continuar}</button>
          <button type="button" onClick={() => c.terminar()} className={secundario}>{t.porEscrito}</button>
        </div>
      </>
    );
  } else if (e.fase === "a_acabar") {
    corpo = <p className="text-texto-2">{t.aGuardar}</p>;
  } else {
    // Só se diz que ficou escrita se ficou mesmo alguma coisa, e guardada.
    const vazia = e.falas.length === 0;
    corpo = (
      <>
        {e.erro === "microfone" ? <Alerta>{vazia || e.porGuardar ? `${t.acabouVazia} ${t.erros.microfone}` : t.acabouMicrofone}</Alerta>
          : !e.porGuardar && <p role="status" className="border-l-4 border-verde p-3">{erro ?? (vazia ? t.acabouVazia : t.acabou)}</p>}
        {e.porGuardar && <p role="alert" className="border-l-4 border-cobre p-3">{t.porGuardar}</p>}
        {e.perdida && <p role="status" className="px-3 text-texto-2">{t.perdida.replace("{texto}", () => e.perdida!)}</p>}
      </>
    );
  }

  return (
    <section
      ref={caixa}
      id="debrief-conversa"
      tabIndex={-1}
      aria-label={t.titulo}
      data-fase={e.fase}
      className={`flex scroll-mt-8 flex-col gap-3 outline-none! ${
        e.fase === "acabada" ? "" : "rounded-lg border border-linha-forte bg-superficie p-3 sm:p-4"
      } ${aberta ? "z-10 shadow-menu [@media(min-height:640px)]:sticky [@media(min-height:640px)]:bottom-2" : ""}`}
    >
      {/* Um só anúncio por mudança: o leitor de ecrã não repete as falas, que já se ouvem. */}
      <p role="status" className="sr-only">{anuncio}</p>
      {corpo}
    </section>
  );
}
