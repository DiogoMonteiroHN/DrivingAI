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
  var map = null, mapv = -1, loading = false;

  function loadMap(v) {
    if (loading) return;
    loading = true;
    fetch("map" + location.search, { cache: "no-store" })
      .then(function (r) { return r.json(); })
      .then(function (m) { map = m; mapv = v; })
      .catch(function () {})
      .then(function () { loading = false; });
  }

  function drawMap(s) {
    var c = $("map"), g = fit(c);
    g.clearRect(0, 0, c.width, c.height);
    if (!map || !map.pts || map.pts.length < 2) {
      g.fillStyle = css("--t3"); g.font = "14px Inter, sans-serif";
      g.fillText("O mapa aparece depois da primeira volta completa.", 12, 24);
      return;
    }
    var minx = Infinity, maxx = -Infinity, minz = Infinity, maxz = -Infinity;
    map.pts.forEach(function (p) {
      if (p[0] < minx) minx = p[0]; if (p[0] > maxx) maxx = p[0];
      if (p[1] < minz) minz = p[1]; if (p[1] > maxz) maxz = p[1];
    });
    var pad = 24, sc = Math.min((c.width - 2 * pad) / (maxx - minx || 1), (c.height - 2 * pad) / (maxz - minz || 1));
    var ox = (c.width - (maxx - minx) * sc) / 2, oz = (c.height - (maxz - minz) * sc) / 2;
    var X = function (x) { return ox + (x - minx) * sc; };
    var Z = function (z) { return oz + (z - minz) * sc; };
    g.lineJoin = "round"; g.lineCap = "round";
    g.strokeStyle = css("--off"); g.lineWidth = 12; g.beginPath();
    map.pts.forEach(function (p, i) { if (i) g.lineTo(X(p[0]), Z(p[1])); else g.moveTo(X(p[0]), Z(p[1])); });
    g.closePath(); g.stroke();
    g.strokeStyle = css("--t3"); g.lineWidth = 2; g.stroke();
    (map.corners || []).forEach(function (k) {
      g.fillStyle = css("--sf"); g.strokeStyle = css("--t3"); g.lineWidth = 1;
      g.fillRect(X(k[1]) - 11, Z(k[2]) - 11, 22, 22); g.strokeRect(X(k[1]) - 11, Z(k[2]) - 11, 22, 22);
      g.fillStyle = css("--tx"); g.font = "600 13px Inter, sans-serif"; g.textAlign = "center"; g.textBaseline = "middle";
      g.fillText(String(k[0]), X(k[1]), Z(k[2]));
    });
    if (s.x != null && s.z != null) {
      g.fillStyle = css("--tx"); g.beginPath(); g.arc(X(s.x), Z(s.z), 7, 0, 7); g.fill();
      g.strokeStyle = css("--bg"); g.lineWidth = 3; g.stroke();
    }
  }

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

    if (s.mapv !== mapv) loadMap(s.mapv);
    drawMap(s);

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
