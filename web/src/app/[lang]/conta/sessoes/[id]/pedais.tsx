import type { AnalisePedais, Estado } from "@/lib/pedais";
import { Cartao } from "../../../_painel/blocos";

type T = Record<string, string>;
const troca = (s: string, v: Record<string, string | number>) =>
  Object.entries(v).reduce((a, [k, x]) => a.replaceAll(`{${k}}`, String(x)), s);

/** Pedais e volante (passo 3.14): cinco verificações pela telemetria do jogo, cada uma com o
 *  estado escrito (não só a cor) e o que fazer. */
export function PedaisVolante({ a, t, lista }: { a: AnalisePedais | null; t: T; lista: (v: string[]) => string }) {
  if (!a) return null;
  const linhas: { titulo: string; estado: Estado; texto: string }[] = [
    {
      titulo: t.travaoFundo,
      estado: a.travaoFundo.estado,
      texto: a.travaoFundo.estado === "semDados" ? t.travaoFundoSem
        : a.travaoFundo.estado === "bem" ? troca(t.travaoFundoBem, { a: a.travaoFundo.aFundo, n: a.travaoFundo.fortes })
        : troca(t.travaoFundoAtencao, { n: a.travaoFundo.fortes, p: a.travaoFundo.maxMediano ?? "—" }),
    },
    {
      titulo: t.solavancos,
      estado: a.solavancos.estado,
      texto: a.solavancos.estado === "semDados" ? t.solavancosSem
        : a.solavancos.estado === "bem" ? troca(t.solavancosBem, { n: a.solavancos.travagens })
        : troca(t.solavancosAtencao, {
          k: a.solavancos.comSolavancos, n: a.solavancos.travagens,
          curvas: a.solavancos.curvas.length ? lista(a.solavancos.curvas.map((c) => troca(t.curva, { n: c }))) : t.foraDasCurvas,
        }),
    },
    {
      titulo: t.largarCedo,
      estado: a.largarCedo.estado,
      texto: a.largarCedo.estado === "semDados" ? t.largarCedoSem
        : a.largarCedo.estado === "bem" ? t.largarCedoBem
        : troca(t.largarCedoAtencao, { curvas: lista(a.largarCedo.curvas.map((c) => troca(t.curvaMetros, { n: c.curva, m: c.metros }))) }),
    },
    {
      titulo: t.acelMeio,
      estado: a.acelMeio.estado,
      texto: a.acelMeio.estado === "semDados" ? t.acelMeioSem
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
  const cor: Record<Estado, string> = { bem: "text-verde", atencao: "text-amarelo", semDados: "text-texto-3" };
  return (
    <Cartao titulo={t.titulo} idTitulo="pedais-titulo">
      <p className="text-texto-2">{troca(t.texto, { n: a.voltas })}</p>
      <ul className="flex flex-col">
        {linhas.map((l) => (
          <li key={l.titulo} className="grid gap-1 border-b border-linha py-3 sm:grid-cols-[14rem_6rem_1fr] sm:gap-4">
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
