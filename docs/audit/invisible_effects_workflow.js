export const meta = {
  name: 'invisible-effects-audit',
  description: 'Audit gameplay mechanics whose effects the affected player cannot see; verify each and propose fixes',
  phases: [
    { title: 'Sweep', detail: 'one finder per rules system plus two cross-cutting ones' },
    { title: 'Verify', detail: 'one skeptic per sweep, tries to find where the player is told' },
    { title: 'Critic', detail: 'names uncovered ground' },
    { title: 'Gaps', detail: 'finders and skeptics on the uncovered ground' },
  ],
}
const COMMON = `
You are auditing a Rust + browser-JS strategy game (a Fall from Heaven 2 descendant) at the repository root, your working directory (READ-ONLY: edit nothing there or in any other checkout, no git writes, no cargo builds, spawn no agents).
QUESTION: which gameplay mechanics are "invisible effects": they change an outcome for a player (help or hurt; combat or economic) but the interface never makes that visible to that player? The reader is the game's owner, who wants a list of real problems with a concrete fix for each.
KINDS of invisibility:
 - unreported: something happens to the player's units/cities/treasury/relations and no message, turn-report line, mark or badge says so
 - unattributed: a number the player sees moves, but no breakdown names the cause
 - undisclosed: a rule or modifier that no help text, tooltip, keyword or panel states anywhere
 - preview_mismatch: a preview/estimate/tooltip omits or misstates a term the rules apply
 - buried: technically shown, but only where a player would not look at the moment it matters (say exactly where)
NOT findings: information hidden from a player by design (fog, an enemy's hidden plans, ordinary dice) UNLESS it lands on that player with no after-the-fact explanation; AI-only internals that alter nothing for the human; pure flavor; code comments/docs being stale.
WHERE VISIBILITY LIVES: rules in crates/ffh-core/src (messages via g.log.msg / msg_at / msg_to / msg_marked; msg(turn, None, ..) reaches only tools, NOT the player); crates/ffh-play/src/report.rs (turn report = state diff + messages); crates/ffh-play/src/view/** (JSON the client gets; view/help/** generates help lines; view/reasons*.rs, view/refusal.rs; view/battles.rs and ffh-core/src/engagement/{preview,report}.rs for battles); crates/ffh-play/assets/app/*.js (what is really drawn: a JSON field nobody renders is still invisible); data/json/*.jsonc incl. keywords.jsonc and data/json/cards; data/text/en.tsv. Docs: docs/HUMAN.md (UI), docs/PORTING.md "Changes from FFH2", docs/ENGAGEMENTS.md, docs/TRADE.md, docs/CARDS.md etc. Docs describe intent: always confirm in code. Civilopedia concept pages/hints that nothing shows do not count as visible. Lead with grep, read the actual code.
OPTIONAL dynamic check: if a release build of ffh-play exists at target/release/ffh-play, use it ("agent" subcommand: JSON lines on stdin; see docs/HUMAN.md "Transports" and "Queries"; "--help" for flags). Use it when a help line or query output settles a question. Put any saves/scripts in your own new folder under /tmp, keep each command under about a minute, and stop only processes you started.
Player-facing text rules for proposed fixes: bare mechanical wording, labels and numbers, no flavor; never show tile coordinates (name places by city/what is on them); a concept shared by many entities is a keyword in data/json/keywords.jsonc rather than repeated text; prefer deriving text from the rule's own data/code (a shared function used by both rule and view) over a hand-written copy; extend existing surfaces (turn report, breakdown tooltip, unit card, battle report, battle plan preview) before adding new ones. Where the best fix is to change or delete the rule rather than explain it, say so.
Cite path:line for both the rule and the surface where it ought to appear. Do not pad: a finding you have not checked in both rules and interface is not a finding.`
const FINDING = {
  type: 'object',
  properties: {
    title: { type: 'string', description: 'plain statement of the invisible effect, under 14 words' },
    kind: { type: 'string', enum: ['unreported', 'unattributed', 'undisclosed', 'preview_mismatch', 'buried'] },
    category: { type: 'string', enum: ['combat', 'economic', 'diplomatic', 'other'] },
    who: { type: 'string', description: 'who is helped or hurt and by how much, with the actual numbers from data/code' },
    rule: { type: 'string', description: 'what the rule does, with path:line' },
    missing: { type: 'string', description: 'which surfaces were searched and what they show instead, with path:line' },
    frequency: { type: 'string', enum: ['most games', 'many games', 'some games', 'rare'] },
    impact: { type: 'string', enum: ['high', 'medium', 'low'] },
    fix: { type: 'string', description: 'concrete: surface, exact wording of the text shown, function/file to change' },
    effort: { type: 'string', enum: ['S', 'M', 'L'] },
  },
  required: ['title', 'kind', 'category', 'who', 'rule', 'missing', 'frequency', 'impact', 'fix', 'effort'],
}
const FINDINGS = { type: 'object', properties: {
  findings: { type: 'array', items: FINDING },
  well_covered: { type: 'array', items: { type: 'string' }, description: 'mechanics checked and found properly shown (short)' },
  not_checked: { type: 'array', items: { type: 'string' }, description: 'parts of your area you did not get to' },
}, required: ['findings', 'well_covered', 'not_checked'] }
const VERDICTS = { type: 'object', properties: { verdicts: { type: 'array', items: { type: 'object', properties: {
  index: { type: 'integer' },
  verdict: { type: 'string', enum: ['confirmed', 'partly', 'refuted'] },
  evidence: { type: 'string', description: 'what you checked, path:line; for refuted, the surface that shows it' },
  corrected: { type: 'string', description: 'corrections to numbers, scope, or claim; empty if none' },
  impact: { type: 'string', enum: ['high', 'medium', 'low'] },
  frequency: { type: 'string', enum: ['most games', 'many games', 'some games', 'rare'] },
  fix: { type: 'string', description: 'the fix you endorse: improved if the proposal was wrong or a simpler surface exists' },
}, required: ['index', 'verdict', 'evidence', 'corrected', 'impact', 'frequency', 'fix'] } } }, required: ['verdicts'] }

const AREAS = [
 ['battle-math', `Engagement combat math versus what the player is told before and after. Enumerate EVERY term that changes A, Dv, magic, speed, initiative, accuracy, crit, damage, targeting, slots, morale/fear, withdrawal, splash, ground rules, river, landing, health scaling, difficulty/barbarian modifiers, leader/hero/army/commander bonuses, resistances and caps (crates/ffh-core/src/engagement/**, crates/ffh-battle or similar crate, unit/combat.rs) and check each against the battle plan/preview (engagement/preview.rs, view/battles.rs, battle_plan.js) and the battle log/report (engagement/report.rs, battle_log.js, battle_report.js). Also battle spells, summons, battle-long buffs, ambush, crazed units, city guards and defenses, bombard/siege wear.`],
 ['unit-aftermath', `What happens to a player's UNITS outside the battle screen's math: afflictions caught in battle, promotions gained/lost/removed/expiring (by event, spell, turn chance, tech, civic, religion change), wounds, XP gain and XP decay/caps, healing rates and what blocks or speeds healing, per-turn damage (terrain, disease, poison), immortality/return, hero XP per turn, summons expiring, duration units, unit conversion/desertion/insanity/betrayal, equipment, level-ups and rolled perks (docs/ROLLED_PERKS.md, SPECIALTIES, STATS_CONTENT), upgrades, units killed or disbanded for lack of gold or by plot effects, equipment destroyed. unit/promotions.rs, unit/ffh.rs, unit/lifecycle.rs, unit/fallen.rs, unit/training.rs, ffh/events.rs.`],
 ['movement-armies-sieges', `Movement, map and army effects: movement cost and bonuses, roads, zone of control or stops, terrain speed changes, vision/invisibility/detection, blockade, sieges and city guards (city/siege.rs, guards.rs), mustering and the muster pool, commissions, fleets and seas (seas.rs, naval.rs, storms, currents), squads and armies (limits, morale, joining penalties), waypoints, outposts and raids (raid.rs, raid_war.rs, outposts.rs: income changed, pillaged, destroyed), pillage gold, orders cancelled or changed automatically (group/missions.rs, group/misc.rs), barbarian bands' spawning rules.`],
 ['city-output', `City OUTPUT: every term in yields, commerces, production, hurry, great people points, specialists, growth and food (city/yields_culture.rs, city/production.rs, city/turn.rs, city/citizens.rs, city/buildings.rs, city/specialties.rs, governor.rs, governors.rs, works.rs), production decay/overflow/waste, building cost modifiers and scripted modifiers in ffh/**, building obsolescence, resource-dependent bonuses gained or lost silently, plot yields changed. Compare with each breakdown in view/city.rs, city.js, citywork.js and view/help/building.rs: is EVERY term itemized? Name the ones lumped or omitted.`],
 ['city-wellbeing', `City HAPPINESS, HEALTH, unrest/occupation/disorder, population loss, culture and borders, revolt/flip, religion spread and removal, crime rate, disease, buildings gained or destroyed by script, per-turn building effects (ffh/events.rs city turn, ffh/custom.rs), plague, food storage loss, city perks. Compare every happiness/health/maintenance/culture/crime/revolt-chance term with view/city.rs, view/help/**, city.js breakdowns and the turn report (report.rs).`],
 ['empire-economy', `EMPIRE economy: income and every expense term (unit cost, supply, city maintenance by distance/number/vassals, civic upkeep, inflation, difficulty modifiers), sliders, research cost modifiers (known-by-others, prerequisites, team size, difficulty, tech transfer/diffusion/inspiration in player/inspiration.rs), trade routes/caravans/cargo and their pay (trade/**), great people threshold growth, golden ages, bankruptcies and what gets disbanded, mana/resource gain and loss, anarchy, free unit support, gold from kills/raids/pillage, tribute. player/economy.rs, player/turn.rs, team/tech.rs. Compare with view/player.rs, view/trade.rs, empire.js, hud.js, trade.js, tech_inspector.js.`],
 ['map-spells', `SPELLS cast on the map and abilities (ffh/spells_a.rs, ffh/spells_b.rs, unit/actions.rs, unit/ffh.rs casting, resist chances, casting's side effects, ffh/cast_war.rs) : what each actually does versus its help (view/help/spell.rs, texts in data/text/en.tsv, crates/ffh-play/tests/audit_spell_help.txt which lists judged ones), AND above all whether the VICTIM or beneficiary (a player whose unit/city/plot is hit by a rival's, barbarian's or random spell) is told what was done, by whom, with what effect. Also resist results told to caster; delayed spells; ongoing spell upkeep effects; autocast effects.`],
 ['world-systems', `WORLD systems: Armageddon counter and its causes and effects (armageddon.rs, deck/doom.rs, doom_cards.rs), hell terrain spread, blight, horsemen, decks and card effects (deck/**, ffh/cards/**, data/json/cards), stronghold wonders, world rituals and world spells (ffh/world_ritual_spells/**, ffh/cards/world_spells*.rs), projects/rituals (ffh/rituals.rs), wonders' global effects, random events and their lingering consequences (player/events.rs, random_events_*.rs), lairs and goody huts (ffh/lairs.rs). For each effect that touches another player or persists over time: is the affected player told, is the lasting effect visible while it lasts, is its expiry told?`],
 ['diplomacy-war', `DIPLOMACY and war: every attitude term (player_ai_get_attitude and what the AI controller adds; memory counts and decay) versus the relations breakdown shown (view/diplo.rs, diplo.js, view/reasons*.rs); hidden AI refusals; war weariness (accumulation, decay, effect on cities); casus belli (casus_belli.rs); vassals (vassals.rs, view/vassals.rs); defensive pacts dragging in; deals cancelled and why; votes/councils (council.rs, game/votes.rs) and resolutions' lasting effects; crusades (crusade/**), lending/loans; raid war; reputation; power ratings; tech trading limits; tribute; third-party relation penalties for the player's own actions.`],
 ['traits-civs-data', `Standing modifiers from DATA: civilizations, leader traits (including adaptive/changing or hidden traits), religions, civics, techs, difficulty (handicaps.jsonc) and game speed/world size, promotions, unit types, improvements, terrain, features, bonuses, processes, buildings, defines. Method: for each info struct in crates/ffh-data/src/infos/*.rs take the fields that some data row sets non-default AND a rule reads, and check that view/help/** (or a JSON field that JS renders) emits it; the help modules and their tests keep lists of fields declared "not shown": inspect those lists critically (grep the tests in crates/ffh-play/tests for not_shown/unshown/allow). Also type names hard-coded in ffh-core rules (d.t::<...>("..."), d.ty) that give a civ/leader/promotion/building a special effect no help mentions, and difficulty-level or AI/human asymmetries and barbarian rules the player is never told (docs/AI_ONLY_RULES.md).`],
 ['message-channel', `CROSS-CUTTING, the message channel. Inventory events by state change rather than by system: go through the rules' mutation functions (unit kill/convert/create, change_damage, set_has_promotion, change_population, set building count, change gold, set_owner, plot improvement/route/feature/bonus changed or destroyed, religion added/removed, deal killed, culture/border loss, resource lost, tech gained/lost, occupation/disorder timers, golden age/anarchy) and their callers, and find those that hit a player during OTHER players' turns or in the turn processing with neither a log message that reaches that player (watch msg(turn, None,..) which reaches only tools, and audiences that exclude the victim) nor a line in crates/ffh-play/src/report.rs. Also what the client does with messages: filters, caps, toasts that expire, categories dropped, the report section not opened, messages lacking cause or amount (hud.js, main.js, screens.js, state.js, modals.js).`],
 ['client-rendering', `CROSS-CUTTING, the last mile. (1) JSON fields that crates/ffh-play/src/view/** and session/command replies send about modifiers, statuses, warnings, reasons, expiries or breakdowns which no file in crates/ffh-play/assets/app/*.js renders. Script this: extract keys from jobj! literals and .with("key"), search the JS, then judge the misses by hand. (2) Effects visible only in one renderer or view (HD-2D default versus flat/iso debug maps, desktop versus phone/gamepad), judged for the default HD-2D map: plot statuses, blight/hell, enchantments, unit afflictions, city statuses. (3) Help lines truncated, collapsed or replaced by "...". (4) Numbers shown rounded or without the modifiers actually applied (turns-left estimates, chances shown as percent versus the roll in code).`],
]
const finderPrompt = (k, d) => `${COMMON}

YOUR AREA: ${k}. ${d}

Work systematically: first enumerate the mechanics in the area, then trace each to a surface. Quality over count, but be exhaustive: report every real finding (roughly 6 to 20), group trivially similar ones into one finding with the full list inside, and rank most consequential first. Be honest in not_checked.`
const verifyPrompt = (k, fs) => `${COMMON}

You are the SKEPTIC for area ${k}. Below are another auditor's claims. For EACH, try to refute it: search independently for any message, report line, help line, tooltip, keyword, badge, panel, preview or JSON-field-that-JS-renders which does tell the affected player, and re-read the rule to check that it is live (reachable with current data, not removed or overridden: rules_defines.jsonc and global_defines_alt.jsonc override global_defines.jsonc) and that the numbers are right. "partly" = real but overstated, or shown somewhere weak. Re-rate impact/frequency soberly for a human player in a normal game. Give one verdict for every index.

CLAIMS:
${JSON.stringify(fs.map((f, index) => ({ index, ...f })), null, 1)}`
const sweep = (areas, p1, p2) => pipeline(areas,
  ([k, d]) => agent(finderPrompt(k, d), { label: 'find:' + k, phase: p1, schema: FINDINGS }),
  (r, [k]) => {
    if (!r) return { area: k, findings: [], failed: 'finder' }
    if (!r.findings.length) return { area: k, ...r }
    return agent(verifyPrompt(k, r.findings), { label: 'verify:' + k, phase: p2, schema: VERDICTS })
      .then(v => ({ area: k, well_covered: r.well_covered, not_checked: r.not_checked,
        findings: r.findings.map((f, i) => ({ ...f, check: v ? v.verdicts.find(x => x.index === i) || null : null })) }))
  })
const first = (await sweep(AREAS, 'Sweep', 'Verify')).map((r, i) => r || { area: AREAS[i][0], findings: [], failed: 'stage' })
log(first.map(r => r.area + ':' + r.findings.length + (r.failed ? '(FAILED)' : '')).join(' '))
const digest = first.map(r => ({ area: r.area, failed: r.failed, titles: r.findings.map(f => f.title + ' [' + (f.check ? f.check.verdict : 'unverified') + ']'), not_checked: r.not_checked }))
const plan = await agent(`${COMMON}

You are the COMPLETENESS CRITIC. Below are the areas swept, the titles found, and what each auditor admits not checking. Look through the repository's rules tree (ffh-core modules, data/json tables, docs/PORTING.md "Changes from FFH2" headlines, newest systems in git log) and name the ground most likely to hold further high-impact invisible effects that nobody covered. Return 2 to 5 areas, each a self-contained brief with files and the questions to ask. Re-issue a failed area as one of them. Do not repeat what is covered.

${JSON.stringify(digest, null, 1)}`, { label: 'critic', phase: 'Critic', schema: { type: 'object', properties: { areas: { type: 'array', maxItems: 5, items: { type: 'object', properties: { key: { type: 'string' }, brief: { type: 'string' } }, required: ['key', 'brief'] } } }, required: ['areas'] } })
const known = digest.flatMap(d => d.titles)
const gapAreas = (plan ? plan.areas : []).map(a => [a.key, a.brief + '\nALREADY FOUND, do not report again: ' + known.join(' | ')])
const second = gapAreas.length ? (await sweep(gapAreas, 'Gaps', 'Gaps')).map((r, i) => r || { area: gapAreas[i][0], findings: [], failed: 'stage' }) : []
return { first, second }