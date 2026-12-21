import Link from "next/link";
import { type Sep, tempoVolta } from "@/lib/tempos";
import { Cartao } from "../../../_painel/blocos";
import { mudarVoltaAberta } from "./voltas-abertas-acoes";

// Voltas abertas para estudar (2.8): o piloto abre uma volta sua (só válidas, com tempo e com a
// telemetria enviada) e quem tem sessão a compara curva a curva com a sua. Fecha quando quiser.

type T = { titulo: string; texto: string; abrir: string; fechar: string; aberta: string; erro: string; abriu: string; fechou: string; ver: string; volta: string };

export type VoltaParaAbrir = { id: string; numero: number; tempo_ms: number; partilhada: boolean };

const botao = "min-h-11 cursor-pointer rounded-lg px-4 font-semibold";

export function AbrirVoltas({ lang, sessao, voltas, erro, estado, t, sep }: {
  lang: string; sessao: string; voltas: VoltaParaAbrir[]; erro: boolean; estado: "1" | "0" | null; t: T; sep: Sep;
}) {
  if (voltas.length === 0) return null;
  return (
    <Cartao titulo={t.titulo} idTitulo="abrir">
      <p className="text-texto-2">{t.texto}</p>
      {erro && <p role="alert" className="text-vermelho-dado">{t.erro}</p>}
      {estado && <p role="status" className="text-verde">{estado === "1" ? t.abriu : t.fechou}</p>}
      <ul className="flex flex-col">
        {voltas.map((v) => (
          <li key={v.id} className="flex flex-wrap items-center gap-3 border-b border-linha py-2">
            <span className="tabular-nums">{t.volta.replace("{n}", String(v.numero))} · {tempoVolta(v.tempo_ms, sep)}</span>
            {v.partilhada && <span className="text-sm text-verde">{t.aberta}</span>}
            <form action={mudarVoltaAberta}>
              <input type="hidden" name="lang" value={lang} />
              <input type="hidden" name="sessao" value={sessao} />
              <input type="hidden" name="volta" value={v.id} />
              <input type="hidden" name="abrir" value={v.partilhada ? "nao" : "sim"} />
              <button type="submit" className={v.partilhada ? `${botao} border border-linha-forte` : `${botao} bg-botao text-white`}>
                {v.partilhada ? t.fechar : t.abrir}
              </button>
            </form>
            {v.partilhada && <Link href={`/${lang}/biblioteca/voltas/${v.id}`} className="underline">{t.ver}</Link>}
          </li>
        ))}
      </ul>
    </Cartao>
  );
}
