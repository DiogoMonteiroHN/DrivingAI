// Cartão "Sobre": nome, versão (a do tauri.conf.json, dada pela app), ligação para o site e os
// avisos de terceiros. A lista das licenças vem da app (gerada no build a partir do
// `cargo metadata`); só se pede quando o piloto abre "Licenças do software incluído", e o texto
// de cada licença só quando abre esse componente. Só textContent (sem HTML).
(function () {
  "use strict";
  var invoke = window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke;
  var $ = function (id) { return document.getElementById(id); };
  var TEXTOS = window.LM_TEXTOS || {};
  if (!$("sobre")) return;
  function lingua() { return document.documentElement.lang || "pt-PT"; }
  /** Texto na língua da janela (se faltar, PT-PT), com `{x}` trocados por `vars.x`. */
  function t(k, vars) {
    var l = TEXTOS[lingua()], v = l && l[k];
    if (!v) v = (TEXTOS["pt-PT"] && TEXTOS["pt-PT"][k]) || "";
    Object.keys(vars || {}).forEach(function (n) { v = v.split("{" + n + "}").join(vars[n]); });
    return v;
  }

  var info = null, lista = null, aCarregar = false, erro = false;

  function desenhar() {
    $("sobre-versao").textContent = info ? t("sobre.versao", { versao: info.versao }) : "";
    $("sobre-endereco").textContent = info ? info.site : "";
    var site = info ? info.site : "lapsmate.com";
    $("sobre-osm").textContent = t("sobre.osm", { endereco: site + "/dados/pistas-osm.json" });
    var nota = $("sobre-licencas-nota");
    if (lista) nota.textContent = t("sobre.licencasNota", { n: String(lista.length) });
    else if (erro) nota.textContent = t("sobre.erro");
    else nota.textContent = aCarregar ? t("sobre.aCarregar") : "";
    // Linhas já desenhadas: só os textos que dependem da língua.
    Array.prototype.forEach.call(document.querySelectorAll("#sobre-lista [data-sem-texto]"), function (el) {
      el.textContent = t("sobre.semTexto");
    });
    Array.prototype.forEach.call(document.querySelectorAll("#sobre-lista [data-autores]"), function (el) {
      el.textContent = t("sobre.autores", { autores: el.getAttribute("data-autores") });
    });
  }

  function linha(p) {
    var li = document.createElement("li");
    var d = document.createElement("details");
    var s = document.createElement("summary");
    // Nomes, versões e licenças (SPDX) ficam como o pacote os declara, em todas as línguas.
    s.textContent = p.nome + " " + p.versao + (p.licenca ? " — " + p.licenca : "");
    d.appendChild(s);
    var corpo = document.createElement("div");
    d.appendChild(corpo);
    var carregado = false;
    d.addEventListener("toggle", function () {
      if (!d.open || carregado) return;
      carregado = true;
      if (p.autores && p.autores.length) {
        var a = document.createElement("p");
        a.className = "muted";
        a.setAttribute("data-autores", p.autores.join(", "));
        a.textContent = t("sobre.autores", { autores: p.autores.join(", ") });
        corpo.appendChild(a);
      }
      if (!p.textos.length) {
        var sem = document.createElement("p");
        sem.className = "muted";
        sem.setAttribute("data-sem-texto", "");
        sem.textContent = t("sobre.semTexto");
        corpo.appendChild(sem);
      }
      if (p.repositorio) {
        var r = document.createElement("p");
        r.className = "muted";
        r.textContent = p.repositorio;
        corpo.appendChild(r);
      }
      p.textos.forEach(function (i) {
        var pre = document.createElement("pre");
        pre.textContent = t("sobre.aCarregar");
        corpo.appendChild(pre);
        invoke("licenca_texto", { i: i })
          .then(function (txt) { pre.textContent = txt; })
          .catch(function () {
            // Fechar e voltar a abrir tenta de novo.
            pre.textContent = t("sobre.erro");
            carregado = false;
            corpo.textContent = "";
          });
      });
    });
    li.appendChild(d);
    return li;
  }

  function carregarLista() {
    if (lista || aCarregar || !invoke) return;
    aCarregar = true; erro = false; desenhar();
    invoke("licencas_lista").then(function (l) {
      lista = l;
      var ul = $("sobre-lista");
      l.forEach(function (p) { ul.appendChild(linha(p)); });
    }).catch(function () { erro = true; }).then(function () { aCarregar = false; desenhar(); });
  }

  desenhar();
  // A língua pode mudar na janela.
  new MutationObserver(desenhar).observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });
  if (!invoke) { $("sobre-site").disabled = true; return; }
  invoke("sobre").then(function (v) { info = v; desenhar(); }).catch(function () {});
  $("sobre-licencas").addEventListener("toggle", function () {
    if ($("sobre-licencas").open) carregarLista();
  });
  $("sobre-site").addEventListener("click", function () {
    invoke("abrir_site", { lingua: lingua() }).catch(function () {});
  });
})();
