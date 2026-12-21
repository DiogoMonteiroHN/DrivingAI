import "server-only";
import { LATEST_JSON, lerVersaoApp, type VersaoApp } from "./app-versao";

// A última versão publicada da app, guardada 10 min por instância (1 min depois de uma falha).
// Sem versão publicada, ou sem resposta do GitHub, devolve null: a página mostra "em preparação".

const VALIDADE_MS = 10 * 60_000;
const VALIDADE_FALHA_MS = 60_000;
let guardado: { ate: number; valor: VersaoApp | null } | null = null;

export async function versaoPublicadaApp(): Promise<VersaoApp | null> {
  if (guardado && Date.now() < guardado.ate) return guardado.valor;
  let valor: VersaoApp | null = null;
  let falhou = false;
  try {
    const r = await fetch(LATEST_JSON, { signal: AbortSignal.timeout(3_000), cache: "no-store" });
    // 404: ainda não há nenhuma versão publicada (não é uma falha).
    if (r.ok) {
      valor = lerVersaoApp(await r.json().catch(() => null));
      // Um latest.json que não serve é uma falha (regista-se e volta a tentar mais cedo).
      if (!valor) falhou = true;
    } else if (r.status !== 404) {
      falhou = true;
    }
  } catch {
    falhou = true;
  }
  if (falhou) console.error("app: não foi possível ler a última versão publicada");
  guardado = { ate: Date.now() + (falhou ? VALIDADE_FALHA_MS : VALIDADE_MS), valor };
  return valor;
}
