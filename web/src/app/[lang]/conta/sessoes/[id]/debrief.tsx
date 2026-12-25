"use client";

import { Mic } from "lucide-react";
import { useActionState, useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { HTML_LANG, type Locale } from "@/i18n/config";
import { juntarFio, ultimoId } from "@/lib/conversa-fio";
import { PARAMETRO_FALAR } from "@/lib/conversa-pagina";
import type { MotivoIndisponivel } from "@/lib/conversa-tipos";
import { guardarRascunho, juntarRascunhos, tirarRascunho } from "@/lib/debrief-rascunho";
import { TRACO } from "../../../_painel/icones";
import type { TextosConversa } from "./debrief/conversa";
import { useConversa } from "./debrief/usar-conversa";
import { type EstadoDebrief, falarComEngenheiro } from "./debrief-acoes";

type Textos = {
  texto: string; comecar: string; engenheiro: string; piloto: string; mensagem: string; exemplo: string;
  enviar: string; aPensar: string; decisoes: string; aviso: string;
  tipos: Record<string, string>;
  erros: Record<string, string>;
  voz: {
    ouvir: string; ouvirRotulo: string; parar: string; aCarregar: string; lerAlto: string; falar: string; aOuvir: string;
    notaMic: string;
    erros: Record<string, string>;
  };
};

/** Os textos da conversa por voz: na página normal só os do botão; todos na aberta para falar. */
export type TextosBotao = {
  falar: string;
  /** Porque é que não se pode falar agora (só os motivos que vale a pena dizer). */
  motivos: Partial<Record<MotivoIndisponivel, string>>;
  aberta: TextosConversa | null;
};

/** O mínimo do reconhecimento de voz do browser (Web Speech API; não está em todos). */
type Reconhecimento = {
  lang: string; interimResults: boolean; continuous: boolean;
  onresult: ((e: { results: ArrayLike<ArrayLike<{ transcript: string }>> }) => void) | null;
  onerror: ((e: { error: string }) => void) | null;
  onend: (() => void) | null;
  start(): void; stop(): void;
};
type ConstrutorReconhecimento = new () => Reconhecimento;
function construtorReconhecimento(): ConstrutorReconhecimento | null {
  const w = window as unknown as { SpeechRecognition?: ConstrutorReconhecimento; webkitSpeechRecognition?: ConstrutorReconhecimento };
  return w.SpeechRecognition ?? w.webkitSpeechRecognition ?? null;
}
const CHAVE_LER_ALTO = "lapsmate-debrief-ler-alto";
const EVENTO_LER_ALTO = "lapsmate-ler-alto";

/** "Ler em voz alta" guardado no browser (preferência de quem vê; sem ele fica desligado). */
function lerLerAlto(): boolean {
  try {
    return localStorage.getItem(CHAVE_LER_ALTO) === "1";
  } catch {
    return false;
  }
}
function subscreverLerAlto(avisar: () => void) {
  window.addEventListener("storage", avisar);
  window.addEventListener(EVENTO_LER_ALTO, avisar);
  return () => {
    window.removeEventListener("storage", avisar);
    window.removeEventListener(EVENTO_LER_ALTO, avisar);
  };
}
const semSubscricao = () => () => {};

/** Ouvir as respostas do engenheiro (voz da ElevenLabs, pelo servidor). Um pedido de cada
 *  vez: parar, pedir outro ou sair da página cancela o que estiver a carregar e liberta o som. */
function useVoz(lang: string, sessao: string) {
  const [aTocar, setATocar] = useState<number | null>(null);
  const [aCarregar, setACarregar] = useState<number | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  const audio = useRef<HTMLAudioElement | null>(null);
  const pedido = useRef<AbortController | null>(null);
  const parar = useCallback(() => {
    pedido.current?.abort();
    pedido.current = null;
    const a = audio.current;
    audio.current = null;
    if (a) {
      a.onended = null;
      a.pause();
      URL.revokeObjectURL(a.src);
    }
    setATocar(null);
    setACarregar(null);
  }, []);
  const ouvir = useCallback(async (id: number) => {
    parar();
    setErro(null);
    const ctrl = new AbortController();
    pedido.current = ctrl;
    setACarregar(id);
    let url: string | null = null;
    try {
      const r = await fetch(`/${lang}/conta/sessoes/${sessao}/debrief/voz?m=${id}`, { cache: "no-store", signal: ctrl.signal });
      if (!r.ok) {
        const j = (await r.json().catch(() => null)) as { erro?: string } | null;
        if (pedido.current === ctrl) setErro(j?.erro ?? "falhou");
        return;
      }
      const som = await r.blob();
      // Entretanto mandaram parar, pediram outro ou saíram da página: não toca.
      if (pedido.current !== ctrl) return;
      url = URL.createObjectURL(som);
      const a = new Audio(url);
      audio.current = a;
      a.onended = () => {
        if (audio.current === a) parar();
      };
      setATocar(id);
      await a.play();
    } catch (e) {
      if (pedido.current !== ctrl) return;
      // O Safari não deixa tocar sozinho (sem um toque): pede para tocar em Ouvir.
      setErro(e instanceof DOMException && e.name === "NotAllowedError" ? "bloqueado" : "falhou");
      if (audio.current === null && url) URL.revokeObjectURL(url);
      parar();
    } finally {
      if (pedido.current === ctrl) {
        pedido.current = null;
        setACarregar(null);
      }
    }
  }, [lang, sessao, parar]);
  useEffect(() => parar, [parar]);
  return { aTocar, aCarregar, erro, ouvir, parar };
}

/** Carregou em falar e afinal não pode: o porquê fica no lugar da conversa, à vista e lido logo. */
function Recusada({ motivo }: { motivo: string }) {
  const caixa = useRef<HTMLParagraphElement>(null);
  useEffect(() => caixa.current?.focus(), []);
  return <p ref={caixa} id="debrief-conversa" role="alert" tabIndex={-1} className="scroll-mt-8 border-l-4 border-cobre p-3 outline-none!">{motivo}</p>;
}

const botao = "min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white disabled:cursor-wait disabled:opacity-60";

/** A conversa do debrief: o engenheiro começa, o piloto responde, as decisões ficam. */
export function Debrief({ lang, sessao, inicial, semPlano, comDados, t, conversa, nomes }: {
  lang: string; sessao: string; inicial: EstadoDebrief; semPlano: boolean; comDados: boolean; t: Textos;
  conversa: TextosBotao; nomes: Record<string, string>;
}) {
  const [estado, acao, aEnviar] = useActionState<EstadoDebrief, FormData>(falarComEngenheiro, inicial);
  const caixa = useRef<HTMLTextAreaElement>(null);
  // Conversa por voz: os textos ficam os da abertura (no fim, o endereço já não os pede).
  const [tv] = useState(conversa.aberta);
  const porVoz = useConversa({ lang, sessao, falar: tv !== null, ativa: !semPlano && comDados });
  const { Painel } = porVoz.aberta ?? {};
  const { disponivel } = porVoz;
  const podeFalar = disponivel?.disponivel || disponivel?.motivo === "em_curso";
  const emVoz = porVoz.estado !== null && porVoz.estado.fase !== "acabada";
  const ocupado = emVoz || porVoz.aPreparar;
  // Acabou sem rede: enquanto não se conseguir guardar, escrever sim, mas nem enviar nem abrir outra.
  const porGuardar = porVoz.estado?.porGuardar ?? false;
  // Depois de uma conversa por voz a página volta a ler o debrief: vale a leitura mais recente.
  const daPagina = ultimoId(inicial.mensagens) > ultimoId(estado.mensagens);
  const { mensagens, decisoes } = daPagina ? inicial : estado;
  const [antes] = useState(() => ultimoId(inicial.mensagens));
  const { fio, guardadas } = juntarFio(mensagens, porVoz.estado?.falas ?? [], antes);
  const combinado = guardadas ? decisoes : [...decisoes, ...(porVoz.estado?.decisoes ?? [])];
  const n = ultimoId(estado.mensagens);
  const nAntes = useRef(n);
  // "Prefiro escrever": o foco passa para onde se escreve.
  const comecar = useRef<HTMLButtonElement>(null);
  const focar = useRef(false);
  useEffect(() => {
    if (!focar.current || porVoz.aberta) return;
    focar.current = false;
    (caixa.current ?? comecar.current)?.focus();
  }, [porVoz.aberta]);
  // Da escrita para a voz e de volta, o que ficou por enviar (aqui ou na caixa da conversa) não se perde.
  const porEnviar = useRef("");
  const temCaixa = fio.length > 0 && !ocupado;
  useEffect(() => {
    const c = caixa.current;
    if (!temCaixa || !c) return;
    c.value = juntarRascunhos(c.value, tirarRascunho(sessao), porEnviar.current);
    porEnviar.current = "";
  }, [temCaixa, sessao]);
  // O fio cresce ao voltar do servidor (os botões de ouvir), e nem todos os browsers seguram o que se
  // está a ver: o fim da conversa continua à vista.
  useEffect(() => {
    if (guardadas) document.getElementById("debrief-conversa")?.scrollIntoView({ block: "nearest" });
  }, [guardadas]);
  const voz = useVoz(lang, sessao);
  // Só no browser (no servidor: desligado e sem microfone; sem diferenças ao montar).
  const lerAlto = useSyncExternalStore(subscreverLerAlto, lerLerAlto, () => false);
  // Ditar uma mensagem só faz falta a quem não pode falar com o engenheiro: dois botões "Falar" confundem.
  const temMic = useSyncExternalStore(semSubscricao, () => construtorReconhecimento() !== null, () => false) && !podeFalar;
  const [aOuvir, setAOuvir] = useState(false);
  const [erroMic, setErroMic] = useState<string | null>(null);
  const rec = useRef<Reconhecimento | null>(null);
  useEffect(() => () => rec.current?.stop(), []);
  // Resposta nova (uma mensagem mais recente) sem erro: limpa a caixa e volta a pôr lá o
  // foco, para continuar a falar; com "ler em voz alta", diz a resposta. Ao abrir a página
  // não mexe no foco, não salta para o fim e não fala.
  const ultima = estado.mensagens.at(-1);
  useEffect(() => {
    const cresceu = n > nAntes.current;
    nAntes.current = n;
    if (!cresceu || estado.erro) return;
    guardarRascunho(sessao, "");
    if (caixa.current) {
      caixa.current.value = "";
      caixa.current.focus();
    }
    if (lerAlto && !semPlano && ultima?.papel === "engenheiro" && typeof ultima.id === "number") void voz.ouvir(ultima.id);
    // Só quando chega uma resposta nova (não quando muda a opção).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [n, estado.erro]);

  const mudarLerAlto = (v: boolean) => {
    if (!v) voz.parar();
    try {
      localStorage.setItem(CHAVE_LER_ALTO, v ? "1" : "0");
    } catch {
      /* sem armazenamento: a opção não fica guardada */
    }
    window.dispatchEvent(new Event(EVENTO_LER_ALTO));
  };
  const falar = () => {
    if (aOuvir) {
      rec.current?.stop();
      return;
    }
    const C = construtorReconhecimento();
    if (!C) return;
    setErroMic(null);
    const r = new C();
    r.lang = HTML_LANG[lang as Locale] ?? "pt-PT";
    r.interimResults = false;
    r.continuous = false;
    r.onresult = (e) => {
      const dito = Array.from(e.results).map((x) => x[0]?.transcript ?? "").join(" ").trim();
      if (dito && caixa.current) {
        const atual = caixa.current.value.trim();
        caixa.current.value = `${atual ? `${atual} ` : ""}${dito}`.slice(0, 1000);
        caixa.current.focus();
      }
    };
    r.onerror = (e) => {
      if (e.error === "not-allowed" || e.error === "service-not-allowed") setErroMic("micNegado");
      else if (e.error === "no-speech" || e.error === "audio-capture") setErroMic("micNada");
      else if (e.error === "network") setErroMic("micRede");
    };
    r.onend = () => {
      setAOuvir(false);
      rec.current = null;
    };
    rec.current = r;
    voz.parar();
    setAOuvir(true);
    try {
      r.start();
    } catch {
      setAOuvir(false);
    }
  };

  const ocultos = (
    <>
      <input type="hidden" name="lang" value={lang} />
      <input type="hidden" name="sessao" value={sessao} />
    </>
  );
  const erro = estado.erro ? <p role="alert" className="border-l-4 border-vermelho-dado p-3">{t.erros[estado.erro] ?? t.erros.falhou}</p> : null;
  const estadoVivo = <p role="status" className="text-texto-2">{aEnviar ? t.aPensar : ""}</p>;

  // Um endereço normal, com carregamento completo: só assim a página vem com a CSP da conversa.
  const botaoFalar = !emVoz && !porGuardar && podeFalar ? (
    <a href={`?${PARAMETRO_FALAR}=1#debrief-conversa`} onClick={() => guardarRascunho(sessao, caixa.current?.value ?? "")} className="inline-flex min-h-11 w-fit items-center gap-2 rounded-lg border border-linha-forte px-4">
      <Mic aria-hidden size={20} strokeWidth={TRACO} />
      {conversa.falar}
    </a>
  ) : null;
  const motivo = disponivel?.motivo && conversa.motivos[disponivel.motivo];
  const semVoz = motivo && !porVoz.recusada ? <p className="text-sm text-texto-3">{motivo}</p> : null;
  const painel = Painel && tv && porVoz.aberta && porVoz.estado && disponivel ? (
    <Painel conversa={porVoz.aberta.conversa} estado={porVoz.estado} estaSessao={porVoz.aberta.estaSessao} disponivel={disponivel}
      t={tv} nomes={nomes} engenheiro={t.engenheiro} aoEscrever={(x) => void (porEnviar.current = x)}
      preferirEscrever={() => {
        focar.current = true;
        porVoz.preferirEscrever();
      }} />
  ) : porVoz.aPreparar && tv ? <p role="status" className="text-texto-2">{tv.aPreparar}</p>
    : porVoz.recusada && motivo ? <Recusada motivo={motivo} /> : null;

  if (fio.length === 0 && semPlano) {
    return (
      <div className="flex flex-col gap-3">
        <p className="text-texto-2">{t.texto}</p>
        <p className="border-l-4 border-cobre p-3">{t.erros.plano}</p>
      </div>
    );
  }

  if (fio.length === 0 && !ocupado) {
    return (
      <form action={acao} className="flex flex-col gap-3">
        {ocultos}
        <p className="text-texto-2">{t.texto}</p>
        {painel}
        {erro}
        <div className="flex flex-wrap gap-3">
          <button ref={comecar} type="submit" disabled={aEnviar || porGuardar} className={botao}>{t.comecar}</button>
          {botaoFalar}
        </div>
        {estadoVivo}
        {semVoz}
        <p className="text-sm text-texto-3">{t.aviso}</p>
      </form>
    );
  }

  return (
    <div className="flex flex-col gap-4">
      {fio.length === 0 ? <p className="text-texto-2">{t.texto}</p> : (
        // Durante a conversa as falas ouvem-se: o leitor de ecrã não as repete.
        <ol className="flex flex-col gap-3" aria-live={emVoz ? "off" : "polite"} aria-relevant="additions">
          {fio.map((m, i, todas) => (
            <li
              key={i}
              className={`max-w-prose rounded-lg p-3 ${m.papel === "engenheiro" ? "bg-fundo" : "self-end border border-linha"}`}
            >
              <p className="text-sm font-semibold text-texto-3">
                {m.papel === "engenheiro" ? (m.especialista && nomes[m.especialista]) || t.engenheiro : t.piloto}
              </p>
              <p className="whitespace-pre-line">{m.texto}</p>
              {!semPlano && !ocupado && m.papel === "engenheiro" && typeof m.id === "number" && (
                <button
                  type="button"
                  onClick={() => (voz.aTocar === m.id || voz.aCarregar === m.id ? voz.parar() : void voz.ouvir(m.id!))}
                  aria-label={voz.aTocar === m.id || voz.aCarregar === m.id
                    ? undefined
                    : t.voz.ouvirRotulo.replace("{n}", String(todas.slice(0, i + 1).filter((x) => x.papel === "engenheiro").length))}
                  className="mt-1 min-h-11 cursor-pointer underline"
                >
                  {voz.aCarregar === m.id ? t.voz.aCarregar : voz.aTocar === m.id ? t.voz.parar : t.voz.ouvir}
                </button>
              )}
            </li>
          ))}
        </ol>
      )}
      {voz.erro && <p role="alert" className="border-l-4 border-vermelho-dado p-3">{t.voz.erros[voz.erro] ?? t.voz.erros.falhou}</p>}
      {!semPlano && !ocupado && (
        <label className="flex min-h-11 w-fit cursor-pointer items-center gap-2">
          <input type="checkbox" checked={lerAlto} onChange={(e) => mudarLerAlto(e.target.checked)} className="size-5" />
          {t.voz.lerAlto}
        </label>
      )}
      {combinado.length > 0 && (
        <div>
          <h3 className="font-titulo text-xl font-bold">{t.decisoes}</h3>
          <ul className="list-disc pl-5">
            {combinado.map((d, i) => (
              <li key={i}><span className="font-semibold">{t.tipos[d.tipo] ?? d.tipo}:</span> {d.texto}</li>
            ))}
          </ul>
        </div>
      )}
      {painel}
      {!ocupado && (
        <form action={acao} className="flex flex-col gap-2">
          {ocultos}
          <label htmlFor="debrief-texto" className="font-semibold">{t.mensagem}</label>
          <textarea
            id="debrief-texto"
            ref={caixa}
            name="texto"
            required
            maxLength={1000}
            rows={3}
            defaultValue={estado.rascunho ?? ""}
            key={`${n}-${estado.erro ?? ""}`}
            placeholder={t.exemplo}
            className="w-full rounded-lg border border-linha-forte bg-fundo p-3"
          />
          {erro}
          {erroMic && <p role="alert" className="border-l-4 border-vermelho-dado p-3">{t.voz.erros[erroMic]}</p>}
          <div className="flex flex-wrap gap-3">
            <button type="submit" disabled={aEnviar || porGuardar} className={botao}>{t.enviar}</button>
            {botaoFalar}
            {temMic && (
              <button
                type="button"
                onClick={falar}
                className="min-h-11 w-fit cursor-pointer rounded-lg border border-linha-forte px-4"
              >
                {aOuvir ? t.voz.aOuvir : t.voz.falar}
              </button>
            )}
          </div>
          {estadoVivo}
          {semVoz}
          {temMic && <p className="text-sm text-texto-3">{t.voz.notaMic}</p>}
        </form>
      )}
      <p className="text-sm text-texto-3">{t.aviso}</p>
    </div>
  );
}
