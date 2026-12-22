"use client";

import { useActionState } from "react";
import { definirEmpresa, type EstadoEmpresa } from "./acoes";

export type CampoEmpresaForm = {
  nome: "nome" | "nif" | "morada" | "email" | "email_privacidade" | "ral" | "telefone";
  rotulo: string; ajuda: string; max: number; tipo?: "email" | "tel"; auto?: string;
};

/** Formulário dos dados da empresa: o que se escreveu fica num erro, e o erro diz o campo. */
export function FormularioEmpresa({ campos, inicial }: { campos: readonly CampoEmpresaForm[]; inicial: Record<string, string> }) {
  const [estado, acao, aGuardar] = useActionState<EstadoEmpresa, FormData>(definirEmpresa, { valores: inicial });
  const valores = estado.valores ?? inicial;
  const campoMau = estado.erro && estado.erro !== "guardar" ? campos.find((c) => c.nome === estado.erro) : undefined;
  return (
    <form action={acao} className="flex flex-col gap-4 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao sm:p-5">
      <div aria-live="polite">
        {estado.ok && <p role="status" className="rounded-cartao border border-linha p-3">Dados guardados. As páginas legais já os mostram.</p>}
        {campoMau && <p role="alert" className="rounded-cartao border border-vermelho-dado p-3">Verifica o campo «{campoMau.rotulo}» (e-mail ou telefone inválido, ou texto longo demais).</p>}
        {estado.erro === "guardar" && <p role="alert" className="rounded-cartao border border-vermelho-dado p-3">Não foi possível guardar (sem permissão ou serviço indisponível). Tenta outra vez.</p>}
      </div>
      {campos.map((c) => {
        const mau = estado.erro === c.nome;
        return (
          <div key={c.nome} className="flex flex-col gap-1">
            <label htmlFor={`empresa-${c.nome}`} className="font-semibold">{c.rotulo}</label>
            {c.ajuda && <p id={`ajuda-${c.nome}`} className="text-sm text-texto-3">{c.ajuda}</p>}
            <input id={`empresa-${c.nome}`} name={c.nome} type={c.tipo ?? "text"} maxLength={c.max} autoComplete={c.auto}
              key={`${c.nome}-${estado.erro ?? ""}-${estado.ok ? "ok" : ""}`} defaultValue={valores[c.nome] ?? ""}
              aria-invalid={mau || undefined} aria-describedby={c.ajuda ? `ajuda-${c.nome}` : undefined} autoFocus={mau || undefined}
              className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3" />
          </div>
        );
      })}
      <button type="submit" disabled={aGuardar} className="min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white disabled:opacity-60">Guardar</button>
    </form>
  );
}
