import type { SupabaseClient } from "@supabase/supabase-js";
import type { MedidaTroco } from "@/lib/duelo";
import type { Estado } from "@/lib/pedais";
import { carregarPedais } from "@/lib/pedais-dados";
import type { Sep } from "@/lib/tempos";
import { Cartao } from "../../../_painel/blocos";

type T = Record<string, string>;
const troca = (s: string, v: Record<string, string | number>) =>
  Object.entries(v).reduce((a, [k, x]) => a.replaceAll(`{${k}}`, String(x)), s);

type Props = {
  supabase: SupabaseClient;
  voltas: { id: string; valida: boolean; tempo_ms: number | null; ficheiro_storage: string | null; corner_metrics: MedidaTroco[] | null }[];
  /** A sessão tem os números oficiais das curvas (`numerosOficiais`). */
  oficiais: boolean; chuva: boolean; t: T; lang: string; sep: Sep;
};

/** Pedais e volante (passo 3.14): cinco verificações pela telemetria do jogo, cada uma com o
 *  estado escrito (não só a cor) e o que fazer. Carrega à parte (dentro de um Suspense): a
 *  página da sessão não espera pelos downloads. */
export async function PedaisVolante({ supabase, voltas, oficiais, chuva, t, lang, sep }: Props) {
  const r = await carregarPedais(supabase, voltas, chuva, oficiais).catch((e) => {
    console.error("pedais:", e instanceof Error ? e.message : e);
    return { tipo: "falhou" as const };
  });
  if (r.tipo === "semVoltas") return null;
  if (r.tipo === "falhou") {
    return <Cartao titulo={t.titulo} idTitulo="pedais-titulo"><p role="alert">{t.falhou}</p></Cartao>;
  }
  const a = r.analise;
  const lista = (v: string[]) => new Intl.ListFormat(lang, { type: "conjunction" }).format(v);
  const curvasTxt = (ns: number[]) => (ns.length ? lista(ns.map((c) => troca(t.curva, { n: c }))) : t.foraDasCurvas);
  const linhas: { titulo: string; estado: Estado; texto: string }[] = [
    {
      titulo: t.travaoFundo,
      estado: a.travaoFundo.estado,
      texto: a.travaoFundo.estado === "semDados" ? t.travaoFundoSem
        : a.travaoFundo.estado === "bem" ? troca(t.travaoFundoBem, { a: a.travaoFundo.aFundo, n: a.travaoFundo.fortes })
        : a.travaoFundo.estado === "info" ? troca(t.travaoFundoInfo, { a: a.travaoFundo.aFundo, n: a.travaoFundo.fortes })
        : troca(t.travaoFundoAtencao, { n: a.travaoFundo.fortes, p: a.travaoFundo.maxMediano ?? "—" }),
    },
    {
      titulo: t.solavancos,
      estado: a.solavancos.estado,
      texto: a.solavancos.estado === "semDados" ? t.solavancosSem
        : a.solavancos.estado === "bem" ? t.solavancosBem
        : troca(t.solavancosAtencao, { k: a.solavancos.voltasCom, n: a.voltas, curvas: curvasTxt(a.solavancos.curvas) }),
    },
    {
      titulo: t.largarCedo,
      estado: a.largarCedo.estado,
      texto: a.largarCedo.estado === "semDados" ? t.largarCedoSem
        : a.largarCedo.estado === "bem" ? t.largarCedoBem
        : troca(t.largarCedoAtencao, {
          curvas: lista(a.largarCedo.curvas.map((c) => troca(t.curvaSegundos, { n: c.curva, s: (c.ms / 1000).toFixed(1).replace(".", sep) }))),
        }),
    },
    {
      titulo: t.acelMeio,
      estado: a.acelMeio.estado,
      texto: a.acelMeio.chuva ? t.acelMeioChuva
        : a.acelMeio.estado === "semDados" ? t.acelMeioSem
        : a.acelMeio.estado === "bem" ? t.acelMeioBem
        : troca(t.acelMeioAtencao, { trocos: lista(a.acelMeio.trocos.map((x) => troca(t.troco, { a: x.inicioM, b: x.fimM }))) }),
    },
    {
      titulo: t.volante,
      estado: a.volante.estado,
      texto: a.volante.estado === "semDados" ? t.volanteSem
        : a.volante.estado === "bem" ? t.volanteBem
        : troca(t.volanteAtencao, { curvas: lista(a.volante.curvas.map((c) => troca(t.curvaCorr, { n: c.curva, k: c.correcoes }))) }),
    },
  ];
  const cor: Record<Estado, string> = { bem: "text-verde", atencao: "text-amarelo", info: "text-texto-2", semDados: "text-texto-3" };
  return (
    <Cartao titulo={t.titulo} idTitulo="pedais-titulo">
      <p className="text-texto-2">{troca(t.texto, { n: a.voltas })}</p>
      <ul className="flex flex-col">
        {linhas.map((l) => (
          <li key={l.titulo} className="grid gap-1 border-b border-linha py-3 sm:grid-cols-[14rem_7rem_1fr] sm:gap-4">
            <span className="font-semibold">{l.titulo}</span>
            <span className={`text-sm font-semibold ${cor[l.estado]}`}>{t[l.estado]}</span>
            <span>{l.texto}</span>
          </li>
        ))}
      </ul>
      <p><span className="font-semibold">{t.calibracaoTitulo}: </span><span className="text-texto-2">{t.calibracao}</span></p>
      <p className="text-sm text-texto-3">{t.nota}</p>
    </Cartao>
  );
}
