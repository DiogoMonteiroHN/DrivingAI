// IP do cliente para limites (nunca guardado em claro: só o hash com sal diário).
//
// Só se confia no que o proxy da plataforma escreve: cf-connecting-ip (o Cloudflare
// reescreve-o sempre) e, sem ele, o ÚLTIMO endereço do x-forwarded-for (o primeiro pode
// vir do cliente). A CONFIRMAR no primeiro deploy qual destes o Supabase põe.
// Um IPv6 conta pelo prefixo /64 (uma casa tem milhões de endereços).

export function ipDoCliente(h: Headers): string {
  const ip = (h.get("cf-connecting-ip") ?? (h.get("x-forwarded-for") ?? "").split(",").at(-1) ?? "")
    .trim()
    .toLowerCase();
  if (!ip || ip.length > 64 || !/^[0-9a-f.:]+$/.test(ip)) return "sem-ip";
  // IPv4 escrito como IPv6 (::ffff:1.2.3.4): conta como o IPv4.
  const mapeado = /^::ffff:(\d{1,3}(?:\.\d{1,3}){3})$/.exec(ip);
  if (mapeado) return mapeado[1];
  if (!ip.includes(":")) return ip;
  const [a, b = ""] = ip.split("::");
  const esq = a ? a.split(":") : [], dir = b ? b.split(":") : [];
  const grupos = [...esq, ...Array(Math.max(0, 8 - esq.length - dir.length)).fill("0"), ...dir];
  // Sem zeros à esquerda: 0db8 e db8 são o mesmo grupo.
  return grupos.slice(0, 4).map((g) => g.replace(/^0+(?=.)/, "")).join(":") + "::/64";
}

/** País aproximado (cabeçalho do Cloudflare), só para o piloto conferir o pedido. */
export function paisDoCliente(h: Headers): string | null {
  const p = (h.get("cf-ipcountry") ?? "").toUpperCase();
  return /^[A-Z]{2}$/.test(p) && p !== "XX" && p !== "T1" ? p : null;
}

/** HMAC-SHA-256 do IP com sal diário (64 hex). O segredo vem do ambiente. */
export async function hashIp(ip: string, segredo: string, dia = new Date().toISOString().slice(0, 10)): Promise<string> {
  const enc = new TextEncoder();
  const chave = await crypto.subtle.importKey("raw", enc.encode(segredo), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const sig = new Uint8Array(await crypto.subtle.sign("HMAC", chave, enc.encode(`${dia}|${ip}`)));
  return Array.from(sig, (b) => b.toString(16).padStart(2, "0")).join("");
}
