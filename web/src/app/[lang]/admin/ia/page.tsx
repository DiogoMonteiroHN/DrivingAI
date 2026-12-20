import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { configuracaoIa } from "@/lib/debrief-ia";
import { MODELOS_DEBRIEF } from "@/lib/debrief-modelos";
import { definirChaveAnthropic, definirModeloDebrief } from "./acoes";
import { GerarCodigo } from "./codigo";

// Super Admin → IA do debrief (PLANO §4.8). Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Config = { modelo: string; chave_em: string | null; token_em: string | null };

const MENSAGENS: Record<string, string> = {
  "ok=chave": "Chave guardada.",
  "erro=chave": "A chave não foi guardada (tem de começar por sk-ant-, ou sem permissão).",
  "ok=modelo": "Modelo guardado (o site usa-o no máximo 1 minuto depois).",
  "erro=modelo": "O modelo não foi guardado.",
};
const NOME_MODELO: Record<string, string> = {
  "claude-opus-5-5": "Claude Opus 5.5 (recomendado)",
  "claude-sonnet-5-5": "Claude Sonnet 5.5 (mais barato)",
  "claude-haiku-5-5": "Claude Haiku 5.5 (o mais barato)",
};

export default async function IaAdmin({ params, searchParams }: PageProps<"/[lang]/admin/ia">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const q = await searchParams;
  const [{ data }, site] = await Promise.all([
    supabase.from("debrief_config").select("modelo, chave_em, token_em").maybeSingle(),
    configuracaoIa({ fresca: true }),
  ]);
  const cfg = (data as Config | null) ?? null;
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeStyle: "short", timeZone: "Europe/Lisbon" });
  const msg = Object.keys(MENSAGENS).find((k) => {
    const [a, b] = k.split("=");
    return q[a] === b;
  });
  const cartao = "flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao sm:p-5";
  return (
    <div className="mx-auto flex w-full max-w-4xl flex-col gap-6">
      <h1 className="font-titulo text-4xl font-bold">IA do debrief</h1>
      <p className="text-texto-2">
        O engenheiro do debrief (página de cada sessão, só nos planos pagos) usa o Claude, da Anthropic.
        Aqui escolhes a chave e o modelo.
      </p>
      {msg && <p role="status" className="rounded-cartao border border-linha bg-superficie p-3">{MENSAGENS[msg]}</p>}

      <section aria-labelledby="estado" className={cartao}>
        <h2 id="estado" className="font-titulo text-2xl font-bold">Estado no site</h2>
        {site.codigoErrado && (
          <p role="alert" className="border-l-4 border-vermelho-dado p-3">
            O código do servidor que está na Vercel (DEBRIEF_SERVIDOR_TOKEN) não bate com o último gerado aqui: o site não
            consegue ler esta configuração. Põe o código novo na Vercel e faz um novo deploy (ou gera outro e usa esse).
          </p>
        )}
        <p>
          {site.origem === "painel"
            ? `A funcionar com a chave e o modelo desta página (${site.modelo}).`
            : site.origem === "ambiente"
              ? `A funcionar com a chave das variáveis da Vercel (ANTHROPIC_API_KEY, ${site.modelo}). Para passar a usar esta página: guarda a chave e o código do servidor abaixo.`
              : site.codigoErrado
                ? "Desligado: o debrief diz \"ainda não está disponível\" até a Vercel ter o código certo."
                : "Desligado: o debrief diz \"ainda não está disponível\". Guarda a chave e o código do servidor abaixo."}
        </p>
        <p className="text-sm text-texto-3">
          O site volta a ler esta configuração no máximo a cada minuto. Se a Anthropic recusar a chave desta página (ex.:
          revogada), o debrief fica desligado até guardares outra: não passa para a chave da Vercel.
        </p>
      </section>

      <section aria-labelledby="chave" className={cartao}>
        <h2 id="chave" className="font-titulo text-2xl font-bold">1. Chave da API da Anthropic</h2>
        <p className="text-texto-2">
          {cfg?.chave_em
            ? `Configurada em ${quando.format(new Date(cfg.chave_em))}. Por segurança nunca se mostra; para mudar, cola a nova.`
            : "Ainda sem chave."}{" "}
          Fica cifrada no Supabase Vault. Cria-a em console.anthropic.com → API Keys.
        </p>
        <form action={definirChaveAnthropic} className="flex flex-wrap items-end gap-3">
          <input type="hidden" name="lang" value={lang} />
          <label className="flex flex-col gap-1">
            <span className="text-sm text-texto-3">Nova chave (sk-ant-…)</span>
            <input name="chave" type="password" autoComplete="off" required minLength={27} maxLength={260}
              className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3" />
          </label>
          <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">Guardar a chave</button>
        </form>
      </section>

      <section aria-labelledby="codigo" className={cartao}>
        <h2 id="codigo" className="font-titulo text-2xl font-bold">2. Código do servidor</h2>
        <p className="text-texto-2">
          O site corre na Vercel e precisa deste código para ler a chave (só serve para isso). Faz-se uma vez:
          gera-o, cola-o na Vercel como <code>DEBRIEF_SERVIDOR_TOKEN</code> e faz um novo deploy. Depois disso,
          a chave e o modelo mudam-se só aqui.{" "}
          {cfg?.token_em ? `Gerado em ${quando.format(new Date(cfg.token_em))}.` : "Ainda não foi gerado."}
        </p>
        <GerarCodigo lang={lang} jaExiste={!!cfg?.token_em} />
      </section>

      <section aria-labelledby="modelo" className={cartao}>
        <h2 id="modelo" className="font-titulo text-2xl font-bold">3. Modelo</h2>
        <form action={definirModeloDebrief} className="flex flex-wrap items-end gap-3">
          <input type="hidden" name="lang" value={lang} />
          <label className="flex flex-col gap-1">
            <span className="text-sm text-texto-3">Modelo da Anthropic</span>
            <select name="modelo" defaultValue={cfg?.modelo ?? MODELOS_DEBRIEF[0]} className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3">
              {MODELOS_DEBRIEF.map((m) => <option key={m} value={m}>{NOME_MODELO[m] ?? m}</option>)}
            </select>
          </label>
          <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">Guardar o modelo</button>
        </form>
        <p className="text-sm text-texto-3">Custos por milhão de tokens não confirmados aqui: vê os preços atuais em anthropic.com/pricing antes de mudar.</p>
      </section>
    </div>
  );
}
