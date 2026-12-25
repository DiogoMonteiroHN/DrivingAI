/** O traçado de um rival (extras da volta) na forma das amostras de uma volta normal, para passar
 *  pelas mesmas contas e pelos mesmos gráficos do modo avançado. Função pura, com testes. */
import type { RivalExtras } from "./extras-formato.ts";
import type { Amostra } from "./volta-ficheiro.ts";

/** Pontos a mais do que isto uns dos outros (ms) contam como buraco no modo avançado (150 ms), e a 5 m
 *  de distância isso acontece em todas as curvas lentas. A app só preenche um ponto se tiver amostras
 *  verdadeiras a 20 m ou menos dos dois lados, e fá-lo em linha reta: continuar essa reta entre dois
 *  pontos seguidos é ler o mesmo traçado, não inventar outro. */
const PASSO_MS = 100;

/** Um ponto com alguma coluna por saber fica de fora (e com ele o bocado: vê-se a falha). */
export function amostrasDoRival(r: RivalExtras, passoM: number): Amostra[] {
  const out: Amostra[] = [];
  let antes: (Amostra & { k: number }) | null = null;
  r.t.forEach((t, k) => {
    const [kmh, acel, trav, mudanca] = [r.kmh[k], r.acel[k], r.trav[k], r.mudanca[k]];
    if (t === null || kmh === null || acel === null || trav === null || mudanca === null || (out.length && t <= out[out.length - 1].t)) return;
    const p = { k, d: k * passoM, t, kmh, acel, trav, vol: 0, mudanca };
    const a = antes?.k === k - 1 ? antes : null;
    const n = a ? Math.ceil((t - a.t) / PASSO_MS) : 1;
    for (let i = 1; a && i < n; i++) {
      const entre = (x: number, y: number) => x + ((y - x) * i) / n;
      out.push({ d: entre(a.d, p.d), t: entre(a.t, t), kmh: entre(a.kmh, kmh), acel: entre(a.acel, acel), trav: entre(a.trav, trav), vol: 0, mudanca: a.mudanca });
    }
    antes = p;
    out.push({ d: p.d, t, kmh, acel, trav, vol: 0, mudanca });
  });
  return out;
}

/** "6-12": o carro (índice 0 a 23) e a volta dele. */
export function lerRival(id: string): { carro: number; volta: number } | null {
  const [, c, v] = /^(\d{1,2})-(\d{1,3})$/.exec(id) ?? [];
  const [carro, volta] = [Number(c), Number(v)];
  return c !== undefined && carro <= 23 && volta <= 255 ? { carro, volta } : null;
}
