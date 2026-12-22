// Cartão das atualizações (passo 1.10): mostra o aviso da versão nova com [Atualizar agora]
// [Mais tarde]. A regra (nunca sozinha, nunca durante o jogo) está no Rust; aqui só se mostra.
// Só textContent (as notas vêm da rede).
(function () {
  "use strict";
  var invoke = window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke;
  var $ = function (id) { return document.getElementById(id); };
  var TEXTOS = window.LM_TEXTOS || {};
  function t(k, vars) {
    var lang = document.documentElement.lang || "pt-PT";
    var v = (TEXTOS[lang] && TEXTOS[lang][k]) || (TEXTOS["pt-PT"] && TEXTOS["pt-PT"][k]) || "";
    Object.keys(vars || {}).forEach(function (n) { v = v.split("{" + n + "}").join(vars[n]); });
    return v;
  }
  if (!invoke || !$("atualizacao")) return;
  var texto = $("atualizacao-texto"), notas = $("atualizacao-notas"), aviso = $("atualizacao-aviso");
  var agora = $("atualizacao-agora"), depois = $("atualizacao-depois"), procurar = $("atualizacao-procurar");
  var espera = null;

  function mostrar(v) {
    $("atualizacao-titulo").textContent = t("atualizacao.titulo");
    agora.textContent = t("atualizacao.agora");
    depois.textContent = t("atualizacao.maisTarde");
    var perguntar = v.estado === "perguntar";
    agora.hidden = depois.hidden = !perguntar;
    agora.disabled = false;
    var aProcurar = v.procura === "a_procurar";
    procurar.textContent = t("atualizacao.procurar");
    procurar.hidden = !v.configurada || !(v.estado === "nada" || v.estado === "adiada");
    procurar.disabled = aProcurar;
    notas.hidden = !perguntar || !v.notas;
    notas.textContent = perguntar ? v.notas : "";
    aviso.hidden = !(perguntar && v.seguranca);
    aviso.textContent = t("atualizacao.seguranca");
    var s;
    if (!v.configurada) s = t("atualizacao.porConfigurar");
    else if (v.estado === "a_instalar") s = t("atualizacao.aInstalar");
    else if (v.estado === "jogo") s = t("atualizacao.jogo");
    else if (v.estado === "adiada") s = t("atualizacao.adiada", { versao: v.versao });
    else if (perguntar) s = t("atualizacao.nova", { versao: v.versao });
    else if (aProcurar) s = t("atualizacao.aProcurar");
    else if (v.procura === "falhou") s = t("atualizacao.semResposta");
    else if (v.procura !== "feita") s = t("atualizacao.porProcurar", { versao: v.atual });
    else s = t("atualizacao.emDia", { versao: v.atual });
    if (v.falhou) s = t("atualizacao.falhou") + " " + s;
    // O cartão é lido em voz alta (aria-live) quando muda: só se escreve o que mudou.
    if (texto.textContent !== s) texto.textContent = s;
    // A procura acaba em segundos: não esperar pelos 5 s do costume.
    clearTimeout(espera);
    if (aProcurar) espera = setTimeout(refresh, 700);
  }
  function refresh() { invoke("atualizacao_estado").then(mostrar).catch(function () {}); }
  agora.addEventListener("click", function () {
    agora.disabled = true;
    invoke("atualizar_agora").then(mostrar).catch(refresh);
  });
  depois.addEventListener("click", function () {
    invoke("atualizacao_mais_tarde").then(mostrar).catch(function () {});
  });
  procurar.addEventListener("click", function () {
    procurar.disabled = true;
    invoke("procurar_atualizacoes").then(mostrar).catch(refresh);
  });
  refresh();
  setInterval(refresh, 5000);
})();
