// Janela do LapsMate: lê o estado do agente e muda preferências. Só textContent (sem HTML).
(function () {
  "use strict";
  var invoke = window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke;
  var $ = function (id) { return document.getElementById(id); };
  if (!invoke) { $("jogo").textContent = "Abre esta janela pela app do LapsMate."; return; }

  function fmt(ms) {
    if (ms == null) return "—";
    var m = Math.floor(ms / 60000), s = (ms % 60000) / 1000;
    return m + ":" + (s < 10 ? "0" : "") + s.toFixed(3);
  }
  function rate(v) { return (v / 100).toFixed(1).replace(".", ",") + "×"; }

  var touched = false;
  function show(s) {
    var dot = $("dot");
    if (s.erro_telemetria) {
      dot.className = "dot err";
      $("jogo").textContent = "A telemetria não está a funcionar";
      $("ajuda").textContent = s.erro_telemetria;
    } else if (s.jogo_ligado) {
      dot.className = "dot on";
      $("jogo").textContent = "Jogo ligado";
      $("ajuda").textContent = "";
    } else {
      dot.className = "dot";
      $("jogo").textContent = "À espera do jogo…";
      $("ajuda").textContent = "Abre o F1 25 e liga a telemetria UDP (127.0.0.1, porta 20777, formato 2026).";
    }
    $("volta").textContent = s.volta == null ? "—" : String(s.volta);
    $("alvo").textContent = fmt(s.alvo_ms);
    $("ideal").textContent = fmt(s.ideal_ms);
    $("radio").textContent = s.a_ouvir ? "🎙 A ouvir-te…" : (s.radio || "—");
    $("abrir-ecra").disabled = !s.ecra_url;
    if (!touched) {
      $("velocidade").value = s.voz_velocidade;
      $("volume").value = s.voz_volume;
    }
    $("velocidade-v").textContent = rate($("velocidade").value);
    $("volume-v").textContent = $("volume").value + " %";
    $("voz-estado").textContent = s.voz_estado || "";
    $("desempenho").textContent = s.desempenho
      ? "Motor do LapsMate (sem a janela), média dos últimos 5 min: " + s.desempenho +
        (s.dentro_orcamento ? "" : " — acima do previsto; diz-nos em Reportar problema.")
      : "";
    if (modes.length === 0 && s.modos) {
      modes = s.modos;
      modes.forEach(function (m) { $("modo").appendChild(new Option(m.nome, m.id)); });
    }
    if (document.activeElement !== $("modo")) $("modo").value = s.modo;
    var cur = modes.filter(function (m) { return m.id === $("modo").value; })[0];
    $("modo-ajuda").textContent = (cur ? cur.ajuda : "") +
      (s.modo === "auto" && s.modo_atual ? " Agora: " + s.modo_atual + "." : "");
  }
  var modes = [];

  function refresh() {
    if (document.hidden) return;
    invoke("estado").then(show).catch(function () {});
  }
  setInterval(refresh, 1000);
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
      .then(function (msg) { $("reportar-r").textContent = msg; $("problema").value = ""; })
      .catch(function (e) { $("reportar-r").textContent = String(e); })
      .then(function () { b.disabled = false; });
  });

  // Conta: ligar com um código (escrito no site), como numa TV.
  function conta(v) {
    var txt = $("conta-texto"), cod = $("conta-codigo"), lig = $("conta-ligar"), des = $("conta-desligar");
    cod.hidden = true; lig.hidden = true; des.hidden = true;
    if (v.estado === "indisponivel") {
      txt.textContent = "A ligação à conta chega numa próxima versão. O engenheiro funciona sem conta.";
    } else if (v.estado === "desligada") {
      txt.textContent = v.erro || "Liga a app à tua conta para guardar as voltas e ver a análise no site.";
      lig.hidden = false;
    } else if (v.estado === "a-espera") {
      txt.textContent = "Abre " + v.endereco + " (já abrimos no browser) e escreve este código:";
      cod.textContent = v.codigo; cod.hidden = false;
      des.textContent = "Cancelar"; des.hidden = false;
    } else if (v.estado === "ligada") {
      txt.textContent = "Ligada à tua conta. Para tirar este PC da conta de vez, usa a lista de PCs no site.";
      des.textContent = "Esquecer a conta neste PC"; des.hidden = false;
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
    b.disabled = true; b.textContent = "A verificar…";
    invoke("verificar").then(function (list) {
      ul.replaceChildren();
      list.forEach(function (c) {
        var li = document.createElement("li");
        li.className = c.estado.replace(" ", "-");
        var st = document.createElement("span"); st.className = "st"; st.textContent = c.titulo + " — " + c.estado;
        var d = document.createElement("span"); d.className = "fix"; d.textContent = c.detalhe;
        li.append(st, d);
        if (c.estado !== "verde" && c.o_que_fazer) {
          var f = document.createElement("span"); f.className = "fix"; f.textContent = "O que fazer: " + c.o_que_fazer;
          li.append(f);
        }
        ul.appendChild(li);
      });
    }).catch(function () {}).then(function () { b.disabled = false; b.textContent = "Verificar agora"; });
  });
})();
