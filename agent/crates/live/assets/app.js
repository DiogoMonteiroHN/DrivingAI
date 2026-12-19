// Ecrã ao vivo: recebe ~25 atualizações/s e desenha só quando chegam dados novos.
// Sem bibliotecas, sem animações CSS; Canvas 2D simples (funciona sem placa gráfica).
(function () {
  "use strict";
  var root = document.documentElement;
  if (localStorage.getItem("lm-tema") === "claro") root.classList.add("light");
  document.getElementById("theme").addEventListener("click", function () {
    root.classList.toggle("light");
    localStorage.setItem("lm-tema", root.classList.contains("light") ? "claro" : "escuro");
  });

  var $ = function (id) { return document.getElementById(id); };
  var css = function (name) { return getComputedStyle(root).getPropertyValue(name).trim(); };
  var trace = [];

  function fmt(ms) {
    if (ms == null) return "—";
    var m = Math.floor(ms / 60000), s = (ms % 60000) / 1000;
    return m + ":" + (s < 10 ? "0" : "") + s.toFixed(3);
  }
  function fit(c) {
    var w = c.clientWidth;
    if (c.width !== w) c.width = w;
    return c.getContext("2d");
  }
  function bar(id, v, color) {
    var c = $(id), g = fit(c);
    g.fillStyle = css("--off"); g.fillRect(0, 0, c.width, c.height);
    g.fillStyle = color; g.fillRect(0, 0, c.width * Math.max(0, Math.min(1, v || 0)), c.height);
  }
  function draw(s) {
    $("lap").textContent = s.lap || "—";
    $("t").textContent = fmt(s.t);
    var d = $("d");
    d.textContent = (s.d > 0 ? "+" : s.d < 0 ? "−" : "") + (Math.abs(s.d || 0) / 1000).toFixed(3);
    d.className = "n big " + (s.d < 0 ? "good" : s.d > 0 ? "bad" : "");
    $("target").textContent = fmt(s.target);
    $("ideal").textContent = fmt(s.ideal);
    $("v").textContent = s.v == null ? "—" : Math.round(s.v);
    $("g").textContent = s.g === 0 ? "N" : s.g < 0 ? "R" : s.g;
    $("radio").textContent = s.radio || "";

    var ms = $("ms"), g1 = fit(ms), n = (s.ms || "").length;
    var col = { p: css("--pu"), g: css("--gr"), y: css("--ye"), n: css("--off") };
    for (var i = 0; i < n; i++) {
      g1.fillStyle = col[s.ms[i]] || col.n;
      g1.fillRect(i * ms.width / n + 1, 0, ms.width / n - 2, ms.height);
    }
    bar("thr", s.thr, css("--gr"));
    bar("brk", s.brk, css("--re"));

    trace.push(s.v == null ? null : s.v);
    if (trace.length > 150) trace.shift();
    var c = $("trace"), g = fit(c);
    g.clearRect(0, 0, c.width, c.height);
    g.strokeStyle = css("--tx"); g.lineWidth = 2; g.beginPath();
    var started = false;
    for (var k = 0; k < trace.length; k++) {
      if (trace[k] == null) { started = false; continue; }
      var x = k * c.width / 149, y = c.height - (trace[k] / 350) * c.height;
      if (started) g.lineTo(x, y); else { g.moveTo(x, y); started = true; }
    }
    g.stroke();
  }

  var es = new EventSource("events" + location.search);
  es.onopen = function () { $("state").textContent = "ligado ao agente"; };
  es.onerror = function () { $("state").textContent = "sem ligação — a tentar de novo…"; };
  es.onmessage = function (e) {
    try { draw(JSON.parse(e.data)); } catch (err) { /* ignora dados estragados */ }
  };
})();
