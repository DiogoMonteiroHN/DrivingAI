// Ecrã ao vivo: recebe ~25 atualizações/s e desenha no máximo uma vez por imagem do ecrã.
// Sem bibliotecas, sem animações CSS; Canvas 2D no CPU (sem placa gráfica, que é do jogo).
// O traçado da pista é desenhado uma vez (por mapa, tamanho e tema) e depois só copiado.
// Com o separador escondido não desenha nada.
(function () {
  "use strict";
  // ---- Língua: a do <html lang> (o agente põe a da voz); textos em textos.js, gerado a
  // partir de docs/localizacao/textos-app.md. Sem tradução, fica o texto em PT-PT.
  var LM = window.LM_AO_VIVO || {};
  var TX = LM[document.documentElement.lang] || LM["pt-PT"] || {};
  function T(k, pt) { return TX[k] || pt; }
  Array.prototype.forEach.call(document.querySelectorAll("[data-t]"), function (el) {
    el.textContent = T(el.getAttribute("data-t"), el.textContent);
  });
  Array.prototype.forEach.call(document.querySelectorAll("[data-ta]"), function (el) {
    el.setAttribute("aria-label", T(el.getAttribute("data-ta"), el.getAttribute("aria-label")));
  });
  var root = document.documentElement;
  var $ = function (id) { return document.getElementById(id); };

  // Cores lidas uma vez (e de novo ao mudar de tema), em vez de a cada imagem.
  var C = {};
  function readColors() {
    var st = getComputedStyle(root);
    ["--bg", "--sf", "--tx", "--t3", "--pu", "--gr", "--ye", "--re", "--off"].forEach(function (n) {
      C[n] = st.getPropertyValue(n).trim();
    });
  }
  if (localStorage.getItem("lm-tema") === "claro") root.classList.add("light");
  readColors();
  $("theme").addEventListener("click", function () {
    root.classList.toggle("light");
    localStorage.setItem("lm-tema", root.classList.contains("light") ? "claro" : "escuro");
    readColors();
    track = null;
    schedule();
  });

  // Contextos 2D criados uma vez; `willReadFrequently` obriga o Chrome/Edge a desenhar no CPU.
  var ctxs = {};
  function fit(c) {
    var w = c.clientWidth, h = c.clientHeight;
    if (w > 0 && c.width !== w) c.width = w;
    // A altura é a da página (o mapa encolhe numa janela baixa): sem isto ficava esticado.
    if (h > 0 && c.height !== h) c.height = h;
    if (!ctxs[c.id]) ctxs[c.id] = c.getContext("2d", { willReadFrequently: true });
    return ctxs[c.id];
  }

  // ---- Mapa da pista -------------------------------------------------------
  var map = null, mapv = -1, loading = false, retryAt = 0, retryMs = 2000;
  var track = null; // { canvas, w, h, X, Z } com o traçado já desenhado

  function loadMap(v) {
    var now = Date.now();
    if (loading || now < retryAt) return;
    loading = true;
    fetch("map" + location.search, { cache: "no-store" })
      .then(function (r) { if (!r.ok) throw new Error(r.status); return r.json(); })
      .then(function (m) { map = m; mapv = v; track = null; retryMs = 2000; schedule(); })
      .catch(function () {
        // Sem martelar o agente: espera cada vez mais (até 30 s) antes de tentar de novo.
        retryAt = Date.now() + retryMs;
        retryMs = Math.min(retryMs * 2, 30000);
      })
      .then(function () { loading = false; });
  }

  // Onde pôr o número de uma curva: em cima dela ou, se já lá estiver outro (a 1 e a 2 podem
  // estar a 30 m), no sítio livre mais perto à volta, sem sair do quadro.
  function lugar(x, y, postas, w, h) {
    var livre = function (a, b) {
      return a >= 12 && b >= 12 && a <= w - 12 && b <= h - 12 &&
        postas.every(function (p) { return Math.abs(p[0] - a) >= 24 || Math.abs(p[1] - b) >= 24; });
    };
    if (livre(x, y)) return [x, y];
    for (var r = 26; r <= 78; r += 13) {
      for (var i = 0; i < 16; i++) {
        var a = x + r * Math.cos(i * Math.PI / 8), b = y + r * Math.sin(i * Math.PI / 8);
        if (livre(a, b)) return [a, b];
      }
    }
    return [x, y];
  }

  function buildTrack(w, h) {
    var off = document.createElement("canvas");
    off.width = w; off.height = h;
    var g = off.getContext("2d", { willReadFrequently: true });
    var minx = Infinity, maxx = -Infinity, minz = Infinity, maxz = -Infinity;
    // Traçado real (OpenStreetMap), já nas coordenadas do jogo: o agente alinhou-o com o
    // contorno da volta de referência. Entra nas contas do tamanho, como o do jogo.
    var real = Array.isArray(map.real) && map.real.length >= 10 ? map.real : null;
    (real ? map.pts.concat(real) : map.pts).forEach(function (p) {
      if (p[0] < minx) minx = p[0]; if (p[0] > maxx) maxx = p[0];
      if (p[1] < minz) minz = p[1]; if (p[1] > maxz) maxz = p[1];
    });
    var pad = 24, sc = Math.min((w - 2 * pad) / (maxx - minx || 1), (h - 2 * pad) / (maxz - minz || 1));
    var ox = (w - (maxx - minx) * sc) / 2, oz = (h - (maxz - minz) * sc) / 2;
    var X = function (x) { return ox + (x - minx) * sc; };
    var Z = function (z) { return oz + (z - minz) * sc; };
    g.lineJoin = "round"; g.lineCap = "round";
    var path = function (pts) {
      g.beginPath();
      pts.forEach(function (p, i) { if (i) g.lineTo(X(p[0]), Z(p[1])); else g.moveTo(X(p[0]), Z(p[1])); });
      g.closePath();
    };
    // Faixa larga: o traçado real, se houver; senão o do jogo (como antes). Linha fina: o jogo.
    g.strokeStyle = C["--off"]; g.lineWidth = 12; path(real || map.pts); g.stroke();
    if (real) path(map.pts);
    g.strokeStyle = C["--t3"]; g.lineWidth = 2; g.stroke();
    g.font = "600 13px Inter, sans-serif"; g.textAlign = "center"; g.textBaseline = "middle";
    var postas = [];
    (map.corners || []).forEach(function (k) {
      var x = X(k[1]), y = Z(k[2]), q = lugar(x, y, postas, w, h);
      postas.push(q);
      g.fillStyle = C["--sf"]; g.strokeStyle = C["--t3"]; g.lineWidth = 1;
      if (q[0] !== x || q[1] !== y) { g.beginPath(); g.moveTo(x, y); g.lineTo(q[0], q[1]); g.stroke(); }
      g.fillRect(q[0] - 11, q[1] - 11, 22, 22); g.strokeRect(q[0] - 11, q[1] - 11, 22, 22);
      g.fillStyle = C["--tx"];
      g.fillText(String(k[0]), q[0], q[1]);
    });
    return { canvas: off, w: w, h: h, X: X, Z: Z };
  }

  function drawMap(s) {
    var c = $("map"), g = fit(c);
    // Atribuição do OpenStreetMap (ODbL) sempre que o traçado real aparece.
    var osm = $("osm"), comReal = !!(map && Array.isArray(map.real) && map.real.length >= 10);
    if (osm.hidden === comReal) osm.hidden = !comReal;
    g.clearRect(0, 0, c.width, c.height);
    if (!map || !map.pts || map.pts.length < 2) {
      g.fillStyle = C["--t3"]; g.font = "14px Inter, sans-serif"; g.textAlign = "left"; g.textBaseline = "alphabetic";
      g.fillText(T("mapaVazio", "O mapa aparece depois da primeira volta completa."), 12, 24);
      return;
    }
    if (!track || track.w !== c.width || track.h !== c.height) track = buildTrack(c.width, c.height);
    g.drawImage(track.canvas, 0, 0);
    if (s.x != null && s.z != null) {
      g.fillStyle = C["--tx"]; g.beginPath(); g.arc(track.X(s.x), track.Z(s.z), 7, 0, 7); g.fill();
      g.strokeStyle = C["--bg"]; g.lineWidth = 3; g.stroke();
    }
  }

  // ---- Resto do ecrã -------------------------------------------------------
  function fmt(ms) {
    if (ms == null) return "—";
    var m = Math.floor(ms / 60000), s = (ms % 60000) / 1000;
    return m + ":" + (s < 10 ? "0" : "") + s.toFixed(3);
  }
  function bar(id, v, color) {
    var c = $(id), g = fit(c);
    g.fillStyle = C["--off"]; g.fillRect(0, 0, c.width, c.height);
    g.fillStyle = color; g.fillRect(0, 0, c.width * Math.max(0, Math.min(1, v || 0)), c.height);
  }
  function text(id, v) {
    var el = $(id), t = String(v);
    if (el.textContent !== t) el.textContent = t;
  }

  // ---- Equipa virtual (painel "Ver equipa", fechado por defeito) ------------
  // Os nomes estão aqui; o agente manda só o id, o estado e a última observação.
  var TEAM = [
    ["performance", "Performance"], ["spotter", "Spotter"], ["diretor", "Diretor desportivo"],
    ["pneus", "Pneus"], ["energia", "Energia"], ["estratega", "Estratega"],
    ["meteorologia", "Meteorologia"], ["setup", "Setup"], ["sistemas", "Sistemas"]
  ];
  var teamEl = $("team"), teamRows = {};
  (function () {
    var ul = $("teamlist");
    TEAM.forEach(function (t) {
      var li = document.createElement("li"), dot = document.createElement("span"),
        who = document.createElement("span"), obs = document.createElement("span");
      dot.className = "dot"; who.className = "who"; obs.className = "obs";
      who.textContent = T("equipa." + t[0], t[1]); obs.textContent = T("equipa.semObs", "Sem observações");
      li.className = "i"; li.appendChild(dot); li.appendChild(who); li.appendChild(obs);
      ul.appendChild(li);
      teamRows[t[0]] = { li: li, obs: obs };
    });
  })();
  teamEl.addEventListener("toggle", schedule);
  function drawTeam(list) {
    // Fechado, não se mexe em nada.
    if (!teamEl.open) return;
    var seen = {};
    (Array.isArray(list) ? list : []).forEach(function (t) {
      var r = Array.isArray(t) && teamRows[t[0]];
      if (!r) return;
      seen[t[0]] = true;
      var st = t[1] === "a" ? "a" : "o";
      if (r.li.className !== st) r.li.className = st;
      var txt = String(t[2] || "") + (t[3] ? "" : " · " + T("equipa.naoDito", "não dito"));
      if (r.obs.textContent !== txt) r.obs.textContent = txt;
      if (r.obs.title !== txt) r.obs.title = txt;
    });
    TEAM.forEach(function (t) {
      if (seen[t[0]]) return;
      var r = teamRows[t[0]];
      if (r.li.className !== "i") r.li.className = "i";
      var sem = T("equipa.semObs", "Sem observações");
      if (r.obs.textContent !== sem) r.obs.textContent = sem;
      if (r.obs.title) r.obs.title = "";
    });
  }

  var trace = [];
  function draw(s) {
    text("lap", s.lap || "—");
    text("t", fmt(s.t));
    var d = $("d");
    text("d", (s.d > 0 ? "+" : s.d < 0 ? "−" : "") + (Math.abs(s.d || 0) / 1000).toFixed(3));
    var cls = "n big " + (s.d < 0 ? "good" : s.d > 0 ? "bad" : "");
    if (d.className !== cls) d.className = cls;
    text("target", fmt(s.target));
    text("ideal", fmt(s.ideal));
    // O agente manda o nome do modo em PT-PT: aqui mostra-se na língua do ecrã.
    text("mode", s.mode ? T("modo:" + s.mode, s.mode) : "—");
    text("v", s.v == null ? "—" : Math.round(s.v));
    text("g", s.g === 0 ? "N" : s.g < 0 ? "R" : s.g);
    text("radio", s.ptt ? T("aOuvir", "🎙 A ouvir-te…") : (s.radio || ""));
    drawTeam(s.team);

    var ms = $("ms"), g1 = fit(ms), n = (s.ms || "").length;
    var col = { p: C["--pu"], g: C["--gr"], y: C["--ye"], n: C["--off"] };
    g1.clearRect(0, 0, ms.width, ms.height);
    for (var i = 0; i < n; i++) {
      g1.fillStyle = col[s.ms[i]] || col.n;
      g1.fillRect(i * ms.width / n + 1, 0, ms.width / n - 2, ms.height);
    }
    bar("thr", s.thr, C["--gr"]);
    bar("brk", s.brk, C["--re"]);

    if (s.mapv !== mapv) loadMap(s.mapv);
    drawMap(s);

    var c = $("trace"), g = fit(c);
    g.clearRect(0, 0, c.width, c.height);
    g.strokeStyle = C["--tx"]; g.lineWidth = 2; g.beginPath();
    var started = false;
    for (var k = 0; k < trace.length; k++) {
      if (trace[k] == null) { started = false; continue; }
      var x = k * c.width / 149, y = c.height - (trace[k] / 350) * c.height;
      if (started) g.lineTo(x, y); else { g.moveTo(x, y); started = true; }
    }
    g.stroke();
  }

  // Guarda só o último instante e desenha uma vez por imagem; escondido, não desenha.
  var latest = null, pending = false;
  function schedule() {
    if (pending || !latest || document.hidden) return;
    pending = true;
    requestAnimationFrame(function () {
      pending = false;
      if (latest && !document.hidden) draw(latest);
    });
  }
  document.addEventListener("visibilitychange", schedule);
  window.addEventListener("resize", function () { track = null; schedule(); });

  // ---- Avisos (evento "aviso", só quando mudam): porque é que o engenheiro ainda não ouve o
  // piloto, e o jogo a enviar num formato que o LapsMate não lê. O agente manda o id e os números.
  var ligado = false, formatoErrado = "";
  function mostraLigado() {
    if (!ligado) return;
    text("state", formatoErrado ? T("aviso." + formatoErrado, "Jogo no formato errado") : T("ligado", "ligado ao agente"));
  }
  function avisos(json) {
    var a = {}, frases = [];
    try { a = JSON.parse(json) || {}; } catch (err) { /* ignora dados estragados */ }
    if (a.formato) {
      frases.push(T("aviso." + a.formato.id, "")
        .replace("{formato}", String(a.formato.formato)).replace("{jogo}", String(a.formato.jogo)));
    }
    if (a.ouvido) {
      frases.push(T("aviso.ouvido." + a.ouvido.id, "")
        .replace("{falta}", String(a.ouvido.falta)).replace("{mb}", String(a.ouvido.mb)));
    }
    // O "%" não passa sozinho para a linha de baixo.
    text("aviso", frases.join(" ").replace(" %", "\u00a0%"));
    $("aviso").hidden = !frases.length;
    formatoErrado = a.formato ? a.formato.curto : "";
    mostraLigado();
  }

  // ---- Ligação ao agente ---------------------------------------------------
  var es = null, waitMs = 2000;
  function connect() {
    es = new EventSource("events" + location.search);
    es.onopen = function () { waitMs = 2000; ligado = true; mostraLigado(); };
    // Pneus e condições (painel.js): vêm à parte, só quando mudam.
    var painel = window.LM_PAINEL || function () {};
    es.addEventListener("painel", function (e) { painel(e.data); });
    es.addEventListener("aviso", function (e) { avisos(e.data); });
    es.onerror = function () {
      ligado = false;
      painel("{}"); // sem agente, nada de valores velhos
      avisos("{}");
      if (es.readyState === EventSource.CLOSED) {
        // O browser desiste sozinho quando o agente recusa (ecrãs a mais, código, agente
        // fechado): tenta de novo, cada vez mais devagar.
        text("state", T("semLigacao", "sem ligação ao agente — nova tentativa em {s} s").replace("{s}", String(Math.round(waitMs / 1000))));
        es.close();
        setTimeout(connect, waitMs);
        waitMs = Math.min(waitMs * 2, 30000);
      } else {
        text("state", T("aTentar", "sem ligação — a tentar de novo…"));
      }
    };
    es.onmessage = function (e) {
      var s;
      try { s = JSON.parse(e.data); } catch (err) { return; /* ignora dados estragados */ }
      // A linha da velocidade guarda tudo, mesmo escondido, para não ter buracos.
      trace.push(s.v == null ? null : s.v);
      if (trace.length > 150) trace.shift();
      latest = s;
      schedule();
    };
  }
  connect();
})();
