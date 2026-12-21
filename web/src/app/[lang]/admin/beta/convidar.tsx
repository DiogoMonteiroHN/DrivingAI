"use client";

import { useActionState, useState } from "react";
import { criarConviteBeta, type EstadoNovoConvite } from "./acoes";

// Convidar por e-mail (4.7). O link e a mensagem aparecem só aqui, uma vez: o código não fica
// guardado (só o SHA-256). Nada é enviado sozinho: copia-se ou abre-se no programa de e-mail.
// Ferramenta interna: só em português.
const ERROS: Record<string, string> = {
  dados: "Verifica o e-mail, a língua, a validade (1 a 30 dias) e a data.",
  email: "E-mail inválido.",
  lingua: "Língua inválida.",
  dias: "A validade tem de ser de 1 a 30 dias.",
  data: "O acesso tem de durar pelo menos até ao fim da validade do convite, e no máximo um ano.",
  muitos_hoje: "Já criaste 20 convites nas últimas 24 horas. Tenta mais tarde.",
  muitos_abertos: "Já há 100 convites por usar. Revoga alguns ou espera que acabem.",
  ja_convidado: "Esse e-mail já tem um convite por usar. Revoga-o primeiro se quiseres outro.",
  geral: "Não foi possível criar o convite.",
};
const LINGUAS = [["pt", "Português (Portugal)"], ["br", "Português (Brasil)"], ["es", "Español"], ["en", "English"]] as const;

export function Convidar({ hoje, omissaoAte }: { hoje: string; omissaoAte: string }) {
  const [estado, acao, aEnviar] = useActionState<EstadoNovoConvite, FormData>(criarConviteBeta, { estado: "novo" });
  const [copiado, setCopiado] = useState<string | null>(null);
  const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-2";
  const copiar = async (o: string, texto: string) => {
    try {
      await navigator.clipboard.writeText(texto);
      setCopiado(o);
    } catch {
      setCopiado(null);
    }
  };
  return (
    <div className="flex flex-col gap-4">
      <form action={acao} className="flex flex-wrap items-end gap-3">
        <label className="flex flex-col text-sm">E-mail
          <input name="email" type="email" required maxLength={254} autoComplete="off" className={`${campo} w-72 max-w-full`} />
        </label>
        <label className="flex flex-col text-sm">Língua do convite
          <select name="lingua" defaultValue="pt" className={campo}>
            {LINGUAS.map(([v, n]) => <option key={v} value={v}>{n}</option>)}
          </select>
        </label>
        <label className="flex flex-col text-sm">Na beta até (inclusive)
          <input name="ate" type="date" required min={hoje} defaultValue={omissaoAte} className={campo} />
        </label>
        <label className="flex flex-col text-sm">Convite válido (dias)
          <input name="dias" type="number" required min={1} max={30} defaultValue={14} className={`${campo} w-24`} />
        </label>
        <button type="submit" disabled={aEnviar} className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-3 disabled:opacity-60">
          Criar convite
        </button>
      </form>
      <p className="text-sm text-texto-3">
        Nada é enviado automaticamente. Depois de criar, copia o link (ou a mensagem) e envia-o tu, ou abre a mensagem no teu
        programa de e-mail. O link aparece só agora e só serve a quem entrar com esse e-mail.
      </p>
      {estado.estado === "erro" && <p role="alert" className="text-vermelho-dado">{ERROS[estado.erro] ?? ERROS.geral}</p>}
      {estado.estado === "criado" && (
        <div role="status" className="flex flex-col gap-3 border-t border-linha pt-3">
          <p className="text-verde">Convite criado para {estado.email}. Guarda o link agora: não volta a aparecer.</p>
          <label className="flex flex-col gap-1 text-sm">Link do convite
            <input readOnly value={estado.link} className={`${campo} w-full font-mono`} onFocus={(e) => e.currentTarget.select()} />
          </label>
          <label className="flex flex-col gap-1 text-sm">Mensagem ({estado.assunto})
            <textarea readOnly value={estado.corpo} rows={10} className="w-full rounded-lg border border-linha-forte bg-fundo p-2" />
          </label>
          <div className="flex flex-wrap gap-3">
            <button type="button" onClick={() => copiar("link", estado.link)} className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-3">
              Copiar o link
            </button>
            <button type="button" onClick={() => copiar("mensagem", `${estado.assunto}\n\n${estado.corpo}`)}
              className="min-h-11 cursor-pointer rounded-lg border border-linha-forte px-3">
              Copiar a mensagem
            </button>
            <a href={estado.mailto} className="inline-flex min-h-11 items-center rounded-lg border border-linha-forte px-3">
              Abrir no meu e-mail
            </a>
          </div>
          <p aria-live="polite" className="text-sm text-texto-3">
            {copiado === "link" ? "Link copiado." : copiado === "mensagem" ? "Mensagem copiada." : ""}
          </p>
        </div>
      )}
    </div>
  );
}
