// GreekerMesh dashboard. Plain TypeScript, no frameworks, nothing loaded
// from outside this server. Every value from the API is written with
// textContent, never parsed as HTML.

type Json = null | boolean | number | string | Json[] | { [k: string]: Json };

interface Page {
  id: string;
  title: string;
  render?: (root: HTMLElement) => Promise<void>;
  task?: string;
}

const PAGES: Page[] = [
  { id: "overview", title: "Overview", render: renderOverview },
  { id: "device", title: "This device", render: renderDevice },
  { id: "networks", title: "Networks", render: renderNetworks },
  { id: "provider", title: "Provider", task: "GM-552" },
  { id: "consumer", title: "Consumer", task: "GM-553" },
  { id: "health", title: "Network health", task: "GM-554" },
  { id: "clusters", title: "Clusters", task: "GM-555" },
  { id: "fraud", title: "Fraud and incidents", task: "GM-556" },
  { id: "settlement", title: "Settlement", task: "GM-557" },
];

function el(tag: string, text?: string, cls?: string): HTMLElement {
  const e = document.createElement(tag);
  if (text !== undefined) e.textContent = text;
  if (cls) e.className = cls;
  return e;
}

async function getJson(path: string): Promise<Json> {
  const r = await fetch(path, { headers: { Accept: "application/json" } });
  if (!r.ok) throw new Error(`${path}: HTTP ${r.status}`);
  return (await r.json()) as Json;
}

function show(value: Json): string {
  if (value === null) return "unknown";
  if (Array.isArray(value)) return value.length ? value.map(show).join(", ") : "none";
  if (typeof value === "object") return JSON.stringify(value);
  return String(value);
}

function gib(v: Json): string {
  return typeof v === "number" ? `${(v / 1024 ** 3).toFixed(1)} GiB` : "unknown";
}

function table(rows: [string, string][]): HTMLElement {
  const t = el("table");
  for (const [k, v] of rows) {
    const tr = el("tr");
    tr.appendChild(el("th", k));
    tr.appendChild(el("td", v));
    t.appendChild(tr);
  }
  return t;
}

async function renderOverview(root: HTMLElement): Promise<void> {
  const h = (await getJson("/api/v1/health")) as { [k: string]: Json };
  root.appendChild(el("h2", "Overview"));
  root.appendChild(
    table([
      ["Status", show(h.status)],
      ["Version", show(h.version)],
      ["Storage", show(h.storage)],
      ["Mode", show(h.mode)],
    ]),
  );
  root.appendChild(
    el(
      "p",
      "Development mode: credits are simulated and nothing is paid out. Results from local worker processes are not physical multi-machine results.",
      "note",
    ),
  );
}

async function renderDevice(root: HTMLElement): Promise<void> {
  const d = (await getJson("/api/v1/device")) as { [k: string]: Json };
  root.appendChild(el("h2", "This device"));
  root.appendChild(
    table([
      ["OS / architecture", `${show(d.os)} / ${show(d.arch)}`],
      ["CPU", show(d.cpu_model)],
      ["Cores (physical / logical)", `${show(d.physical_cores)} / ${show(d.logical_cores)}`],
      ["Feature flags", show(d.flags)],
      ["Kernel class", show(d.kernel_class)],
      ["Memory (total / available)", `${gib(d.ram_total_bytes)} / ${gib(d.ram_available_bytes)}`],
      ["Free disk", gib(d.disk_free_bytes)],
      ["Memory bandwidth", show(d.memory_bandwidth)],
      ["Network", show(d.network)],
    ]),
  );
  root.appendChild(el("p", "Self-reported numbers never decide a provider's quality; measured benchmarks do.", "note"));
}

async function renderNetworks(root: HTMLElement): Promise<void> {
  const list = (await getJson("/api/v1/networks")) as { [k: string]: Json }[];
  root.appendChild(el("h2", "Networks on this machine"));
  if (!Array.isArray(list) || list.length === 0) {
    root.appendChild(el("p", "No networks yet. Run `gm gen networks`.", "empty"));
    return;
  }
  for (const n of list) {
    root.appendChild(el("h3", show(n.name)));
    if (n.error) {
      root.appendChild(el("p", `Rejected: ${show(n.error)}`, "error"));
      continue;
    }
    root.appendChild(
      table([
        ["Layers / width / heads", `${show(n.layers)} / ${show(n.d_model)} / ${show(n.heads)}`],
        ["Vocabulary / max sequence", `${show(n.vocab)} / ${show(n.max_seq)}`],
        ["Bytes per layer", show(n.layer_bytes)],
        ["SHA-256", show(n.sha256)],
      ]),
    );
  }
}

async function open(page: Page): Promise<void> {
  const root = document.getElementById("main");
  if (!root) return;
  root.replaceChildren();
  document.querySelectorAll("nav button").forEach((b) => b.setAttribute("aria-current", String(b.getAttribute("data-page") === page.id)));
  if (!page.render) {
    root.appendChild(el("h2", page.title));
    root.appendChild(el("p", `Not built yet. See ${page.task} in docs/TASKS.md.`, "empty"));
    return;
  }
  root.appendChild(el("p", "Loading…", "loading"));
  try {
    const content = el("div");
    await page.render(content);
    root.replaceChildren(content);
  } catch (e) {
    root.replaceChildren(el("p", `Could not load: ${(e as Error).message}`, "error"));
  }
}

function init(): void {
  const nav = document.getElementById("nav");
  if (!nav) return;
  for (const p of PAGES) {
    const b = el("button", p.title) as HTMLButtonElement;
    b.type = "button";
    b.setAttribute("data-page", p.id);
    b.addEventListener("click", () => void open(p));
    nav.appendChild(b);
  }
  void open(PAGES[0]);
}

document.addEventListener("DOMContentLoaded", init);
