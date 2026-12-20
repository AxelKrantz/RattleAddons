// Search over window.RATTLEDOC_INDEX (search-index.js), and line ranges on source pages.
(function () {
  var root = document.body.dataset.root || "";
  var input = document.getElementById("search");
  var box = document.getElementById("results");
  var index = window.RATTLEDOC_INDEX || [];

  function esc(s) {
    return s.replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; });
  }

  // Exact name first, then name prefix, then path substring, then summary substring.
  function search(q) {
    q = q.toLowerCase();
    var hits = [];
    for (var i = 0; i < index.length; i++) {
      var e = index[i], n = e.n.toLowerCase(), p = e.p.toLowerCase();
      var score = n === q ? 0 : n.indexOf(q) === 0 ? 1 : p.indexOf(q) >= 0 ? 2 : e.d.toLowerCase().indexOf(q) >= 0 ? 3 : -1;
      if (score >= 0) hits.push([score, p.length, e]);
    }
    hits.sort(function (a, b) { return a[0] - b[0] || a[1] - b[1]; });
    return hits.slice(0, 60).map(function (h) { return h[2]; });
  }

  function show() {
    var q = input.value.trim();
    if (!q) { box.hidden = true; return; }
    var hits = search(q);
    box.innerHTML = hits.length ? hits.map(function (e) {
      return '<a href="' + root + e.u + '"><span class="k">' + esc(e.k) + "</span>" + esc(e.p) +
        '<span class="d">' + esc(e.d) + "</span></a>";
    }).join("") : "<a>No results</a>";
    box.hidden = false;
  }

  if (input) {
    input.addEventListener("input", show);
    input.addEventListener("keydown", function (ev) {
      if (ev.key === "Escape") { input.value = ""; show(); }
      if (ev.key === "Enter") { var a = box.querySelector("a[href]"); if (a) location.href = a.href; }
    });
    document.addEventListener("keydown", function (ev) {
      if (ev.key === "/" && document.activeElement !== input) { ev.preventDefault(); input.focus(); }
    });
  }

  // #L10-L20 on a source page marks those lines.
  function mark() {
    var m = /^#L(\d+)(?:-L(\d+))?$/.exec(location.hash);
    if (!m) return;
    var a = +m[1], b = +(m[2] || m[1]);
    document.querySelectorAll(".line.hl").forEach(function (l) { l.classList.remove("hl"); });
    for (var i = a; i <= b; i++) { var l = document.getElementById("L" + i); if (l) l.classList.add("hl"); }
    var first = document.getElementById("L" + a);
    if (first) first.scrollIntoView();
  }
  window.addEventListener("hashchange", mark);
  mark();
})();
