import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { br } from "./br.ts";
import { en } from "./en.ts";
import { es } from "./es.ts";
import { pt } from "./pt.ts";
import {
  CAMPO_VERSAO, camposEmFalta, CAMPOS_EMPRESA, CARRO_NA_IA_DESDE, carroPodeIr, preencher, type TextosLegais, VERSAO_LEGAL, viuVersaoAtual,
} from "./tipos.ts";

const TODAS: Record<string, TextosLegais> = { pt, br, es, en };

test("preencher: dados da empresa ou marcador visível", () => {
  assert.equal(preencher("{EMPRESA}, NIF {NIF}. {EMAIL} / {EMAIL_PRIVACIDADE}", { EMPRESA: "X, Lda.", EMAIL: "a@b.pt" }, pt.marcadores),
    "X, Lda., NIF [NIF]. a@b.pt / [E-MAIL DE PRIVACIDADE]");
  assert.equal(preencher("{EMPRESA}", { EMPRESA: "   " }, pt.marcadores), "[NOME DA EMPRESA]");
  assert.deepEqual(camposEmFalta({ EMPRESA: "X", NIF: "" }), ["NIF", "MORADA", "TELEFONE", "EMAIL", "EMAIL_PRIVACIDADE", "RAL"]);
});

test("dicionários sem notas por resolver", () => {
  for (const l of Object.keys(TODAS)) {
    const tudo = readFileSync(new URL(`../i18n/dictionaries/${l}.json`, import.meta.url), "utf8");
    assert.doesNotMatch(tudo, /A CONFIRMAR|POR CONFIRMAR|TO BE CONFIRMED|\bTODO\b/, `por resolver em ${l}`);
  }
});

test("as 4 línguas têm as mesmas secções, sem campos desconhecidos", () => {
  // As mesmas secções em todas (o conteúdo de cada uma pode ter o que é próprio do país,
  // como os organismos de litígios de consumo).
  const forma = (t: TextosLegais) => (["termos", "privacidade", "cookies"] as const).map((k) => t[k].secoes.length);
  for (const [l, t] of Object.entries(TODAS)) {
    assert.deepEqual(forma(t), forma(pt), `estrutura de ${l}`);
    assert.deepEqual(Object.keys(t.marcadores).sort(), [...CAMPOS_EMPRESA].sort(), `marcadores de ${l}`);
    const tudo = JSON.stringify(t);
    for (const m of tudo.matchAll(/\{([A-Z_]+)\}/g)) {
      assert.ok([...CAMPOS_EMPRESA, "VERSAO"].includes(m[1]), `campo desconhecido {${m[1]}} em ${l}`);
    }
    // Publicado: sem notas por resolver nem avisos de rascunho.
    assert.doesNotMatch(tudo.replace(JSON.stringify(t.marcadores), ""), /\[[A-ZÁÉÍÓÚÇÃÕ]{2,}|[Rr]ascunho|[Bb]orrador|\b[Dd]raft\b/, `por resolver em ${l}`);
    // Nada do que não existe: palavra-passe/password só para dizer que não há.
    assert.doesNotMatch(tudo, /Google Analytics|Meta Pixel|DrivingAI/, `promessas antigas em ${l}`);
  }
});

test("clips: a Política de Privacidade diz a duração do clip mais comprido que a app faz", () => {
  // Um clip esticado, em pedaços inteiros: entra mais um por não começar no corte.
  const rust = (f: string) => readFileSync(new URL(`../../../agent/crates/clips/src/${f}.rs`, import.meta.url), "utf8");
  const ms = (texto: string, nome: RegExp) => Number(nome.exec(texto)?.[1].replaceAll("_", ""));
  const pedaco = ms(rust("lib"), /segmento_ms: ([\d_]+),/);
  const maximo = (ms(rust("clipper"), /MAX_ESTICADO_MS: u64 = ([\d_]+);/) + pedaco) / 1000;
  assert.equal(maximo, 25);
  for (const [l, t] of Object.entries(TODAS)) {
    const clips = (t.privacidade.secoes[1].p[0] as string[]).filter((x) => /720p/.test(x));
    assert.equal(clips.length, 1, l);
    assert.match(clips[0], new RegExp(`15 (a|to) ${maximo} (segundos|seconds)`), l);
  }
});

test("a Política de Privacidade diz de onde vêm a app, as atualizações e o ficheiro da voz", () => {
  const ler = (f: string) => readFileSync(new URL(`../../../agent/${f}`, import.meta.url), "utf8");
  const daqui = "https://github.com/DiogoMonteiroHN/DrivingAI/releases/";
  assert.ok(ler("crates/stt/src/model.rs").includes(`url: "${daqui}`), "ficheiro da voz");
  assert.ok(ler("app/tauri.conf.json").includes(`"endpoints": ["${daqui}`), "atualizações");
  // Em cada língua: o que vem do GitHub, e que a voz não sai do PC.
  const diz: Record<string, RegExp> = {
    pt: /app para Windows .*atualizações e, uma vez, o ficheiro .* O que dizes à app não sai do teu PC\.$/,
    br: /app para Windows .*atualizações e, uma vez, o arquivo .* O que você diz ao app não sai do seu PC\.$/,
    es: /app para Windows.*actualizaciones y, una vez, el archivo .* Lo que le dices a la app no sale de tu PC\.$/,
    en: /Windows app .*updates and, once, the file .* What you say to the app never leaves your PC\.$/,
  };
  for (const [l, t] of Object.entries(TODAS)) {
    const linhas = t.privacidade.secoes[3].p.flat().filter((x) => x.startsWith("GitHub: "));
    assert.equal(linhas.length, 1, l);
    assert.match(linhas[0], diz[l], l);
    // Os dois recebem o IP: o GitHub e, até à 0.2.4, o Hugging Face.
    assert.match(linhas[0], /\bIP\b.*0\.2\.4,.*Hugging Face.*\bIP\b/, l);
  }
});

test("só conta como aceite a versão que a página mostrou, se ainda for a atual", () => {
  const formulario = (versao?: string) => {
    const d = new FormData();
    d.set("aceito", "1");
    if (versao !== undefined) d.set(CAMPO_VERSAO, versao);
    return d;
  };
  assert.ok(viuVersaoAtual(formulario(VERSAO_LEGAL)));
  // Uma página aberta antes de o campo existir, e outra aberta com o texto anterior.
  for (const v of [undefined, "", "2026-12-22", "2099-01-01", `${VERSAO_LEGAL} `]) assert.ok(!viuVersaoAtual(formulario(v)), String(v));
});

test("a versão que o servidor pede para os extras da volta nunca é maior do que a que o site dá a aceitar", () => {
  // Se fosse, ninguém a conseguia aceitar e os extras ficavam para sempre no PC. Vale a última
  // definição, pela ordem das migrações.
  const pasta = new URL("../../../supabase/migrations/", import.meta.url);
  const sql = readdirSync(pasta).filter((f) => f.endsWith(".sql")).sort().map((f) => readFileSync(new URL(f, pasta), "utf8")).join("\n");
  const criadas = sql.match(/create (or replace )?function public\.extras_versao_minima\(/g) ?? [];
  const versoes = [...sql.matchAll(/function public\.extras_versao_minima\(\) returns text\s+language sql[^$]*\$\$ select '(\d{4}-\d{2}-\d{2})' \$\$;/g)].map((m) => m[1]);
  assert.ok(versoes.length > 0 && versoes.length === criadas.length, `definições que este teste não sabe ler: ${criadas.length} criadas, ${versoes.length} lidas`);
  const minima = versoes.at(-1) as string;
  for (const v of [minima, VERSAO_LEGAL]) assert.equal(new Date(`${v}T00:00:00Z`).toISOString().slice(0, 10), v, "não é uma data");
  assert.ok(minima <= VERSAO_LEGAL, `o servidor pede ${minima} e o site dá a aceitar ${VERSAO_LEGAL}`);
});

test("os dados do carro estão na Política de Privacidade das 4 línguas, como no texto que o Diogo aprova; os dos outros carros não", () => {
  const doc = readFileSync(new URL("../../../docs/legal/extras-da-volta.md", import.meta.url), "utf8");
  const titulos: Record<string, string> = { pt: "## Português (PT)", br: "## Português (BR)", es: "## Espanhol (ES)", en: "## Inglês (EN)" };
  for (const [l, t] of Object.entries(TODAS)) {
    const parte = doc.split(`${titulos[l]}\n`)[1]?.split("\n## ")[0] ?? "";
    const ponto = /\*\*1\. Parte A\*\*\n\n> (.+)/.exec(parte)?.[1];
    const frase = /parte A: «(.+?)»\)/.exec(parte)?.[1];
    assert.ok(ponto && frase, `texto da parte A em ${l}`);
    const [guardamos, quemVe] = [t.privacidade.secoes[1].p[0], t.privacidade.secoes[3].p[0]] as string[][];
    assert.equal(guardamos.filter((x) => x === ponto).length, 1, `secção 2 em ${l}`);
    // A seguir às sessões, e no ponto dos colegas de equipa (o segundo, depois de "Tu.").
    assert.match(guardamos[guardamos.indexOf(ponto) - 1], /^(Sessões enviadas pel[ao] app|Sesiones enviadas por la app|Sessions sent by the app)/, l);
    assert.ok(quemVe[1].endsWith(` ${frase}`), `secção 4 em ${l}: ${quemVe[1]}`);
    // A parte B só se publica se o Diogo ligar esses dados: até lá, prometer isto seria mentira.
    assert.doesNotMatch(JSON.stringify(t.privacidade) + t.mudou, /outros carros|demás coches|other cars/i, `parte B em ${l}`);
    // Quem volta a aceitar lê uma frase a dizer o que mudou.
    assert.match(t.mudou, /^[^.]{40,170}\.$/, `o que mudou em ${l}: ${t.mudou.length}`);
  }
});

test("os números do carro só vão para a IA de quem aceitou o texto que o diz", () => {
  const desde = "2027-02-01";
  for (const v of [desde, "2027-02-02"]) assert.ok(carroPodeIr(v, desde), v);
  // Uma versão antiga, nenhuma, ou um perfil que não se conseguiu ler: não vão.
  for (const v of ["2027-01-31", "", null, undefined]) assert.ok(!carroPodeIr(v, desde), String(v));
  // Sem um texto que o diga, não vão para ninguém.
  assert.ok(!carroPodeIr("2099-01-01", null));
});

test("o interruptor dos números do carro anda com a Política de Privacidade das 4 línguas", () => {
  // Secção 4: o ponto da Anthropic tem de falar do carro, e o dos colegas não pode dizer que só o piloto os vê.
  const CARRO = /teu carro|seu carro|tu coche|your car/;
  const SO_ELE = /\) só tu os vês\.$|\), só você vê\.$|\) solo los ves tú\.$|\) is visible only to you\.$/;
  for (const [l, t] of Object.entries(TODAS)) {
    const quemVe = (t.privacidade.secoes[3].p as (string | string[])[]).flat();
    const anthropic = quemVe.filter((x) => x.startsWith("Anthropic: "));
    assert.equal(anthropic.length, 1, l);
    if (CARRO_NA_IA_DESDE === null) {
      assert.match(quemVe[1], SO_ELE, l);
      continue;
    }
    assert.match(anthropic[0], CARRO, l);
    assert.doesNotMatch(quemVe[1], SO_ELE, l);
  }
  if (CARRO_NA_IA_DESDE !== null) {
    assert.equal(new Date(`${CARRO_NA_IA_DESDE}T00:00:00Z`).toISOString().slice(0, 10), CARRO_NA_IA_DESDE, "não é uma data");
    assert.ok(CARRO_NA_IA_DESDE > "2026-12-26", "a 2026-12-26 diz que só o piloto vê os dados do carro");
    assert.ok(CARRO_NA_IA_DESDE <= VERSAO_LEGAL, `pede-se ${CARRO_NA_IA_DESDE} e o site dá a aceitar ${VERSAO_LEGAL}`);
  }
});
