"use client";

import { useEffect, useRef } from "react";

// Cloudflare Turnstile (CAPTCHA) dentro de um formulário. O widget junta ao formulário o campo
// escondido `cf-turnstile-response`, que a ação do servidor passa ao Supabase Auth.
// O script é inserido por este código (que já corre com o nonce da CSP): com 'strict-dynamic'
// é aceite sem abrir a CSP a scripts de fora; o iframe precisa de frame-src (src/proxy.ts).

type Turnstile = {
  render(el: HTMLElement, o: Record<string, unknown>): string;
  reset(id: string): void;
  remove(id: string): void;
};
declare global {
  interface Window {
    turnstile?: Turnstile;
  }
}

const SCRIPT = "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit";
let aCarregar: Promise<Turnstile> | null = null;

function carregar(): Promise<Turnstile> {
  if (window.turnstile) return Promise.resolve(window.turnstile);
  aCarregar ??= new Promise<Turnstile>((resolve, reject) => {
    const s = document.createElement("script");
    s.src = SCRIPT;
    s.async = true;
    s.onload = () => (window.turnstile ? resolve(window.turnstile) : reject(new Error("turnstile")));
    s.onerror = () => {
      aCarregar = null;
      s.remove();
      reject(new Error("turnstile"));
    };
    document.head.appendChild(s);
  });
  return aCarregar;
}

/** `versao` muda depois de cada envio: o token já foi gasto e o widget pede outro. */
export function CampoTurnstile({ chaveSite, versao, rotulo }: { chaveSite: string; versao: number; rotulo: string }) {
  const caixa = useRef<HTMLDivElement>(null);
  const id = useRef<string | null>(null);

  useEffect(() => {
    let vivo = true;
    carregar()
      .then((t) => {
        if (!vivo || !caixa.current || id.current) return;
        id.current = t.render(caixa.current, {
          sitekey: chaveSite,
          theme: document.documentElement.dataset.theme === "escuro" ? "dark" : "light",
          size: "flexible",
        });
      })
      .catch(() => {
        // Sem o script (rede ou bloqueador): o servidor responde "erroCaptcha" ao enviar.
      });
    return () => {
      vivo = false;
      if (id.current) window.turnstile?.remove(id.current);
      id.current = null;
    };
  }, [chaveSite]);

  useEffect(() => {
    if (versao > 0 && id.current) window.turnstile?.reset(id.current);
  }, [versao]);

  return <div ref={caixa} role="group" aria-label={rotulo} className="min-h-[65px] max-w-md" />;
}
