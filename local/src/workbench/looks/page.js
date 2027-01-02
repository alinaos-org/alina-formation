// Runs in a world of its own beside the page. It sees the same elements, and
// the page's scripts cannot change what it uses.
(() => {
  const clean = (t) => String(t || "").replace(/\s+/g, " ").trim();
  const shown = (el) => {
    if (!el.isConnected) return false;
    const box = el.getBoundingClientRect();
    if (box.width < 1 || box.height < 1) return false;
    if (el.checkVisibility && !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false;
    return true;
  };
  const name = (el) => {
    const by = el.getAttribute("aria-labelledby");
    if (by) {
      const text = clean(by.split(/\s+/).map((id) => document.getElementById(id)?.textContent || "").join(" "));
      if (text) return text;
    }
    const own = clean(el.getAttribute("aria-label"));
    if (own) return own;
    if (/^(INPUT|SELECT|TEXTAREA)$/.test(el.tagName)) {
      if (/^(submit|button|reset)$/.test(el.type)) return clean(el.value) || "Submit";
      const label = el.labels && el.labels[0] ? clean(el.labels[0].innerText) : "";
      return label || clean(el.placeholder) || clean(el.title) || clean(el.name);
    }
    if (el.tagName === "IMG") return clean(el.alt);
    return clean(el.innerText) || clean(el.querySelector("img[alt],svg title")?.alt) || clean(el.title);
  };
  const role = (el) => {
    const said = el.getAttribute("role");
    if (said) return { textbox: "field", searchbox: "field", combobox: "field", img: "picture" }[said] || said;
    const tag = el.tagName;
    if (/^H[1-6]$/.test(tag)) return "heading";
    if (tag === "BUTTON" || tag === "SUMMARY") return "button";
    if (tag === "A" && el.hasAttribute("href")) return "link";
    if (tag === "INPUT") {
      if (/^(submit|button|reset|image)$/.test(el.type)) return "button";
      if (/^(checkbox|radio)$/.test(el.type)) return el.type === "radio" ? "choice" : "checkbox";
      return el.type === "hidden" ? "" : "field";
    }
    if (tag === "SELECT" || tag === "TEXTAREA") return "field";
    if (tag === "IMG" || tag === "SVG" || tag === "svg" || tag === "CANVAS" || tag === "VIDEO") return "picture";
    return "";
  };
  const roles = /^(heading|button|link|field|checkbox|choice|picture|tab|menuitem|switch|dialog|alert|radio)$/;
  const hex = (text) => {
    const n = (text.match(/[\d.]+/g) || []).map(Number);
    if (n.length < 3 || n[3] === 0) return "";
    return n.slice(0, 3).map((v) => Math.round(v).toString(16).padStart(2, "0")).join("");
  };
  const behind = (el) => {
    for (let at = el; at; at = at.parentElement) {
      const fill = hex(getComputedStyle(at).backgroundColor);
      if (fill) return fill;
    }
    return "ffffff";
  };
  const visible = () => clean(document.body ? document.body.innerText : "");
  const find = (on) => {
    if (/^[#.[]/.test(on)) {
      try {
        return [...document.querySelectorAll(on)].find(shown) || null;
      } catch {
        return null;
      }
    }
    const want = clean(on).toLowerCase();
    const named = [...document.querySelectorAll("a,button,input,select,textarea,summary,[role],[onclick],[tabindex],label")].filter(shown);
    const is = (el) => name(el).toLowerCase() === want;
    const has = (el) => name(el).toLowerCase().includes(want);
    const rest = () => [...document.querySelectorAll("body *")].filter((el) => shown(el) && clean(el.innerText).toLowerCase() === want).pop();
    return named.find((el) => el.tagName !== "LABEL" && is(el)) || named.find(is) || rest() || named.find(has) || null;
  };
  return {
    // Finish what moves and hide the blinking cursor before a picture.
    still() {
      for (const a of document.getAnimations ? document.getAnimations() : []) {
        try {
          if (a.effect && a.effect.getComputedTiming().endTime === Infinity) a.cancel();
          else a.finish();
        } catch {}
      }
      if (!document.getElementById("formation-still") && document.head) {
        const style = document.createElement("style");
        style.id = "formation-still";
        style.textContent = "*{caret-color:transparent!important;scroll-behavior:auto!important}";
        document.head.append(style);
      }
      return !document.fonts || document.fonts.status === "loaded";
    },
    extent() {
      scrollTo(0, 0);
      const d = document.documentElement;
      return { width: Math.max(d.scrollWidth, document.body ? document.body.scrollWidth : 0), height: d.scrollHeight, view: d.clientWidth };
    },
    point(on) {
      const el = find(on);
      if (!el) return null;
      el.scrollIntoView({ block: "center", inline: "center" });
      const box = el.getBoundingClientRect();
      return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    },
    fill(on, text) {
      let el = find(on);
      if (el && el.tagName === "LABEL" && el.control) el = el.control;
      if (!el) return "missing";
      el.focus();
      if (el.tagName === "SELECT") {
        const option = [...el.options].find((o) => clean(o.text) === clean(text) || o.value === text);
        if (!option) return "missing";
        el.value = option.value;
        el.dispatchEvent(new Event("input", { bubbles: true }));
        el.dispatchEvent(new Event("change", { bubbles: true }));
        return "done";
      }
      if (typeof el.select === "function") el.select();
      else if (el.isContentEditable) getSelection().selectAllChildren(el);
      else return "unfit";
      return "type";
    },
    sees(text) {
      const want = clean(text).toLowerCase();
      if (visible().toLowerCase().includes(want)) return true;
      return [...document.querySelectorAll("input,textarea,select,img,[aria-label]")].some(
        (el) => shown(el) && (name(el).toLowerCase().includes(want) || clean(el.value).toLowerCase().includes(want)),
      );
    },
    look() {
      const seen = [];
      const add = (el, kind, text) => {
        const box = el.getBoundingClientRect();
        const style = getComputedStyle(el);
        seen.push({
          role: kind,
          text: text.slice(0, 80),
          at: [box.x + scrollX, box.y + scrollY, box.width, box.height].map(Math.round),
          ink: hex(style.color),
          fill: behind(el),
          size: Math.round(parseFloat(style.fontSize)) || 0,
        });
      };
      const walk = (el) => {
        if (seen.length >= 150 || /^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|HEAD)$/.test(el.tagName)) return;
        const kind = role(el);
        if (roles.test(kind) && shown(el)) {
          const text = name(el);
          if (kind !== "dialog" && kind !== "alert") {
            if (text || kind !== "picture") add(el, kind, text);
            return;
          }
          add(el, kind, clean(el.getAttribute("aria-label")));
        } else if (shown(el)) {
          const own = clean([...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.data).join(" "));
          if (own) add(el, "text", own);
        }
        for (const child of el.children) walk(child);
        if (el.shadowRoot) for (const child of el.shadowRoot.children) walk(child);
      };
      if (document.body) walk(document.body);
      return { title: clean(document.title).slice(0, 120), seen };
    },
  };
})()
