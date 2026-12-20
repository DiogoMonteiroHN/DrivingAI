import "server-only";
import Anthropic from "@anthropic-ai/sdk";
import { ESQUEMA_RESPOSTA, type RespostaEngenheiro, validarResposta } from "./debrief";

/** O modelo do debrief (Claude, da Anthropic; decidido pelo Claude a 20/12 — o Diogo pode
 *  mudar). A chave fica só no servidor da Vercel: ANTHROPIC_API_KEY. O modelo pode mudar-se
 *  com DEBRIEF_MODELO, sem mexer no código. */
const MODELO_PADRAO = "claude-opus-5-5";
const MODELO = /^claude-[a-z0-9-]{3,60}$/.test(process.env.DEBRIEF_MODELO ?? "")
  ? (process.env.DEBRIEF_MODELO as string)
  : MODELO_PADRAO;
/** Modelos que aceitam o "plano B" do servidor (outro modelo responde se este recusar). */
const COM_RESERVA = new Set(["claude-opus-5-5", "claude-opus-5", "claude-fable-5-2", "claude-fable-5-1"]);

export type ResultadoIa = { ok: true; r: RespostaEngenheiro } | { ok: false; erro: "configurar" | "falhou" };

export const iaConfigurada = () => Boolean(process.env.ANTHROPIC_API_KEY);

let cliente: Anthropic | null = null;

/** Uma resposta do engenheiro. `sistema` = instruções + dados da sessão (iguais em toda a
 *  conversa: ficam em cache e custam menos a partir da 2.ª mensagem). */
export async function perguntarEngenheiro(
  sistema: string,
  mensagens: { role: "user" | "assistant"; content: string }[],
): Promise<ResultadoIa> {
  if (!iaConfigurada()) return { ok: false, erro: "configurar" };
  cliente ??= new Anthropic({ timeout: 25_000, maxRetries: 0 });
  const pedir = (comReserva: boolean) =>
    cliente!.beta.messages.create({
      model: MODELO,
      max_tokens: 4000,
      system: sistema,
      messages: mensagens,
      cache_control: { type: "ephemeral" },
      // Conversa: esforço baixo chega (respostas curtas, sobre dados já resumidos).
      output_config: { effort: "low", format: { type: "json_schema", schema: ESQUEMA_RESPOSTA } },
      ...(comReserva ? { betas: ["server-side-fallback-2026-07-01"], fallbacks: "default" as const } : {}),
    });
  try {
    let resposta;
    try {
      resposta = await pedir(COM_RESERVA.has(MODELO));
    } catch (e) {
      // Se o plano B (beta) for recusado, tenta uma vez sem ele.
      const doPlanoB = e instanceof Anthropic.BadRequestError && /fallback|beta/i.test(e.message);
      if (!doPlanoB || !COM_RESERVA.has(MODELO)) throw e;
      console.error("debrief: pedido recusado com reserva; sem reserva");
      resposta = await pedir(false);
    }
    if (resposta.stop_reason !== "end_turn") {
      console.error("debrief: resposta incompleta", resposta.stop_reason);
      return { ok: false, erro: "falhou" };
    }
    const texto = resposta.content.flatMap((b) => (b.type === "text" ? [b.text] : [])).join("");
    let dados: unknown = null;
    try {
      dados = JSON.parse(texto);
    } catch {
      dados = null;
    }
    const r = validarResposta(dados);
    if (!r) {
      console.error("debrief: resposta inválida");
      return { ok: false, erro: "falhou" };
    }
    return { ok: true, r };
  } catch (e) {
    if (e instanceof Anthropic.AuthenticationError) {
      console.error("debrief: chave da Anthropic recusada");
      return { ok: false, erro: "configurar" };
    }
    console.error("debrief: falhou", e instanceof Anthropic.APIError ? e.status : e instanceof Error ? e.name : "erro");
    return { ok: false, erro: "falhou" };
  }
}
