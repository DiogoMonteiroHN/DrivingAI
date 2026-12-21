// Prontidão de cada língua (passo 6.7): o que falta para a abrir (beta ou ativa). Os dados do
// repositório vêm de `i18n/prontidao.json`, gerado por scripts/prontidao-linguas.py (um teste
// falha se estiver desatualizado); a voz da conversa (tabela voz_config) vem da base de dados.
// Lógica pura (testada com node --test): quem chama passa os dados.

export type ProntidaoLingua = {
  caminho: string | null;
  site: { faltam: number };
  legal: { existe: boolean };
  app: { faltam: number };
  motor: { faltam: number };
  voz: { gravadas: number; total: number; faltam: number };
  suspeitos: number | null;
  pronta: boolean;
};
export type Prontidao = { linguas: Record<string, ProntidaoLingua> };

const n = (x: number, um: string, varios: string) => `${x} ${x === 1 ? um : varios}`;

/** O que falta para abrir a língua (vazio = pode abrir). Ferramenta interna: só em português. */
export function faltas(p: Prontidao, codigo: string, vozConversa: boolean): string[] {
  const l = Object.hasOwn(p.linguas, codigo) ? p.linguas[codigo] : undefined;
  if (!l) return ["Não está no registo do site (web/src/i18n/linguas.ts) nem no da voz (agent/voice/locales.yaml)."];
  const f: string[] = [];
  if (!l.caminho) f.push("Sem entrada no registo do site (web/src/i18n/linguas.ts).");
  if (l.site.faltam > 0) f.push(`Textos do site: ${n(l.site.faltam, "chave em falta", "chaves em falta")}.`);
  if (!l.legal.existe) f.push("Sem páginas legais (web/src/legal/).");
  if (l.app.faltam > 0) f.push(`Textos da app: ${n(l.app.faltam, "texto em falta", "textos em falta")} (docs/localizacao/textos-app.md).`);
  if (l.motor.faltam > 0) f.push(`Textos do motor: ${n(l.motor.faltam, "texto em falta", "textos em falta")} (docs/localizacao/textos-motor.md).`);
  if (l.voz.faltam > 0) f.push(`Biblioteca de voz: ${l.voz.gravadas} de ${l.voz.total} pedaços gravados.`);
  if (l.suspeitos === null) f.push("Biblioteca de voz ainda não verificada com o Whisper.");
  if (!vozConversa) f.push("Sem voz da conversa (Super Admin → Voz).");
  return f;
}

/** Avisos que não impedem abrir (qualidade): pedaços que o Whisper marcou e ninguém resolveu. */
export function avisos(p: Prontidao, codigo: string): string[] {
  const l = Object.hasOwn(p.linguas, codigo) ? p.linguas[codigo] : undefined;
  if (!l || !l.suspeitos) return [];
  return [`Biblioteca de voz: ${n(l.suspeitos, "pedaço suspeito", "pedaços suspeitos")} do Whisper por regravar ou aprovar ao ouvido.`];
}

const ORDEM: Record<string, number> = { "em-preparacao": 0, beta: 1, ativa: 2 };

/** Mudar de `atual` para `novo` exige a língua pronta? Só subir (em preparação → beta → ativa);
 *  descer ou ficar nunca exige (para se poder fechar uma língua que não está pronta). */
export function exigeProntidao(novo: string, atual?: string | null): boolean {
  const de = atual != null && Object.hasOwn(ORDEM, atual) ? ORDEM[atual] : 0;
  return Object.hasOwn(ORDEM, novo) && ORDEM[novo] > de;
}

