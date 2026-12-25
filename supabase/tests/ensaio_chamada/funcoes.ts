// Só para o ensaio (ensaio.ts): corre os index.ts verdadeiros de `chamada`, `chamada-modelo` e
// `chamada-fim` num processo Deno, em 127.0.0.1. Os endereços do Supabase, da ElevenLabs e da IA
// vão parar à "nuvem" falsa do ensaio (ENSAIO_NUVEM); o Deno corre sem mais rede nenhuma.

const NUVEM = Deno.env.get("ENSAIO_NUVEM")!;
const NOMES = ["chamada", "chamada-modelo", "chamada-fim"];

const servir = Deno.serve;
const pedir = globalThis.fetch;
let aqui = "";

globalThis.fetch = (para, opcoes) => {
  const u = new URL(para as string | URL);
  const local = u.pathname.startsWith("/functions/v1/") ? aqui : `${NUVEM}/${u.host}`;
  return pedir(local + u.pathname + u.search, opcoes);
};

const funcoes = new Map<string, (req: Request) => Response | Promise<Response>>();
for (const nome of NOMES) {
  // Cada index.ts chama Deno.serve(…) ao ser importado.
  Deno.serve = ((f: (req: Request) => Response | Promise<Response>) => funcoes.set(nome, f)) as unknown as typeof Deno.serve;
  await import(`../../functions/${nome}/index.ts`);
}

servir({
  hostname: "127.0.0.1",
  port: 0,
  onListen(a) {
    aqui = `http://127.0.0.1:${a.port}`;
    console.log(`ensaio: pronto em ${aqui}`);
  },
}, (req) => funcoes.get(new URL(req.url).pathname.split("/")[3])?.(req) ?? new Response(null, { status: 404 }));
