"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import {
  erroDaBase, erroDaFuncao, falasDoEnsaio, lerEstado, lerLimites, lerLinguas, lerPergunta, lerQuando, lerSegredo, lerVozes,
  linguaConversa, type Passo,
} from "@/lib/conversa-admin";
import { pedirConversaAdmin } from "@/lib/conversa-admin-dados";
import type { ClienteConfirmado } from "@/lib/supabase-cliente";

// Cada ação confirma o Super Admin com 2FA, valida o que vem e escreve só pelas funções da base de
// dados (que voltam a confirmar tudo e registam a mudança na auditoria). Os erros vão só com um
// código no endereço; nunca o valor escrito.

function voltar(lang: unknown, q: Record<string, string>): never {
  redirect(`/${typeof lang === "string" && hasLocale(lang) ? lang : "pt"}/admin/conversa?${new URLSearchParams(q)}`);
}
const recusar = (lang: unknown, passo: Passo, erro: string): never => voltar(lang, { erro, passo });

async function definir(supabase: ClienteConfirmado, lang: unknown, passo: Passo, p: Record<string, unknown>, ok: string): Promise<never> {
  const { error } = await supabase.rpc("definir_chamada_config", { p });
  if (error) recusar(lang, passo, erroDaBase(error.code));
  return voltar(lang, { ok });
}

/** O estado atual (para juntar a mudança ao que já lá está). */
async function estadoAtual(supabase: ClienteConfirmado, lang: unknown, passo: Passo) {
  const { data, error } = await supabase.rpc("admin_chamada");
  const estado = error ? null : lerEstado(data);
  return estado ?? recusar(lang, passo, erroDaBase(error?.code));
}

export async function definirTreino(dados: FormData): Promise<void> {
  const lang = dados.get("lang");
  const supabase = await exigirSuperAdmin();
  if (dados.get("apagar") === "sim") await definir(supabase, lang, "treino", { treino_excluido_em: null }, "treino_apagado");
  const quando = lerQuando(dados.get("quando")) ?? recusar(lang, "treino", "quando");
  await definir(supabase, lang, "treino", { treino_excluido_em: quando }, "treino");
}

/** O segredo vai para o Vault (cifrado). Nunca volta: nem em mensagens, nem em registos. */
export async function definirSegredo(dados: FormData): Promise<void> {
  const lang = dados.get("lang");
  const supabase = await exigirSuperAdmin();
  const s = lerSegredo(dados.get("nome"), dados.get("valor")) ?? recusar(lang, "chave", "segredo");
  // Trocar estes dois a meio deixava as conversas a decorrer sem resposta.
  if (s.nome !== "elevenlabs" && (await estadoAtual(supabase, lang, "chave")).ligada) recusar(lang, "chave", "segredo_ligada");
  const { error } = await supabase.rpc("guardar_segredo_chamada", { p_nome: s.nome, p_valor: s.valor });
  if (error) recusar(lang, "chave", error.code === "22023" ? "segredo" : erroDaBase(error.code));
  voltar(lang, { ok: s.nome === "elevenlabs" ? "chave" : "segredo" });
}

export type ErroVozes = "voz" | "vozes_iguais";
export async function definirVozes(_antes: ErroVozes | null, dados: FormData): Promise<ErroVozes> {
  const lang = dados.get("lang");
  const supabase = await exigirSuperAdmin();
  const lingua = dados.get("lingua");
  if (!linguaConversa(lingua)) return "voz";
  const r = lerVozes((nome) => dados.get(nome));
  if ("erro" in r) return r.erro;
  const { vozes } = await estadoAtual(supabase, lang, "vozes");
  return await definir(supabase, lang, "vozes", { vozes: { ...vozes, [lingua]: r.vozes } }, "vozes");
}

export async function definirLimites(dados: FormData): Promise<void> {
  const lang = dados.get("lang");
  const supabase = await exigirSuperAdmin();
  const r = lerLimites((nome) => dados.get(nome));
  if ("erro" in r) return voltar(lang, { erro: "limite", campo: r.erro, passo: "limites" });
  await definir(supabase, lang, "limites", r.p, "limites");
}

export async function definirLinguas(dados: FormData): Promise<void> {
  const lang = dados.get("lang");
  const supabase = await exigirSuperAdmin();
  const r = lerLinguas(dados.getAll("linguas"));
  if ("erro" in r) return recusar(lang, "linguas", r.erro);
  await definir(supabase, lang, "linguas", { linguas: r.linguas }, "linguas");
}

/** O interruptor. A base de dados recusa ligar se faltar alguma coisa. */
export async function definirLigada(dados: FormData): Promise<void> {
  const lang = dados.get("lang");
  const supabase = await exigirSuperAdmin();
  const ligada = dados.get("ligada") === "sim";
  await definir(supabase, lang, "ligar", { ligada }, ligada ? "ligada" : "desligada");
}

/** Quem a vê: só o Super Admin, ou também os pilotos (só com a confirmação marcada). */
export async function definirQuem(dados: FormData): Promise<void> {
  const lang = dados.get("lang");
  const supabase = await exigirSuperAdmin();
  const pilotos = dados.get("quem") === "pilotos";
  if (pilotos && dados.get("confirmo") !== "sim") recusar(lang, "ligar", "confirmar");
  await definir(supabase, lang, "ligar", { so_admin: !pilotos }, pilotos ? "pilotos" : "so_admin");
}

/** Cria ou atualiza o agente na ElevenLabs (até 5 pedidos seguidos). Repetir continua onde parou, mas
 *  dois ao mesmo tempo podiam criar dois agentes: o botão fica bloqueado enquanto isto corre. */
export async function aplicarAgente(lang: string, lingua: string): Promise<void> {
  const supabase = await exigirSuperAdmin();
  if (!linguaConversa(lingua)) return recusar(lang, "agente", "valor");
  const r = await pedirConversaAdmin(supabase, { acao: "aplicar_agente", lingua }, 55_000);
  if (r.status !== 200 || r.corpo?.ok !== true) recusar(lang, "agente", `agente_${erroDaFuncao(r)}`);
  voltar(lang, { ok: r.corpo?.criado === true ? "agente_criado" : "agente" });
}

export type Ensaio = {
  pergunta?: string;
  falas?: { quem: string | null; texto: string }[];
  ms?: { primeira: number; total: number };
  erro?: "pergunta" | ReturnType<typeof erroDaFuncao>;
};

/** Uma pergunta por texto ao engenheiro, com uma sessão inventada: não gasta voz nem escreve nada. */
export async function ensaiar(lingua: string, _antes: Ensaio, dados: FormData): Promise<Ensaio> {
  const supabase = await exigirSuperAdmin();
  const pergunta = lerPergunta(dados.get("pergunta"));
  if (!pergunta || !linguaConversa(lingua)) return { erro: "pergunta" };
  const r = await pedirConversaAdmin(supabase, { acao: "ensaio_texto", lingua, texto: pergunta }, 30_000);
  const { resposta, ms_primeira, ms_total } = r.corpo ?? {};
  if (r.status !== 200 || typeof resposta !== "string") return { pergunta, erro: erroDaFuncao(r) };
  return { pergunta, falas: falasDoEnsaio(resposta), ms: { primeira: Number(ms_primeira), total: Number(ms_total) } };
}
