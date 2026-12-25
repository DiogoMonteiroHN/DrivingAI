import { gzipSync } from "node:zlib";
import { NextResponse } from "next/server";
import { idDeVolta } from "@/lib/avancado";
import { carregarExtras, concorrentesLigados, ficheiroDeExtras } from "@/lib/extras-dados";
import { semRivais } from "@/lib/extras-formato";
import { abrir, CABECALHOS, erro } from "../guarda";

// Os extras da volta (docs/formatos/EXTRAS-DA-VOLTA.md), só quando o piloto abre o separador do carro
// ou o dos concorrentes. Sem parâmetros: os textos, a linha do carro de cada volta e o quadro. Com
// `volta=<id>`: o ficheiro dela já descomprimido e conferido, que o browser lê com o mesmo leitor (o
// browser não tem zstd). Com os concorrentes desligados, os rivais que o ficheiro traga não saem daqui.

export async function GET(req: Request, ctx: RouteContext<"/[lang]/conta/sessoes/[id]/avancado/extras">) {
  const q = new URL(req.url).searchParams;
  const id = idDeVolta(q.get("volta"));
  const c = await abrir(req, ctx.params, id !== null || !q.has("volta"));
  if (c instanceof Response) return c;
  if (!id) {
    const r = await carregarExtras(c);
    return r ? NextResponse.json(r, { headers: CABECALHOS }) : erro(502, "falhou");
  }
  const volta = c.voltas.find((v) => v.id === id);
  if (!volta) return erro(404, "naoEncontrada");
  const [f, ligados] = await Promise.all([ficheiroDeExtras(c, volta), concorrentesLigados(c.supabase)]);
  const raw = f && (ligados ? f.raw : semRivais(f.raw));
  if (!raw) return erro(404, "semFicheiro");
  const gzip = /\bgzip\b/.test(req.headers.get("accept-encoding") ?? "");
  return new Response(new Uint8Array(gzip ? gzipSync(raw) : raw), {
    headers: { ...CABECALHOS, "Content-Type": "application/octet-stream", Vary: "Accept-Encoding", ...(gzip ? { "Content-Encoding": "gzip" } : {}) },
  });
}
