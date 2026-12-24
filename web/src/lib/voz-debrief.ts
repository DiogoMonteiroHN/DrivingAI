/** Voz do debrief (3.3, parte 2): a resposta do engenheiro dita pela ElevenLabs, através da
 *  função `voz` do Supabase (a mesma da app; PCM 16 bits mono 24 kHz). Sem rede (testado com
 *  node --test). */

/** A função aceita 600, mas diz os números por palavras, até 1 000 caracteres: uma resposta
 *  cheia de tempos cresce ≈ 2,1 a 2,5 vezes (medido), por isso vai em pedaços mais pequenos. */
export const MAX_PEDACO = 400;
export const TAXA = 24_000;

/** Parte o texto em pedaços de até `max` caracteres, sem cortar frases quando dá (depois
 *  palavras; só uma palavra gigante se corta a meio). */
export function partirTexto(texto: string, max = MAX_PEDACO): string[] {
  // Sem caracteres invisíveis (a função voz recusa-os) e com os espaços juntos.
  const limpo = texto
    .replace(/[\u0000-\u001f\u007f-\u009f\u200b-\u200f\u2028-\u202e\u2066-\u2069\ufeff]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  if (!limpo) return [];
  // Fim de frase: pontuação seguida de espaço ou do fim (o "0.3" e o "1,5" não partem).
  const frases = limpo.split(/(?<=[.!?…]["»”)]*)\s+/);
  const out: string[] = [];
  let atual = "";
  const juntar = (p: string) => {
    const s = p.trim();
    if (!s) return;
    if (!atual) atual = s;
    else if (atual.length + 1 + s.length <= max) atual += ` ${s}`;
    else {
      out.push(atual);
      atual = s;
    }
  };
  for (const f of frases) {
    if (f.trim().length <= max) {
      juntar(f);
      continue;
    }
    for (const palavra of f.trim().split(" ")) {
      if (palavra.length <= max) juntar(palavra);
      else for (let i = 0; i < palavra.length; i += max) juntar(palavra.slice(i, i + max));
    }
  }
  if (atual) out.push(atual);
  return out;
}

/** Junta pedaços de PCM 16 bits mono num WAV (o que o <audio> do browser toca). */
export function pcmParaWav(pedacos: Uint8Array[], taxa = TAXA): Uint8Array {
  const n = pedacos.reduce((a, p) => a + p.byteLength, 0);
  const wav = new Uint8Array(44 + n);
  const v = new DataView(wav.buffer);
  const txt = (o: number, s: string) => [...s].forEach((c, i) => v.setUint8(o + i, c.charCodeAt(0)));
  txt(0, "RIFF");
  v.setUint32(4, 36 + n, true);
  txt(8, "WAVE");
  txt(12, "fmt ");
  v.setUint32(16, 16, true); // tamanho do bloco fmt
  v.setUint16(20, 1, true); // PCM
  v.setUint16(22, 1, true); // mono
  v.setUint32(24, taxa, true);
  v.setUint32(28, taxa * 2, true); // bytes por segundo
  v.setUint16(32, 2, true); // bytes por amostra
  v.setUint16(34, 16, true); // bits
  txt(36, "data");
  v.setUint32(40, n, true);
  let o = 44;
  for (const p of pedacos) {
    wav.set(p, o);
    o += p.byteLength;
  }
  return wav;
}
