// O que o piloto estava a escrever no debrief quando carregou em "Falar com o engenheiro": a página
// carrega-se de novo e a caixa vinha vazia. Fica só neste separador do browser, por sessão, e
// apaga-se ao voltar para a caixa.
const chave = (sessao: string) => `lapsmate-debrief-rascunho:${sessao}`;

export function guardarRascunho(sessao: string, texto: string) {
  try {
    if (texto.trim()) sessionStorage.setItem(chave(sessao), texto);
    else sessionStorage.removeItem(chave(sessao));
  } catch {
    /* sem armazenamento: não se guarda */
  }
}

/** Devolve o que ficou guardado e apaga-o. */
export function tirarRascunho(sessao: string): string {
  try {
    const texto = sessionStorage.getItem(chave(sessao)) ?? "";
    sessionStorage.removeItem(chave(sessao));
    return texto;
  } catch {
    return "";
  }
}

/** Junta o que já está na caixa com o que ficou por enviar, sem repetir. */
export function juntarRascunhos(...textos: string[]): string {
  const partes: string[] = [];
  for (const t of textos.map((x) => x.trim())) if (t && !partes.some((p) => p.includes(t))) partes.push(t);
  return partes.join("\n");
}
