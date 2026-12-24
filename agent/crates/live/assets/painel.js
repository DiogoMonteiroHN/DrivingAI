// Painel "Pneus e condições" do ecrã ao vivo. O agente manda-o à parte do resto, no máximo
// duas vezes por segundo e só quando muda. Aqui só se mexe no que mudou; o que o jogo não diz
// fica escondido ou com "—". Com o separador escondido não desenha nada.
(function () {
  "use strict";
  var lang = document.documentElement.lang;
  var LM = window.LM_AO_VIVO || {}, TX = LM[lang] || LM["pt-PT"] || {};
  var $ = function (id) { return document.getElementById(id); };
  function T(k) { return TX["painel." + k] || ""; }
  function num(v) { return typeof v === "number" && isFinite(v); }
  // Decimais com vírgula, menos em inglês; espaço antes do % em Portugal e em Espanha.
  function dec(v, casas) {
    var t = Math.abs(v).toFixed(casas);
    if (lang !== "en-GB") t = t.replace(".", ",");
    return (v < 0 && Number(Math.abs(v).toFixed(casas)) !== 0 ? "−" : "") + t;
  }
  function pct(v) { return Math.round(v) + (lang === "pt-BR" || lang === "en-GB" ? "%" : "\u00a0%"); }
  function graus(v) { return dec(v, 0) + "\u00a0°C"; }
  function sinal(v, casas) { return (Number(v.toFixed(casas)) > 0 ? "+" : "") + dec(v, casas); }

  function texto(el, t) { if (el.textContent !== t) el.textContent = t; }
  function ver(el, sim) { if (el.hidden === !!sim) el.hidden = !sim; }
  function classe(el, c) { if (el.className !== c) el.className = c; }
  // Escreve o texto e mostra, ou esconde se não houver.
  function linha(el, t) { ver(el, t); if (t) texto(el, t); }

  var CEU = ["limpo", "poucasNuvens", "nublado", "chuvaFraca", "chuvaForte", "tempestade"];
  var ERS = ["nenhum", "medio", "voltaRapida", "boost"];
  function ceu(c) { return num(c) && CEU[c] ? T("ceu." + CEU[c]) : ""; }

  function pneus(p, cr) {
    ver($("pnl-pneus"), p);
    if (!p) return;
    var nome = p.comp ? T("composto." + p.comp) : "";
    texto($("pnl-comp"), nome ? nome + (num(p.c) ? " · C" + p.c : "") : "—");
    linha($("pnl-voltas"), num(p.voltas) ? (p.voltas === 1 ? T("volta") : T("voltas").replace("{n}", p.voltas)) : "");
    classe($("pnl-frios"), p.frios ? "aviso frio" : "aviso frio apagado");
    var rodas = Array.isArray(p.rodas) ? p.rodas : [];
    for (var i = 0; i < 4; i++) {
      var r = rodas[i] || {}, q = !!r.quente, g = !!r.gasto && !cr;
      texto($("pnl-d" + i), num(r.desg) ? pct(r.desg) : "—");
      texto($("pnl-i" + i), num(r.int) ? graus(r.int) : "—");
      // O aviso toma o lugar da legenda do número: nada muda de sítio.
      classe($("pnl-r" + i), "roda" + (g ? " gasto" : "") + (q ? " quente" : ""));
      linha($("pnl-s" + i), num(r.sup) ? T("superficie") + " " + graus(r.sup) : "");
      linha($("pnl-p" + i), num(r.psi) ? dec(r.psi, 1) + "\u00a0psi" : "");
    }
  }

  // Lista curta: reaproveita as linhas que já lá estão.
  function lista(ul, itens) {
    while (ul.children.length > itens.length) ul.removeChild(ul.lastChild);
    itens.forEach(function (it, i) {
      var li = ul.children[i];
      if (!li) {
        li = document.createElement("li");
        for (var k = 0; k < 3; k++) li.appendChild(document.createElement("span"));
        li.children[0].className = "n q";
        li.children[2].className = "unit";
        ul.appendChild(li);
      }
      for (var j = 0; j < 3; j++) linha(li.children[j], it[j] || "");
    });
  }

  function valor(id, t) {
    var el = $(id);
    ver(el, t);
    if (t) texto(el.firstElementChild, t);
  }

  function tempo(s) {
    var agora = ceu(s.ceu);
    if (!agora) {
      // Outros jogos: dizem se chove e como está a pista, não o céu.
      agora = num(s.chuva) ? T(s.chuva ? "chover" : "semChuva") : "";
      var piso = s.piso ? T("piso." + s.piso) : "";
      if (piso) agora = agora ? agora + " · " + piso : piso.charAt(0).toUpperCase() + piso.slice(1);
    }
    linha($("pnl-ceu"), agora);
    valor("pnl-pista", num(s.pista) ? graus(s.pista) : "");
    valor("pnl-ar", num(s.ar) ? graus(s.ar) : "");
    valor("pnl-vento", num(s.vento) ? s.vento + "\u00a0km/h" : "");
    var pv = s.prev, itens = [];
    if (pv && Array.isArray(pv.muda)) {
      itens = pv.muda.filter(function (m) { return Array.isArray(m) && ceu(m[1]); }).map(function (m) {
        return ["+" + m[0] + "\u00a0min", ceu(m[1]), T("probChuva").replace("{n}", m[2])];
      });
      if (!itens.length && num(pv.ate)) {
        itens = [["", T("semMudancas").replace("{n}", pv.ate), num(pv.chuva) ? T("ateChuva").replace("{n}", pv.chuva) : ""]];
      }
    }
    ver($("pnl-prev"), itens.length);
    lista($("pnl-muda"), itens);
    ver($("pnl-tempo"), agora || num(s.pista) || num(s.ar) || num(s.vento) || itens.length);
  }

  function combustivel(c) {
    ver($("pnl-comb"), c);
    if (!c) return;
    var kg = num(c.kg) ? dec(c.kg, 1) : "";
    if (!num(c.voltas)) {
      // Não se sabe o que as voltas do jogo medem nesta sessão: só os kg.
      texto($("pnl-cv"), kg || "—");
      texto($("pnl-cu"), "kg");
      linha($("pnl-kg"), "");
      return;
    }
    // Em corrida o jogo dá a margem até ao fim (com sinal); nos treinos, o que há no depósito.
    texto($("pnl-cv"), c.margem ? sinal(c.voltas, 1) : dec(c.voltas, 1));
    texto($("pnl-cu"), !c.margem ? T("voltasDeposito") : c.voltas < 0 ? T("voltasFalta") : T("voltasSobra"));
    linha($("pnl-kg"), [c.margem ? T("fimCorrida") : "", kg && kg + "\u00a0kg"].filter(Boolean).join(" · "));
  }

  function bateria(b) {
    ver($("pnl-bat"), b);
    if (!b) return;
    // Sem percentagem (mais energia do que os 4 MJ do regulamento), fica só a energia.
    texto($("pnl-bp"), num(b.pct) ? pct(b.pct) : num(b.mj) ? dec(b.mj, 1) + "\u00a0MJ" : "—");
    texto($("pnl-bm"), [
      num(b.pct) && num(b.mj) ? T("deMj").replace("{n}", dec(b.mj, 1)) : "",
      num(b.modo) && ERS[b.modo] ? T("ers." + ERS[b.modo]) : ""
    ].filter(Boolean).join(" · "));
  }

  function danos(d) {
    var itens = (Array.isArray(d) ? d : []).filter(function (x) {
      return Array.isArray(x) && T("dano." + x[0]);
    }).map(function (x) { return [num(x[1]) ? pct(x[1]) : T("avaria"), T("dano." + x[0])]; });
    ver($("pnl-danos"), itens.length);
    lista($("pnl-dl"), itens);
  }

  function desenhar(s) {
    var ha = Object.keys(s).length > 0;
    ver($("pnl-vazio"), !ha);
    ver($("pnl-corpo"), ha);
    ver($("pnl-cr"), s.cr);
    ver($("pnl-sp"), s.semPneus);
    // "cheio": há pneus e nada a explicar (no ecrã largo, o título deixa de fazer falta).
    classe($("painel"), "painel" + (s.cr ? " cr" : s.pneus ? " cheio" : ""));
    pneus(s.pneus, s.cr);
    tempo(s);
    combustivel(s.comb);
    bateria(s.bat);
    danos(s.danos);
  }

  // O último painel recebido; escondido, desenha-se só ao voltar.
  var ultimo = null;
  function mostrar() {
    if (ultimo === null || document.hidden) return;
    var s = ultimo;
    ultimo = null;
    desenhar(s);
  }
  document.addEventListener("visibilitychange", mostrar);
  window.LM_PAINEL = function (json) {
    var s;
    try { s = JSON.parse(json); } catch (err) { return; /* ignora dados estragados */ }
    if (!s || typeof s !== "object") return;
    ultimo = s;
    mostrar();
  };
})();
