const ASCENT = 10;
const DESCENT = 3;
const CELL = 6;
const ZOOM = 10;
const $ = (id) => document.getElementById(id);

// what we know

/**
 * every baseline glyph by key: {key, variant, codepoint, name, block, cells, drawn, glyph}. `cells` is how many cells ghostty makes
 * room for, `drawn` how many the drawing can cover
 */
const glyphs = new Map();
/** every review entry by key, as last seen in the file */
const entries = new Map();
/** notes that were typed but aren't in the file yet */
const drafts = new Map();
/** when a proposal changed under the page, by key */
const changedAt = new Map();
/** what's on the page by key: {node, card, note, update, enter, leave} */
let views = new Map();
let shown = [];
let selected = null;
let undoStep = null;
const filter = { state: "proposed", group: "", kind: "" };

const STATES = [
  ["proposed", "waiting"],
  ["approved", "approved"],
  ["rejected", "rejected"],
  ["ok", "ok as is"],
  ["none", "unreviewed"],
  ["all", "all"],
];

const KINDS = [
  ["", "everything"],
  ["redraw", "redraws"],
  ["width", "widths only"],
  ["added", "added"],
  ["removed", "removed"],
];

const keyOf = ({ variant, codepoint }) => `${variant ?? ""}/${codepoint}`;
const about = (key) => glyphs.get(key) ?? entries.get(key);
const stateOf = (key) => entries.get(key)?.state ?? "none";
const groupOf = (key) => {
  const { variant, block } = about(key);
  return variant ? `${variant}, ${block}` : block;
};
/**
 * "removed" and "added" speak for themselves. "width" if a proposal changes the advance and keeps the ink, give or take a move sideways. moving
 * the ink without changing the advance is a drawing decision, so it counts as a "redraw"
 */
function kindOf(key) {
  const proposal = entries.get(key)?.proposal ?? "-";
  if (proposal === "-") return null;
  if (proposal === "remove") return "removed";
  if (!glyphs.has(key)) return "added";
  // glyphs are cropped to their ink, so the same ink has the same top, width and rows
  const ink = (text) => text.split(" ").slice(2).join(" ");
  const before = glyphs.get(key).glyph;
  return proposal.split(" ")[0] !== before.split(" ")[0] && ink(proposal) === ink(before) ? "width" : "redraw";
}
const codeOf = (key) => `U+${about(key).codepoint.toString(16).toUpperCase().padStart(4, "0")}`;
const count = (n, what) => `${n.toLocaleString("en")} ${what}${n === 1 ? "" : "s"}`;

/** reads the `advance left top width rows` encoding of the baseline */
function decode(text) {
  const [advance, left, top, , rows] = text.split(" ");
  const pixels = [];
  if (rows !== "-") {
    rows.split(",").forEach((row, r) => {
      const bits = parseInt(row.padEnd(8, "0"), 16);
      for (let x = 0; x < 32; x++) {
        if ((bits >>> (31 - x)) & 1) pixels.push([+left + x, +top - r]);
      }
    });
  }
  return { advance: +advance, pixels };
}

/** null if the proposal is to remove the glyph */
const afterOf = (key) => {
  const { proposal } = entries.get(key);
  return proposal === "remove" ? null : decode(proposal);
};

const beforeOf = (key) => {
  const glyph = glyphs.get(key);
  return glyph ? decode(glyph.glyph) : null;
};

// the bold variant only holds the glyphs that are drawn for it. all others are smeared from the
// regular ones, so for bold that's what a proposal is up against

const isBold = (key) => about(key).variant === "bold";

/** the same as `Glyph::emboldened` */
function smear({ advance, pixels }) {
  const ink = new Map(pixels.flatMap(([x, y]) => [[x, y], [x + 1, y]]).map((pixel) => [String(pixel), pixel]));
  return { advance, pixels: [...ink.values()] };
}

/** null if there's no regular glyph to smear */
function smearOf(codepoint) {
  const key = keyOf({ codepoint });
  const regular = stateOf(key) === "approved" ? afterOf(key) : beforeOf(key);
  return regular && smear(regular);
}

function boldOf(codepoint) {
  const key = keyOf({ variant: "bold", codepoint });
  const drawn = ["proposed", "approved"].includes(stateOf(key)) ? afterOf(key) : beforeOf(key);
  return drawn ?? smearOf(codepoint);
}

// drawing. everything is measured in font pixels, with y growing upwards from the baseline

let colors;
function readColors() {
  const style = getComputedStyle(document.documentElement);
  colors = Object.fromEntries(
    ["paper", "outside", "grid", "ink", "gone", "new", "edge", "baseline", "off"].map((name) => [
      name,
      style.getPropertyValue(`--${name}`).trim(),
    ]),
  );
}

/** the smallest frame around whole lines of text and any ink outside of them */
function frameOf(pens, margin = 0) {
  const frame = { left: 0, right: 0, top: ASCENT, bottom: -DESCENT };
  for (const { glyph, x: penX, y: penY } of pens) {
    frame.right = Math.max(frame.right, penX + glyph.advance);
    frame.bottom = Math.min(frame.bottom, penY - DESCENT);
    for (const [x, y] of glyph.pixels) {
      frame.left = Math.min(frame.left, penX + x);
      frame.right = Math.max(frame.right, penX + x + 1);
      frame.top = Math.max(frame.top, penY + y + 1);
      frame.bottom = Math.min(frame.bottom, penY + y);
    }
  }
  frame.left -= margin;
  frame.right += margin;
  frame.top += margin;
  frame.bottom -= margin;
  return frame;
}

/** the frame of the zoomed view: some glyphs on top of each other, their cells, and some air */
const cellFrame = (glyphs, info) =>
  frameOf([...glyphs, ...glyphs.map((glyph) => ({ advance: cellsBehind(glyph, info) * CELL, pixels: [] }))].map((glyph) => ({ glyph, x: 0, y: 0 })), 1);

/** device pixels per font pixel. always whole, so that glyphs stay sharp at any browser zoom */
const deviceScale = (zoom) => Math.max(1, Math.round(zoom * devicePixelRatio));

function picture(label, className) {
  const canvas = make("canvas", { className, role: "img", ariaLabel: label });
  return {
    canvas,
    show(frame, zoom, paint) {
      const scale = deviceScale(zoom);
      canvas.style.width = `${((frame.right - frame.left) * scale) / devicePixelRatio}px`;
      canvas.style.height = `${((frame.top - frame.bottom) * scale) / devicePixelRatio}px`;
      canvas.width = (frame.right - frame.left) * scale;
      canvas.height = (frame.top - frame.bottom) * scale;
      const context = canvas.getContext("2d");
      const fill = (color, x, y, width, height) => {
        context.fillStyle = color;
        context.fillRect((x - frame.left) * scale, (frame.top - y - height) * scale, width * scale, height * scale);
      };
      paint(fill, 1 / scale, frame);
    },
    /** frees the bitmap without waiting for the canvas to be collected */
    release() {
      canvas.width = canvas.height = 0;
    },
  };
}

const paintText = (pens) => (fill) => {
  for (const { glyph, x: penX, y: penY } of pens) {
    for (const [x, y] of glyph.pixels) fill(colors.ink, penX + x, penY + y, 1, 1);
  }
};

const widthsFor = ({ drawn }) => drawn.map((cells) => cells * CELL);
/** characters that are never drawn can have any advance */
const suits = ({ advance }, info) => !info.drawn.length || widthsFor(info).includes(advance);
/** how many cells to show behind a glyph. one without any still gets one, to show where it ends up */
const cellsBehind = ({ advance }, { cells, drawn }) => (drawn.includes(advance / CELL) ? advance / CELL : cells) || 1;

/** the zoomed view. pixels that `other` doesn't have are drawn in `changed` */
const paintZoomed = (glyph, other, changed, info) => (fill, hair, frame) => {
  const { left, right, top, bottom } = frame;
  const line = Math.max(2 * hair, 0.1);
  const cells = cellsBehind(glyph, info);
  fill(colors.outside, left, bottom, right - left, top - bottom);
  fill(colors.paper, 0, -DESCENT, cells * CELL, ASCENT + DESCENT);
  const has = new Set(other?.pixels.map(String));
  for (const pixel of glyph.pixels) {
    fill(other && !has.has(String(pixel)) ? changed : colors.ink, ...pixel, 1, 1);
  }
  for (let x = left; x <= right; x++) fill(colors.grid, x, bottom, hair, top - bottom);
  for (let y = bottom; y <= top; y++) fill(colors.grid, left, y, right - left, hair);
  for (let cell = 0; cell <= cells; cell++) {
    fill(colors.edge, cell * CELL - line / 2, -DESCENT, line, ASCENT + DESCENT);
  }
  fill(colors.baseline, left, -line / 2, right - left, line);
  if (!suits(glyph, info)) {
    for (let y = bottom; y < top; y += 1) fill(colors.off, glyph.advance - line / 2, y + 0.2, line, 0.6);
  }
};

// neighbours

const TILED = new Set([
  "box drawing",
  "block elements",
  "braille patterns",
  "symbols for legacy computing",
  "symbols for legacy computing supplement",
]);

/** a neighbour in the same weight as the glyph it's for */
const neighbourOf = (key, codepoint) => (isBold(key) ? boldOf(codepoint) : beforeOf(keyOf({ codepoint })));

/** letters of the same script and case, so that a cyrillic letter sits between cyrillic ones */
function siblings(key) {
  const { codepoint, block, cells } = about(key);
  const kind = (codepoint) => {
    const char = String.fromCodePoint(codepoint);
    return /\p{Lu}/u.test(char) ? "upper" : /\p{L}/u.test(char) ? "lower" : null;
  };
  const alike = (step) => {
    const found = [];
    for (let c = codepoint + step; found.length < (cells === 2 ? 1 : 2) && Math.abs(c - codepoint) < 1024; c += step) {
      const glyph = glyphs.get(keyOf({ codepoint: c }));
      if (glyph?.block === block && glyph.cells === cells && kind(c) === kind(codepoint)) {
        const neighbour = neighbourOf(key, c);
        if (neighbour) found.push(neighbour);
      }
    }
    return found;
  };
  return [alike(-1).reverse(), alike(1)];
}

/** where to draw a glyph and its neighbours, each one starting where the last one's advance ends */
function inContext(key, glyph) {
  const { codepoint, block } = about(key);
  if (TILED.has(block)) {
    return [0, 1, 2].flatMap((row) =>
      [0, 1, 2].map((column) => ({ glyph, x: column * glyph.advance, y: -row * (ASCENT + DESCENT) })),
    );
  }
  const char = codepoint >= 0xd800 && codepoint < 0xe000 ? "" : String.fromCodePoint(codepoint);
  const letters = (before, after) => [before, after].map((text) => [...text].map((char) => neighbourOf(key, char.codePointAt(0))));
  let around;
  if (/\p{L}/u.test(char) && !/\p{Script=Latin}/u.test(char)) around = siblings(key);
  else if (/\p{Lu}/u.test(char)) around = letters("HO", "HO");
  else if (/\p{Nd}/u.test(char)) around = letters("10", "10");
  else if (/\p{L}/u.test(char)) around = letters("no", "no");
  else around = letters("an", "oe");
  let x = 0;
  return [...around[0], glyph, ...around[1]].map((glyph) => {
    const pen = { glyph, x, y: 0 };
    x += glyph.advance;
    return pen;
  });
}

// building the page

function make(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  // not every browser reflects these as properties
  if (props.role) node.setAttribute("role", props.role);
  if (props.ariaLabel) node.setAttribute("aria-label", props.ariaLabel);
  node.append(...children);
  return node;
}

/** runs a change that may resize things further up, without moving what's on screen */
function holdingStill(change) {
  let anchor;
  for (let y = $("bar").getBoundingClientRect().bottom; !anchor && y < innerHeight; y += 40) {
    anchor = document.elementFromPoint(innerWidth / 2, y)?.closest("[data-key]");
  }
  const top = anchor?.getBoundingClientRect().top;
  change();
  const shift = anchor ? anchor.getBoundingClientRect().top - top : 0;
  if (shift) scrollBy(0, shift);
}

/** the insides of cards and tiles only exist near the screen. all of them at once take seconds */
const watcher = new IntersectionObserver(
  (changes) => {
    holdingStill(() => {
      for (const { target, isIntersecting, boundingClientRect } of changes) {
        const view = views.get(target.dataset.key);
        if (view?.node !== target) continue;
        if (isIntersecting) view.enter();
        else view.leave(boundingClientRect.height);
      }
    });
  },
  { rootMargin: "800px 0px" },
);

/** a view whose node stays, with a body from `build` that comes and goes: {update, add, remove} */
function lazyView(key, node, card, updateNode, build) {
  let body = null;
  const view = {
    node,
    card,
    get note() {
      return body?.note;
    },
    enter() {
      if (body) return;
      body = build();
      body.update();
      body.add();
      node.classList.remove("bare");
      node.style.minHeight = "";
    },
    update() {
      updateNode();
      body?.update();
    },
    leave(height) {
      if (!body || node.querySelector(":focus")) return;
      body.remove();
      body = null;
      node.classList.add("bare");
      node.style.minHeight = `${height}px`;
    },
  };
  node.dataset.key = key;
  node.classList.add("bare");
  return view;
}

/** `none` says why there's no glyph on this side, if there isn't */
function sideView(title, none) {
  const zoomed = picture(`${title}, zoomed in`, "zoom");
  const large = picture(`${title}, between neighbours, 4 times the size`);
  const alone = picture(`${title}, real size`);
  const real = picture(`${title}, between neighbours, real size`);
  const pictures = [zoomed, large, alone, real];
  const neighbours = make("div", { className: "context" }, large.canvas, make("div", { className: "real" }, alone.canvas, real.canvas));
  const missing = make("p", { className: "missing", textContent: none });
  const views = make("div", { className: "views" }, zoomed.canvas, neighbours, missing);
  return {
    node: make("section", { className: "side" }, make("h3", { textContent: title }), views),
    /** `frames` are the same on both sides, so that nothing but the glyph moves between them */
    show(key, glyph, other, changed, frames) {
      const info = about(key);
      neighbours.hidden = !glyph;
      missing.hidden = !!glyph;
      if (!glyph) {
        const blank = { advance: widthsFor(info)[0] ?? CELL, pixels: [] };
        zoomed.show(frames.zoomed, ZOOM, paintZoomed(blank, null, null, info));
        return;
      }
      const context = inContext(key, glyph);
      zoomed.show(frames.zoomed, ZOOM, paintZoomed(glyph, other ?? { pixels: [] }, changed, info));
      large.show(frames.context, 4, paintText(context));
      alone.show(frames.alone, 1, paintText([{ glyph, x: 0, y: 0 }]));
      real.show(frames.context, 1, paintText(context));
    },
    release: () => pictures.forEach((picture) => picture.release()),
  };
}

/** what ghostty does with a character, and which advances that leaves */
function roomText({ drawn }) {
  if (!drawn.length) return "ghostty never draws it, so any advance works";
  if (drawn.length > 1) return "ghostty gives it 1 cell, but lets it cover 2 when a space comes after it, so 6 and 12 both work";
  if (!drawn[0]) return "ghostty draws it over the character before it, so it needs exactly 0";
  return `ghostty gives it ${count(drawn[0], "cell")}, so it needs exactly ${drawn[0] * CELL}`;
}

function advanceText(before, after, info) {
  if (!after) return before ? `advance ${before.advance} → none` : "";
  const change = before && before.advance !== after.advance ? `${before.advance} → ${after.advance}` : after.advance;
  return `advance ${change}${suits(after, info) ? "" : ", which doesn't fit"}. ${roomText(info)}`;
}

const times = (n) => ["no rejections", "rejected once", "rejected twice"][n] ?? `rejected ${n} times`;

function cardView(key) {
  const { name, block } = about(key);
  const state = make("span", { className: "state" });
  const node = make(
    "article",
    { className: "card", tabIndex: -1, ariaLabel: `${codeOf(key)} ${name ?? ""}` },
    make(
      "header",
      {},
      make("span", { className: "code", textContent: codeOf(key) }),
      make("span", { className: "name", textContent: name ?? `no name (${block})` }),
      state,
    ),
  );
  node.addEventListener("pointerdown", () => select(key));
  node.addEventListener("focusin", () => select(key));
  const updateNode = () => {
    const entry = entries.get(key);
    const label = { proposed: "waiting", approved: "approved", rejected: "rejected" }[entry.state];
    const kind = { added: "new glyph, ", removed: "removal, " }[kindOf(key)] ?? "";
    state.textContent = `${kind}${label}, ${times(entry.rejections)}`;
    state.dataset.state = entry.state;
    node.classList.toggle("decided", entry.state !== "proposed");
  };
  return lazyView(key, node, true, updateNode, () => cardBody(key, node));
}

function cardBody(key, node) {
  const fresh = make("p", { className: "fresh" });
  const [before, after] = [sideView(isBold(key) ? "before: smeared, as it is now" : "before", "not in the font yet"), sideView("after", "removed from the font")];
  const advance = make("p", { className: "advance small" });
  const reason = make("p", { className: "reason" });
  const note = make("textarea", { rows: 1, placeholder: "a note, if you like", ariaLabel: `note on ${codeOf(key)}` });
  const button = (action, letter) =>
    make("button", { type: "button", className: action, onclick: () => decide(action, [key]) }, action, " ", make("kbd", { textContent: letter }));
  const [approve, reject] = [button("approve", "a"), button("reject", "x")];
  note.addEventListener("input", () => drafts.set(key, note.value));
  note.addEventListener("change", () => {
    if (note.value.trim() !== entries.get(key)?.note) decide("note", [key]);
  });
  const parts = [
    fresh,
    make("div", { className: "sides" }, before.node, after.node),
    advance,
    reason,
    make("div", { className: "decide" }, note, approve, reject),
  ];
  return {
    note,
    update() {
      const entry = entries.get(key);
      const info = about(key);
      const old = beforeOf(key) ?? (isBold(key) ? smearOf(info.codepoint) : null);
      const proposed = afterOf(key);
      const both = [old, proposed].filter(Boolean);
      const frames = {
        zoomed: cellFrame(both, info),
        alone: frameOf(both.map((glyph) => ({ glyph, x: 0, y: 0 }))),
        context: frameOf(both.flatMap((glyph) => inContext(key, glyph))),
      };
      before.show(key, old, proposed, colors.gone, frames);
      after.show(key, proposed, old, colors.new, frames);
      fresh.hidden = !changedAt.has(key);
      fresh.textContent = `this proposal changed while the page was open. here's the new one.${
        fits(key) ? "" : " it isn't what you're filtering for anymore, so approving all of them leaves it out."
      }`;
      advance.textContent = advanceText(old, proposed, info);
      advance.classList.toggle("off", !!proposed && !suits(proposed, info));
      reason.textContent = entry.reason || "no reason given";
      reason.classList.toggle("quiet", !entry.reason);
      note.value = drafts.get(key) ?? entry.note;
      approve.disabled = entry.state === "approved";
      reject.disabled = entry.state === "rejected";
    },
    add: () => node.append(...parts),
    remove() {
      for (const part of parts) part.remove();
      before.release();
      after.release();
    },
  };
}

/** a glyph with nothing to decide */
function tileView(key) {
  const info = about(key);
  const { name } = info;
  const title = [name, roomText(info)].filter(Boolean).join("\n");
  const node = make("div", { className: "tile", title }, make("span", { className: "code", textContent: codeOf(key) }));
  return lazyView(key, node, false, () => {}, () => {
    const drawing = picture(name ?? codeOf(key), "zoom");
    const facts = make("span", { className: "advance small" });
    const reason = make("span", { className: "small quiet" });
    const note = make("span", { className: "small" });
    return {
      update() {
        const glyph = beforeOf(key);
        const off = glyph && !suits(glyph, info);
        drawing.canvas.hidden = !glyph;
        if (glyph) drawing.show(cellFrame([glyph], info), 4, paintZoomed(glyph, null, null, info));
        const wanted = widthsFor(info).join(" or ");
        facts.textContent = !glyph ? "not in the baseline" : off ? `${glyph.advance} wide, not ${wanted}` : `${glyph.advance} wide`;
        facts.classList.toggle("off", !!off);
        const entry = entries.get(key);
        reason.textContent = entry?.reason ?? "";
        // she can turn down a redraw and keep the old drawing
        note.textContent = [entry?.rejections && `redraw ${times(entry.rejections)}`, entry?.note && `your note: ${entry.note}`].filter(Boolean).join(". ");
      },
      add() {
        node.prepend(drawing.canvas);
        node.append(facts, reason, note);
      },
      remove() {
        for (const part of [drawing.canvas, facts, reason, note]) part.remove();
        drawing.release();
      },
    };
  });
}

const isCard = (key) => !["none", "ok"].includes(stateOf(key));
const FITS = {
  state: (key) => filter.state === "all" || stateOf(key) === filter.state,
  group: (key) => !filter.group || groupOf(key) === filter.group,
  kind: (key) => !filter.kind || kindOf(key) === filter.kind,
};
/** whether a glyph gets through the filters. with `except`, through all of them but that one */
const fits = (key, except) => Object.keys(FITS).every((name) => name === except || FITS[name](key));

/** all keys, in file order: the base font by codepoint, then each variant */
function allKeys() {
  const items = [...glyphs.values(), ...[...entries.values()].filter(({ key }) => !glyphs.has(key))];
  const variant = (item) => item.variant ?? "";
  return items
    .sort((a, b) => (variant(a) < variant(b) ? -1 : variant(a) > variant(b) ? 1 : a.codepoint - b.codepoint))
    .map(({ key }) => key);
}

/** draws the whole list. glyphs in `keep` stay even if they no longer match the filter */
function renderList(keep = new Set()) {
  const old = views;
  const typing = document.activeElement;
  const anchor = old.get(selected)?.node.getBoundingClientRect().top;
  shown = allKeys().filter((key) => fits(key) || (keep.has(key) && isCard(key)));
  watcher.disconnect();
  views = new Map();
  for (const key of shown) {
    const reused = old.get(key);
    const view = reused?.card === isCard(key) ? reused : isCard(key) ? cardView(key) : tileView(key);
    views.set(key, view);
    view.update();
  }
  const groups = Map.groupBy(shown, groupOf);
  $("list").replaceChildren(
    ...[...groups].map(([group, keys]) => {
      const cards = keys.filter(isCard);
      const tiles = keys.filter((key) => !isCard(key));
      const approve = make("button", { type: "button", className: "approve", onclick: () => approveAll(waitingIn(group)) });
      const section = make(
        "section",
        { className: "group", ariaLabel: group },
        make(
          "header",
          {},
          make("h2", { textContent: group }),
          make("span", { className: "quiet small", textContent: count(keys.length, "glyph") }),
          approve,
        ),
        ...cards.map((key) => views.get(key).node),
      );
      if (tiles.length) section.append(make("div", { className: "tiles" }, ...tiles.map((key) => views.get(key).node)));
      section.dataset.group = group;
      return section;
    }),
  );
  if (!shown.length) {
    const nothing = {
      proposed: "nothing is waiting for you here.",
      approved: "nothing approved here yet.",
      rejected: "nothing rejected here.",
      ok: "nothing marked as ok here yet.",
      none: "everything here has been looked at.",
    };
    $("list").append(make("p", { className: "empty", textContent: (!filter.kind && nothing[filter.state]) || "nothing like that here." }));
  }
  for (const { node } of views.values()) watcher.observe(node);
  if (!views.get(selected)?.card) selected = shown.find(isCard) ?? null;
  views.get(selected)?.node.classList.add("selected");
  if (anchor !== undefined && old.get(selected)?.node.isConnected) {
    scrollBy(0, old.get(selected).node.getBoundingClientRect().top - anchor);
  }
  if (typing !== document.activeElement && typing?.isConnected) typing.focus({ preventScroll: true });
  renderSummary();
}

/** what approving all of them covers: everything in the list that waits and still fits the filters */
const waitingShown = () => shown.filter((key) => isWaiting(key) && fits(key));
const waitingIn = (group) => waitingShown().filter((key) => groupOf(key) === group);

/** counts, filters and undo */
function renderSummary() {
  const keys = allKeys();
  const total = (keys) => keys.length.toLocaleString("en");
  const byState = Map.groupBy(keys.filter((key) => fits(key, "state")), stateOf);
  $("states").replaceChildren(
    ...STATES.map(([state, label]) => {
      const inState = state === "all" ? [...byState.values()].flat() : (byState.get(state) ?? []);
      const button = make("button", { type: "button", onclick: () => setFilter({ state }) }, `${label} `, make("span", { textContent: total(inState) }));
      button.setAttribute("aria-pressed", state === filter.state);
      return button;
    }),
  );
  const byGroup = Map.groupBy(keys.filter((key) => fits(key, "group")), groupOf);
  if (filter.group && !byGroup.has(filter.group)) byGroup.set(filter.group, []);
  $("group").replaceChildren(
    make("option", { value: "", textContent: "every block" }),
    ...[...byGroup].map(([group, keys]) => make("option", { value: group, textContent: `${group} (${total(keys)})` })),
  );
  $("group").value = filter.group;
  const byKind = Map.groupBy(keys.filter((key) => fits(key, "kind")), kindOf);
  $("kind").replaceChildren(
    ...KINDS.map(([value, label]) => make("option", { value, textContent: value ? `${label} (${total(byKind.get(value) ?? [])})` : label })),
  );
  $("kind").value = filter.kind;
  const settled = keys.filter((key) => ["ok", "approved"].includes(stateOf(key)));
  $("progress").textContent = `${total(settled)} of ${count(keys.length, "glyph")} settled`;
  $("undo").disabled = !undoStep;
  $("undo").title = undoStep ? `you ${undoStep.label}` : "nothing to undo";
  const waiting = Map.groupBy(waitingShown(), groupOf);
  const offer = (button, waiting) => {
    button.hidden = !waiting;
    button.textContent = waiting === 1 ? "approve the one waiting" : `approve all ${waiting.toLocaleString("en")} waiting`;
  };
  for (const section of document.querySelectorAll(".group")) {
    offer(section.querySelector(":scope > header button"), waiting.get(section.dataset.group)?.length ?? 0);
  }
  // with a single block, its own button already covers everything
  offer($("approve-shown"), waiting.size > 1 ? [...waiting.values()].flat().length : 0);
}

function setFilter(change) {
  Object.assign(filter, change);
  changedAt.clear();
  renderList();
  scrollTo(0, 0);
}

// moving around

function select(key) {
  if (key === selected) return;
  views.get(selected)?.node.classList.remove("selected");
  selected = key;
  views.get(key)?.node.classList.add("selected");
}

function goTo(key) {
  const node = views.get(key)?.node;
  if (!node) return;
  select(key);
  // whatever ends up on screen has to have its real size before scrolling there
  const index = shown.indexOf(key);
  for (const near of shown.slice(Math.max(0, index - 2), index + 3)) views.get(near).enter();
  node.focus({ preventScroll: true });
  const room = innerHeight - $("bar").offsetHeight;
  node.scrollIntoView({ block: node.offsetHeight < room * 0.8 ? "center" : "start" });
}

function move(step, wanted = () => true) {
  const cards = shown.filter(isCard);
  let index = cards.indexOf(selected) + step;
  while (cards[index] && !wanted(cards[index])) index += step;
  if (cards[index]) goTo(cards[index]);
  return !!cards[index];
}

function moveGroup(step) {
  const cards = shown.filter(isCard);
  const groups = [...new Set(cards.map(groupOf))];
  const target = groups[groups.indexOf(groupOf(selected)) + step];
  if (target) goTo(cards.find((key) => groupOf(key) === target));
}

// talking to the server

let toastTimer;
function toast(text) {
  $("toast").textContent = text;
  $("toast").classList.add("shown");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => $("toast").classList.remove("shown"), 2500 + 30 * text.length);
}

function problem(text) {
  $("problem").textContent = text;
  $("problem").hidden = !text;
}

/** one request at a time, so that decisions are saved in the order they were made */
let queue = Promise.resolve();
function request(path, body) {
  const reply = queue.then(async () => {
    try {
      const response = await fetch(path, body && { method: "POST", body: JSON.stringify(body) });
      const reply = await response.json();
      if (response.ok || response.status === 409) {
        problem("");
        return { ...reply, ok: response.ok };
      }
      problem(body ? `${reply.message}. nothing was saved.` : `${reply.message}.`);
    } catch {
      problem("the review server isn't answering. is it still running?");
    }
    return null;
  });
  queue = reply;
  return reply;
}

/** takes over what the file says now, and remembers which proposals aren't what was on screen */
function takeIn(news) {
  for (const entry of news) {
    const key = keyOf(entry);
    const old = entries.get(key);
    const swapped = old && old.proposal !== "-" && old.proposal !== entry.proposal;
    if (swapped && entry.state === "proposed") changedAt.set(key, performance.now());
    if (entry.state) entries.set(key, { ...entry, key });
    else entries.delete(key);
  }
}

function updateShown(keys) {
  if (keys.some((key) => views.has(key) && views.get(key).card !== isCard(key))) {
    renderList(new Set(shown));
    return;
  }
  // bold cards show each other as neighbours
  const stale = keys.some(isBold) ? [...views.keys()] : keys;
  for (const key of stale) views.get(key)?.update();
  renderSummary();
}

const asItem = (key) => {
  const { variant, codepoint, proposal, note } = entries.get(key);
  return { variant, codepoint, proposal, note: drafts.get(key) ?? note };
};

/** whether a proposal was swapped so recently that a key press may have been meant for the old one */
const justChanged = (key) => performance.now() - changedAt.get(key) < 1000;

const isWaiting = (key) => stateOf(key) === "proposed";

/** decides on what's on screen right now. the server refuses if the file says something else */
async function decide(action, keys, items = keys.map(asItem)) {
  const surprise = keys.find(justChanged);
  if (surprise && action !== "note") {
    toast(`${codeOf(surprise)} changed just now, so have another look first`);
    return false;
  }
  const reply = await request("/api/decide", { action, items });
  if (!reply) return false;
  undoStep = reply.undo;
  takeIn(reply.entries);
  if (reply.ok) {
    keys.forEach((key, index) => {
      if (drafts.get(key) === items[index].note) drafts.delete(key);
      if (action !== "note") changedAt.delete(key);
    });
  }
  updateShown(reply.entries.map(keyOf));
  if (reply.ok) {
    const what = keys.length === 1 ? codeOf(keys[0]) : count(keys.length, "glyph");
    toast({ approve: `approved ${what}`, reject: `rejected ${what}`, note: `saved your note on ${what}` }[action]);
  } else {
    const changed = reply.entries.map(keyOf);
    const what = changed.length === 1 ? codeOf(changed[0]) : count(changed.length, "glyph");
    toast(`${what} changed in the meantime, so nothing was saved. here's the new version`);
    goTo(changed[0]);
  }
  return reply.ok;
}

/** for the keyboard: moves on right away, and comes back only if something went wrong */
async function decideAndMove(action) {
  const key = selected;
  if (!key || !isCard(key)) return;
  const wanted = { approve: "approved", reject: "rejected" }[action];
  if (stateOf(key) === wanted) return;
  const swapped = justChanged(key);
  const saved = decide(action, [key]);
  if (swapped) return;
  move(1, isWaiting);
  if (!(await saved)) goTo(key);
}

async function approveAll(keys) {
  if (!keys.length || $("confirm").open) return;
  // exactly what was on screen when asking, even if the page updates before the answer
  const items = keys.map(asItem);
  const groups = new Set(keys.map(groupOf));
  const where = groups.size === 1 ? groupOf(keys[0]) : count(groups.size, "block");
  const removals = keys.filter((key) => kindOf(key) === "removed").length;
  const mixed = removals ? `, including ${count(removals, "removal")}` : "";
  const kind = { redraw: ", redraws only", width: ", widths only", added: ", additions only", removed: ", removals only" }[filter.kind] ?? mixed;
  $("confirm-title").textContent = `approve ${count(keys.length, "glyph")} in ${where}${kind}?`;
  $("confirm-yes").textContent = `approve ${keys.length.toLocaleString("en")}`;
  $("confirm").returnValue = "";
  $("confirm").showModal();
  await new Promise((resolve) => $("confirm").addEventListener("close", resolve, { once: true }));
  if ($("confirm").returnValue === "yes" && (await decide("approve", keys, items))) {
    select(keys.at(-1));
    move(1, isWaiting);
  }
}

async function undo() {
  if (!undoStep) return;
  const { id, label } = undoStep;
  // pressing it twice should undo two things, not the same one twice
  undoStep = null;
  $("undo").disabled = true;
  const reply = await request("/api/undo", { id });
  if (!reply) return refresh();
  undoStep = reply.undo;
  takeIn(reply.entries);
  const keys = reply.entries.map(keyOf);
  for (const key of keys) changedAt.delete(key);
  if (keys.some((key) => !views.has(key))) renderList(new Set([...shown, ...keys]));
  else updateShown(keys);
  if (keys.length) goTo(keys[0]);
  toast(reply.ok ? `undone: ${label}` : "that changed again since, so it can't be undone");
}

async function refresh() {
  const reply = await request("/api/review");
  if (!reply) return;
  undoStep = reply.undo;
  const now = new Set(reply.entries.map(keyOf));
  const gone = [...entries.keys()].filter((key) => !now.has(key));
  const same = (a, b) => a && ["state", "proposal", "rejections", "reason", "note"].every((field) => a[field] === b[field]);
  const news = reply.entries.filter((entry) => !same(entries.get(keyOf(entry)), entry));
  if (views.size && !news.length && !gone.length) return renderSummary();
  takeIn(news);
  for (const key of gone) entries.delete(key);
  renderList(new Set(shown));
}

// keys

const KEYS = {
  j: () => move(1),
  ArrowDown: () => move(1),
  k: () => move(-1),
  ArrowUp: () => move(-1),
  "]": () => moveGroup(1),
  "[": () => moveGroup(-1),
  n() {
    views.get(selected)?.enter();
    views.get(selected)?.note?.focus();
  },
  a: () => decideAndMove("approve"),
  x: () => decideAndMove("reject"),
  A: () => selected && approveAll(waitingIn(groupOf(selected))),
  u: undo,
  "?": () => $("help").showModal(),
};
/** these may repeat while held down. the others would run away with your decisions */
const REPEATS = new Set(["j", "k", "ArrowDown", "ArrowUp"]);

addEventListener("keydown", (event) => {
  if (event.isComposing || event.ctrlKey || event.metaKey || event.altKey || document.querySelector("dialog[open]")) return;
  if (event.target.matches("textarea")) {
    if (event.key === "Escape") goTo(event.target.closest(".card").dataset.key);
    return;
  }
  if (event.target.matches("select")) return;
  const run = Object.hasOwn(KEYS, event.key) && KEYS[event.key];
  if (!run || (event.repeat && !REPEATS.has(event.key))) return;
  event.preventDefault();
  run();
});

const measureBar = () => document.documentElement.style.setProperty("--bar-height", `${$("bar").offsetHeight}px`);

function redraw() {
  readColors();
  for (const view of views.values()) view.update();
}

$("undo").onclick = undo;
$("help-open").onclick = KEYS["?"];
$("approve-shown").onclick = () => approveAll(waitingShown());
$("group").onchange = (event) => setFilter({ group: event.target.value });
$("kind").onchange = (event) => setFilter({ kind: event.target.value });
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", redraw);
new ResizeObserver(measureBar).observe($("bar"));
let ratio = devicePixelRatio;
addEventListener("resize", () => {
  if (ratio !== devicePixelRatio) redraw();
  ratio = devicePixelRatio;
});
// someone may have edited the file while this page was in the background
addEventListener("focus", () => glyphs.size && refresh());

readColors();
const start = await request("/api/glyphs");
if (start) {
  $("notice").textContent = start.notice ?? "";
  $("notice").hidden = !start.notice;
  document.title = `${start.notice ? "demo, " : ""}cozette review`;
  for (const glyph of start.glyphs) glyphs.set(keyOf(glyph), { ...glyph, key: keyOf(glyph) });
  await refresh();
}
