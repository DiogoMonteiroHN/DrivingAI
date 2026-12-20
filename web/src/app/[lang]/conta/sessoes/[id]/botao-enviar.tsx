"use client";

import { useFormStatus } from "react-dom";

/** Botão de um formulário que fica desativado enquanto o pedido vai (nada de duplo clique). */
export function BotaoEnviar({ className, children }: { className: string; children: React.ReactNode }) {
  const { pending } = useFormStatus();
  return <button type="submit" disabled={pending} aria-disabled={pending} className={className}>{children}</button>;
}
