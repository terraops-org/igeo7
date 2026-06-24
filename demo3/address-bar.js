import { getBitLayout } from "./bit-layout.js";
import { hexId } from "../demo/dggs.js";

export function createAddressBar(containerId, { onNavigate }) {
  const root = document.getElementById(containerId);
  const crumbEl = document.getElementById("breadcrumb");
  const stripEl = document.getElementById("bitstrip");

  function update(id) {
    root.classList.add("on");
    const base = id.slice(0, 2);
    const dirs = id.slice(2).split("");

    // Breadcrumb: parent arrow + base + each direction digit, clickable.
    crumbEl.innerHTML = "";
    const up = document.createElement("button");
    up.textContent = "↑";
    up.title = "Parent cell";
    up.disabled = dirs.length === 0;
    up.addEventListener("click", () => onNavigate(id.slice(0, id.length - 1)));
    crumbEl.appendChild(up);
    const crumbs = [{ label: base, idLen: 2 }, ...dirs.map((d, i) => ({ label: d, idLen: 3 + i }))];
    crumbs.forEach((c, i) => {
      if (i > 0) {
        const s = document.createElement("span");
        s.className = "sep";
        s.textContent = "›";
        crumbEl.appendChild(s);
      }
      const btn = document.createElement("button");
      btn.textContent = c.label;
      if (i === crumbs.length - 1) btn.className = "cur";
      btn.addEventListener("click", () => onNavigate(id.slice(0, c.idLen)));
      crumbEl.appendChild(btn);
    });

    // 64-bit strip from the authoritative hex.
    const { segments } = getBitLayout(hexId(id));
    stripEl.innerHTML = "";
    for (const seg of segments) {
      const wrap = document.createElement("div");
      wrap.className = `seg ${seg.type}`;
      wrap.title = `${seg.label || "unused"}: ${seg.value} (${seg.bits})`;
      const b = document.createElement("div");
      b.className = "b";
      b.textContent = seg.bits;
      const l = document.createElement("div");
      l.className = "l";
      l.textContent = seg.label;
      wrap.appendChild(b);
      wrap.appendChild(l);
      stripEl.appendChild(wrap);
    }
  }

  function clear() {
    root.classList.remove("on");
    crumbEl.innerHTML = "";
    stripEl.innerHTML = "";
  }

  return { update, clear };
}
