"use client";

import { useEffect } from "react";
import { usePathname } from "next/navigation";

// Pixels de publicidade e medição (4.2). Este componente só é desenhado quando o visitante
// ACEITOU no banner (decidido no servidor, pelo cookie). Os scripts carregam-se pelo src (sem
// código inline): a CSP aceita-os por 'strict-dynamic' e pelas origens juntas em src/proxy.ts.

type Fbq = ((...a: unknown[]) => void) & { queue?: unknown[]; loaded?: boolean; version?: string; push?: unknown };
type Janela = Window & { fbq?: Fbq; _fbq?: Fbq; dataLayer?: unknown[]; gtag?: (...a: unknown[]) => void };

function carregar(src: string, nonce: string) {
  if (document.querySelector(`script[src="${src}"]`)) return;
  const s = document.createElement("script");
  s.async = true;
  s.src = src;
  s.nonce = nonce;
  document.head.appendChild(s);
}

export function Pixeis({ meta, google, nonce }: { meta: string | null; google: string | null; nonce: string }) {
  const caminho = usePathname();

  useEffect(() => {
    const w = window as Janela;
    if (meta && !w.fbq) {
      const f: Fbq = (...a: unknown[]) => { f.queue!.push(a); };
      f.queue = []; f.loaded = true; f.version = "2.0"; f.push = f;
      w.fbq = f; w._fbq = f;
      f("init", meta);
      carregar("https://connect.facebook.net/en_US/fbevents.js", nonce);
    }
    if (google && !w.gtag) {
      w.dataLayer = w.dataLayer ?? [];
      w.gtag = function gtag() {
        // A biblioteca do Google lê os argumentos tal como vêm (objeto arguments).
        // eslint-disable-next-line prefer-rest-params
        w.dataLayer!.push(arguments);
      };
      // Consent Mode v2: só se chega aqui depois de aceitar.
      w.gtag("consent", "default", { ad_storage: "granted", analytics_storage: "granted", ad_user_data: "granted", ad_personalization: "granted" });
      w.gtag("js", new Date());
      w.gtag("config", google, { send_page_view: false });
      carregar(`https://www.googletagmanager.com/gtag/js?id=${encodeURIComponent(google)}`, nonce);
    }
  }, [meta, google, nonce]);

  // Uma visita por página (também nas mudanças de página sem recarregar).
  useEffect(() => {
    const w = window as Janela;
    w.fbq?.("track", "PageView");
    if (google) w.gtag?.("event", "page_view", { page_path: caminho });
  }, [caminho, google]);

  return null;
}
