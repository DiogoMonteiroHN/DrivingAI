import { NextResponse } from "next/server";
import { idDeVolta, lerReferencia } from "@/lib/avancado";
import { carregarArranque, carregarPar } from "@/lib/avancado-dados";
import { CABECALHOS, erro, exigirAvancado } from "./guarda";

// Modo avançado de uma sessão: os números para os gráficos, a pedido (o modo simples nunca passa
// por aqui). Sem parâmetros: o arranque (escolhas possíveis, consumo e o par que abre). Com
// `a=<volta>` e, se houver comparação, `b=<origem>:<volta>`: só esse par. Tudo com a sessão do
// piloto e a RLS; o que não é dele, não existe ou não se pode comparar responde igual (404).

export async function GET(req: Request, ctx: RouteContext<"/[lang]/conta/sessoes/[id]/avancado">) {
  const q = new URL(req.url).searchParams;
  const [a, b] = [idDeVolta(q.get("a")), lerReferencia(q.get("b"))];
  const c = await exigirAvancado(req, ctx.params, !((q.has("a") && !a) || (q.has("b") && (!b || !a))));
  if (c instanceof Response) return c;
  if (!a) return NextResponse.json(await carregarArranque(c), { headers: CABECALHOS });
  const r = await carregarPar(c, a, b);
  return r.erro ? erro(r.erro === "naoEncontrada" ? 404 : 422, r.erro) : NextResponse.json(r, { headers: CABECALHOS });
}
