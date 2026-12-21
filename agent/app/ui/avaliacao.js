// Cartão da avaliação após 30 dias (passo 4.10): o mesmo pedido do painel do site. Quando é
// altura (decide a conta: avaliacao_por_pedir), mostra [Avaliar no site] [Agora não]. Avalia-se
// no site (estrelas, frase e a autorização à parte); "Agora não" adia 3 dias. Nunca bloqueia
// nada. Numa língua cujos textos ainda não estão traduzidos, não aparece (o painel do site pede).
(function () {
  "use strict";
  var invoke = window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke;
  var $ = function (id) { return document.getElementById(id); };
  var TEXTOS = window.LM_TEXTOS || {};
  var CHAVES = ["avaliacao.titulo", "avaliacao.texto", "avaliacao.avaliar", "avaliacao.agoraNao", "avaliacao.erro"];
  function lingua() { return document.documentElement.lang || "pt-PT"; }
  function traduzido() {
    var l = TEXTOS[lingua()];
    return !!l && CHAVES.every(function (k) { return !!l[k]; });
  }
  if (!invoke || !$("avaliacao")) return;
  var cartao = $("avaliacao"), erro = $("avaliacao-erro");
  var avaliar = $("avaliacao-avaliar"), depois = $("avaliacao-depois");
  // Depois de abrir o site, não se volta a pedir enquanto a app estiver aberta.
  var aberta = false;
  var pedir = false;

  function mostrar() { cartao.hidden = !(pedir && !aberta && traduzido()); }
  function falhou() { erro.textContent = TEXTOS[lingua()]["avaliacao.erro"]; erro.hidden = false; }
  function refresh() {
    // Numa língua sem textos não se mostra: nem se pergunta à conta.
    if (!traduzido()) return;
    invoke("avaliacao_pedir").then(function (v) { pedir = v === true; mostrar(); }).catch(function () {});
  }
  avaliar.addEventListener("click", function () {
    erro.hidden = true;
    avaliar.disabled = true;
    invoke("avaliacao_abrir", { lingua: lingua() })
      .then(function () { aberta = true; mostrar(); })
      .catch(falhou)
      .then(function () { avaliar.disabled = false; });
  });
  depois.addEventListener("click", function () {
    erro.hidden = true;
    depois.disabled = true;
    invoke("avaliacao_adiar")
      // Também se false (sem conta ou perfil): esconde-se na mesma.
      .then(function () { pedir = false; mostrar(); })
      .catch(falhou)
      .then(function () { depois.disabled = false; });
  });
  // A língua pode mudar na janela: volta a ver se há textos nessa língua.
  new MutationObserver(function () { mostrar(); refresh(); }).observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });
  // A conta liga-se uns segundos depois de a app abrir (outra vez ao minuto, se a renovação
  // do token demorar); depois, de 10 em 10 minutos.
  setTimeout(refresh, 10000);
  setTimeout(refresh, 60000);
  setInterval(refresh, 10 * 60 * 1000);
})();
