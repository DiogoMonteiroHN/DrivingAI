"use client";

import { useRef, type ReactNode } from "react";

// Coluna de preço que se inclina em 3D na direção do rato (até 5°). Só com rato e sem
// "reduzir movimento"; no toque fica como está.
export function Inclinar({ children, className = "" }: { children: ReactNode; className?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  const pode = () => window.matchMedia("(pointer: fine) and (prefers-reduced-motion: no-preference)").matches;
  return (
    <div
      ref={ref}
      className={`inclinar ${className}`}
      onPointerMove={(e) => {
        const el = ref.current;
        if (!el || e.pointerType !== "mouse" || !pode()) return;
        const r = el.getBoundingClientRect();
        const x = (e.clientX - r.left) / r.width - 0.5;
        const y = (e.clientY - r.top) / r.height - 0.5;
        el.style.transform = `perspective(900px) rotateX(${(-y * 5).toFixed(2)}deg) rotateY(${(x * 5).toFixed(2)}deg) translateZ(0)`;
      }}
      onPointerLeave={() => {
        if (ref.current) ref.current.style.transform = "";
      }}
    >
      {children}
    </div>
  );
}
