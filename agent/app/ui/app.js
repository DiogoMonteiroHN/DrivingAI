// Janela do LapsMate: lê o estado do agente e muda preferências. Só textContent (sem HTML).
(function () {
  "use strict";
  var invoke = window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke;
  var $ = function (id) { return document.getElementById(id); };

  // ---- Línguas (textos em textos.js, gerado de docs/localizacao/textos-app.md) ----
  // Línguas ativas do registo (agent/voice/locales.yaml), em linguas.js (gerado por
  // scripts/linguas-app.py): código, nome e separador decimal.
  var REG = window.LM_LINGUAS && window.LM_LINGUAS.length ? window.LM_LINGUAS
    : [{ codigo: "pt-PT", nome: "Português (Portugal)", decimal: "," }];
  var LINGUAS = REG.map(function (l) { return l.codigo; });
  var NOMES = {}, DECIMAL = {};
  REG.forEach(function (l) { NOMES[l.codigo] = l.nome; DECIMAL[l.codigo] = l.decimal; });
  function dec() { return DECIMAL[lang] || ","; }
  // Línguas que o engenheiro já fala (o motor ainda escreve as frases em português).
  var FALADAS = ["pt-PT", "pt-BR"];
  var TEXTOS = window.LM_TEXTOS || {};
  var lang = "pt-PT";
  /** O reconhecimento de voz está pronto (do último estado do agente). */
  var microfoneOk = false;
  /** A língua do Windows (a do WebView), entre as do LapsMate: a mesma língua e país; senão
   *  a primeira do registo com a mesma língua (ex.: "pt" → pt-PT, "en-US" → en-GB); senão
   *  a primeira do registo. */
  function doWindows() {
    // Só a língua e o país (sem extensões como "-u-nu-latn").
    var n = (navigator.language || "").toLowerCase().split("-").slice(0, 2).join("-");
    var exata = LINGUAS.filter(function (c) { return c.toLowerCase() === n; })[0];
    if (exata) return exata;
    var base = n.split("-")[0];
    return LINGUAS.filter(function (c) { return c.split("-")[0].toLowerCase() === base; })[0] || LINGUAS[0];
  }
  /** Texto na língua da janela (se faltar, PT-PT). `{x}` substituídos por `vars.x`. */
  function t(k, vars) {
    var v = (TEXTOS[lang] && TEXTOS[lang][k]);
    if (v == null) v = (TEXTOS["pt-PT"] && TEXTOS["pt-PT"][k]) || "";
    Object.keys(vars || {}).forEach(function (n) { v = v.split("{" + n + "}").join(vars[n]); });
    return v;
  }
  // ---- Verificação do PC: o código manda PT-PT; aqui troca-se pelo modelo da língua ----
  var PC = (window.LM_PC || []).map(function (m) {
    var nomes = [];
    var re = m[0].split(/(\{\w+\})/).map(function (p) {
      var n = /^\{(\w+)\}$/.exec(p);
      if (n) { nomes.push(n[1]); return "([\\s\\S]*?)"; }
      return p.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    }).join("");
    // Os mais específicos primeiro (mais texto fixo), para um modelo só de marcadores
    // não ficar com tudo.
    var fixo = m[0].replace(/\{\w+\}/g, "").length;
    return { re: new RegExp("^" + re + "$"), nomes: nomes, m: m, fixo: fixo };
  }).sort(function (a, b) { return b.fixo - a.fixo; });
  /** Texto da verificação na língua da janela (o que não está no documento fica igual). */
  // Marcadores cujo valor é outra frase do documento (os outros são nomes e números do PC).
  var FRASES = ["passos", "codificador", "detalhe", "memoria", "mais"];
  // Marcadores com números (vírgula em PT, ponto em EN-GB).
  var NUMEROS = ["total", "livre", "tamanho", "cpu", "ram"];
  function tPc(texto, fundo) {
    // As colunas da verificação do PC são as do documento dos textos (não as do registo).
    var i = (window.LM_PC_LINGUAS || LINGUAS).indexOf(lang);
    // Textos enormes (de fora do LapsMate) ficam como estão: o encaixe é quadrático.
    if (i <= 0 || !texto || texto.length > 2000 || (fundo || 0) > 3) return texto;
    for (var k = 0; k < PC.length; k++) {
      var e = PC[k], a = e.re.exec(texto);
      if (!a) continue;
      var v = e.m[i];
      e.nomes.forEach(function (n, j) {
        // Um valor pode ser outra frase do documento (ex.: os passos no jogo).
        var x = a[j + 1];
        if (FRASES.indexOf(n) >= 0) x = tPc(x, (fundo || 0) + 1);
        // Números do código com vírgula ("15,8"): em inglês leva ponto.
        if (dec() === "." && NUMEROS.indexOf(n) >= 0) x = x.replace(/(\d),(\d)/g, "$1.$2");
        v = v.split("{" + n + "}").join(x);
      });
      return v;
    }
    return texto;
  }
  /** O texto da chave, ou null se não existir em nenhuma língua (fica o que está no HTML). */
  function tOuNada(k) {
    var l = TEXTOS[lang], p = TEXTOS["pt-PT"];
    if (l && l[k] != null) return l[k];
    if (p && p[k] != null) return p[k];
    return null;
  }
  function aplicar() {
    document.documentElement.lang = lang;
    Array.prototype.forEach.call(document.querySelectorAll("[data-t]"), function (el) {
      // Elementos com uma mensagem do momento (ex.: resultado do relatório) ficam como estão.
      if (el.dataset.ocupado) return;
      var v = tOuNada(el.getAttribute("data-t"));
      if (v === null) return;
      el.textContent = v;
      // Texto de propósito vazio nesta língua (ex.: exemplos de pedidos por voz, que só se
      // percebem em português): não se mostra. Só mexe no que ele próprio escondeu.
      if (v === "") { el.hidden = true; el.dataset.tVazio = "1"; }
      else if (el.dataset.tVazio) {
        delete el.dataset.tVazio;
        // Os exemplos de pedidos por voz só aparecem com o microfone pronto (ver `mostrar`).
        el.hidden = el.hasAttribute("data-microfone") ? !microfoneOk : false;
      }
    });
    // Textos da escolha de língua: do documento (textos-app.md, "Janela da app").
    $("lingua-titulo").textContent = t("lingua.titulo");
    // A lista só tem opções com a app (sem ela, a janela mostra só o aviso).
    var auto = $("lingua").options[0];
    if (auto) auto.textContent = t("lingua.auto");
  }

  if (!invoke) { lang = doWindows(); aplicar(); $("jogo").textContent = t("estado.semApp"); return; }

  var linguaSel = $("lingua");
  linguaSel.appendChild(new Option("", "auto"));
  LINGUAS.forEach(function (l) { linguaSel.appendChild(new Option(NOMES[l], l)); });
  function mostrarLingua(v) {
    lang = v.auto ? doWindows() : v.lingua;
    linguaSel.value = v.auto ? "auto" : v.lingua;
    aplicar();
    var nota = "";
    if (FALADAS.indexOf(lang) < 0) nota = t("lingua.soPt");
    else if (lang !== v.voz) nota = t("lingua.nota");
    $("lingua-nota").textContent = nota;
    $("lingua-nota").hidden = nota === "";
    // O que já estava desenhado volta a sair na língua nova.
    if (ultimaConta) conta(ultimaConta);
    if (ultimoEstado) show(ultimoEstado);
    if (ultimasPropostas) propostas(ultimasPropostas);
    volanteMostrar();
  }
  var ultimaConta = null, ultimoEstado = null;
  invoke("lingua").then(function (v) {
    // Automática: guarda a língua do Windows (a voz passa a usá-la na próxima abertura).
    if (v.auto && v.lingua !== doWindows()) {
      return invoke("definir_lingua", { lingua: doWindows(), auto: true }).then(mostrarLingua);
    }
    mostrarLingua(v);
  }).catch(function () { lang = doWindows(); aplicar(); });
  linguaSel.addEventListener("change", function () {
    var auto = linguaSel.value === "auto";
    invoke("definir_lingua", { lingua: auto ? doWindows() : linguaSel.value, auto: auto })
      .then(mostrarLingua).catch(function () {});
  });

  function fmt(ms) {
    if (ms == null) return "—";
    var m = Math.floor(ms / 60000), s = (ms % 60000) / 1000;
    return m + ":" + (s < 10 ? "0" : "") + s.toFixed(3);
  }
  // Os pneus e o combustível, só em corrida. O que não se mediu não aparece.
  function carro(pneus, comb) {
    var n1 = function (x) { return Number(x).toFixed(1).replace(".", dec()); };
    var p = [], c = [];
    if (pneus) {
      p.push(t(pneus.no_fim == null ? "carro.pneus" : "carro.pneusFim", { n: pneus.gastos, fim: pneus.no_fim }));
      if (pneus.esquerda) {
        p.push(t(pneus.esquerda > 0 ? "carro.esquerda" : "carro.direita", { n: Math.abs(pneus.esquerda) }));
      }
    }
    if (comb && comb.voltas != null) {
      c.push(t("carro.combustivel", { n: n1(comb.voltas) }));
      if (comb.faltam != null) c.push(t("carro.porFazer", { n: comb.faltam }));
      if (comb.em_falta != null) c.push(t("carro.emFalta", { n: n1(comb.em_falta) }));
      if (comb.a_poupar) c.push(t("carro.aPoupar"));
      if (comb.sem_medida) c.push(t("carro.semMedida"));
    }
    $("carro-pneus").textContent = p.join(" ");
    $("carro-pneus").hidden = !p.length;
    $("carro-combustivel").textContent = c.join(" ");
    $("carro-combustivel").hidden = !c.length;
  }
  // O ouvido do engenheiro (o que ele precisa para perceber os pedidos por voz): quanto falta
  // descarregar, ou o que correu mal. Pronto, só se diz alguma coisa se ele não te ouvir várias vezes.
  function ouvido(o, jogo) {
    var progresso = "", erro = "";
    if (o.id === "conferir") progresso = t("ouvido.conferir");
    if (o.id === "descarregar") {
      progresso = t("ouvido.descarregar", { pct: o.pct, mb: o.mb }) + (jogo ? " " + t("ouvido.devagar") : "");
    }
    if (o.id === "falhou") {
      erro = t("ouvido.erro." + o.erro, { mb: o.precisa_mb }) + " " + t("ouvido.tentar", { min: o.minutos });
    }
    if (o.id === "parada") progresso = t("ouvido.parada", { mb: o.mb });
    if (o.id === "processador" || o.id === "avaria") erro = t("ouvido." + o.id);
    if (o.id === "pronto" && o.surdo) erro = t("ouvido.surdo." + o.surdo);
    $("ouvido-parar").hidden = o.id !== "descarregar" && o.id !== "falhou";
    $("ouvido-baixar").hidden = o.id !== "parada";
    $("ouvido").textContent = progresso;
    $("ouvido").hidden = !progresso;
    // Só se mexe no aviso quando muda: um leitor de ecrã não o repete a cada segundo.
    if ($("ouvido-erro").textContent !== erro) $("ouvido-erro").textContent = erro;
  }
  function rate(v) {
    var x = (v / 100).toFixed(1);
    return (dec() === "." ? x : x.replace(".", dec())) + "×";
  }

  var touched = false;
  function show(s) {
    ultimoEstado = s;
    var dot = $("dot");
    $("ajuda").className = (s.formato || s.porta_ocupada) && !s.erro_telemetria ? "muted err" : "muted";
    if (s.erro_telemetria) {
      dot.className = "dot err";
      $("jogo").textContent = t("estado.erro");
      $("ajuda").textContent = s.erro_telemetria;
    } else if (s.porta_ocupada) {
      dot.className = "dot err";
      $("jogo").textContent = t("estado.porta");
      $("ajuda").textContent = t("estado.portaAjuda", { porta: s.porta_ocupada });
    } else if (s.formato) {
      // Chegam pacotes (ou chegavam, antes da pausa), mas num formato que a app não lê: o engenheiro não
      // fala até ele o mudar.
      dot.className = "dot err";
      $("jogo").textContent = t("aviso." + s.formato.curto);
      $("ajuda").textContent = t("aviso." + s.formato.id, s.formato);
    } else if (s.jogo_ligado) {
      dot.className = "dot on";
      // O nome do jogo é um nome próprio: igual em todas as línguas.
      $("jogo").textContent = t("estado.ligado") + (s.jogo ? " · " + s.jogo : "");
      $("ajuda").textContent = "";
    } else {
      dot.className = "dot";
      $("jogo").textContent = t("estado.espera");
      $("ajuda").textContent = t("estado.ajuda");
    }
    var falta = s.sem_ouvido
      ? t("aviso.ouvido." + s.sem_ouvido.id, { falta: s.sem_ouvido.falta, mb: s.sem_ouvido.mb }) : "";
    // O "%" não passa sozinho para a linha de baixo.
    $("sem-ouvido").textContent = falta.replace(" %", "\u00a0%");
    $("sem-ouvido").hidden = !falta;
    $("volta").textContent = s.volta == null ? "—" : String(s.volta);
    $("alvo").textContent = fmt(s.alvo_ms);
    $("ideal").textContent = fmt(s.ideal_ms);
    carro(s.pneus, s.combustivel);
    $("radio").textContent = s.a_ouvir ? t("estado.aOuvir") : (s.radio || "—");
    // Exemplos de pedidos por voz: só com o reconhecimento de voz pronto e com texto nesta
    // língua (vazio = ainda por rever pela Conta B).
    Array.prototype.forEach.call(document.querySelectorAll("[data-microfone]"), function (el) {
      el.hidden = !s.microfone || !!el.dataset.tVazio || !el.textContent;
    });
    microfoneOk = !!s.microfone;
    ouvido(s.ouvido, s.jogo_ligado || (s.formato && !s.formato.calado));
    $("abrir-ecra").disabled = !s.ecra_url;
    if (!touched) {
      $("velocidade").value = s.voz_velocidade;
      $("volume").value = s.voz_volume;
    }
    $("velocidade-v").textContent = rate($("velocidade").value);
    $("volume-v").textContent = $("volume").value + (lang === "pt-PT" || lang === "es-ES" ? " %" : "%");
    $("voz-estado").textContent = s.voz_estado || "";
    $("desempenho").textContent = s.desempenho
      ? t("pc.desempenho", { valor: s.desempenho }) +
        (s.dentro_orcamento ? "" : " " + t("pc.acima"))
      : "";
    $("voz-memoria").textContent = s.voz_mb ? t("ouvido.memoria", { mb: s.voz_mb }) : "";
    $("voz-memoria").hidden = !s.voz_mb;
    if (modes.length === 0 && s.modos) {
      modes = s.modos;
      modes.forEach(function (m) { $("modo").appendChild(new Option(m.nome, m.id)); });
    }
    // Nomes e ajudas dos modos na língua da janela (o que vier do motor fica como reserva).
    Array.prototype.forEach.call($("modo").options, function (o) {
      var n = t("modo." + o.value);
      if (n) o.textContent = n;
    });
    if (document.activeElement !== $("modo")) $("modo").value = s.modo;
    var cur = modes.filter(function (m) { return m.id === $("modo").value; })[0];
    var ajuda = cur ? (t("modo." + cur.id + ".ajuda") || cur.ajuda) : "";
    var atual = s.modo_atual_id ? (t("modo." + s.modo_atual_id) || s.modo_atual) : s.modo_atual;
    $("modo-ajuda").textContent = ajuda +
      (s.modo === "auto" && atual ? " " + t("modo.agora", { modo: atual }) : "");
    calados(s.calados);
    paragem(s.paragem);
    volanteMostrar();
  }
  var modes = [];

  function refresh() {
    if (document.hidden) return;
    invoke("estado").then(show).catch(function () {});
  }
  setInterval(refresh, 1000);

  // ---- O que o engenheiro aprendeu com o uso (passo 3.7) ---------------------------
  // Só propostas: o piloto aceita ou recusa; nada muda sozinho. Textos por traduzir caem
  // para PT-PT (em vez de ficarem vazios).
  function tPt(k, vars) {
    var v = t(k, vars);
    if (v) return v;
    var guarda = lang; lang = "pt-PT";
    v = t(k, vars);
    lang = guarda;
    return v;
  }
  var TEMAS = {
    "travagem": "travagem", "velocidade-curva": "velocidadeCurva", "acelerador": "acelerador",
    "mudancas": "mudancas", "energia": "energia", "pneus": "pneus", "combustivel": "combustivel",
    "diferencas": "diferencas", "cansaco": "cansaco"
  };
  // ---- Temas calados: o piloto volta a ligá-los aqui -------------------------------
  // O que está desenhado (língua e temas): a lista só se refaz quando muda, para o estado
  // de cada segundo não tirar o foco nem o clique aos botões.
  var caladosFeitos = "";
  function calados(ids) {
    var lista = (ids || []).filter(function (id) {
      return Object.prototype.hasOwnProperty.call(TEMAS, id);
    });
    var agora = lang + ":" + lista.join(",");
    if (agora === caladosFeitos) return;
    caladosFeitos = agora;
    var ul = $("calados-lista");
    var foco = Array.prototype.indexOf.call(ul.querySelectorAll("button"), document.activeElement);
    ul.replaceChildren();
    lista.forEach(function (id) {
      var nome = tPt("tema." + TEMAS[id]);
      var li = document.createElement("li");
      var s = document.createElement("span");
      s.textContent = nome.charAt(0).toLocaleUpperCase(lang) + nome.slice(1);
      var bt = document.createElement("button");
      bt.type = "button";
      bt.textContent = tPt("calados.ligar");
      // Com vários temas, um leitor de ecrã tem de dizer qual é o de cada botão.
      bt.setAttribute("aria-label", tPt("calados.ligarTema", { tema: nome }));
      bt.addEventListener("click", function () {
        invoke("ligar_tema", { id: id }).then(show).catch(function () {});
      });
      li.append(s, bt);
      ul.appendChild(li);
    });
    $("calados").hidden = lista.length === 0;
    // O botão carregado saiu da lista: o foco passa para o que ficou no lugar dele.
    var botoes = ul.querySelectorAll("button");
    if (foco >= 0 && botoes.length) botoes[Math.min(foco, botoes.length - 1)].focus();
  }

  // ---- Antes de parar nas boxes: só o que o jogo diz, sem conselho -------------------
  function numero(v) { return String(Math.round(v * 10) / 10).replace(".", dec()); }
  function factosDaParagem(p) {
    var f = [];
    if (p.pedida != null) f.push(tPt("paragem.pedida", { n: p.pedida }));
    if (p.janela) {
      f.push(p.janela[1] > p.janela[0]
        ? tPt("paragem.janela", { de: p.janela[0], ate: p.janela[1] })
        : tPt("paragem.janelaVolta", { n: p.janela[0] }));
    }
    if (p.compostos.length) {
      var nomes = p.compostos.map(function (c) { return tPt("paragem.composto." + c); });
      f.push(tPt("paragem.compostos", { lista: nomes.join(", ") }));
    }
    if (p.falta_composto) f.push(tPt("paragem.faltaComposto"));
    if (p.gasto) f.push(tPt("paragem.gasto", { pneu: tPt("paragem.pneu." + p.gasto[0]), pct: p.gasto[1] }));
    if (p.dano_asa) f.push(tPt("paragem.danoAsa", { pct: p.dano_asa }));
    if (p.asa != null) {
      f.push(p.proxima_asa != null
        ? tPt("paragem.asa", { agora: p.asa, depois: numero(p.proxima_asa) })
        : tPt("paragem.asaAgora", { agora: p.asa }));
    }
    return f;
  }
  var paragemFeita = "";
  function paragem(p) {
    var factos = p ? factosDaParagem(p) : [];
    var agora = factos.join("\n");
    if (agora === paragemFeita) return;
    paragemFeita = agora;
    $("paragem-lista").replaceChildren.apply($("paragem-lista"), factos.map(function (t) {
      var li = document.createElement("li");
      li.textContent = t;
      return li;
    }));
    $("paragem").hidden = factos.length === 0;
  }

  function textoProposta(id) {
    if (id === "devagar") return tPt("aprender.devagar");
    var tema = id.indexOf("calar:") === 0 && TEMAS[id.slice(6)];
    return tema ? tPt("aprender.calar", { tema: tPt("tema." + tema) }) : null;
  }
  // Aviso do momento (chave do texto, para mudar de língua) e quando sai.
  var ultimasPropostas = null, avisoAprender = "", avisoAte = 0;
  function avisar(k) { avisoAprender = k; avisoAte = Date.now() + 8000; }
  function propostas(lista) {
    ultimasPropostas = lista;
    $("aprender-titulo").textContent = tPt("aprender.titulo");
    $("aprender-esquecer").textContent = tPt("aprender.esquecer");
    $("aprender-nota").textContent = tPt("aprender.nota");
    var ul = $("propostas");
    while (ul.firstChild) ul.removeChild(ul.firstChild);
    var n = 0;
    (lista || []).forEach(function (id) {
      var texto = textoProposta(String(id));
      if (!texto) return;
      n++;
      var li = document.createElement("li");
      var p = document.createElement("p");
      p.textContent = texto;
      li.appendChild(p);
      [["aprender.sim", true], ["aprender.nao", false]].forEach(function (b) {
        var bt = document.createElement("button");
        bt.type = "button";
        bt.textContent = tPt(b[0]);
        bt.addEventListener("click", function () {
          invoke("responder_proposta", { id: String(id), aceitar: b[1] })
            .then(function (st) { avisar(""); show(st); propostasRefresh(); })
            .catch(function () { avisar("aprender.jaNaoVale"); propostasRefresh(); });
        });
        li.appendChild(bt);
      });
      ul.appendChild(li);
    });
    if (avisoAprender && Date.now() > avisoAte) avisoAprender = "";
    $("aprender-vazio").textContent = avisoAprender ? tPt(avisoAprender) : (n ? "" : tPt("aprender.vazio"));
    $("aprender-vazio").hidden = !avisoAprender && n > 0;
  }
  function propostasRefresh() {
    invoke("aprendizagem").then(propostas).catch(function () {});
  }
  $("aprender-esquecer").addEventListener("click", function () {
    invoke("esquecer_aprendizagem").then(function () {
      avisar("aprender.esquecido");
      propostasRefresh();
    }).catch(function () {});
  });
  propostasRefresh();
  setInterval(propostasRefresh, 5000);
  document.addEventListener("visibilitychange", refresh);
  refresh();

  function voice() {
    touched = true;
    invoke("definir_voz", {
      velocidade: Number($("velocidade").value),
      volume: Number($("volume").value)
    }).then(show).catch(function () {});
  }
  $("velocidade").addEventListener("input", voice);
  $("volume").addEventListener("input", voice);

  $("modo").addEventListener("change", function () {
    invoke("definir_modo", { modo: $("modo").value })
      .then(function (s) { $("modo").blur(); show(s); })
      .catch(function (e) { $("modo-ajuda").textContent = String(e); });
  });

  // Parar ou continuar a descarga do ouvido do engenheiro (a app guarda a escolha).
  [["ouvido-parar", false], ["ouvido-baixar", true]].forEach(function (b) {
    $(b[0]).addEventListener("click", function () {
      invoke("ouvido_descarregar", { descarregar: b[1] }).then(show).catch(function () {});
    });
  });

  // ---- Botão do volante para falar (igual em todos os jogos) -----------------------
  // Fica guardado nesta janela (localStorage) e volta a ser dado à app a cada arranque.
  // UDP Action (só F1 25): a alternativa, para quando a app não consegue ler o volante. A
  // app usa-a sozinha sem botão escolhido ou com o volante desligado.
  var sel = $("botao");
  for (var i = 1; i <= 12; i++) sel.appendChild(new Option("UDP Action " + i, String(i)));
  try { sel.value = localStorage.getItem("lm-botao") || "1"; } catch (e) {}
  if (!sel.value) sel.value = "1";
  invoke("definir_botao", { acao: Number(sel.value) }).catch(function () {});
  sel.addEventListener("change", function () {
    invoke("definir_botao", { acao: Number(sel.value) })
      .then(function () { try { localStorage.setItem("lm-botao", sel.value); } catch (e) {} volanteMostrar(); })
      .catch(function () {});
  });

  function volanteGuardado() {
    try {
      var b = JSON.parse(localStorage.getItem("lm-volante") || "null");
      var ok = b && typeof b.dispositivo === "string" && typeof b.nome === "string" &&
        b.botao === (b.botao & 0xffff);
      return ok ? b : null;
    } catch (e) { return null; }
  }
  /** Segundos que faltam para carregar no botão (null: não está a escolher). */
  var volanteFalta = null;
  /** A última escolha falhada: {erro, volantes}, até se escolher outra vez. */
  var volanteFalha = null;
  /** Quando se deu o botão à app: só depois de ela procurar o volante é que se avisa. */
  var volanteDesde = 0;
  function volantePor(id, texto) {
    // Só mexe no que mudou: os leitores de ecrã leem estas linhas quando mudam.
    if ($(id).textContent !== texto) $(id).textContent = texto;
  }
  function volanteMostrar() {
    var b = volanteGuardado(), s = ultimoEstado || {}, txt, aviso = false;
    var nome = b && (b.nome || b.dispositivo);
    if (volanteFalta !== null) txt = t("volante.agora");
    else if (b && s.volante === "desligado" && Date.now() - volanteDesde > 3000) {
      txt = t("volante.desligado", { nome: nome });
      aviso = true;
    } else if (b) {
      // Com o botão carregado, diz que está a ouvir: serve para experimentar sem o jogo.
      txt = t("volante.escolhido", { botao: b.botao, nome: nome }) + (s.a_ouvir ? " " + t("estado.aOuvir") : "");
    } else if (sel.value !== "1") {
      // A 1 é a de origem: só se fala das outras, que foram mesmo escolhidas.
      txt = t("volante.nenhumUdp", { n: sel.value });
    } else txt = t("volante.nenhum");
    volantePor("volante-escolhido", txt);
    $("volante-escolhido").className = aviso ? "aviso" : "";
    volantePor("volante-erro", volanteFalha
      ? (t("volante.erro." + volanteFalha.erro, { nomes: (volanteFalha.volantes || []).join(", ") }) || t("volante.erro.parou"))
      : "");
    volantePor("volante-escolher", volanteFalta !== null
      ? t("volante.aEspera", { s: volanteFalta }) : t("volante.escolher"));
    $("volante-escolher").disabled = volanteFalta !== null;
    $("volante-esquecer").hidden = !b || volanteFalta !== null;
  }
  function volanteUsar(b) {
    return invoke("definir_botao_volante", { botao: b }).then(function () {
      try {
        if (b) localStorage.setItem("lm-volante", JSON.stringify(b));
        else localStorage.removeItem("lm-volante");
      } catch (e) {}
      volanteFalha = null;
      volanteDesde = Date.now();
    }).catch(function (e) {
      // Um botão guardado que a app não percebe é como não ter nenhum.
      if (e && e.erro === "invalido") { try { localStorage.removeItem("lm-volante"); } catch (x) {} }
      else volanteFalha = { erro: "parou" };
    }).then(volanteMostrar);
  }
  $("volante-escolher").addEventListener("click", function () {
    volanteFalha = null;
    volanteFalta = 10;
    var relogio = setInterval(function () {
      volanteFalta = Math.max(0, volanteFalta - 1);
      volanteMostrar();
    }, 1000);
    volanteMostrar();
    function acabou() { clearInterval(relogio); volanteFalta = null; volanteDesde = Date.now(); }
    invoke("escolher_botao_volante").then(function (b) { acabou(); return volanteUsar(b); }, function (e) {
      acabou();
      volanteFalha = e && e.erro ? e : { erro: "parou" };
      volanteMostrar();
    });
  });
  $("volante-esquecer").addEventListener("click", function () { volanteUsar(null); });
  volanteUsar(volanteGuardado());

  $("reportar").addEventListener("click", function () {
    var b = $("reportar");
    b.disabled = true;
    invoke("reportar", { descricao: $("problema").value })
      .then(function (msg) { $("reportar-r").textContent = msg; $("reportar-r").dataset.ocupado = "1"; $("problema").value = ""; })
      .catch(function (e) { $("reportar-r").textContent = String(e); })
      .then(function () { b.disabled = false; });
  });

  // Conta: ligar com um código (escrito no site), como numa TV.
  function conta(v) {
    ultimaConta = v;
    var txt = $("conta-texto"), cod = $("conta-codigo"), lig = $("conta-ligar"), des = $("conta-desligar");
    cod.hidden = true; lig.hidden = true; des.hidden = true;
    if (v.estado === "indisponivel") {
      txt.textContent = t("conta.indisponivel");
    } else if (v.estado === "desligada") {
      txt.textContent = v.erro || t("conta.desligada");
      lig.hidden = false;
    } else if (v.estado === "a-espera") {
      txt.textContent = t("conta.aEspera", { endereco: v.endereco });
      cod.textContent = v.codigo; cod.hidden = false;
      des.textContent = t("conta.cancelar"); des.hidden = false;
    } else if (v.estado === "ligada") {
      txt.textContent = t("conta.ligada");
      des.textContent = t("conta.esquecer"); des.hidden = false;
    }
  }
  function contaRefresh() { invoke("conta_estado").then(conta).catch(function () {}); }
  contaRefresh();
  setInterval(contaRefresh, 2000);
  $("conta-ligar").addEventListener("click", function () {
    var b = this;
    b.disabled = true;
    invoke("ligar_conta").then(conta)
      .catch(function (e) { $("conta-texto").textContent = String(e); })
      .then(function () { b.disabled = false; });
  });
  $("conta-desligar").addEventListener("click", function () {
    invoke("desligar_conta").then(conta).catch(function () {});
  });

  $("abrir-ecra").addEventListener("click", function () {
    invoke("abrir_ecra").catch(function (e) { $("ajuda").textContent = String(e); });
  });

  $("medicoes-apagar").addEventListener("click", function () {
    var b = $("medicoes-apagar"), r = $("medicoes-r");
    b.disabled = true; r.textContent = "";
    invoke("apagar_medicoes")
      .then(function () { r.textContent = t("medicoes.apagadas"); })
      .catch(function () { r.textContent = t("medicoes.falhou"); })
      .finally(function () { b.disabled = false; });
  });
  $("verificar").addEventListener("click", function () {
    var b = $("verificar"), ul = $("checks");
    b.disabled = true; b.textContent = t("pc.aVerificar"); b.dataset.ocupado = "1";
    invoke("verificar").then(function (list) {
      ul.replaceChildren();
      list.forEach(function (c) {
        var li = document.createElement("li");
        li.className = c.estado.replace(" ", "-");
        var st = document.createElement("span"); st.className = "st"; st.textContent = tPc(c.titulo) + " — " + tPc(c.estado);
        var d = document.createElement("span"); d.className = "fix"; d.textContent = tPc(c.detalhe);
        li.append(st, d);
        if (c.estado !== "verde" && c.o_que_fazer) {
          var f = document.createElement("span"); f.className = "fix"; f.textContent = t("pc.oQueFazer", { texto: tPc(c.o_que_fazer) });
          li.append(f);
        }
        ul.appendChild(li);
      });
    }).catch(function () {}).then(function () { b.disabled = false; delete b.dataset.ocupado; b.textContent = t("pc.verificar"); });
  });

  // ---- Clips dos melhores momentos (desligados por defeito) ----
  var CLIPS_MOTIVOS = ["so_windows", "sem_codificador", "placa_por_verificar", "disco"];
  // O que se passa com a gravação, e o último clip ou porque não o houve (códigos do Rust).
  var CLIPS_SITUACAO = {
    espera_jogo: "clips.estado.esperaJogo",
    sem_janela: "clips.estado.semJanela",
    a_arrancar: "clips.estado.aArrancar",
    a_gravar: "clips.estado.aGravar",
    recusada: "clips.estado.recusada",
  };
  // Com a pasta cheia já há um aviso próprio (`clips-cheia`).
  var CLIPS_ULTIMO = {
    primeira: "clips.ultimo.primeira",
    primeira_condicao: "clips.ultimo.primeiraCondicao",
    nao_melhorou: "clips.ultimo.naoMelhorou",
    nao_conta: "clips.ultimo.naoConta",
    corrida: "clips.ultimo.corrida",
    sem_video: "clips.ultimo.semVideo",
    teto: "clips.ultimo.teto",
    sem_imagem: "clips.ultimo.semImagem",
    perdido: "clips.ultimo.perdido",
  };
  var CLIPS_MOMENTO = {
    ultrapassagem: "clips.momento.ultrapassagem",
    chegada: "clips.momento.chegada",
    "volta-recorde": "clips.momento.voltaRecorde",
    "melhor-curva": "clips.momento.melhorCurva",
    "desafio-semanal": "clips.momento.desafioSemanal",
  };
  function clipsUltimo(v) {
    if (!v.situacao) return "";
    var u = v.ultimo;
    if (!u) return v.situacao === "a_gravar" ? t("clips.ultimo.ainda") : "";
    if (u.que !== "guardado") return t(CLIPS_ULTIMO[u.que]);
    return t("clips.ultimo.guardado", {
      m: t(CLIPS_MOMENTO[u.momento]),
      h: new Date(u.quando * 1000).toLocaleTimeString(lang, { hour: "2-digit", minute: "2-digit" }),
    });
  }
  function clipsLinha(id, texto) {
    var p = $(id);
    // Só muda quando é preciso: um leitor de ecrã não repete a mesma frase de 5 em 5 s.
    if (p.textContent !== (texto || "")) p.textContent = texto || "";
    p.hidden = !texto;
  }
  function clips(v) {
    $("clips-ligado").checked = v.ligado;
    // Num PC fraco grava sempre em leve: mostra o modo que vale.
    $("clips-modo").value = v.so_leve ? "leve" : v.modo;
    var bloqueado = !!v.bloqueio;
    // Bloqueado: não se pode ligar, mas pode-se sempre desligar.
    $("clips-ligado").disabled = bloqueado && !v.ligado;
    $("clips-modo").disabled = bloqueado || v.so_leve;
    CLIPS_MOTIVOS.forEach(function (m) { $("clips-" + m).hidden = v.bloqueio !== m; });
    $("clips-so_leve").hidden = bloqueado || !v.so_leve;
    $("clips-cheia").hidden = !v.cheia;
    $("clips-cloud_cheia").hidden = !v.cloud_cheia;
    clipsLinha("clips-situacao", v.situacao && t(CLIPS_SITUACAO[v.situacao]));
    clipsLinha("clips-ultimo", clipsUltimo(v));
    var modelo = tOuNada("clips.guardados") || "Clips guardados neste PC: {n}";
    $("clips-guardados").textContent = modelo.split("{n}").join(String(v.guardados));
  }
  var clipsMudouEm = 0;
  function clipsDefinir() {
    clipsMudouEm = Date.now();
    invoke("definir_clips", { ligado: $("clips-ligado").checked, modo: $("clips-modo").value })
      .then(clips).catch(function () {});
  }
  $("clips-ligado").addEventListener("change", clipsDefinir);
  $("clips-modo").addEventListener("change", clipsDefinir);
  $("clips-pasta").addEventListener("click", function () {
    invoke("abrir_pasta_clips").catch(function () {});
  });
  function clipsRefresh() {
    // Logo a seguir a uma mudança, a resposta dela é que manda (não desfaz o clique).
    if (Date.now() - clipsMudouEm < 3000) return;
    invoke("clips_estado").then(clips).catch(function () {});
  }
  clipsRefresh();
  setInterval(clipsRefresh, 5000);
})();
