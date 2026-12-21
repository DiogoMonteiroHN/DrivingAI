// Janela do LapsMate: lê o estado do agente e muda preferências. Só textContent (sem HTML).
(function () {
  "use strict";
  var invoke = window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke;
  var $ = function (id) { return document.getElementById(id); };

  // ---- Línguas (textos em textos.js, gerado de docs/localizacao/textos-app.md) ----
  var LINGUAS = ["pt-PT", "pt-BR", "es-ES", "en-GB"];
  var NOMES = { "pt-PT": "Português (Portugal)", "pt-BR": "Português (Brasil)", "es-ES": "Español (España)", "en-GB": "English (UK)" };
  // Ainda não estão no documento das línguas (pedido à Conta B em docs/EM-CURSO.md).
  var EXTRA = {
    "pt-PT": { titulo: "Língua", auto: "Automática (a do Windows)", nota: "A voz do engenheiro muda para esta língua na próxima vez que abrires a app.", soPt: "Por agora o engenheiro fala em português." },
    "pt-BR": { titulo: "Idioma", auto: "Automático (o do Windows)", nota: "A voz do engenheiro muda para este idioma na próxima vez que você abrir o app.", soPt: "Por enquanto o engenheiro fala em português." },
    "es-ES": { titulo: "Idioma", auto: "Automático (el de Windows)", nota: "La voz del ingeniero cambiará a este idioma la próxima vez que abras la app.", soPt: "Por ahora el ingeniero habla en portugués." },
    "en-GB": { titulo: "Language", auto: "Automatic (Windows language)", nota: "The engineer's voice will switch to this language next time you open the app.", soPt: "For now the engineer speaks Portuguese." }
  };
  // Línguas que o engenheiro já fala (o motor ainda escreve as frases em português).
  var FALADAS = ["pt-PT", "pt-BR"];
  var TEXTOS = window.LM_TEXTOS || {};
  var lang = "pt-PT";
  /** A língua do Windows (a do WebView), entre as 4 do LapsMate. */
  function doWindows() {
    var n = (navigator.language || "pt-PT").toLowerCase();
    if (n.indexOf("pt-br") === 0) return "pt-BR";
    if (n.indexOf("pt") === 0) return "pt-PT";
    if (n.indexOf("es") === 0) return "es-ES";
    if (n.indexOf("en") === 0) return "en-GB";
    return "pt-PT";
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
    var i = LINGUAS.indexOf(lang);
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
        if (lang === "en-GB" && NUMEROS.indexOf(n) >= 0) x = x.replace(/(\d),(\d)/g, "$1.$2");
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
      else if (el.dataset.tVazio) { el.hidden = false; delete el.dataset.tVazio; }
    });
    var x = EXTRA[lang];
    $("lingua-titulo").textContent = x.titulo;
    $("lingua").options[0].textContent = x.auto;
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
    if (FALADAS.indexOf(lang) < 0) nota = EXTRA[lang].soPt;
    else if (lang !== v.voz) nota = EXTRA[lang].nota;
    $("lingua-nota").textContent = nota;
    $("lingua-nota").hidden = nota === "";
    // O que já estava desenhado volta a sair na língua nova.
    if (ultimaConta) conta(ultimaConta);
    if (ultimoEstado) show(ultimoEstado);
    if (ultimasPropostas) propostas(ultimasPropostas);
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
  function rate(v) {
    var x = (v / 100).toFixed(1);
    return (lang === "en-GB" ? x : x.replace(".", ",")) + "×";
  }

  var touched = false;
  function show(s) {
    ultimoEstado = s;
    var dot = $("dot");
    if (s.erro_telemetria) {
      dot.className = "dot err";
      $("jogo").textContent = t("estado.erro");
      $("ajuda").textContent = s.erro_telemetria;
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
    $("volta").textContent = s.volta == null ? "—" : String(s.volta);
    $("alvo").textContent = fmt(s.alvo_ms);
    $("ideal").textContent = fmt(s.ideal_ms);
    $("radio").textContent = s.a_ouvir ? t("estado.aOuvir") : (s.radio || "—");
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

  var sel = $("botao");
  for (var i = 1; i <= 12; i++) sel.appendChild(new Option("UDP Action " + i, String(i)));
  sel.value = localStorage.getItem("lm-botao") || "1";
  function button() {
    invoke("definir_botao", { acao: Number(sel.value) })
      .then(function () { localStorage.setItem("lm-botao", sel.value); })
      .catch(function () {});
  }
  sel.addEventListener("change", button);
  button();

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
})();
