"use client";

import { useEffect, useRef, type ReactNode } from "react";

// Entrada das secções ao rolar a página: sobe um pouco e aparece. Sem JavaScript, ou com
// "reduzir movimento", o conteúdo está sempre visível (só se esconde o que ainda está
// abaixo do ecrã quando a página abre).
export function Revelar({ children, className = "", atraso = 0 }: { children: ReactNode; className?: string; atraso?: number }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    if (el.getBoundingClientRect().top < window.innerHeight * 0.92) return;
    el.dataset.revelar = "escondido";
    const obs = new IntersectionObserver((entradas) => {
      if (entradas.some((e) => e.isIntersecting)) {
        el.dataset.revelar = "visivel";
        obs.disconnect();
      }
    }, { rootMargin: "0px 0px -8% 0px" });
    obs.observe(el);
    return () => obs.disconnect();
  }, []);
  return (
    <div ref={ref} className={className} style={atraso ? { transitionDelay: `${atraso}ms` } : undefined}>
      {children}
    </div>
  );
}
