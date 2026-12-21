import type { SupabaseClient } from "@supabase/supabase-js";
import { frase, lerEquipa } from "@/lib/equipa-sessao";
import { frasesVoz } from "@/lib/frases-voz";
import { Cartao } from "../../../_painel/blocos";

type T = { titulo: string; texto: string; contagem: string; ultima: string; importante: string; semFrase: string; semNada: string; nota: string; nomes: Record<string, string> };

/** "A tua equipa" (passo 3.5): uma linha por especialista com o que viu e disse na sessão,
 *  como a app o guardou no fim (só o dono lê, RLS). Sem resumo, erro a ler ou formato
 *  estranho: não mostra nada (sessões antigas e apps antigas não o enviam). */
export async function EquipaSessao({ supabase, sessao, codigo, t }: { supabase: SupabaseClient; sessao: string; codigo: string; t: T }) {
  const { data, error } = await supabase.from("sessao_equipa").select("resumo").eq("session_id", sessao).maybeSingle();
  if (error || !data) return null;
  const linhas = lerEquipa((data as { resumo?: unknown }).resumo);
  if (!linhas) return null;
  const frases = await frasesVoz(codigo);
  return (
    <Cartao titulo={t.titulo} idTitulo="equipa-titulo">
      <p className="text-texto-2">{t.texto}</p>
      <ul className="grid gap-x-6 sm:grid-cols-2 lg:grid-cols-3">
        {linhas.map((l) => {
          const ultima = frase(l.ultima, frases);
          const importante = frase(l.importante, frases);
          return (
            <li key={l.id} className="flex flex-col gap-1 border-b border-linha py-3">
              <span className="font-semibold">{t.nomes[l.id] ?? l.id}</span>
              <span className="text-sm text-texto-3 tabular-nums">
                {t.contagem.replace("{o}", String(l.observacoes)).replace("{d}", String(l.ditas))}
              </span>
              {l.observacoes === 0 ? (
                <span className="text-texto-2">{t.semNada}</span>
              ) : (
                <>
                  {importante && importante !== ultima && (
                    <span className="text-texto-2"><span className="text-sm text-texto-3">{t.importante}: </span>{importante}</span>
                  )}
                  <span className="text-texto-2">
                    <span className="text-sm text-texto-3">{t.ultima}: </span>{ultima ?? t.semFrase}
                  </span>
                </>
              )}
            </li>
          );
        })}
      </ul>
      <p className="text-sm text-texto-3">{t.nota}</p>
    </Cartao>
  );
}
