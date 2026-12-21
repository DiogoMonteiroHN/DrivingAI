"use client";

import { useState } from "react";
import { type FicheiroSetup, nomeDoFicheiro, textoDoFicheiro } from "@/lib/setup-ficheiro";

const botaoLeve = "min-h-11 w-fit border border-linha-forte px-4 font-titulo font-bold uppercase tracking-wider";

/** "Descarregar .json": cria o ficheiro no browser (nada vai ao servidor). */
export function BotaoDescarregar({ ficheiro, extra, t }: {
  ficheiro: FicheiroSetup; extra?: string; t: { descarregar: string; descarregado: string };
}) {
  const [feito, setFeito] = useState<string | null>(null);
  const descarregar = () => {
    const nome = nomeDoFicheiro(ficheiro, extra);
    const url = URL.createObjectURL(new Blob([textoDoFicheiro(ficheiro)], { type: "application/json" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = nome;
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    setFeito(nome);
  };
  return (
    <div className="flex flex-wrap items-center gap-3">
      <button type="button" onClick={descarregar} className={botaoLeve}>{t.descarregar}</button>
      <p role="status" className="text-texto-2">{feito ? t.descarregado.replace("{nome}", feito) : ""}</p>
    </div>
  );
}
