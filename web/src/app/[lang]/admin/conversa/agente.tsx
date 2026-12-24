"use client";

import { type ReactNode, useActionState, useState, useTransition } from "react";
import { aplicarAgente, definirVozes, ensaiar, type Ensaio, type ErroVozes } from "./acoes";

const BOTAO = "min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white disabled:cursor-default disabled:opacity-60";

/** Aplicar o agente: o botão fica bloqueado enquanto corre (dois ao mesmo tempo podiam criar dois).
 *  Sem formulário, para não haver envio antes de a página estar pronta a bloquear. */
export function BotaoAplicar({ lang, lingua, texto }: { lang: string; lingua: string; texto: string }) {
  const [aCorrer, correr] = useTransition();
  return (
    <div className="flex flex-col gap-2">
      <button type="button" disabled={aCorrer} onClick={() => correr(() => aplicarAgente(lang, lingua))} className={BOTAO}>
        {aCorrer ? "A aplicar…" : texto}
      </button>
      <p role="status" className="text-sm text-texto-3">{aCorrer ? "Pode demorar até um minuto. Não feches esta página." : ""}</p>
    </div>
  );
}

/** As vozes de uma língua. Se alguma não servir, diz porquê aqui e não perde o que se escolheu. */
export function FormVozes({ tituloId, erros, children }: { tituloId: string; erros: Record<ErroVozes, string>; children: ReactNode }) {
  const [erro, acao, aCorrer] = useActionState<ErroVozes | null, FormData>(definirVozes, null);
  return (
    // Depois de enviar, o React limpa os campos: aqui ficam como estavam.
    <form action={acao} onReset={(e) => e.preventDefault()} aria-labelledby={tituloId} className="flex flex-col gap-4">
      {children}
      {erro && !aCorrer && <p role="alert" className="text-vermelho-dado">{erros[erro]}</p>}
      <button type="submit" disabled={aCorrer} className={BOTAO}>{aCorrer ? "A guardar…" : "Guardar as vozes"}</button>
    </form>
  );
}

type Opcao = { id: string; nome: string };
/** Escolher uma voz pelo nome e ouvi-la antes de guardar (só gasta créditos ao tocar). */
export function EscolhaVoz({ lang, lingua, papel, rotulo, guardada, grupos }: {
  lang: string; lingua: string; papel: string; rotulo: string; guardada?: string; grupos: { nome: string; vozes: Opcao[] }[];
}) {
  const [id, mudar] = useState(guardada ?? "");
  const campo = `${lingua}-${papel}`;
  return (
    <div className="grid items-end gap-3 border-b border-linha pb-4 sm:grid-cols-2">
      <div className="flex min-w-0 flex-col gap-1">
        <label htmlFor={campo} className="text-sm">{rotulo}</label>
        <select id={campo} name={papel} value={id} onChange={(e) => mudar(e.target.value)} className="min-h-11 w-full rounded-lg border border-linha-forte bg-fundo px-3">
          <option value="" disabled>Escolhe…</option>
          {guardada && !grupos.some((g) => g.vozes.some((v) => v.id === guardada)) && <option value={guardada}>Fora da lista: {guardada}</option>}
          {grupos.map((g) => g.vozes.length > 0 && (
            <optgroup key={g.nome} label={g.nome}>
              {g.vozes.map((v) => <option key={v.id} value={v.id}>{v.nome}</option>)}
            </optgroup>
          ))}
        </select>
      </div>
      {id && <audio controls preload="none" src={`/${lang}/admin/voz/amostra?lingua=${lingua}&voz=${id}`} aria-label={`Ouvir: ${rotulo}`} className="w-full" />}
    </div>
  );
}

const ERROS: Record<NonNullable<Ensaio["erro"]>, string> = {
  pergunta: "Escreve uma pergunta com 1 a 300 letras.",
  tempo: "O engenheiro não respondeu a tempo. Tenta outra vez daqui a um minuto.",
  sessao: "A tua sessão acabou. Entra outra vez e repete.",
  funcao: "A função «chamada» ainda não está publicada no Supabase. Pede ao Claude para a publicar.",
  desligada: "Ainda não há segredo para falar com o engenheiro. Aplica primeiro o agente (passo 4).",
  falhou: "O engenheiro não conseguiu responder. Vê se a chave da IA do debrief está guardada (Super Admin, IA do debrief) e tenta outra vez.",
};
const segundos = (ms: number) => `${(ms / 1000).toFixed(1).replace(".", ",")} s`;

/** Ensaio por texto: uma pergunta de cada vez, com a resposta por quem fala e o tempo que demorou. */
export function EnsaioTexto({ lingua }: { lingua: string }) {
  const [e, acao, aCorrer] = useActionState<Ensaio, FormData>(ensaiar.bind(null, lingua), {});
  return (
    <div className="flex flex-col gap-3">
      <form action={acao} className="flex flex-wrap items-end gap-3">
        <label className="flex min-w-0 flex-1 basis-64 flex-col gap-1">
          <span className="text-sm text-texto-3">A tua pergunta</span>
          <input name="pergunta" required maxLength={300} autoComplete="off" defaultValue={e.pergunta ?? "Como foram os pneus?"} key={e.pergunta}
            className="min-h-11 w-full rounded-lg border border-linha-forte bg-fundo px-3" />
        </label>
        <button type="submit" disabled={aCorrer} className={BOTAO}>{aCorrer ? "A responder…" : "Perguntar"}</button>
      </form>
      <div role="status" className="flex flex-col gap-2">
        {!aCorrer && e.falas && e.ms && (
          <>
            {e.falas.map((f, i) => <p key={i}><strong>{f.quem ?? "Engenheiro"}:</strong> {f.texto}</p>)}
            <p className="text-sm text-texto-3">Começou a responder ao fim de {segundos(e.ms.primeira)} e acabou aos {segundos(e.ms.total)}.</p>
          </>
        )}
      </div>
      {!aCorrer && e.erro && <p role="alert" className="text-vermelho-dado">{ERROS[e.erro]}</p>}
    </div>
  );
}
