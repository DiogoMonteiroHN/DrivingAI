import { cookies } from "next/headers";
import { type NextRequest, NextResponse } from "next/server";
import { exigirSuperAdmin } from "@/lib/admin";
import { chamarFaturacao } from "@/lib/pagamentos";
import { COOKIE_MOLONI } from "../programas";

// Volta do Moloni depois de o Super Admin lá entrar (?code=…). O Moloni não devolve um `state`:
// só se aceita um código a quem começou a ligação neste browser há menos de 10 minutos, e a
// conta só fica verificada se tiver o NIF da empresa.
export async function GET(req: NextRequest) {
  const supabase = await exigirSuperAdmin();
  const bolachas = await cookies();
  const comecou = bolachas.get(COOKIE_MOLONI)?.value === "1";
  bolachas.delete({ name: COOKIE_MOLONI, path: "/pt/admin/pagamentos/moloni" });
  const codigo = req.nextUrl.searchParams.get("code") ?? "";
  const r = comecou && codigo ? await chamarFaturacao(supabase, { acao: "moloni_codigo", codigo }) : null;
  const url = new URL("/pt/admin/pagamentos", req.nextUrl.origin);
  if (r?.status === 200) url.searchParams.set("programa", "moloni");
  else url.searchParams.set("erro", "ligar_moloni");
  url.hash = "programas";
  return NextResponse.redirect(url, 303);
}
