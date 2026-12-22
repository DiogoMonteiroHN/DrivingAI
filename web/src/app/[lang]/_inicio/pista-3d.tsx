"use client";

import { useEffect, useRef, useSyncExternalStore } from "react";

// Pista em 3D na página inicial: o traçado real (OpenStreetMap) num plano inclinado, com
// relevo (várias cópias do traçado empilhadas em profundidade), desenhado ao abrir, e um
// carro a dar a volta. Inclina-se um pouco com o rato. Só CSS 3D e SVG (sem bibliotecas);
// com "reduzir movimento" fica parado e sem carro.

const CAMADAS = 7;

function subscreverMovimento(cb: () => void) {
  const m = window.matchMedia("(prefers-reduced-motion: reduce)");
  m.addEventListener("change", cb);
  return () => m.removeEventListener("change", cb);
}
const reduzMovimento = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

export function Pista3d({ d, rotulo }: { d: string; rotulo: string }) {
  const parado = useSyncExternalStore(subscreverMovimento, reduzMovimento, () => true);
  const cena = useRef<HTMLDivElement>(null);
  const plano = useRef<HTMLDivElement>(null);

  // Inclinação com o rato: muda variáveis CSS (sem voltar a desenhar o React).
  useEffect(() => {
    const c = cena.current;
    const p = plano.current;
    if (!c || !p || parado || !window.matchMedia("(pointer: fine)").matches) return;
    let pedido = 0;
    const mover = (e: PointerEvent) => {
      const r = c.getBoundingClientRect();
      const x = (e.clientX - r.left) / r.width - 0.5;
      const y = (e.clientY - r.top) / r.height - 0.5;
      cancelAnimationFrame(pedido);
      pedido = requestAnimationFrame(() => {
        p.style.setProperty("--rx", `${52 - y * 10}deg`);
        p.style.setProperty("--rz", `${-24 + x * 14}deg`);
      });
    };
    const sair = () => {
      p.style.removeProperty("--rx");
      p.style.removeProperty("--rz");
    };
    c.addEventListener("pointermove", mover);
    c.addEventListener("pointerleave", sair);
    return () => {
      cancelAnimationFrame(pedido);
      c.removeEventListener("pointermove", mover);
      c.removeEventListener("pointerleave", sair);
    };
  }, [parado]);

  return (
    <div ref={cena} className="pista-cena relative aspect-[5/4] w-full" role="img" aria-label={rotulo}>
      <div ref={plano} className="pista-plano absolute inset-[6%]">
        <div className={parado ? "pista-balanco absolute inset-0" : "pista-balanco pista-balanco-mexe absolute inset-0"}>
          {/* Chão: grelha fina, como as linhas do muro das boxes. */}
          <svg aria-hidden viewBox="0 0 1000 1000" className="absolute inset-0 size-full text-linha">
            <defs>
              <pattern id="pista-grelha" width="50" height="50" patternUnits="userSpaceOnUse">
                <path d="M50 0H0V50" fill="none" stroke="currentColor" strokeWidth="1.5" />
              </pattern>
            </defs>
            <rect width="1000" height="1000" fill="url(#pista-grelha)" />
          </svg>

          {/* Relevo: a mesma pista em camadas, de baixo para cima. */}
          {Array.from({ length: CAMADAS }, (_, i) => (
            <svg key={i} aria-hidden viewBox="0 0 1000 1000" className="absolute inset-0 size-full text-linha-forte"
              style={{ transform: `translateZ(${i * 4}px)`, opacity: 0.25 + (i / CAMADAS) * 0.5 }}>
              <path d={d} fill="none" stroke="currentColor" strokeWidth="14" strokeLinejoin="round" />
            </svg>
          ))}

          {/* Topo: asfalto e linha branca, desenhados ao abrir; carro a dar a volta. */}
          <svg aria-hidden viewBox="0 0 1000 1000" className="absolute inset-0 size-full overflow-visible"
            style={{ transform: `translateZ(${CAMADAS * 4}px)` }}>
            <path id="pista-tracado" d={d} fill="none" stroke="var(--texto)" strokeWidth="14" strokeLinejoin="round"
              pathLength={1} className={parado ? undefined : "pista-desenha"} />
            <path d={d} fill="none" stroke="var(--fundo)" strokeWidth="3" strokeLinejoin="round" strokeDasharray="10 14" />
            {!parado && (
              <g className="pista-carro">
                <circle r="16" fill="var(--cobre)" opacity="0.25">
                  <animateMotion dur="14s" begin="1.6s" repeatCount="indefinite" rotate="auto">
                    <mpath href="#pista-tracado" />
                  </animateMotion>
                </circle>
                <circle r="9" fill="var(--cobre)" stroke="var(--fundo)" strokeWidth="3">
                  <animateMotion dur="14s" begin="1.6s" repeatCount="indefinite" rotate="auto">
                    <mpath href="#pista-tracado" />
                  </animateMotion>
                </circle>
              </g>
            )}
          </svg>
        </div>
      </div>
    </div>
  );
}
