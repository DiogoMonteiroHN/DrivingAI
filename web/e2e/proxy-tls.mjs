// SÓ PARA OS TESTES PONTA A PONTA (scripts/e2e.sh): proxy HTTPS local com um certificado
// gerado na hora. O site exige HTTPS (SUPABASE_URL e SITE_URL começam por https:// e os
// cookies da sessão são `secure`), por isso pomos HTTPS à frente do Next e do Supabase local.
//
//   node proxy-tls.mjs <cert.pem> <chave.pem> <porta-https> <destino-http> [funcoes.json]
//
// funcoes.json (opcional): {"registo": 56001, ...} — os pedidos /functions/v1/<nome> vão para
// a função a correr no Deno nessa porta (o Edge Runtime do Supabase em Docker não chega à
// internet neste ambiente para descarregar os pacotes npm:). O resto vai para <destino-http>.
// Só escuta em 127.0.0.1.

import { readFileSync } from "node:fs";
import http from "node:http";
import https from "node:https";

const [cert, chave, porta, destino, funcoesJson] = process.argv.slice(2);
const alvo = new URL(destino);
const funcoes = funcoesJson ? JSON.parse(readFileSync(funcoesJson, "utf8")) : {};

const servidor = https.createServer({ cert: readFileSync(cert), key: readFileSync(chave) }, (req, res) => {
  let host = alvo.hostname;
  let port = Number(alvo.port);
  let caminho = req.url ?? "/";
  const m = /^\/functions\/v1\/([a-z0-9-]+)(\/.*|\?.*)?$/.exec(caminho);
  if (m && funcoes[m[1]]) {
    host = "127.0.0.1";
    port = funcoes[m[1]];
    // No Supabase a função recebe o caminho a partir do nome (/<nome>...).
    caminho = `/${m[1]}${m[2] ?? ""}`;
  } else if (m) {
    res.writeHead(404, { "content-type": "application/json" }).end('{"erro":"função não servida nos testes"}');
    return;
  }
  const cabecalhos = { ...req.headers };
  // O Next confere a origem das server actions com o Host: mantém-se o do browser.
  // O IP do cliente: o último do x-forwarded-for (é o que o site lê fora da Vercel).
  cabecalhos["x-forwarded-for"] = req.socket.remoteAddress ?? "127.0.0.1";
  cabecalhos["x-forwarded-proto"] = "https";
  // O `next start` atrás deste proxy dá às rotas um request.url com a sua própria origem
  // (https://localhost:<porta do next>, com o x-forwarded-proto), não a do browser (na Vercel é o https:// público). As
  // rotas que comparam o Origin com essa origem (ex.: exportar) recusariam o próprio site: só
  // o Origin igual a este proxy passa a ser o do next; outras origens ficam como vêm.
  // As server actions (cabeçalho next-action) comparam só o anfitrião, com o x-forwarded-host:
  // ficam como vêm.
  if (!m && !req.headers["next-action"] && req.headers.origin === `https://${req.headers.host}`) cabecalhos.origin = `https://localhost:${alvo.port}`;
  const p = http.request({ host, port, path: caminho, method: req.method, headers: cabecalhos }, (r) => {
    const h = { ...r.headers };
    // Pela mesma razão, os redirecionamentos absolutos que as rotas fazem a partir do
    // request.url apontam para a porta do next: voltam a apontar para este proxy.
    if (typeof h.location === "string" && h.location.startsWith(`https://localhost:${alvo.port}/`)) {
      h.location = `https://${req.headers.host}${h.location.slice(`https://localhost:${alvo.port}`.length)}`;
    }
    res.writeHead(r.statusCode ?? 502, h);
    r.pipe(res);
  });
  p.on("error", () => {
    if (!res.headersSent) res.writeHead(502);
    res.end();
  });
  req.pipe(p);
});
servidor.listen(Number(porta), "127.0.0.1", () => console.log(`proxy https://localhost:${porta} -> ${destino}`));
