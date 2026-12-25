import assert from "node:assert/strict";
import { test } from "node:test";
import {
  type AdaptadorVoz, criarConversa, type EventoVoz, type Imediata, type LigacaoVoz, type Meios, pedacos, porConfirmar, porResponder, TEMPOS,
} from "./conversa-ligacao.ts";
import { AVISO_CONVERSA, type EstadoConversa, type FalaConversa, type PedidoConversa } from "./conversa-tipos.ts";

// Tudo a fingir e sintético: relógio, rota do site, SDK e microfone.
const ID = "00000000-0000-4000-8000-00000000000a";
const OUTRA = "00000000-0000-4000-8000-00000000000b";
const eng = (texto: string, especialista: FalaConversa["especialista"] = null): FalaConversa => ({ papel: "engenheiro", especialista, texto });
const pil = (texto: string): FalaConversa => ({ papel: "piloto", especialista: null, texto });

/** Deixa correr as promessas já resolvidas. */
const folga = async () => {
  for (let i = 0; i < 30; i++) await Promise.resolve();
};

function montar() {
  let t = 1_000_000;
  const relogios = new Set<{ em: number; f: () => void }>();
  const x = {
    mic: { pedidos: 0, largados: 0, recusa: false, segura: null as Promise<void> | null },
    pedidos: [] as PedidoConversa[],
    lidas: 0,
    avisos: [] as string[],
    /** O que a rota responde a ligar/religar/fechar. */
    resposta: (p: PedidoConversa): ReturnType<Meios["pedir"]> | Awaited<ReturnType<Meios["pedir"]>> =>
      p.acao === "fechar"
        ? { ok: true }
        : { ok: true, chamada: ID, token: "bilhete-sintetico", conversa: "conv_sintetica", max_s: 600, participantes: [{ especialista: "pneus", voz_id: "voz-b" }] },
    servidor: { estado: "aberta", resta_s: 600, falas: [], decisoes: [] } as EstadoConversa | null,
    ligacoes: [] as { emitir: (e: EventoVoz) => void; sinal: AbortSignal; token: string; fechos: number; escritas: string[]; mudos: boolean[] }[],
    /** Segura a abertura do SDK até se resolver. */
    abertura: null as Promise<void> | null,
    abreFalha: false,
  };
  const adaptador: AdaptadorVoz = async ({ token, sinal, aoEvento }) => {
    const l = { emitir: aoEvento, sinal, token, fechos: 0, escritas: [] as string[], mudos: [] as boolean[] };
    x.ligacoes.push(l);
    if (x.abertura) await x.abertura;
    if (x.abreFalha) throw new Error("sem ligação");
    return {
      silenciar: (m) => void l.mudos.push(m), escrever: (s) => void l.escritas.push(s), aEscrever: () => {}, fechar: () => void l.fechos++,
    } satisfies LigacaoVoz;
  };
  const c = criarConversa({
    lingua: "pt-PT",
    voz: async () => adaptador,
    async microfone() {
      x.mic.pedidos++;
      if (x.mic.segura) await x.mic.segura;
      if (x.mic.recusa) throw new Error("NotAllowedError");
      return () => void x.mic.largados++;
    },
    async pedir(p) {
      x.pedidos.push(p);
      return x.resposta(p);
    },
    async ler() {
      x.lidas++;
      return x.servidor;
    },
    agora: () => t,
    daqui(ms, f) {
      const r = { em: t + ms, f };
      relogios.add(r);
      return () => relogios.delete(r);
    },
    avisar: (id) => void x.avisos.push(id),
  });
  /** Avança o relógio, chamando cada temporizador na sua hora. */
  async function passar(ms: number) {
    const fim = t + ms;
    await folga();
    for (;;) {
      const r = [...relogios].filter((q) => q.em <= fim).sort((a, b) => a.em - b.em)[0];
      if (!r) break;
      relogios.delete(r);
      t = Math.max(t, r.em);
      r.f();
      await folga();
    }
    t = fim;
  }
  const feitos = (acao: PedidoConversa["acao"]) => x.pedidos.filter((p) => p.acao === acao);
  return { c, x, passar, feitos, relogios, agora: () => t };
}
async function aberta() {
  const m = montar();
  m.c.ligar();
  await folga();
  assert.equal(m.c.estado().fase, "aberta");
  return { ...m, sdk: m.x.ligacoes[0] };
}

test("abre: microfone primeiro, depois a conversa com a versão do aviso, depois a voz", async () => {
  const m = montar();
  let deixar = () => {};
  m.x.mic.segura = new Promise((r) => (deixar = r));
  m.c.ligar();
  await folga();
  assert.equal(m.c.estado().fase, "a_abrir");
  assert.deepEqual(m.x.pedidos, [], "a conversa só se pede depois do microfone");
  deixar();
  await folga();
  assert.deepEqual(m.x.pedidos, [{ acao: "ligar", lingua: "pt-PT", aviso: AVISO_CONVERSA }]);
  assert.equal(m.x.ligacoes[0].token, "bilhete-sintetico");
  const e = m.c.estado();
  assert.deepEqual([e.fase, e.vez, e.participantes, e.resta_s], ["aberta", "pensar", ["pneus"], null]);
  assert.equal(m.x.mic.largados, 1, "o microfone de pedir autorização larga-se; o SDK tem o seu");
  assert.deepEqual(m.x.avisos, [ID]);
});

test("microfone recusado: frase própria e nenhum pedido (não gasta uma tentativa)", async () => {
  const m = montar();
  m.x.mic.recusa = true;
  m.c.ligar();
  await folga();
  assert.deepEqual([m.c.estado().fase, m.c.estado().erro], ["parada", "microfone"]);
  assert.deepEqual(m.x.pedidos, []);
  // Dá a permissão e tenta outra vez.
  m.x.mic.recusa = false;
  m.c.ligar();
  await folga();
  assert.deepEqual([m.c.estado().fase, m.c.estado().erro], ["aberta", null]);
});

test("cada recusa do servidor fica com o seu código e larga o microfone", async () => {
  for (const erro of ["aviso", "sem_dados", "limite_piloto", "teto", "tentativas", "sem_creditos", "sessao", "plano", "idade", "desligada", "falhou"] as const) {
    const m = montar();
    m.x.resposta = () => ({ ok: false, erro });
    m.c.ligar();
    await folga();
    assert.deepEqual([m.c.estado().fase, m.c.estado().erro, m.c.estado().outra], ["parada", erro, null]);
    assert.equal(m.x.mic.largados, 1);
    assert.equal(m.relogios.size, 0, "não ficam temporizadores");
  }
});

test("dois separadores: continuar a que está aberta, ou terminá-la e começar outra", async () => {
  const m = montar();
  const normal = m.x.resposta;
  m.x.resposta = () => ({ ok: false, erro: "em_curso", chamada: OUTRA });
  m.c.ligar();
  await folga();
  assert.deepEqual([m.c.estado().erro, m.c.estado().outra], ["em_curso", OUTRA]);
  m.x.resposta = normal;
  m.c.ligar(OUTRA);
  await folga();
  assert.deepEqual(m.x.pedidos.slice(1).map((p) => p.acao), ["fechar", "ligar"]);
  assert.equal(m.c.estado().fase, "aberta");

  const n = montar();
  n.c.religar(OUTRA);
  await folga();
  assert.deepEqual(n.x.pedidos, [{ acao: "religar", chamada: OUTRA }]);
  assert.equal(n.c.estado().fase, "aberta");
});

test("cancelar o regresso a uma conversa de outro separador não a termina", async () => {
  const m = montar();
  m.x.abertura = new Promise(() => {});
  m.c.religar(OUTRA);
  await folga();
  m.c.terminar();
  await folga();
  assert.deepEqual([m.c.estado().fase, m.c.estado().outra], ["parada", OUTRA]);
  assert.equal(m.feitos("fechar").length, 0);
});

test("outro separador ficou com a conversa: este larga-a sem a fechar", async () => {
  const m = await aberta();
  m.c.tomada(OUTRA);
  assert.equal(m.c.estado().fase, "aberta", "não é a desta página");
  m.c.tomada(ID);
  await m.passar(60_000);
  m.c.largar();
  assert.deepEqual([m.c.estado().fase, m.c.estado().erro], ["acabada", "noutro_separador"]);
  assert.equal(m.sdk.fechos, 1);
  assert.equal(m.feitos("fechar").length, 0);
});

test("demora: avisa aos 15 s, desiste aos 32 s, e a ligação que abre depois fecha-se logo", async () => {
  const m = montar();
  let abrir = () => {};
  m.x.abertura = new Promise((r) => (abrir = r));
  m.c.ligar();
  await m.passar(14_900);
  assert.equal(m.c.estado().demora, false);
  await m.passar(200);
  assert.deepEqual([m.c.estado().fase, m.c.estado().demora], ["a_abrir", true]);
  await m.passar(17_000);
  assert.deepEqual([m.c.estado().fase, m.c.estado().erro], ["parada", "rede"]);
  assert.equal(m.x.ligacoes[0].sinal.aborted, true);
  assert.deepEqual(m.feitos("fechar"), [{ acao: "fechar", chamada: ID }]);
  abrir();
  await m.passar(1000);
  assert.equal(m.x.ligacoes[0].fechos, 1, "abriu tarde: fechou-se");
  assert.equal(m.c.estado().fase, "parada");
  assert.equal(m.x.mic.largados, 1);
});

test("cancelar enquanto o servidor ainda não respondeu: a conversa que nasce depois fecha-se", async () => {
  const m = montar();
  let responder: (r: Awaited<ReturnType<Meios["pedir"]>>) => void = () => {};
  const normal = m.x.resposta;
  m.x.resposta = (p) => (p.acao === "ligar" ? new Promise((r) => (responder = r)) : normal(p));
  m.c.ligar();
  await folga();
  m.c.terminar();
  assert.deepEqual([m.c.estado().fase, m.c.estado().erro], ["parada", null]);
  assert.equal(m.x.mic.largados, 1);
  responder({ ok: true, chamada: ID, token: "bilhete-sintetico", conversa: "conv_sintetica", max_s: 600, participantes: [] });
  await folga();
  assert.deepEqual(m.feitos("fechar"), [{ acao: "fechar", chamada: ID }]);
  assert.equal(m.x.ligacoes.length, 0, "nem chega a ligar a voz");
});

test("cancelar com o pedido do microfone aberto: se o piloto o der depois, larga-se logo", async () => {
  const m = montar();
  let deixar = () => {};
  m.x.mic.segura = new Promise((r) => (deixar = r));
  m.c.ligar();
  await folga();
  m.c.terminar();
  deixar();
  await folga();
  assert.equal(m.x.mic.largados, 1);
  assert.deepEqual(m.x.pedidos, []);
});

test("a vez e quem fala: a voz diz o nome, um instante entre vozes não é silêncio", async () => {
  const { c, sdk, passar } = await aberta();
  sdk.emitir({ tipo: "som", falando: true });
  assert.deepEqual([c.estado().vez, c.estado().quem], ["falar", null]);
  sdk.emitir({ tipo: "voz", voz_id: "voz-b" });
  assert.equal(c.estado().quem, "pneus");
  sdk.emitir({ tipo: "som", falando: false });
  await passar(300);
  assert.equal(c.estado().vez, "falar");
  sdk.emitir({ tipo: "som", falando: true });
  sdk.emitir({ tipo: "voz", voz_id: "voz-do-engenheiro" });
  assert.equal(c.estado().quem, null);
  sdk.emitir({ tipo: "som", falando: false });
  await passar(700);
  assert.equal(c.estado().vez, "ouvir");
  sdk.emitir({ tipo: "fala", papel: "piloto", texto: "E os pneus?" });
  assert.equal(c.estado().vez, "pensar");
});

test("interromper: passa logo a ouvir, e fica só o que o piloto ouviu", async () => {
  const { c, x, sdk, passar } = await aberta();
  x.servidor!.falas = [eng("Bom trabalho. Vamos ver os pneus.")];
  sdk.emitir({ tipo: "som", falando: true });
  sdk.emitir({ tipo: "fala", papel: "engenheiro", texto: "Bom trabalho. Vamos ver os pneus." });
  await passar(800);
  assert.deepEqual(c.estado().falas, [eng("Bom trabalho. Vamos ver os pneus.")]);
  sdk.emitir({ tipo: "interrompida" });
  assert.equal(c.estado().vez, "ouvir");
  sdk.emitir({ tipo: "fala", papel: "piloto", texto: "Espera." });
  x.servidor!.falas = [eng("Bom trabalho."), pil("Espera.")];
  await passar(500);
  assert.deepEqual(c.estado().falas, [eng("Bom trabalho."), pil("Espera.")]);
});

test("as falas aparecem logo e trocam-se pelo texto do servidor, com algarismos e por especialista", async () => {
  const { c, x, sdk, passar } = await aberta();
  x.servidor!.falas = [eng("Boas.")];
  sdk.emitir({ tipo: "fala", papel: "engenheiro", texto: "Boas." });
  await passar(800);
  sdk.emitir({ tipo: "fala", papel: "piloto", texto: "E os pneus?" });
  assert.deepEqual(c.estado().falas, [eng("Boas."), pil("E os pneus?")]);
  sdk.emitir({ tipo: "fala", papel: "engenheiro", texto: "Passo aos pneus. <Pneus>Médios: dois vírgula um por cento por volta.</Pneus>" });
  assert.deepEqual(c.estado().falas.slice(2), [eng("Passo aos pneus."), eng("Médios: dois vírgula um por cento por volta.", "pneus")]);
  x.servidor!.falas = [eng("Boas."), pil("E os pneus?"), eng("Passo aos pneus."), eng("Médios: 2,1% de desgaste por volta.", "pneus")];
  x.servidor!.decisoes = [{ tipo: "alvo", texto: "Médios até à volta 12" }];
  await passar(800);
  assert.deepEqual(c.estado().falas, x.servidor!.falas);
  assert.deepEqual(c.estado().decisoes, x.servidor!.decisoes);
  // Uma fala só com pontuação não é uma fala (é o que se manda ao abrir).
  sdk.emitir({ tipo: "fala", papel: "piloto", texto: "." });
  assert.equal(c.estado().falas.length, 4);
});

test("o servidor já tem a resposta quando o SDK a anuncia: não aparece duas vezes", async () => {
  const { c, x, sdk, passar } = await aberta();
  x.servidor!.falas = [eng("Boas. A tua melhor foi a volta 3: 1:22,455.")];
  await passar(TEMPOS.confirmar);
  sdk.emitir({ tipo: "fala", papel: "engenheiro", texto: "Boas. A tua melhor foi a volta três: um minuto e vinte e dois vírgula quatro cinco cinco." });
  assert.deepEqual(c.estado().falas, x.servidor!.falas);
  // A seguinte volta a aparecer logo.
  sdk.emitir({ tipo: "fala", papel: "piloto", texto: "E os pneus?" });
  sdk.emitir({ tipo: "fala", papel: "engenheiro", texto: "Aguentaram bem." });
  assert.deepEqual(c.estado().falas, [...x.servidor!.falas, pil("E os pneus?"), eng("Aguentaram bem.")]);
  x.servidor!.falas = c.estado().falas;
  await passar(800);
  // E uma resposta que só o servidor chegou a ter não esconde a que vem a seguir a outra pergunta.
  x.servidor!.falas = [...x.servidor!.falas, eng("Estou aqui, quando quiseres.")];
  await passar(TEMPOS.leitura);
  sdk.emitir({ tipo: "fala", papel: "piloto", texto: "E a frente?" });
  sdk.emitir({ tipo: "fala", papel: "engenheiro", texto: "Também." });
  assert.deepEqual(c.estado().falas.slice(-2), [pil("E a frente?"), eng("Também.")]);
});

test("escrever a meio: vai pela mesma conversa, aparece logo e o eco do SDK não repete", async () => {
  const { c, x, sdk, passar } = await aberta();
  assert.equal(c.escrever("   "), false);
  assert.equal(c.escrever(" Trava mais tarde na 8? "), true);
  sdk.emitir({ tipo: "fala", papel: "piloto", texto: "Trava mais tarde na 8?" });
  assert.deepEqual(sdk.escritas, ["Trava mais tarde na 8?"]);
  assert.deepEqual(c.estado().falas, [pil("Trava mais tarde na 8?")]);
  assert.equal(c.estado().vez, "pensar");
  x.servidor!.falas = [pil("Trava mais tarde na 8?")];
  await passar(500);
  sdk.emitir({ tipo: "fala", papel: "piloto", texto: "Trava mais tarde na 8?" });
  assert.deepEqual(c.estado().falas, [pil("Trava mais tarde na 8?")]);
  // Depois de uma resposta já não é o eco: disse mesmo outra vez.
  x.servidor!.falas = [pil("Trava mais tarde na 8?"), eng("Não, na 9.")];
  await passar(TEMPOS.leitura);
  sdk.emitir({ tipo: "fala", papel: "piloto", texto: "Trava mais tarde na 8?" });
  assert.deepEqual(c.estado().falas, [...x.servidor!.falas, pil("Trava mais tarde na 8?")]);
});

test("silenciar e voltar a ligar o microfone", async () => {
  const { c, sdk } = await aberta();
  c.silenciar(true);
  assert.equal(c.estado().silenciado, true);
  c.silenciar(false);
  assert.deepEqual(sdk.mudos, [true, false]);
});

test("o tempo que resta só aparece no último minuto, certo com o do servidor", async () => {
  const { c, x, passar } = await aberta();
  // A conta começa no servidor quando o engenheiro fala, não quando o browser abre.
  x.servidor!.resta_s = 598;
  await passar(2000);
  x.servidor = null;
  assert.equal(c.estado().resta_s, null);
  await passar(535_000);
  assert.equal(c.estado().resta_s, null);
  await passar(5000);
  assert.ok(c.estado().resta_s! <= 60 && c.estado().resta_s! > 50, `${c.estado().resta_s}`);
  await passar(60_000);
  assert.equal(c.estado().resta_s, 0);
  // Se o servidor não se despedir, o microfone não fica aberto.
  await passar(TEMPOS.despedida * 2 + 5000);
  assert.equal(c.estado().fase, "acabada");
});

test("Terminar conversa: larga tudo já, fecha no servidor e fica com o texto certo", async () => {
  const { c, x, sdk, feitos, passar } = await aberta();
  sdk.emitir({ tipo: "fala", papel: "engenheiro", texto: "Um minuto e vinte e três." });
  const falas = [eng("1:23,147 na volta 14.")];
  x.resposta = (p) => {
    if (p.acao === "fechar") x.servidor = { estado: "terminada", resta_s: 0, falas, decisoes: [] };
    return { ok: true };
  };
  c.terminar();
  assert.equal(sdk.fechos, 1, "a voz e o microfone largam-se antes de esperar pelo servidor");
  assert.equal(c.estado().fase, "a_acabar");
  await passar(100);
  assert.deepEqual(feitos("fechar"), [{ acao: "fechar", chamada: ID }]);
  assert.deepEqual([c.estado().fase, c.estado().falas], ["acabada", falas]);
  c.largar();
  assert.equal(feitos("fechar").length, 1, "já estava fechada");
});

test("terminar sem rede: acaba já com as falas à vista, diz que falta guardar e tenta até conseguir", async () => {
  const { c, x, sdk, feitos, passar, relogios } = await aberta();
  sdk.emitir({ tipo: "fala", papel: "engenheiro", texto: "Trava mais tarde." });
  const antes = x.servidor!;
  x.servidor = null;
  x.resposta = () => ({ ok: false, erro: "rede" });
  c.terminar();
  await passar(0);
  const semGuardar = () => [c.estado().fase, c.estado().porGuardar, c.estado().falas];
  assert.deepEqual(semGuardar(), ["acabada", true, [eng("Trava mais tarde.")]]);
  assert.equal(sdk.fechos, 1);
  await passar(10_000);
  assert.equal(feitos("fechar").length, 3);
  // O pedido passou, mas a base de dados ainda a dá por aberta: ainda não está guardada.
  x.servidor = antes;
  x.resposta = () => ({ ok: true });
  await passar(TEMPOS.fechar);
  assert.equal(c.estado().porGuardar, true);
  // Voltou a rede: fica o texto do servidor, e não se pede mais nada.
  x.servidor = { estado: "terminada", resta_s: 0, falas: [eng("Trava mais tarde na 8.")], decisoes: [] };
  await passar(TEMPOS.fechar);
  assert.deepEqual(semGuardar(), ["acabada", false, [eng("Trava mais tarde na 8.")]]);
  assert.equal(relogios.size, 0);
});

test("por guardar: sair da página manda fechar, outro separador fica com ela, e sem sessão não se insiste", async () => {
  const sem = async (erro: "rede" | "sessao") => {
    const m = await aberta();
    m.x.servidor = null;
    m.x.resposta = () => ({ ok: false, erro });
    m.c.terminar();
    await m.passar(500);
    return m;
  };
  const a = await sem("rede");
  a.c.largar();
  assert.equal(a.feitos("fechar").length, 2);
  await a.passar(60_000);
  assert.deepEqual([a.feitos("fechar").length, a.c.estado().porGuardar], [2, false], "depois de sair não se tenta mais");
  const b = await sem("rede");
  b.c.tomada(ID);
  await b.passar(60_000);
  assert.deepEqual([b.feitos("fechar").length, b.c.estado().porGuardar, b.c.estado().erro], [1, false, "noutro_separador"]);
  const s = await sem("sessao");
  await s.passar(60_000);
  assert.deepEqual([s.feitos("fechar").length, s.c.estado().fase, s.c.estado().porGuardar], [1, "acabada", false]);
});

test("a última fala do piloto, sem resposta: fica à vista até se saber, e só se diz que se perdeu quando é certo", async () => {
  // Uma fala curta no fim pode ter as letras, ou as palavras todas, de outra que já lá está.
  for (const [antes, ultima] of [["E os pneus?", "Pronto, vou jantar."], ["Acho que sim, foi isso", "Sim."], ["Não travei tarde", "Não."], ["Acho que sim.", "Sim."], ["Sim.", "Sim."]])
    await ultimaFala(antes, ultima);
});
async function ultimaFala(antes: string, JANTAR: string) {
  const falas = [eng("Boas."), pil(antes), eng("Aguentaram.")];
  /** Termina com a última fala ainda só no ecrã; o servidor fica no estado `estado`. */
  const terminada = async (estado: "terminada" | "liquidada" = "terminada") => {
    const a = await aberta();
    a.x.servidor!.falas = falas;
    await a.passar(TEMPOS.confirmar);
    a.sdk.emitir({ tipo: "fala", papel: "piloto", texto: JANTAR });
    await a.passar(500);
    assert.deepEqual(a.c.estado().falas.at(-1), pil(JANTAR));
    a.x.servidor = { estado, resta_s: 0, falas, decisoes: [] };
    a.c.terminar();
    await a.passar(100);
    return { ...a, ver: () => [a.c.estado().fase, a.c.estado().falas, a.c.estado().aConfirmar, a.c.estado().perdida] };
  };
  // Chega com a transcrição: até lá vê-se na mesma, sem alarmes.
  const certa = await terminada();
  assert.deepEqual(certa.ver(), ["acabada", [...falas, pil(JANTAR)], true, null]);
  certa.x.servidor = null;
  await certa.passar(6000);
  assert.deepEqual(certa.ver(), ["acabada", [...falas, pil(JANTAR)], true, null], "uma leitura que falha não é uma resposta");
  const doServidor = pil(JANTAR.toLowerCase().replace(".", ""));
  certa.x.servidor = { estado: "liquidada", resta_s: 0, falas: [...falas, doServidor], decisoes: [] };
  await certa.passar(10_000);
  assert.deepEqual(certa.ver(), ["acabada", [...falas, doServidor], false, null], "fica o texto do servidor");
  assert.equal(certa.relogios.size, 0, "já não há nada a perguntar");
  // A transcrição já se leu e não a traz: perdeu-se mesmo, e diz-se qual foi.
  const tarde = await terminada();
  tarde.x.servidor = { estado: "liquidada", resta_s: 0, falas, decisoes: [] };
  await tarde.passar(2100);
  assert.deepEqual(tarde.ver(), ["acabada", falas, false, JANTAR]);
  assert.deepEqual((await terminada("liquidada")).ver(), ["acabada", falas, false, JANTAR]);
  // Nunca se sabe: não se fica a perguntar para sempre, nem se diz que se perdeu.
  const nunca = await terminada();
  const lidas = nunca.x.lidas;
  await nunca.passar(60 * 60_000);
  assert.deepEqual([...nunca.ver(), nunca.x.lidas - lidas, nunca.relogios.size], ["acabada", [...falas, pil(JANTAR)], true, null, TEMPOS.confirmada.length, 0]);
  // Saiu da página: não se pergunta mais.
  const saiu = await terminada();
  const jaLidas = saiu.x.lidas;
  saiu.c.largar();
  await saiu.passar(60_000);
  assert.deepEqual([saiu.x.lidas, saiu.feitos("fechar").length], [jaLidas, 1]);

  // Guardada logo no fecho, com resposta ou sem ela: não há nada a esperar.
  for (const resto of [[], [eng("Até amanhã.")]]) {
    const { c, x, sdk, passar, relogios } = await aberta();
    sdk.emitir({ tipo: "fala", papel: "piloto", texto: "Obrigado, até amanhã." });
    x.servidor = { estado: "terminada", resta_s: 0, falas: [...falas, pil("Obrigado, até amanhã."), ...resto], decisoes: [] };
    sdk.emitir({ tipo: "fim", motivo: "saiu" });
    await passar(100);
    assert.deepEqual([c.estado().fase, c.estado().falas, c.estado().aConfirmar, c.estado().perdida, relogios.size], ["acabada", x.servidor.falas, false, null, 0]);
  }
}

test("porResponder: só as do fim, com outra pontuação, juntas ou cortadas pelo servidor", () => {
  const antes = [eng("Boas."), pil("E os pneus?"), eng("Bem.")];
  assert.equal(porResponder([...antes, pil("Vou jantar.")], antes), "Vou jantar.");
  assert.equal(porResponder([...antes, pil("Pronto."), pil("Vou jantar.")], antes), "Pronto. Vou jantar.");
  assert.equal(porResponder([...antes, pil("Pronto."), pil("Vou jantar.")], [...antes, pil("pronto, vou jantar"), eng("Bom proveito.")]), null);
  assert.equal(porResponder([pil("Olá")], []), "Olá");
  assert.equal(porResponder(antes, antes), null);
  assert.equal(porResponder([], antes), null);
  const comprida = `${"muita conversa ".repeat(80)}e foi assim`;
  assert.equal(porResponder([pil(comprida)], [pil(comprida.slice(-1000))]), null);
  assert.equal(porResponder([...antes, pil(comprida), pil("Assim.")], [...antes, pil(comprida.slice(-1000))]), "Assim.");
});

test("porResponder: cada fala guardada conta para uma só, pela ordem", () => {
  const falta = (ditas: string[], guardadas: string[]) => porResponder(ditas.map(pil), guardadas.map(pil));
  assert.equal(falta(["Acho que sim, foi isso", "Sim"], ["Acho que sim, foi isso"]), "Sim");
  assert.equal(falta(["Acho que sim.", "Sim."], ["acho que sim"]), "Sim.");
  assert.equal(falta(["Não travei tarde", "Não"], ["Não travei tarde"]), "Não");
  assert.equal(falta(["Foi assim", "Sim"], ["Foi assim"]), "Sim", "só palavras inteiras");
  assert.equal(falta(["Sim", "Sim"], ["Sim"]), "Sim", "a segunda é outra");
  assert.equal(falta(["Sim", "E o fim?", "Sim"], ["Sim", "E o fim?"]), "Sim");
  assert.equal(falta(["Sim", "E o fim?", "Sim"], ["Sim", "E o fim?", "sim"]), null);
  // Uma que se perdeu lá atrás não faz repetir as que já lá estão.
  assert.equal(falta(["Sim", "E o fim?", "Sim"], ["E o fim?", "Sim"]), null);
  assert.equal(falta(["Olá", "E o fim?", "Vou jantar."], ["Olá", "Então e o fim?"]), "Vou jantar.", "e o servidor pode ter mais palavras");
  // Um silêncio não é uma fala: não se perdeu nada.
  assert.equal(falta(["Sim", "..."], ["Sim"]), null);
  assert.equal(falta(["Sim", "...", "Não"], ["Sim"]), "Não");
  // Uma conversa inteira com as falas todas diferentes não pode prender a página.
  const muitas = (nome: string) => Array.from({ length: 100 }, (_, n) => `${nome} ${n}: travei tarde na curva quatro e o carro fugiu de frente`);
  const inicio = performance.now();
  assert.equal(falta(muitas("Dita"), muitas("Guardada")), muitas("Dita").join(" "));
  assert.ok(performance.now() - inicio < 1000);
  // Do que ele disse só cá está o princípio.
  assert.equal(falta(["Olá", "Pronto, vou jantar."], ["Olá", "Pronto"]), "Pronto, vou jantar.");
});

test("a rede falha a meio: diz-se logo, não se escreve para ninguém, e se voltar continua", async () => {
  const { c, sdk, passar } = await aberta();
  sdk.emitir({ tipo: "rede", ha: false });
  assert.deepEqual([c.estado().fase, c.estado().semRede], ["aberta", true]);
  assert.equal(c.escrever("Estás aí?"), false, "o texto fica na caixa");
  assert.deepEqual([sdk.escritas, c.estado().falas], [[], []]);
  await passar(TEMPOS.semRede - 100);
  sdk.emitir({ tipo: "rede", ha: false });
  sdk.emitir({ tipo: "rede", ha: true });
  await passar(60_000);
  assert.deepEqual([c.estado().fase, c.estado().semRede, sdk.fechos], ["aberta", false, 0]);
  assert.equal(c.escrever("Estás aí?"), true);
});

test("a rede não volta: ao fim de 15 s larga o microfone e pergunta, e a seguinte começa sem esse aviso", async () => {
  const { c, x, sdk, passar, feitos } = await aberta();
  sdk.emitir({ tipo: "rede", ha: false });
  await passar(TEMPOS.semRede + 100);
  assert.deepEqual([c.estado().fase, sdk.fechos, feitos("fechar").length], ["caiu", 1, 0]);
  c.religar();
  await folga();
  assert.deepEqual([c.estado().fase, c.estado().semRede, x.ligacoes.length], ["aberta", false, 2]);
  await passar(60_000);
  assert.equal(c.estado().fase, "aberta");
});

test("o engenheiro despede-se: acaba sem perguntar nada", async () => {
  const { c, x, sdk, passar } = await aberta();
  x.servidor = { estado: "terminada", resta_s: 0, falas: [pil("Até à próxima."), eng("Até à próxima.")], decisoes: [] };
  sdk.emitir({ tipo: "fim", motivo: "saiu" });
  await passar(100);
  assert.deepEqual([c.estado().fase, c.estado().erro, c.estado().falas.length], ["acabada", null, 2]);
  assert.equal(sdk.fechos, 1);
});

test("o servidor acabou mas a despedida ainda se ouve: não se corta, e não fica aberto para sempre", async () => {
  const { c, x, sdk, passar } = await aberta();
  sdk.emitir({ tipo: "som", falando: true });
  x.servidor = { estado: "terminada", resta_s: 0, falas: [eng("Até à próxima.")], decisoes: [] };
  await passar(3000);
  assert.equal(c.estado().fase, "aberta");
  await passar(TEMPOS.despedida);
  assert.equal(c.estado().fase, "acabada");
  assert.equal(sdk.fechos, 1);
});

test("cai a rede: pergunta, e continuar volta à mesma conversa com as falas", async () => {
  const { c, x, sdk, passar, feitos } = await aberta();
  x.servidor!.falas = [eng("Boas.")];
  await passar(2000);
  sdk.emitir({ tipo: "fim", motivo: "caiu" });
  await passar(100);
  assert.equal(c.estado().fase, "caiu");
  assert.equal(feitos("fechar").length, 0);
  c.religar();
  await folga();
  assert.deepEqual(feitos("religar"), [{ acao: "religar", chamada: ID }]);
  assert.deepEqual([c.estado().fase, c.estado().falas], ["aberta", [eng("Boas.")]]);
  assert.equal(x.ligacoes.length, 2);
  // Um aviso atrasado da ligação antiga não mexe na nova.
  sdk.emitir({ tipo: "fim", motivo: "caiu" });
  assert.equal(c.estado().fase, "aberta");
});

test("caiu e não volta: continua por escrito, fechada no servidor", async () => {
  const { c, sdk, passar, feitos, x } = await aberta();
  sdk.emitir({ tipo: "fim", motivo: "caiu" });
  await passar(100);
  x.resposta = (p) => (p.acao === "fechar" ? ((x.servidor = { ...x.servidor!, estado: "terminada" }), { ok: true }) : { ok: false, erro: "rede" });
  c.religar();
  await folga();
  assert.deepEqual([c.estado().fase, c.estado().erro], ["caiu", "rede"]);
  c.terminar();
  await passar(100);
  assert.equal(c.estado().fase, "acabada");
  assert.equal(feitos("fechar").length, 1);
});

test("caiu quando já não havia tempo para voltar: acaba", async () => {
  const { c, sdk, passar, x } = await aberta();
  x.servidor!.resta_s = 9;
  sdk.emitir({ tipo: "fim", motivo: "caiu" });
  await passar(5000);
  assert.equal(c.estado().fase, "acabada");
  const n = await aberta();
  n.sdk.emitir({ tipo: "fim", motivo: "caiu" });
  await n.passar(100);
  n.x.resposta = (p) => (p.acao === "religar" ? { ok: false, erro: "terminada" } : { ok: true });
  n.x.servidor!.estado = "terminada";
  n.c.religar();
  await n.passar(100);
  assert.deepEqual([n.c.estado().fase, n.c.estado().erro], ["acabada", null]);
});

test("perdeu o microfone a meio: acaba, com a frase própria", async () => {
  const { c, sdk, passar, feitos } = await aberta();
  sdk.emitir({ tipo: "microfone" });
  await passar(10_000);
  assert.deepEqual([c.estado().fase, c.estado().erro], ["acabada", "microfone"]);
  assert.ok(feitos("fechar").length >= 1);
});

test("sair da página fecha tudo na hora, em qualquer altura", async () => {
  const m = await aberta();
  m.c.largar();
  assert.equal(m.sdk.fechos, 1);
  assert.deepEqual(m.feitos("fechar"), [{ acao: "fechar", chamada: ID }]);
  assert.equal(m.relogios.size, 0);
  // A abrir (a voz ainda não respondeu).
  const n = montar();
  n.x.abertura = new Promise(() => {});
  n.c.ligar();
  await folga();
  n.c.largar();
  assert.deepEqual(n.feitos("fechar"), [{ acao: "fechar", chamada: ID }]);
  assert.equal(n.x.mic.largados, 1);
  // Sem conversa não há nada para fechar.
  const p = montar();
  p.c.largar();
  assert.deepEqual([p.x.pedidos, p.c.estado().fase], [[], "parada"]);
});

test("pedacos: etiquetas das vozes, só de quem participa, e nunca à vista", () => {
  assert.deepEqual(pedacos("Boa. <Pneus>Estão gastos.</Pneus> <Pneus>Troca.</Pneus> Combinado?", ["pneus"]), [
    { especialista: null, texto: "Boa." }, { especialista: "pneus", texto: "Estão gastos. Troca." }, { especialista: null, texto: "Combinado?" },
  ]);
  assert.deepEqual(pedacos("<Setup>Mais asa.</Setup>", ["pneus"]), [{ especialista: null, texto: "Mais asa." }]);
  assert.deepEqual(pedacos("Fica assim <Pneus>por fechar", ["pneus"]), [{ especialista: null, texto: "Fica assim por fechar" }]);
  assert.deepEqual(pedacos("… ", []), []);
});

test("porConfirmar: sai o que o servidor já tem, fica o que ainda não, e nada fica para sempre", () => {
  const im = (f: FalaConversa, em: number): Imediata => ({ ...f, em });
  const antes = [eng("Boas.")];
  // O servidor já tem a pergunta, mas ainda não a resposta.
  const [p, r] = [im(pil("E os pneus?"), 100), im(eng("dois vírgula um"), 200)];
  assert.deepEqual(porConfirmar(antes, [eng("Boas."), pil("E os pneus?")], [p, r], 300), [r]);
  assert.deepEqual(porConfirmar(antes, [eng("Boas."), pil("E os pneus?"), eng("2,1%")], [p, r], 300), []);
  // Nada de novo: ficam as duas.
  assert.deepEqual(porConfirmar(antes, antes, [p, r], 300), [p, r]);
  // Duas trocas entre duas leituras: a resposta do meio também já lá está, mesmo cortada.
  const [p2, r2] = [im(pil("E a frente?"), 300), im(eng("três"), 400)];
  const duas = [...antes, pil("E os pneus?"), eng("2,1%"), pil("E a frente?")];
  assert.deepEqual(porConfirmar(antes, duas, [p, r, p2, r2], 500), [r2]);
  assert.deepEqual(porConfirmar(antes, [...duas, eng("3")], [p, r, p2, r2], 500), []);
  // A segunda pergunta ainda não chegou ao servidor: fica ela e o que vier depois.
  assert.deepEqual(porConfirmar(antes, duas.slice(0, 3), [p, r, p2, r2], 500), [p2, r2]);
  // Uma fala que o servidor não guardou (o piloto continuou a falar) não fica pendurada.
  assert.deepEqual(porConfirmar(antes, antes, [p], 100 + TEMPOS.velha + 1), []);
});
