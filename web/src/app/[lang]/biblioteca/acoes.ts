"use server";

import { redirect } from "next/navigation";
import { hasLocale, type Locale } from "@/i18n/config";
import { lerIdSetup, lerNota, lerPartilha, temperaturaDaSessao } from "@/lib/biblioteca";
import { exigirConta } from "@/lib/conta";

// Biblioteca de setups (passo 2.8): partilhar o setup de uma volta, copiar, avaliar e retirar.
// Tudo com a sessão do piloto (RLS): a base de dados só deixa partilhar voltas próprias,
// avaliar setups que copiou e que não são seus, e apagar o que é seu.

const lingua = (dados: FormData): Locale => {
  const l = String(dados.get("lang") ?? "");
  return hasLocale(l) ? l : "pt";
};

/** "Partilhar este setup": cria o setup público a partir do setup guardado com a volta. */
export async function partilharSetup(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const p = lerPartilha(dados);
  // A sessão (só se for um uuid) para voltar a ela com o aviso, mesmo que o resto não sirva.
  const sessao = lerIdSetup(dados.get("sessao")) ?? "";
  const volta = `/${lang}/conta/sessoes/${sessao}`;
  if (!p) redirect(sessao ? `${volta}?erro=partilhar#partilhar` : `/${lang}/conta/sessoes`);
  const conta = await exigirConta(lang, volta);
  if (!conta) redirect(`${volta}?erro=partilhar#partilhar`);
  const { supabase, user } = conta;
  const { data: s } = await supabase
    .from("sessions")
    .select("jogo, pista, carro, condicoes, laps(id, numero, valida, tempo_ms)")
    .eq("id", p.sessao)
    .eq("user_id", user.id)
    .maybeSingle();
  const laps = (s?.laps ?? []) as { id: string; numero: number; valida: boolean; tempo_ms: number | null }[];
  const lap = laps.find((l) => l.numero === p.volta && l.valida && l.tempo_ms);
  if (!s || !lap) redirect(`${volta}?erro=partilhar#partilhar`);
  // Já partilhado: vai para o que existe (não se duplica). Os ids da conta e da volta não se
  // leem da tabela: a função dá só os setups do próprio.
  const jaPartilhado = async () => {
    const { data } = await supabase.rpc("meus_setups_partilhados", { p_laps: [lap.id] });
    const r = (data ?? []) as { id: string }[];
    return r[0]?.id ?? null;
  };
  const ja = await jaPartilhado();
  if (ja) redirect(`/${lang}/biblioteca/${ja}`);
  const { data: ls } = await supabase.from("lap_setups").select("setup").eq("lap_id", lap.id).maybeSingle();
  if (!ls?.setup) redirect(`${volta}?erro=partilhar#partilhar`);
  // O tempo não vai no pedido: a base de dados tira-o da volta (nunca escrito à mão).
  const { data: novo, error } = await supabase
    .from("public_setups")
    .insert({
      jogo: s.jogo, carro: s.carro, pista: s.pista, condicao: p.condicao, tipo: p.tipo,
      // A da sessão, se a tiver (a base de dados usa sempre essa); senão a indicada.
      temperatura_pista: temperaturaDaSessao(s.condicoes) ?? p.temperatura,
      valores: ls.setup, lap_id: lap.id,
    })
    .select("id")
    .single();
  if (error?.code === "23505") {
    // Partilhada ao mesmo tempo noutro pedido (duplo clique): vai para a que ficou.
    const outro = await jaPartilhado();
    if (outro) redirect(`/${lang}/biblioteca/${outro}`);
  }
  // Recusado pelas regras do jogo (código próprio SR001: parâmetro que o jogo não tem, …).
  if (error?.code === "SR001") redirect(`${volta}?erro=regras#partilhar`);
  // Limite de setups novos por piloto (código próprio SL001: 10 em 24 h).
  if (error?.code === "SL001") redirect(`${volta}?erro=limite#partilhar`);
  if (error || !novo) redirect(`${volta}?erro=partilhar#partilhar`);
  redirect(`/${lang}/biblioteca/${novo.id}?partilhado=1`);
}

export type EstadoCopiar = { estado: "inicio" | "copiado" | "erro" };

/** "Copiar": conta a cópia (uma vez por piloto); o texto vai para a área de transferência no browser. */
export async function copiarSetup(_antes: EstadoCopiar, dados: FormData): Promise<EstadoCopiar> {
  const lang = lingua(dados);
  const id = lerIdSetup(dados.get("id"));
  if (!id) return { estado: "erro" };
  const conta = await exigirConta(lang, `/${lang}/biblioteca/${id}`);
  if (!conta) return { estado: "erro" };
  const { error } = await conta.supabase.rpc("copiar_setup", { sid: id });
  return { estado: error ? "erro" : "copiado" };
}

/** Avaliar de 1 a 5 (ou mudar a nota). A RLS só aceita quem copiou e não é o autor. */
export async function avaliarSetup(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const id = lerIdSetup(dados.get("id"));
  const nota = lerNota(dados.get("nota"));
  if (!id) redirect(`/${lang}/biblioteca`);
  const aqui = `/${lang}/biblioteca/${id}`;
  if (!nota) redirect(`${aqui}?erro=avaliar#avaliar`);
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=avaliar#avaliar`);
  const { supabase, user } = conta;
  // Mudar a nota (a coluna setup_id não se pode mudar); se ainda não havia, criar.
  const { data: mudou, error: e1 } = await supabase
    .from("setup_ratings")
    .update({ nota })
    .eq("setup_id", id)
    .eq("user_id", user.id)
    .select("setup_id");
  let erro = !!e1;
  if (!e1 && (mudou ?? []).length === 0) {
    const { error } = await supabase.from("setup_ratings").insert({ setup_id: id, nota });
    erro = !!error;
  }
  redirect(`${aqui}?${erro ? "erro=avaliar" : "avaliado=1"}#avaliar`);
}

/** Retirar a própria avaliação. */
export async function retirarAvaliacao(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const id = lerIdSetup(dados.get("id"));
  if (!id) redirect(`/${lang}/biblioteca`);
  const aqui = `/${lang}/biblioteca/${id}`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=retirar-avaliacao#avaliar`);
  const { error } = await conta.supabase.from("setup_ratings").delete().eq("setup_id", id).eq("user_id", conta.user.id);
  redirect(`${aqui}${error ? "?erro=retirar-avaliacao" : ""}#avaliar`);
}

/** O autor retira o seu setup da biblioteca (a RLS só deixa apagar os próprios). */
export async function retirarSetup(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const id = lerIdSetup(dados.get("id"));
  if (!id) redirect(`/${lang}/biblioteca`);
  const aqui = `/${lang}/biblioteca/${id}`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=retirar`);
  const { data, error } = await conta.supabase
    .from("public_setups")
    .delete()
    .eq("id", id)
    .select("id"); // A RLS só deixa apagar os do próprio (o de outro dá 0 linhas).
  redirect(error || (data ?? []).length === 0 ? `${aqui}?erro=retirar` : `/${lang}/biblioteca?retirado=1`);
}
