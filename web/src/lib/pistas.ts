/** Nomes das pistas do F1 25 (2026 Season Pack), pelo id que o jogo publica no pacote
 *  Session (`m_trackId`). Fonte: especificação oficial da EA "Data Output from F1 25: 2026
 *  Season Pack", v1.2, apêndice "Track IDs". Ids que não estão na tabela ficam sem nome. */
const F1_25: Readonly<Record<number, string>> = {
  0: "Melbourne",
  2: "Shanghai",
  3: "Sakhir (Bahrain)",
  4: "Catalunya",
  5: "Monaco",
  6: "Montreal",
  7: "Silverstone",
  9: "Hungaroring",
  10: "Spa",
  11: "Monza",
  12: "Singapore",
  13: "Suzuka",
  14: "Abu Dhabi",
  15: "Texas",
  16: "Brazil",
  17: "Austria",
  19: "Mexico",
  20: "Baku (Azerbaijan)",
  26: "Zandvoort",
  27: "Imola",
  29: "Jeddah",
  30: "Miami",
  31: "Las Vegas",
  32: "Losail",
  39: "Silverstone (Reverse)",
  40: "Austria (Reverse)",
  41: "Zandvoort (Reverse)",
  42: "Madrid",
};

/** Palavras do nome que mudam com a língua do site (o resto são nomes próprios). */
const TRADUCAO: Readonly<Record<string, Readonly<Record<string, string>>>> = {
  pt: {
    Brazil: "Brasil", Austria: "Áustria", Mexico: "México", Reverse: "invertida", Singapore: "Singapura",
    Monaco: "Mónaco", Bahrain: "Barém", Azerbaijan: "Azerbaijão", Shanghai: "Xangai",
  },
  br: {
    Brazil: "Brasil", Austria: "Áustria", Mexico: "México", Reverse: "invertida", Singapore: "Singapura",
    Monaco: "Mônaco", Bahrain: "Bahrein", Azerbaijan: "Azerbaijão", Shanghai: "Xangai",
  },
  es: {
    Brazil: "Brasil", Mexico: "México", Reverse: "inverso", Singapore: "Singapur", Monaco: "Mónaco",
    Bahrain: "Baréin", Azerbaijan: "Azerbaiyán", Shanghai: "Shanghái",
  },
};

/** Nome da pista na língua do site, ou null se o id não estiver na tabela oficial. */
export function nomePista(id: number, lang = "en", jogo = "f1-25"): string | null {
  if (jogo !== "f1-25") return null;
  const n = F1_25[id];
  if (!n) return null;
  const t = TRADUCAO[lang];
  return t ? n.replace(/[A-Za-z]+/g, (w) => t[w] ?? w) : n;
}

/** "pista:5" → "Monaco"; id sem nome → modelo ("Pista n.º {id}"); outro texto fica igual. */
export function rotuloPista(p: string, modelo: string, lang = "en", jogo = "f1-25"): string {
  // Mesmo formato que `idPista` em tempos.ts (sem import: os testes correm no Node puro).
  const m = /^pista:(\d{1,5})$/.exec(p);
  if (!m) return p;
  const id = Number(m[1]);
  return nomePista(id, lang, jogo) ?? modelo.replace("{id}", String(id));
}

/** As pistas do F1 25 com nome, por ordem alfabética na língua do site (para filtros). */
export function pistasF1(lang = "en"): { id: number; nome: string }[] {
  return Object.keys(F1_25)
    .map(Number)
    .map((id) => ({ id, nome: nomePista(id, lang) ?? String(id) }))
    .sort((a, b) => a.nome.localeCompare(b.nome));
}
