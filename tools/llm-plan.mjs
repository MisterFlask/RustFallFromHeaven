#!/usr/bin/env node
// A language model sets the strategy, ffh-ai plays the turns (docs/AI.md, "Orders from outside").
//
//   node tools/llm-plan.mjs --bin target/release/ffh-play.exe --seed 3 --turns 100 --model claude-haiku-5-5
//   node tools/llm-plan.mjs --bin .. --llm-cmd "my-model --json"   # any program: prompt in, JSON out
//   node tools/llm-plan.mjs --bin .. --no-llm                      # the control: plain ffh-ai
//
//   --every N    turns played between two questions (5)
//   --log FILE   one JSON line per question (default: none), and a last one with the result
//   -- ARGS      the rest goes to `ffh-play agent` (--opponents 3 --world WORLDSIZE_SMALL --civ ..)
//
// --model needs the Anthropic SDK (`npm install --no-save @anthropic-ai/sdk`) and its credentials
// (`ant auth login`, or ANTHROPIC_API_KEY). Every question is one billed request.
import { spawn } from "node:child_process";
import { appendFileSync, writeFileSync } from "node:fs";
import { createInterface } from "node:readline";
import { parseArgs } from "node:util";

const argv = process.argv.slice(2);
const cut = argv.indexOf("--");
const { values: opt } = parseArgs({
  args: cut < 0 ? argv : argv.slice(0, cut),
  options: {
    bin: { type: "string", default: "target/release/ffh-play" },
    seed: { type: "string", default: "1" },
    turns: { type: "string", default: "100" },
    every: { type: "string", default: "5" },
    model: { type: "string", default: "claude-opus-5-6" },
    "llm-cmd": { type: "string" },
    "no-llm": { type: "boolean", default: false },
    log: { type: "string" },
  },
});
const gameArgs = cut < 0 ? [] : argv.slice(cut + 1);
const count = (name) => {
  const n = Number(opt[name]);
  if (!Number.isInteger(n) || n < 1) throw new Error(`--${name}: a positive integer`);
  return n;
};
const [turns, every] = [count("turns"), count("every")];

const SYSTEM = `You set the strategy of one civilization in a turn-based fantasy 4X game derived from Civilization IV: Fall from Heaven 2. A competent AI plays every turn for you: it moves units, runs cities, researches and trades. You only give it a plan, every few turns.

Answer with one JSON object and nothing else:
{"route": string|null, "step": string|null, "target": number|null, "unit": string|null, "goal": number|null, "turns": number|null, "garrison": [{"city": number, "units": number}], "why": string}

route: how to win, one of the "routes" listed. null leaves it to the AI.
step: what to do now. null leaves it to the AI.
  build_up: economy and research; start no wars.
  expand: settle free land with a small army; start no wars.
  secure: hold what you have; start no wars.
  spike: research "unit", mass it, then declare war on "target" and take cities.
target, unit, goal, turns: only for spike, else null. target is a "team" number from "targets" with reachable true, and can_declare or at_war true. "score" there is a rival's share of the world's people, land and knowledge, to compare with yours: it says nothing of its army. unit is one of the "attackers" (turns: research needed; null: the best you can train now). goal is how many cities to take. (survive, as the current step, is the AI's own while it is losing a war.) turns is how long the preparation may last, counted from the first order (about 45 is usual).
garrison: soldiers to keep in a city whatever the step, besides its own guards: "city" is an "id" from "cities", units 1 to 10. The city trains them if it lacks them and they do not leave with the army, so each one slows its other work. [] leaves the garrisons to the AI. List every city you want kept each time: a city left out goes back to the AI.
why: one sentence.

The numbers to judge by are the AI's own estimates. In "targets": edge is your strength in percent of what would defend that rival against you (100: equal); prizes are its nearest cities you know, take the percent chance that your whole army, once next to the city, takes it in one turn; seen are its units in sight now; attitude is how it feels about you. In "cities", yours: lost is the percent chance to lose the city within 10 turns to those at war with you now, the barbarians among them, and eta the turns until their nearest stack can reach it; guards belong to the city, garrison are soldiers that stay, army are units that come and go. "units" is your whole army.

Your plan holds until you change it. A spike ends by itself when it is won, lost or out of time: "ended" says why. Repeat the current plan to continue it. War is worth it against a weaker neighbour with a stronger unit than its defenders; a plan changed every few turns achieves nothing.`;

const SCHEMA = {
  type: "object",
  additionalProperties: false,
  required: ["route", "step", "target", "unit", "goal", "turns", "garrison", "why"],
  properties: {
    route: { type: ["string", "null"] },
    step: { type: ["string", "null"] },
    target: { type: ["integer", "null"] },
    unit: { type: ["string", "null"] },
    goal: { type: ["integer", "null"] },
    turns: { type: ["integer", "null"] },
    garrison: {
      type: "array",
      items: { type: "object", additionalProperties: false, required: ["city", "units"], properties: { city: { type: "integer" }, units: { type: "integer" } } },
    },
    why: { type: "string" },
  },
};

/** The model as a function from a prompt to its answer's text. */
async function model() {
  if (opt["llm-cmd"]) return (prompt) => command(opt["llm-cmd"], `${SYSTEM}\n\n${prompt}`);
  let Anthropic;
  try {
    ({ default: Anthropic } = await import("@anthropic-ai/sdk"));
  } catch (e) {
    if (e.code !== "ERR_MODULE_NOT_FOUND") throw e;
    throw new Error("--model needs the Anthropic SDK: npm install --no-save @anthropic-ai/sdk (or use --llm-cmd, --no-llm)");
  }
  const client = new Anthropic();
  return async (prompt) => {
    // (No fallback model for a refusal: the games are to compare models.)
    const r = await client.messages.create({
      model: opt.model,
      max_tokens: 16000,
      system: SYSTEM,
      output_config: { effort: "medium", format: { type: "json_schema", schema: SCHEMA } },
      messages: [{ role: "user", content: prompt }],
    });
    if (r.stop_reason !== "end_turn") throw new Bad(`no answer: ${r.stop_reason}`);
    return r.content.filter((b) => b.type === "text").map((b) => b.text).join("");
  };
}

/** An answer that is no plan: the game goes on with the old one. */
class Bad extends Error {}

function command(cmd, input) {
  return new Promise((resolve, reject) => {
    const p = spawn(cmd, { shell: true, stdio: ["pipe", "pipe", "inherit"] });
    let out = "";
    p.stdout.setEncoding("utf8").on("data", (s) => (out += s));
    p.on("error", reject);
    p.on("close", (code) => (code === 0 ? resolve(out) : reject(new Error(`--llm-cmd exited with ${code}`))));
    p.stdin.on("error", () => {}); // it may answer without reading everything
    p.stdin.end(input);
  });
}

function parse(text) {
  const [a, b] = [text.indexOf("{"), text.lastIndexOf("}")];
  let j;
  try {
    j = JSON.parse(text.slice(a, b + 1));
  } catch {
    throw new Bad("not one JSON object");
  }
  const orders = {};
  for (const k of ["route", "step", "target", "unit", "goal", "turns"]) orders[k] = j[k] ?? null;
  orders.garrison = j.garrison ?? [];
  return { orders, why: String(j.why ?? "") };
}

const ATTITUDES = ["furious", "annoyed", "cautious", "pleased", "friendly"];

/** What happened since the last question: the cities won and lost, and every message. */
function report(entries, before, now) {
  const lines = [];
  const lost = [...before].filter(([id]) => !now.has(id)).map(([, name]) => name);
  const won = [...now].filter(([id]) => !before.has(id)).map(([, name]) => name);
  if (lost.length) lines.push(`Cities lost: ${lost.join(", ")}`);
  if (won.length) lines.push(`Cities gained: ${won.join(", ")}`);
  // (The things built on one line, the borders on none: the rest is what matters.)
  const built = new Map();
  const rest = [];
  for (const { t, text } of entries) {
    const m = /^(.+) completed in (.+)$/.exec(text);
    if (m) built.set(m[1], (built.get(m[1]) ?? 0) + 1);
    else if (!/^The borders of .+ have expanded$/.test(text)) rest.push(`  t${t}: ${text}`);
  }
  if (built.size) lines.push(`Completed: ${[...built].map(([what, n]) => (n > 1 ? `${what} x${n}` : what)).join(", ")}`);
  return [...lines, ...rest].join("\n") || "nothing";
}

/** `ffh-play agent`: one line per request, one per reply, and events. */
class Game {
  constructor() {
    this.p = spawn(opt.bin, ["agent", "--no-saves", "--seed", opt.seed, ...gameArgs], { stdio: ["pipe", "pipe", "inherit"] });
    this.p.on("error", (e) => {
      console.error(`${opt.bin}: ${e.message}`);
      process.exit(2);
    });
    this.lines = createInterface({ input: this.p.stdout })[Symbol.asyncIterator]();
  }
  send(j) {
    this.p.stdin.write(`${JSON.stringify(j)}\n`);
  }
  async next() {
    const { value, done } = await this.lines.next();
    if (done) throw new Error("the game ended without a word");
    const j = JSON.parse(value);
    if (["crashed", "stuck", "error", "no_game"].includes(j.ev)) throw new Error(`the game: ${value}`);
    return j;
  }
  /** Sends a request and returns its reply. */
  async ask(j) {
    this.send({ ...j, id: "ask" });
    for (;;) {
      const r = await this.next();
      if (r.id === "ask") return r;
    }
  }
  async query(q, more = {}) {
    const r = await this.ask({ k: "q", q, ...more });
    if (!r.ok) throw new Error(`${q}: ${r.detail}`);
    return r.r;
  }
  /** Until the player has control (true) or the game is over (false). */
  async control() {
    for (;;) {
      const j = await this.next();
      if (j.ev === "control") return true;
      if (j.ev === "over") return false;
      if (j.ev === "decision") this.send({ k: "answer", decision: j.decision.id, advisor: true });
      else if (j.ok === false) throw new Error(`${j.error}: ${j.detail}`);
    }
  }
}

const log = (j) => opt.log && appendFileSync(opt.log, `${JSON.stringify(j)}\n`);
if (opt.log) writeFileSync(opt.log, "");
const llm = opt["no-llm"] ? null : await model();
const game = new Game();
let going = await game.control();
let refused = 0;
const history = [];
let last = 0;
let cursor = 0;
let held = new Map();
const start = (await game.query("status")).turn;
while (going) {
  const plan = await game.query("plan");
  last = plan.turn;
  const left = start + turns - plan.turn;
  if (left <= 0) break;
  // (Before the first city, and as a vassal, there is nothing to plan.)
  if (llm && plan.routes.length) {
    // (Its last messages are in the report, whole; the research is the AI's to choose.)
    const state = (await game.query("text")).text.replace(/\nMessages:\n[^]*$/, "\n").replace(/^Research needed\n/m, "").replace("research none", "research (the AI chooses next turn)");
    const view = await game.query("view");
    for (const t of plan.targets) {
      const rival = view.players.find((p) => p.id === t.player);
      t.score = rival?.score ?? null;
      t.attitude = ATTITUDES[rival?.attitude] ?? null;
    }
    const news = await game.query("log", { since: cursor });
    cursor = news.next;
    const cities = new Map(view.cities.filter((c) => c.owner === view.me.player).map((c) => [c.id, c.name]));
    const happened = report(news.entries, held, cities);
    held = cities;
    const standing = `Turn ${plan.turn} of ${start + turns}. Your score ${view.me.score}, cities ${cities.size}`;
    const before = history.slice(-4).join("\n") || "none";
    let note = "";
    // A plan the game refuses is asked for once more, with the reason.
    for (let attempt = 0; attempt < 2; attempt++) {
      let error, orders, why;
      try {
        ({ orders, why } = parse(await llm(`${state}\n${standing}\nSINCE THE LAST QUESTION\n${happened}\n\nYour last plans:\n${before}\n\nPLAN AND CHOICES\n${JSON.stringify(plan)}\n${note}`)));
        const r = await game.ask({ k: "cmd", c: "set_plan", ...orders });
        if (!r.ok) error = r.detail;
      } catch (e) {
        if (!(e instanceof Bad)) throw e;
        error = e.message;
      }
      const { route, step, target, unit, until, at_war, ended } = plan;
      log({ turn: plan.turn, before: { route, step, target, unit, until, at_war, ended }, orders, why, error });
      console.log(`turn ${plan.turn}: ${orders ? JSON.stringify(orders) : "-"} ${error ? `REFUSED: ${error}` : (why ?? "")}`);
      if (!error) {
        history.push(`turn ${plan.turn}: ${JSON.stringify({ ...orders, why })}`);
        break;
      }
      refused++;
      note = `\nYour last answer was refused: ${error}. Answer again.`;
    }
  }
  game.send({ k: "cmd", c: "autoplay", turns: Math.min(every, left) });
  going = await game.control();
}
const result = { seed: opt.seed, llm: opt["no-llm"] ? "none" : (opt["llm-cmd"] ?? opt.model), turn: last, over: !going, refused };
// The standings at the end, everybody's: revealed only now, when nothing is decided any more.
if ((await game.ask({ k: "session", op: "debug", reveal: true })).ok) {
  const view = await game.query("view");
  const cities = (p) => view.cities.filter((c) => c.owner === p).length;
  result.score = view.me.score;
  result.cities = cities(view.me.player);
  result.rivals = view.players
    .filter((p) => p.id !== view.me.player && p.score > 0)
    .map((p) => ({ name: p.name, alive: p.alive, score: p.score, cities: cities(p.id), our_vassal: p.vassal_of_us }));
}
log({ result });
console.log(JSON.stringify(result));
game.p.stdin.end();
