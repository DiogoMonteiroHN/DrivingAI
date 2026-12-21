"use client";

import { useEffect } from "react";
import { usePathname, useSearchParams } from "next/navigation";
import { paginaComPixeis } from "@/lib/consentimento";

// Pixels de publicidade e medição (4.2). Só é desenhado quando o visitante ACEITOU no banner
// (decidido no servidor, pelo cookie). Regras:
// - só contam visitas nas páginas públicas de apresentação (paginaComPixeis); nas outras
//   (conta, Super Admin, convites, pilotos) ficam parados; também quando o endereço traz
//   `seguinte` (ex.: o registo a partir de um convite para a beta leva o código do convite);
// - o Google recebe o endereço sem parâmetros (a Meta e o TikTok leem o endereço completo); sem
//   eventos automáticos da Meta (texto de botões, etc.);
// - ao recusar (o componente sai do ecrã), revoga-se o consentimento nos três fornecedores,
//   mesmo sem recarregar a página;
// - scripts pelo src, sem código inline (CSP com 'strict-dynamic' e origens em src/proxy.ts).

type Fbq = ((...a: unknown[]) => void) & {
  callMethod?: (...a: unknown[]) => void; queue: unknown[]; loaded: boolean; version: string; push: unknown; disablePushState?: boolean;
};
type Ttq = unknown[] & Record<string, unknown> & { methods: string[]; page?: () => void; revokeConsent?: () => void; grantConsent?: () => void };
type Janela = Window & { fbq?: Fbq; _fbq?: Fbq; dataLayer?: unknown[]; gtag?: (...a: unknown[]) => void; ttq?: Ttq; TiktokAnalyticsObject?: string } & Record<string, unknown>;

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

/** O arranque oficial do pixel do TikTok (fila de métodos até o events.js carregar), sem
 *  código inline: o script carrega-se com o nonce. */
function arrancarTiktok(w: Janela, id: string, nonce: string): Ttq {
  const ttq = (w.ttq = (w.ttq ?? []) as Ttq);
  w.TiktokAnalyticsObject = "ttq";
  ttq.methods = ["page", "track", "identify", "instances", "debug", "on", "off", "once", "ready", "alias", "group",
    "enableCookie", "disableCookie", "holdConsent", "revokeConsent", "grantConsent"];
  for (const m of ttq.methods) ttq[m] = (...a: unknown[]) => { ttq.push([m, ...a]); };
  const url = "https://analytics.tiktok.com/i18n/pixel/events.js";
  const i = (ttq._i = (ttq._i ?? {}) as Record<string, unknown>);
  i[id] = Object.assign([], { _u: url });
  ttq._t = { ...((ttq._t ?? {}) as object), [id]: Date.now() };
  ttq._o = { ...((ttq._o ?? {}) as object), [id]: {} };
  carregar(`${url}?sdkid=${encodeURIComponent(id)}&lib=ttq`, nonce);
  return ttq;
}

export function Pixeis({ lang, meta, google, tiktok, nonce }: { lang: string; meta: string | null; google: string | null; tiktok: string | null; nonce: string }) {
  const caminho = usePathname();
  const comSeguinte = useSearchParams().has("seguinte");
  const ativa = paginaComPixeis(lang, caminho) && !comSeguinte;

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
    if (tiktok && w.ttq) w.ttq.grantConsent?.();
    if (tiktok && !w.ttq) arrancarTiktok(w, tiktok, nonce);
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
  }, [ativa, meta, google, tiktok, nonce]);

  // Uma visita por página pública; nas outras, o Google fica desligado (nem as visitas
  // automáticas por mudança de endereço) e a Meta não recebe nada.
  useEffect(() => {
    const w = window as unknown as Janela;
    if (google) w[`ga-disable-${google}`] = !ativa;
    // Meta e TikTok: consentimento só enquanto se está numa página pública (assim não
    // enviam nada sozinhos, nem eventos automáticos, nas páginas da conta).
    if (!ativa) {
      w.fbq?.("consent", "revoke");
      w.ttq?.revokeConsent?.();
      return;
    }
    w.fbq?.("consent", "grant");
    w.ttq?.grantConsent?.();
    const local = `${window.location.origin}${caminho}`;
    w.fbq?.("track", "PageView");
    if (tiktok) w.ttq?.page?.();
    if (google) w.gtag?.("event", "page_view", { page_location: local, page_title: document.title });
  }, [ativa, caminho, google, tiktok]);

  // Recusou (ou a escolha mudou): revogar já, sem esperar por recarregar a página.
  useEffect(() => () => {
    const w = window as unknown as Janela;
    w.fbq?.("consent", "revoke");
    w.ttq?.revokeConsent?.();
    if (google) {
      w.gtag?.("consent", "update", { ad_storage: "denied", analytics_storage: "denied", ad_user_data: "denied", ad_personalization: "denied" });
      w[`ga-disable-${google}`] = true;
    }
  }, [google]);

  return null;
}
