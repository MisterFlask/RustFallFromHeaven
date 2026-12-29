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
{"route": string|null, "step": string|null, "target": number|null, "unit": string|null, "goal": number|null, "turns": number|null, "why": string}

route: how to win, one of the "routes" listed. null leaves it to the AI.
step: what to do now. null leaves it to the AI.
  build_up: economy and research; start no wars.
  expand: settle free land with a small army; start no wars.
  secure: hold what you have; start no wars.
  spike: research "unit", mass it, then declare war on "target" and take cities.
target, unit, goal, turns: only for spike, else null. target is a "team" number from "targets" with reachable true, and can_declare or at_war true. "score" there is a rival's share of the world's people, land and knowledge, to compare with yours: it says nothing of its army. unit is one of the "attackers" (turns: research needed; null: the best you can train now). goal is how many cities to take. (survive, as the current step, is the AI's own while it is losing a war.) turns is how long the preparation may last, counted from the first order (about 45 is usual).
why: one sentence.

Your plan holds until you change it. A spike ends by itself when it is won, lost or out of time: "ended" says why. Repeat the current plan to continue it. War is worth it against a weaker neighbour with a stronger unit than its defenders; a plan changed every few turns achieves nothing.`;

const SCHEMA = {
  type: "object",
  additionalProperties: false,
  required: ["route", "step", "target", "unit", "goal", "turns", "why"],
  properties: {
    route: { type: ["string", "null"] },
    step: { type: ["string", "null"] },
    target: { type: ["integer", "null"] },
    unit: { type: ["string", "null"] },
    goal: { type: ["integer", "null"] },
    turns: { type: ["integer", "null"] },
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
  return { orders, why: String(j.why ?? "") };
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
  async query(q) {
    const r = await this.ask({ k: "q", q });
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
const start = (await game.query("status")).turn;
while (going) {
  const plan = await game.query("plan");
  last = plan.turn;
  const left = start + turns - plan.turn;
  if (left <= 0) break;
  // (Before the first city, and as a vassal, there is nothing to plan.)
  if (llm && plan.routes.length) {
    const state = (await game.query("text")).text;
    const view = await game.query("view");
    for (const t of plan.targets) t.score = view.players.find((p) => p.id === t.player)?.score ?? null;
    const standing = `Turn ${plan.turn} of ${start + turns}. Your score ${view.me.score}, cities ${view.cities.filter((c) => c.owner === view.me.player).length}`;
    const before = history.slice(-4).join("\n") || "none";
    let note = "";
    // A plan the game refuses is asked for once more, with the reason.
    for (let attempt = 0; attempt < 2; attempt++) {
      let error, orders, why;
      try {
        ({ orders, why } = parse(await llm(`${state}\n${standing}\nYour last plans:\n${before}\n\nPLAN AND CHOICES\n${JSON.stringify(plan)}\n${note}`)));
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
