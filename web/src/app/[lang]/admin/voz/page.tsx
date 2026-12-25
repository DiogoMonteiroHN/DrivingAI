import { existsSync } from "node:fs";
import path from "node:path";
import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { FRASE_AMOSTRA, LINGUAS_VOZ, listarVozes } from "@/lib/voz-admin";
import { definirChave, definirModelo, definirVoz } from "./acoes";

// Super Admin → Voz da ElevenLabs (PLANO §6, regra da voz). Ferramenta interna: só em
// português. A voz de cada língua deve soar como a voz gravada: ouvem-se as duas lado a lado.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Config = { lingua: string; voz_id: string; nome: string; atualizado_em: string };
type Modelo = { modelo: string; chave_em: string | null; atualizado_em: string };

// Nome de cada língua em português (Intl): "Espanhol (Espanha)".
const nomeLingua = new Intl.DisplayNames(["pt-PT"], { type: "language", languageDisplay: "standard" });
const NOME = (l: string) => {
  const n = nomeLingua.of(l) ?? l;
  return n.charAt(0).toLocaleUpperCase("pt-PT") + n.slice(1);
};
// Modelos da ElevenLabs multilingues (confirmar no plano da tua conta).
// O v4 turbo é o que o Diogo escolheu (24/12): diz bem os números, ao preço por letra dos v2.5.
const MODELOS = ["eleven_v4_turbo", "eleven_multilingual_v2", "eleven_flash_v2_5", "eleven_turbo_v2_5"];

const MENSAGENS: Record<string, string> = {
  "ok=chave": "Chave guardada.",
  "erro=chave": "A chave não foi guardada (formato inválido ou sem permissão).",
  "ok=modelo": "Modelo guardado.",
  "erro=modelo": "O modelo não foi guardado.",
  "erro=voz": "A voz não foi guardada.",
};

export default async function VozAdmin({ params, searchParams }: PageProps<"/[lang]/admin/voz">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const q = await searchParams;
  const [{ data: cfg }, { data: mod }] = await Promise.all([
    supabase.from("voz_config").select("lingua, voz_id, nome, atualizado_em"),
    supabase.from("voz_modelo").select("modelo, chave_em, atualizado_em").maybeSingle(),
  ]);
  const config = new Map(((cfg ?? []) as Config[]).map((c) => [c.lingua, c]));
  const modelo = (mod as Modelo | null) ?? null;
  const vozes = modelo?.chave_em ? await listarVozes(supabase) : null;
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeStyle: "short", timeZone: "Europe/Lisbon" });
  const chaveMsg = Object.keys(MENSAGENS).find((k) => {
    const [a, b] = k.split("=");
    return q[a] === b;
  });
  const vozOk = typeof q.ok === "string" && (LINGUAS_VOZ as readonly string[]).includes(q.ok.slice(4)) && q.ok.startsWith("voz-")
    ? q.ok.slice(4)
    : null;
  const temGravada = (l: string) => existsSync(path.join(process.cwd(), "public", "vozes", "amostras", `${l}.ogg`));
  return (
    <div className="mx-auto flex w-full max-w-4xl flex-col gap-6">
      <h1 className="font-titulo text-4xl font-bold">Voz da ElevenLabs</h1>
      <p className="text-texto-2">
        Para o que não é tempo real (resumo do fim da sessão, conversa), só nos planos pagos. Em pista
        o engenheiro usa sempre as frases gravadas. A voz de cada língua deve soar como a voz gravada
        dessa língua: cria-a na ElevenLabs a partir das amostras da biblioteca e compara aqui.
      </p>
      {chaveMsg && <p role="status" className="rounded-cartao border border-linha bg-superficie p-3">{MENSAGENS[chaveMsg]}</p>}
      {vozOk && <p role="status" className="rounded-cartao border border-linha bg-superficie p-3">Voz de {NOME(vozOk)} guardada.</p>}

      <section aria-labelledby="chave" className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao sm:p-5">
        <h2 id="chave" className="font-titulo text-2xl font-bold">Chave da API</h2>
        <p className="text-texto-2">
          {modelo?.chave_em
            ? `Configurada em ${quando.format(new Date(modelo.chave_em))}. Por segurança nunca se mostra; para mudar, cola a nova.`
            : "Ainda sem chave."}{" "}
          Fica cifrada no Supabase Vault e só o servidor a lê.
        </p>
        <form action={definirChave} className="flex flex-wrap items-end gap-3">
          <input type="hidden" name="lang" value={lang} />
          <label className="flex flex-col gap-1">
            <span className="text-sm text-texto-3">Nova chave</span>
            <input name="chave" type="password" autoComplete="off" required minLength={20} maxLength={200}
              className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3" />
          </label>
          <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">Guardar a chave</button>
        </form>
      </section>

      <section aria-labelledby="modelo" className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao sm:p-5">
        <h2 id="modelo" className="font-titulo text-2xl font-bold">Modelo</h2>
        <form action={definirModelo} className="flex flex-wrap items-end gap-3">
          <input type="hidden" name="lang" value={lang} />
          <label className="flex flex-col gap-1">
            <span className="text-sm text-texto-3">Modelo da ElevenLabs</span>
            <select name="modelo" defaultValue={modelo?.modelo ?? MODELOS[0]} className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3">
              {[...new Set([...(modelo?.modelo ? [modelo.modelo] : []), ...MODELOS])].map((m) => (
                <option key={m} value={m}>{m}</option>
              ))}
            </select>
          </label>
          <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">Guardar o modelo</button>
        </form>
      </section>

      <section aria-labelledby="vozes" className="flex flex-col gap-4">
        <h2 id="vozes" className="font-titulo text-2xl font-bold">Uma voz por língua</h2>
        {!modelo?.chave_em ? (
          <p className="text-texto-2">Guarda primeiro a chave: a lista vem da tua conta da ElevenLabs.</p>
        ) : vozes === null ? (
          <p role="alert">Não foi possível ler as vozes da ElevenLabs (chave certa? serviço em baixo?).</p>
        ) : (
          LINGUAS_VOZ.map((l) => {
            const atual = config.get(l);
            return (
              <article key={l} aria-labelledby={`l-${l}`} className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao sm:p-5">
                <h3 id={`l-${l}`} className="font-titulo text-xl font-bold">{NOME(l)}</h3>
                <p className="text-sm text-texto-3">
                  {atual ? `Agora: ${atual.nome || atual.voz_id} (desde ${quando.format(new Date(atual.atualizado_em))})` : "Ainda sem voz."}
                </p>
                <form action={definirVoz} className="flex flex-wrap items-end gap-3">
                  <input type="hidden" name="lang" value={lang} />
                  <input type="hidden" name="lingua" value={l} />
                  <label className="flex flex-col gap-1">
                    <span className="text-sm text-texto-3">Voz</span>
                    <select name="voz" defaultValue={atual ? `${atual.voz_id}|${atual.nome}` : ""} required
                      className="min-h-11 max-w-md rounded-lg border border-linha-forte bg-fundo px-3">
                      <option value="" disabled>Escolhe…</option>
                      {vozes.map((v) => (
                        <option key={v.id} value={`${v.id}|${v.nome}`}>{v.nome}{v.etiquetas ? ` — ${v.etiquetas}` : ""}</option>
                      ))}
                    </select>
                  </label>
                  <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">Guardar</button>
                </form>
                <div className="flex flex-col gap-2">
                  <p className="text-sm text-texto-3">Comparar: “{FRASE_AMOSTRA[l]}”</p>
                  <div className="grid gap-3 sm:grid-cols-2">
                    <div>
                      <p className="text-sm">Voz gravada</p>
                      {temGravada(l) ? (
                        <audio controls preload="none" src={`/vozes/amostras/${l}.ogg`} className="w-full" />
                      ) : (
                        <p className="text-sm text-texto-3">Amostra gravada em falta (a Conta B põe-na em web/public/vozes/amostras/).</p>
                      )}
                    </div>
                    <div>
                      <p className="text-sm">ElevenLabs (a voz guardada)</p>
                      {atual ? (
                        <audio controls preload="none" src={`/${lang}/admin/voz/amostra?lingua=${l}&voz=${atual.voz_id}`} className="w-full" />
                      ) : (
                        <p className="text-sm text-texto-3">Guarda uma voz para ouvir.</p>
                      )}
                    </div>
                  </div>
                </div>
              </article>
            );
          })
        )}
      </section>
    </div>
  );
}
