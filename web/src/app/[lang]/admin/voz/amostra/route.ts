import { NextResponse } from "next/server";
import { eSuperAdmin } from "@/lib/admin";
import { sessaoDoPedido } from "@/lib/conta";
import { FRASE_AMOSTRA, LINGUAS_VOZ, type LinguaVoz, pedirVozAdmin } from "@/lib/voz-admin";

// Super Admin: a frase de comparação de uma língua na voz da ElevenLabs escolhida (MP3).
// Só o Super Admin com 2FA (verificado aqui e outra vez na função voz-admin).
export async function GET(req: Request) {
  // Só do próprio site (uma janela aberta por outro site não gasta caracteres da ElevenLabs).
  const origem = req.headers.get("sec-fetch-site");
  if (origem !== null && origem !== "same-origin") return new NextResponse(null, { status: 403 });
  const u = new URL(req.url);
  const lingua = u.searchParams.get("lingua") ?? "";
  const voz = u.searchParams.get("voz") ?? "";
  if (!(LINGUAS_VOZ as readonly string[]).includes(lingua) || !/^[A-Za-z0-9]{8,64}$/.test(voz)) {
    return new NextResponse(null, { status: 400 });
  }
  const s = await sessaoDoPedido();
  if (!s || !(await eSuperAdmin(s.supabase, s.nivel))) return new NextResponse(null, { status: 404 });
  const r = await pedirVozAdmin(s.supabase, { acao: "amostra", voz, texto: FRASE_AMOSTRA[lingua as LinguaVoz] });
  if (!r || !r.ok || r.headers.get("content-type") !== "audio/mpeg") return new NextResponse(null, { status: 502 });
  const som = await r.arrayBuffer();
  if (som.byteLength > 2 * 1024 * 1024) return new NextResponse(null, { status: 502 });
  return new NextResponse(som, { headers: { "Content-Type": "audio/mpeg", "Cache-Control": "no-store" } });
}
