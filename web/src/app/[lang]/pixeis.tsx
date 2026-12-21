"use client";

import { useEffect } from "react";
import { usePathname } from "next/navigation";
import { paginaComPixeis } from "@/lib/consentimento";

// Pixels de publicidade e medição (4.2). Só é desenhado quando o visitante ACEITOU no banner
// (decidido no servidor, pelo cookie). Regras:
// - só contam visitas nas páginas públicas de apresentação (paginaComPixeis); nas outras
//   (conta, Super Admin, convites, pilotos) ficam parados;
// - endereço enviado sem parâmetros; sem eventos automáticos da Meta (texto de botões, etc.);
// - ao recusar (o componente sai do ecrã), revoga-se o consentimento nos dois fornecedores,
//   mesmo sem recarregar a página;
// - scripts pelo src, sem código inline (CSP com 'strict-dynamic' e origens em src/proxy.ts).

type Fbq = ((...a: unknown[]) => void) & {
  callMethod?: (...a: unknown[]) => void; queue: unknown[]; loaded: boolean; version: string; push: unknown; disablePushState?: boolean;
};
type Janela = Window & { fbq?: Fbq; _fbq?: Fbq; dataLayer?: unknown[]; gtag?: (...a: unknown[]) => void } & Record<string, unknown>;

function carregar(src: string, nonce: string) {
  if (document.querySelector(`script[src="${src}"]`)) return;
  const s = document.createElement("script");
  s.async = true;
  s.src = src;
  s.nonce = nonce;
  document.head.appendChild(s);
}

/** O arranque oficial do pixel da Meta, sem código inline: as chamadas ficam em fila até o
 *  fbevents.js carregar e definir callMethod no mesmo objeto. */
function arrancarMeta(w: Janela): Fbq {
  const f = function (...a: unknown[]) {
    if (f.callMethod) f.callMethod(...a);
    else f.queue.push(a);
  } as Fbq;
  f.push = f; f.loaded = true; f.version = "2.0"; f.queue = [];
  w.fbq = f; w._fbq = f;
  return f;
}

export function Pixeis({ lang, meta, google, nonce }: { lang: string; meta: string | null; google: string | null; nonce: string }) {
  const caminho = usePathname();
  const ativa = paginaComPixeis(lang, caminho);

  // Carregar uma vez (só a partir de uma página pública).
  useEffect(() => {
    if (!ativa) return;
    const w = window as unknown as Janela;
    // Já carregados antes (ex.: aceitou, recusou e voltou a aceitar sem recarregar): repor.
    if (meta && w.fbq) w.fbq("consent", "grant");
    if (google && w.gtag) {
      w.gtag("consent", "update", { ad_storage: "granted", analytics_storage: "granted", ad_user_data: "granted", ad_personalization: "granted" });
      w[`ga-disable-${google}`] = false;
    }
    if (meta && !w.fbq) {
      const f = arrancarMeta(w);
      f.disablePushState = true; // as visitas contam-se só aqui, página a página
      f("set", "autoConfig", false, meta);
      f("consent", "grant");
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
      w.gtag("consent", "default", { ad_storage: "granted", analytics_storage: "granted", ad_user_data: "granted", ad_personalization: "granted" });
      w.gtag("js", new Date());
      w.gtag("config", google, { send_page_view: false });
      carregar(`https://www.googletagmanager.com/gtag/js?id=${encodeURIComponent(google)}`, nonce);
    }
  }, [ativa, meta, google, nonce]);

  // Uma visita por página pública; nas outras, o Google fica desligado (nem as visitas
  // automáticas por mudança de endereço) e a Meta não recebe nada.
  useEffect(() => {
    const w = window as unknown as Janela;
    if (google) w[`ga-disable-${google}`] = !ativa;
    if (!ativa) return;
    const local = `${window.location.origin}${caminho}`;
    w.fbq?.("track", "PageView");
    if (google) w.gtag?.("event", "page_view", { page_location: local, page_title: document.title });
  }, [ativa, caminho, google]);

  // Recusou (ou a escolha mudou): revogar já, sem esperar por recarregar a página.
  useEffect(() => () => {
    const w = window as unknown as Janela;
    w.fbq?.("consent", "revoke");
    if (google) {
      w.gtag?.("consent", "update", { ad_storage: "denied", analytics_storage: "denied", ad_user_data: "denied", ad_personalization: "denied" });
      w[`ga-disable-${google}`] = true;
    }
  }, [google]);

  return null;
}
