# The audit: checks that two descriptions of an entity agree

An entity (a unit, building, spell, tech, civic...) is described in several independent places: its
data row, its written text, what the rules do, what the AI thinks it is worth, and what the AI does
with it in games. A bug is two of these disagreeing. These checks compare them. Built in December
2026; the findings of that round are in `docs/audit/findings.jsonl`, and `docs/audit/WHERE.md` says
where it stopped.

## Check 1: the texts against the data

A strategy, help or pedia text is prose. Nothing in the engine reads it, so nothing notices when a rule changes and its text does not. Two instruments look for that.

### The automatic check: `crates/ffh-play/tests/audit_text.rs`

**What it compares.** Every text that a row names in `strategy`, `help` or `civilopedia` is split into sentences. A sentence that states a rule in a form the test knows becomes a claim, and the claim is checked against the entry's row in `data/json` or against the help lines the client generates from the row (without the written help some of them repeat). The kinds: unlimited specialists, hurry, draft, effect numbers ("+20% Gold", "+1 Happy from Market"), requirements ("Requires X", "X state religion required"), what a tech allows ("Allows the Moat"), limits per player, stats, cost, level, starting promotions, immunities, abilities, upgrades, "replaces", "can only join", affinity, the Armageddon counter, a ritual's spell, what a state religion gives, links to entries, and names of entries the game no longer has.

**What a claim is about.** The entry that shows the text, or the one its sentence opens with ("A Mage ..."). On a concept page it is the last one named before the claim. A text several entries share is right if it is right for one of them.

**Run it.**

```
tools/agents/build-tree.sh --test -- -p ffh-play --test audit_text -- --nocapture
```

`AUDIT_TEXT_ALL=1` also prints the sentences that nothing read (`unread number` marks those with a number), and the wrong claims on pages nothing shows.

**Read it.** First comes the coverage: claims and wrong claims by kind, what was not judged and why, and how many sentences were not read. A failure prints `kind`, text key and claim, then the sentence and what the data says. Correct the text (or the data), or add the line with a reason to `crates/ffh-play/tests/audit_text_allow.txt` (tabs between the fields). A reason that starts with `UNTRIAGED:` marks a finding nobody has decided on. A listed claim that no longer fails is an error, so the list only shrinks. Nearly every kind has a floor (`FLOORS`): if a change makes the test read far fewer claims, it fails instead of passing on nothing.

**Limits.**

- It reads a minority of the rules sentences: about 215 of 1420 when it was built, and about 95 of the 406 that hold a number. Most of the rest state effects in the code of spells, cards and events. A pass says nothing about a sentence it did not read.
- It does not report an effect the row has and the text leaves out. For spells a list stands in: each spell with a callback, delay, population change, or limit has a line with a reason in `crates/ffh-play/tests/audit_spell_help.txt`, and `every_scripted_spell_has_had_its_help_judged` fails for a new one or a changed callback until someone has compared its functions with its help.
- It trusts the generated help: a help line that misstates its row is not found here.
- It does not read events, diplomacy or interface texts.
- About 200 concept pages and hints are shown nowhere. Their errors are counted and do not fail.
- In a pedia story only capitalised names count, and abilities are not read.

### The reading sheets: `tools/audit/entity_sheets.py`

For what no parser reads, a sheet puts the places that must agree next to each other: the row (without empty and art fields), its class, its written texts, the generated help, an event's trigger, the rows that name it, excerpts of other texts that mention it, the source of its hooks, and the lines of `ffh-core` and `ffh-ai` that name its type. It judges nothing.

```
python3 tools/audit/entity_sheets.py --bin DIR/ffh-play --out OUT [--batch 10] [--table civics,spells]
```

It takes about 3 seconds and writes `OUT/NNN_<table>.md`, about ten related entities a file and at most 60 KB, and `OUT/index.json` (the batches with their entities, and under `cut` the sheets that were shortened).

**Read a sheet** by looking for two parts that disagree: a text that promises what the row lacks, a number the hook's code contradicts, a requirement one place has and another does not, an AI term for an effect that is gone.

**Limits.** Code is found by the type, class and hook names in it. A rule that works through a field (`specialist_valids`) does not name the entity and is not on its sheet. Art, sound, `asset`, `power` and advanced start fields are left out without a note. Long lists are capped, and each cap says how much it left out.

## Check 2: fields no rule reads

**What it compares.** The data against the rules: every field of the info structs (`crates/ffh-data/src/infos/*.rs`) that some entity sets, against the code that reads it. The loader already warns about a JSON key that no reader looks up. This check finds the next gap: a key read into a field that the rules then ignore, so the data (and often the help text) promises something the game does not do. It also lists values that can never matter: a reference or a per-type entry naming a type no game can have.

**Two parts.**

- `crates/ffh-core/tests/audit_fields.rs`, a cargo test. It scans the source of ffh-battle, ffh-data and ffh-core and fails on a field with no read that is not listed in `crates/ffh-core/tests/audit_fields_allow.txt`, and on a listed field that is gone or is read now.
- `tools/audit/fields.py`, the full report. It infers types more thoroughly, says who reads each field (a rule, the AI, the client, the frozen benchmark, or a rules function nobody calls), which entities set it, whether a rule only adds it to state nothing reads back, and which values can never matter.

**How to run it.**

```
python3 tools/audit/fields.py                              # the findings, about 9 s
python3 tools/audit/fields.py --field UnitInfo.pillage     # one field: entities, every read
python3 tools/audit/fields.py --values                     # only the values that can never matter
python3 tools/audit/fields.py --all                        # every field, as TSV
tools/agents/build-tree.sh --test -- -p ffh-core --test audit_fields
```

The script exits 1 when a finding has no reason in the allow file, or an entry there is out of date.

**How to read it.**

- `NEW`: no reason is listed. Make a rule read the field, remove it, or list it with a reason.
- `Open (UNTRIAGED)`: known, and nobody has decided yet. `core for play` means that a function of ffh-core reads the field and only the client asks it; `core, uncalled` that nothing calls it; `-> Player.assets` that a rule only adds the field to state no rule reads back.
- `Explained`: ignored for a reason. After each field: how many entities set it, and who reads it (`cppai` is the frozen benchmark).
- `Neither set by any entity nor read by a rule`: leftovers of the FFH2 schema.
- `Out of date in the allow file`: the rules read the field now; remove the entry.
- `Values that can never matter`: an obtainable entry names a type nothing trains, builds, places, casts or hands out.
- `Entries nobody can have`: rows of the data that are unobtainable themselves. Some are meant to be (`TECH_NEVER`).

**The allow file.** `because: <reason>` applies to the `Struct.field` lines after it; `*` stands for any struct or any run of characters. Keep a pattern as narrow as its reason: `*.ai_*` would also cover the handicaps' `ai_growth_percent`, which is a rule. A reason starts with `UNTRIAGED:` for an open finding, `read:` when a rule does read the field but the test's scan cannot tell whose field it is, and `script:` when the test sees a read in ffh-core that `fields.py` knows is not a rule's.

**Limits.**

- It does not judge whether a rule that reads a field does the right thing with it.
- The test counts every read in ffh-core as a rule's; only `fields.py` sees that nobody but the client or the AI asks. Run the script as well as the test.
- A field under `read:` that loses its reader is noticed by the script, not by the test.
- Obtainability is generous (any type named in ffh-core or in `global_defines.jsonc` counts as obtainable), and it knows only two rules that hand out types by a flag, animals and mutations. Check a listed entry in the code before removing it.
- Skipped: `InfoBase` (names, icons, texts), `global_defines.jsonc`, tests, telemetry, and the entries of cards taken out of the game (`docs/EXILED_CARDS.md`).

## Check 3: what each entity does, and which fields do nothing (`ffh effects`)

**What it compares.** For each entity of the data (a civic, building, unit, promotion, spell, tech, event and so on) the check builds one small game by hand, uses the entity through the real rules functions, and asks the rules about a thousand questions about the players, cities, units and tiles.

1. *With and without the entity:* what the entity changes. Effects written in code show here too.
2. *With and without each key:* the same game replayed on data loaded without that key. If no answer changes, the key does nothing, or it needs a condition the game does not have.

The scenario is written down once, from the unchanged data, and every replay follows it, so a difference comes from the rules and not from the check. Every replay is its own process. Nothing here draws from a played game's random numbers or changes the data on disk.

**How to run it.**

```
ffh effects --entity CIVIC_CASTE_SYSTEM,CIVIC_GUILDS --out smoke.jsonl   # first: must flag nothing
ffh effects --table civics --out civics.jsonl                            # one table
ffh effects --per-key 3 --jobs 4 --out effects.jsonl                     # each key on up to 3 entities
ffh effects --jobs 4 --out effects.jsonl                                 # everything
python3 tools/audit/effects_report.py effects.jsonl [--table T] [--key K] [--list N]
python3 tools/audit/effects_report.py effects.jsonl --entity CIVIC_GUILDS
```

A full run replays about 32,000 keys, `--per-key 3` about 2,800, besides two runs for each of the 3,500 entities. Time the first command before starting a long one. Other options: `--no-ablate` (only what the entity changes), `--diff-lines N`, `--timeout SECONDS`.

**How to read it.** Each key of an entity has one result:

| Result | Meaning |
|---|---|
| `effective` | An answer of the rules changed, or the game's own state did (gold, damage, a promotion). `phase` and `by` say where it showed first |
| `stored` | Only the field that holds the value changed. Nothing asked reads it |
| `none` | Nothing changed |
| `default` | The value is the default: the row reads the same without it |
| `breaks` | The game panics or hangs without the key. It counts as read |
| `skipped` | Not tried; `why` gives the reason |

The phases are `start` (the game as the rules start it), `gate` (the refusal with each prerequisite left out in turn), `now` (right after use), `trained` (units trained then), `fight` (battles and previews) and `turns` (five turns later).

The report starts with what was covered and skipped, then lists the findings, the strongest first: keys that change nothing for any entity, keys that change nothing for some, keys that are only stored, entities the rules refused, and entities whose use changes nothing. Beside each key it shows where the code reads a field of that name:

- *read at file:line*: look there for the condition the scenario lacks before calling the key dead.
- *read only through ffh-data's functions*: the rules get the value from a function of the data crate.
- *NO RULE reads it*: only the AI or the client does.
- *NOTHING reads a field of that name*: a dead field, unless the loader turns the key into fields of other names. Search `crates/ffh-data` for the key.

A `none` is a question, not a verdict: confirm it in the code.

**Limits.**

- One scenario cannot hold every condition. Air units, nukes, most naval cases, effects later than five turns and rare random outcomes can show as `none`.
- A spell the rules refuse to cast here, or an event trigger that finds nothing to fire on, has only its prerequisites tried. Its other keys are `skipped`, and the entity is listed with the refusal.
- `effective` says that something changed, not that the amount is right or that the text describes it.
- Texts, art and fields only the AI reads are not tried. Leaders are tried three to a key.
- Tables that cannot be used inside one game (game speeds, handicaps, world sizes, corporations, victories) are not covered.
- `control` lists answers that differ between two replays of the same data. None are expected; if there are any, the rules are not deterministic there, and those answers are ignored for that entity.
- When a new stored field holds the game's own state and not a modifier, add it to `STATE` in `crates/ffh-cli/src/effects.rs`, or changing it is reported as `stored`.

**Spells its scene cannot cast.** `ffh effects` counts a spell that nobody can cast in its scene as
"not cast", which is no verdict on the spell. `crates/ffh-core/tests/audit_cast` casts those in scenes
of their own and compares the state before and after with the text. When a new spell shows up as "not
cast", add its scene there. The 10 battle spells that only Wonders give have none.

## Check 4: the original (`tools/audit/xml_diff.py`)

**What it compares.** Every row of `data/json` (cards included) with the row of the same type in FFH2 0.41's XML, key by key, the defines, and `data/text/en.tsv` with the original texts. Values are normalised first: a key left out is its reader's default (`crates/ffh-data/src/infos`), order and the form of booleans do not count, renamed keys (docs/DATA.md, "Keys from the old XML") and converted scales are mapped. Each difference is then explained, in this order:

1. by a rule of `tools/audit/xml_diff_explained.json`: a change of a whole system, with a pattern, a reason and a doc reference;
2. by a paragraph of `docs/PORTING.md`, an area doc or a commit message that names the entity and states the change: its new value, with the key or the old value.

What is left is a change nobody wrote down, so perhaps one nobody meant.

**How to run it** (about 7 seconds, no build):

```
bash tools/fetch-reference.sh                                  # once: FFH2 0.41 into /home/user/ref
python3 tools/audit/xml_diff.py --ref /home/user/ref --ref VENDORED --out xml_diff.txt
python3 tools/audit/xml_diff.py --ref ... --entity CIVIC_GOD_KING   # one entity: rows, texts, docs
python3 tools/audit/xml_diff.py --ref ... --all                     # also what is explained
python3 tools/audit/xml_diff.py --ref ... --probe                   # how many invented changes it would miss
```

`VENDORED` is the port's old copy of the XML (`xml/` and `text/`). A table is read from the first reference that has it. The checkout goes first because it is FFH2 as released; the vendored copy already holds some of this game's changes (the palaces' production, for one) and is needed only for the files FFH2 inherits from Civ4 (yields, hurries, climates...). In the fetched directory, FFH2 is read first and stock Civ4 after every other tree. `$FFH2_REF`, separated by `:`, replaces `--ref`. The exit status is 0 with differences and 1 without an original.

**How to read it.**

| Section | What it lists | What to do |
|---|---|---|
| 1. Unexplained | changed values and entries that no doc or commit names | a lead: document it or undo it |
| 2. Weak | a paragraph names the entity, not this change | read the paragraph; if it does not cover the change, as 1 |
| 3. Key without the change | the doc names the entity and the key, but not this change | the doc's number may be old |
| 4. Row changed, text did not | "states the old value" is nearly always a wrong text; "speaks of what changed" is to be read | fix the text, or add it to `read` with the reason it is right |
| 5. Removed names | shown rules texts that name something removed or renamed | fix the text |
| 6. Removed mechanics | shown rules texts, unchanged since FFH2, about a mechanic a doc says is gone (`gone_words`) | fix the text, or add an `except` with its reason |
| 7. Text changed, row did not | the rule changed in the code, the text was wrong before, or it is wrong now | check the code |
| 8. Dropped keys | original keys nothing reads, and whether the C++ read them | a lost rule if the C++ read it |
| 9, 10. Explained | counts by rule and by paragraph | nothing |
| Coverage | tables, texts and what was not compared, with the reason; rules and exceptions that no longer match | keep it free of "no reason given" and "problems" |

**Adding a rule.** Give an `id`, the patterns (`table`, `type`, `key`, `kind`, `old`, `new`; each must match in full, and one left out matches everything; for an added entry `new` is its file), a `why`, and a `doc` reference (`file: words that are in it`). Give `new` when the doc states the value: without it the rule accepts any value. `silent` marks a change no text needs to mention. `key_words` are the words docs and texts use for a key, `doc_words` those only docs use. Do not write a rule for a change no doc records: document the change first.

**Limits.** It finds drift, not errors FFH2 already had: a row and a text that are both as in 0.41 are "identical" even when they disagree (Caste System's "unlimited" specialists). Most rules explain a key and not its value (the third line of the report counts them), so a wrong number in a stat sheet is not seen here. A paragraph can explain a change by accident: `--probe` invents 6000 changes, the same ones every run, and counts those that would pass as documented (109 when this was written); `--all` prints each explained value with its paragraph. An added entry counts as documented once a doc names it or its card. Texts the client generates belong to check 1.

## Invariants over many games

Plays AI games and looks, after every turn, for things the rules do not allow: a second Infernal civilization, a world unit that is there twice, a unit trained without its technology, an event that fired again. The code only reads the game: it draws nothing from the game's RNG and changes no state.

- `crates/ffh-harness/src/check.rs` compares the game's redundant bookkeeping at one moment (every `FFH_STRESS_CHECK` turns, default 5).
- `crates/ffh-harness/src/history.rs` remembers the turn before, so it can see what happened a second time and what something lacked when it was made.

### Running it

| `FFH_AUDIT` | What `ffh-stress run` does |
|---|---|
| unset | as before: `check.rs` only, and a panic at the first disagreement |
| `collect` | checks both every turn or every few turns, plays on, and lists every violation at the end |
| `panic` | checks both and panics at the first violation |

With `FFH_AUDIT_DIR=DIR`, each game also writes its list to a file in `DIR`, saved every 25 turns. A batch needs this, because `batch` does not pass on what its games print.

```
D=/tmp/audit-inv; mkdir -p $D
FFH_AUDIT=collect FFH_AUDIT_DIR=$D <built>/ffh-stress batch --matrix speed,civs,teams,victory,random --turns 2000 --jobs 4 --timeout 7200 --out $D/batch.tsv
```

That is 98 games. `--matrix civs,teams` is 36.

### Reading it

Each violation is one line of JSON: `kind`, `turn` (first seen), `last_turn`, `times`, `player`, `detail` and `game` (the arguments that play it again). Violations that differ only in numbers are one line. A game that panicked has a line of kind `panic`. The last line, of kind `coverage`, counts what was judged and what was passed over (`skipped: ...`). Read it with the violations: a kind with nothing judged has shown nothing.

| Kind | What must hold |
|---|---|
| `unique-civ` | the Infernals and the Mercurians arrive once a game |
| `unique-leader` | a player added during the game does not take a leader some player has or had |
| `dead-player` | a dead player has no units, cities or deals, and from the next turn no armies or tiles |
| `class-count` | the unit and building counts the class limits read equal a recount |
| `range` | nothing is negative or over its bound (gold, food, population, damage, timers, the counter) |
| `world-unit`, `world-unit-again` | a world unit is one at a time, and does not come back once gone |
| `equipment` | an item that is one object is in one place |
| `world-wonder`, `national-wonder`, `national-unit`, `project` | limits are kept |
| `building-unmet`, `unit-unmet` | what a city finished from its queue had its requirements |
| `abandon` | a unit that leaves without its state religion or civic does leave |
| `religion` | a religion is founded once, and no city follows one nobody founded |
| `armageddon` | a card is played once and at its threshold, and the ending is not undone |
| `vassal-winner` | a team that is a vassal does not win (a winner may become a vassal in the turns played after the victory) |
| `trigger-twice`, `trigger-unmet` | an event trigger fires as often as it may, for a player who meets its conditions |
| `once-spell`, `world-spell`, `cast-unmet`, `project-unmet` | spells are cast, and projects completed, by those who may (a Tolerant leader's city: its founder's projects, but its owner's world ritual) |

The other kinds (`slots`, `vassals`, `cities`, `units`, `armies`, ...) are the sections of `check.rs`.

A deliberate exception is in the code with its reason: the tables at the top of `history.rs`, or a comment at the check. For example, Carcosa rises for new Infernals where the first have been destroyed. Before calling a violation a bug, read the rule; if the rule is meant, add the exception there.

### Limits

- A requirement counts as missing only if it was missing both the turn before and now. The rules test it in the middle of a turn, and a resource lost since would otherwise be reported. A trained unit's resources are read at the moment of training (the telemetry's `trained` line, docs/TELEMETRY.md), which also names the city. A building's are not: one given by an event while the same building stood in that city's queue, or built with a resource held only in mid-turn, can be reported wrongly.
- Buildings and units that did not come from a queue (events, spells, cards, captures) are not judged by their requirements. The coverage counts the buildings, and the units a city trained that were not in its queue the turn before (the muster pool's, an order given and finished within the turn).
- Casts are read from the telemetry, which has the caster's type and level and not its promotions or tile.
- First-to-discover rewards, places and counts of buildings, and script requirements are not checked.
- Two teams that each cast the same once-only card spell and then join by a permanent alliance are reported wrongly.
- A batch shows only what its games reach. The rare cases (the second Infernals, an item in two places) have unit tests in `history.rs`.

## Reachability, usage by civilization, and waste (checks 6, 9 and 12)

`ffh usage` plays one AI game, the same one `ffh stats` plays with the same options, and writes one JSON object: for each player and entity, at how many samples (one every 5 turns) it was legal, whether the player had it, and the gate of the rules that refused it. `tools/audit/usage.py` plays the batch and reads it.

```
python3 tools/audit/usage.py closure --top 0                  # check 6 without a game
python3 tools/audit/usage.py closure UNIT_X                   # how UNIT_X can be had, by civilization
python3 tools/audit/usage.py run --bin $B/ffh --out DIR       # 24 games, 4 at a time; goes on where it stopped
python3 tools/audit/usage.py report DIR --json FILE           # the three reports, and all of it uncut
python3 tools/audit/usage.py report DIR --check 9 --civ INFERNAL --top 0
python3 tools/audit/test_usage.py                             # its own tests, after a change to it
```

Use one DIR per build and per set of options: a game whose file is there is not played again. The forced civilizations rotate over every playable one; the Infernals are in every fourth game from the start and the Mercurians in every eighth.

It only observes. Readings are taken between turns through `&Game`, and nothing draws from the game's RNG. The `checksum` in the JSON must equal the final checksum `ffh bench` prints for the same options: compare them after a change to `usage.rs`.

**Check 6, what nobody ever had.** The data's side is a closure: from what a civilization starts with, everything that each way of getting something (training, upgrades, spells and the scripts they call, events, stronghold Wonders, great people, lairs, ..) leads to. The games' side is what players had.
- *No path*: nothing in the data or in the rules' code leads to it. The chain after `<-` ends at the thing that has no way at all.
- *Only the rules' code names it*: read the place given; a name in the code does not prove that the code gives it.
- *A path exists, never had*: with the seats that could have had it and the gates that refused it.
- *Had, though the closure finds no path*: a gap in the closure, to be fixed in `Closure.ways`.

A card's tech comes only with a stronghold (docs/STRONGHOLD_WONDERS.md), and a game places 3 to 12 of the 53 Wonders, so one that nobody held is usually chance. The 50 cards taken out of the game (docs/EXILED_CARDS.md), with all that their files hold, are only counted, unless a player had one: then the entry is listed as had without a path.

**Check 9, what each civilization chose.** Units, buildings, projects, and builds count as chosen when the player made them: a building in a captured city or the free disciple of a religion's tech is no choice. (Of a civilization's own content, what it had and could never make counts as chosen.) First each civilization's own units, buildings, spells, hero, and world spell, the ones never chosen on top. Then what a civilization never chose although it was legal for 20 samples or more and at least a quarter of the other civilizations' seats that could, did (for a civic the AI holds worthless, any seat). The states:
- *tech never reached*: in no seat did a gate asked after the tech refuse it;
- *never legal*, with the gate: the most common one asked after the tech, and in how many seats. `upgrade_only`: no city makes the unit, only an upgrade from a unit of its level;
- *legal, no value*: the AI values it at 0 or less;
- *outbid*: it has a value, but something else was worth more;
- *worth more, not adopted*: a civic worth more than the adopted one in most samples, and still not adopted;
- *legal, not chosen*: no value is recorded (units, projects, religions, builds, and buildings the player got another way).

**Check 12, waste.**
- *Settlers and units idle* for 20 turns in a row or more: no move, fight, cast, healing, or work. City guards, the first two fighters of a city, summons, caravans, armies at a siege or a raid, patrols and escorts, and units lent, aboard, or held are not judged; their unit-turns are printed. `+muster`: its army waits for units.
- *Spells cast without any effect.* With the telemetry's `cast_state` event, nothing that it compares changed (docs/TELEMETRY.md, "Events"); files written before 2026-12-23 miss a fortification, a familiar's bond, a moved storm and a cleaned hell counter (Sanctify on tundra, snow or water). Without it, casts whose spell has an effect that the telemetry does not see are listed apart, not judged.
- *Buildings that change nothing where they stand*: at the end of the game each building is taken away on a copy, and every field of the city, its owner, its team, and its area is compared. Buildings with an effect that the rules read when it is used (a unit unlocked, a promotion offered, a building the code names) are in a table of their own.
- *Buildings that change only percentages or conditions that give nothing there*: a stored percentage moves, but the city's yields, commerce, happiness, health, and great people points do not.
- *Techs none of whose unlocks was used* by a player who knew them for 30 turns. Those that were a step to a later tech, or have an effect of their own, are listed apart.

**Limits.** A path that hangs on an alignment, the Armageddon counter, or a Python requirement counts as open. Spells cast inside battles are not counted by the telemetry, so checks 6 and 9 leave out battle spells and bound summons, and check 6 the units that only those summons make. A building's value is taken at no threat, so a defensive building's is a lower bound. A promotion is legal when the unit's class may be offered it, whatever this unit drew. A specialist slot or free experience counts as an effect, used or not. What the settlers were told is the player's record of the turn, so several settlers share it. A WARNING about a field that nearly every building moves means that it is bookkeeping: add it to `BOOKS` in `usage.rs`.

## Check 7: rule exceptions

Some flags change a general rule for a few civilizations, leaders, civics, cities or units: `ignore_food` (the Infernals' and the Necropolis's cities eat nothing), `no_unhappiness`, a city cap, a unit that heals only in one kind of city. AI code that reads the quantity without knowing the flag is wrong for its holders only, which an ordinary game does not show. The case that started this check: `specialist_value` in `crates/ffh-ai/src/empire.rs` stops when food would go negative, so unlimited specialist slots are always worth 0 to a civilization that ignores food.

**What it compares.** `crates/ffh-ai/tests/audit_exceptions.txt` holds the reviewed list:

- every rule-exception flag of the info structs, with the quantity it changes and where the AI handles it, or why it need not. For traits, civics, civilizations and religions that is every field; for buildings, promotions, units and their battle blocks, every switch (a bool, a reference to another entry, or a list of them);
- every function of `ffh-ai` that reads food, happiness, health, specialists, settlement sizes, the C++ site and resource values, or an owner's unit and building table;
- every function of the rules that names a civilization, trait, civic, leader or religion, and every game option.

The test compares the list with the source and the data. A new flag, reader, hardcoded name or option fails until it has a row, and a row that names something gone fails too. Rows are keyed by file and function, not by line. Test modules and files declared `#[cfg(test)] mod name;` are left out.

**How to run it.**

    python3 tools/audit/rule_exceptions.py                      # the open rows and the totals, about 2 s
    python3 tools/audit/rule_exceptions.py --flag ignore_food   # one flag: holders, rules functions, every AI reader
    python3 tools/audit/rule_exceptions.py --all --json OUT     # the whole table
    tools/agents/build-tree.sh --test -- -p ffh-ai --test audit_exceptions

**How to read it.** Each row has a verdict:

| Verdict | Meaning |
|---|---|
| handled | the AI has code for the flag |
| safe | the AI asks a rules function that applies it, or it cannot matter there |
| plain | no exception to a rule: a number, a name, a requirement, a gift |
| dormant | no data entry sets it; the test fails when one does |
| unread | no rule reads it; the test fails when one does |
| unhandled | wrong for the flag's holders; the reason starts with `UNTRIAGED:` |
| unclear | not settled by reading; the reason starts with `UNTRIAGED:` |

An entry named as a holder of an open flag is not itself wrong: the open point is how the AI treats the flag.

When the test fails, read the function it names, ask whether it is right for the holders of each flag on that quantity (the `tokens` rows say what to ask instead of the raw value), and add the row. When a finding is fixed, change its verdict and reason. A file that decides nothing, such as an instrument, gets a `skip` row.

**Limits.**

- Only the seven quantities with a `tokens` row are scanned for readers. For other flags the verdict is one reading of the code.
- The scan is textual: a quantity read through a helper with an unrelated name is not seen.
- A listed function that changes later does not fail: the row says it was reviewed once.
- The findings come from reading, not from played games. Confirm one in a game before fixing it.
- Not listed, with reasons in the list's header: numeric modifiers of buildings, promotions and units, leader personalities, events, spell targeting flags, names of single promotions, buildings and units in the rules, and `crates/ffh-cppai`. Temporary player states set by spells (disabled production, research or casting) have no row either.
- The test and the script apply the same rules in two languages: change both together.

## Decision log (check 8): what decides the AI's choices

**What it compares.** At each recorded choice of a civic, religion, tech, building, project, unit, production step, promotion, spell, tile improvement and specialist, the AI's chooser names every legal option, its value split into terms (what one named line of the value function adds), and the pick. The recorder is `crates/ffh-ai/src/decision_log.rs`; the calls are in the choosers and value functions. It reads and counts only: it never draws from the game's RNG, and a game must end on the same checksum with it on or off.

**How to run it.**

```
mkdir -p DIR
FFH_DECISIONS_FILE=DIR/7.json ffh stats --seed 7 --civs 8 --turns 300 > /dev/null   # one file per game
python3 tools/audit/decisions.py DIR [--min 20] [--share 50] [--kind civic] [--leader hyborem] [--json OUT]
python3 tools/audit/decisions.py DIR --show --leader hyborem --kind civic            # terms and whole decisions
```

Add games with `--civ CIVILIZATION_INFERNAL --leader LEADER_HYBOREM`: Hyborem otherwise plays only where he is summoned. Write `--json` outside DIR.

**How to read it.** The coverage block comes first: the files refused, the kinds with no decision, how many picks were *contested* (won a comparison of two or more values) or *uncontested* (a rule or ladder step chose, there was one option, or the pick was outscored), the share of the values no term names (`other`), and what fell under `--min`. Then:

- **One term decides for one leader / for everyone.** A term is *decisive* in a pick when, taken out of every option, another option (or doing nothing) would have won. Over 50% of the contested picks, the rest of the value function hardly matters. The first list shows the other leaders' median beside it. Known case: `favourite_civic` for Hyborem in `civic/CIVICOPTION_LABOR`, about 400 of Apprenticeship's 409.
- **Always worth 0 or less though legal.** The AI cannot want the option, or some leaders cannot ("only for N of M leaders").
- **The value never varies.** The same number at every decision: the value does not read the situation.
- **Never picked.** The mean score by which it lost, and the terms that cost it most (negative: the pick had more of it). "Never compared with a pick" means a rule or a ladder step came before every comparison.

A row is a question, not a bug: a term may rightly decide (a found religion, the only defender). Where a kind has one base measure and the alternative is to do nothing (an improvement's `worked_yields`, a summon spell's `summon`), that term decides by definition. Look at `--show` before writing a finding.

**Limits.**

- Production is a ladder: the first step that wants something decides, so most legal buildings and units are listed as *unvalued*. The rules of the kind `production` count the steps.
- A factor is logged as the amount it changed, so a decisive factor is approximate.
- An improvement is one option per build, on its best tile. A specialist decision asks what one citizen could do instead, with all the others in place.
- Not recorded: orders pushed outside the main chooser and the governor (settlers, caravans' own, card and world rituals), spells a civilization's module casts itself, card choices, free promotions, civics adopted by a deal or the council, the values of processes, and citizens removed from a shrinking city.

## Check 10: sanity tests on the AI's value functions

`crates/ffh-ai/src/sanity.rs` (a test module) values every building, civic, event option, improvement, project, promotion, religion, spell, tech, trait and unit in 13 constructed situations, with the data as they are and with patched copies (`GameData::load_patched`), and compares the two values. No game is played.

| Property | What must hold |
|---|---|
| `P1` | An entry with its effects taken away is worth no more than what is left: upkeep, price, and effects written in code. |
| `P2` | A stronger effect is never worth less, a stronger drawback never more, and taking a wanted flag away never raises the value. |
| `P3` | Two entries with the same effects are worth the same in the same place. |
| `P4` | An effect that cannot be used adds nothing: sea yields without a sea, a resource's happiness without the resource, food to a civilization that eats none. |
| `P5` | More of what an entry needs (hammers, commerce, resources, citizens, a state religion) never lowers its value. |
| `USE` | A civic with unlimited specialists is worth more than the same civic without them, in a city of a civilization that ignores food. |
| `KEYS` | Every key of the tables is classified in `KEYS`, so a new effect is not skipped. |

**Run.** `tools/agents/build-tree.sh --test -- -p ffh-ai sanity`. Every finding, with values and coverage: `FFH_SANITY_PRINT=1 cargo test --release -p ffh-ai sanity -- --nocapture`.

**Read.** A finding is `property table entity field`, followed by the situations and values where it shows. Findings are grouped by cause (the same property, table and field). The test passes when the findings are exactly those of `crates/ffh-ai/src/sanity_allow.txt`: one line each, `property table entity field | reason`, where a word may end in `*`. A line that matches nothing fails the test, so remove it with the fix. `UNTRIAGED:` marks a finding nobody has judged. For a new finding the test prints the line to paste; a cause with more than 4 findings gets one line with `*`, which also covers entries added later.

A finding is a question, not a verdict: the value may be right and the property too simple for it. In `P1` the last word says what kind it is: `favourite` (a leader's favourite is worth a flat bonus), `battle_only` (a battle spell), `scripted` (a spell whose effect is in code), `all` (the rest). In `P3` it is the other entry.

A new key in a data table fails `KEYS` until it is added there as `Good`, `Bad`, `Fixed` (wanted, but its number has no direction or is a price), `Other` (no direction) or `Keep` (no effect).

**Limits.**

- It tests directions and zeros, not sizes: a value ten times too high passes.
- An effect is tested only where a situation uses it. The full report lists the fields whose change moved no value anywhere.
- Terms written in code by an entity's name (`code_effects`, `ext`) count as legitimate in `P1` and `P3`.
- Buildings of one civilization are left out of `P1` and `P3`, improvements on a resource out of `P1`, and civics that also give a free specialist (Liberty) out of `USE`.
- Unit keys that are not in `KEYS`, and keys without a direction, are not stepped.
- Tables the AI builds once per process (tech unlocks, spells valued by name) come from the real data; a patch does not reach them.
- Unit roles and projects are read in two situations only.
- Failures are confirmed one change at a time for up to 40 loads; the rest are marked `[not confirmed alone]`.

## Check 11: forced choice

**What it compares.** The AI's values are only as good as the games they lead to. This check takes one position, forces one option for one player, plays on, and sets the result beside the same game in which the AI chooses. An option the AI values at 0 and never takes, and that raises production in nearly every seed, is a bug in the value. The case it was built for: the Infernals never adopt Guilds; forced, their production rose from 33 to 84 a turn and was higher in 21 of 22 paired seeds.

**The instrument** is `ffh force` (`crates/ffh-cli/src/force.rs`, whose header lists every kind, place and flag). It is not an AI switch: `ffh-ai` does not know of it. It resumes a save like `ffh resume` and wraps the controller of one player.

```
ffh force SAVE --player CIVILIZATION_X --choice civic:CIVIC_GUILDS --turns 35 --reseed 1 --pair
ffh force SAVE --player 2 --list civic          # the options of its next review: values, pick
ffh force SAVE --player 2 --status --choice civic:CIVIC_GUILDS     # legal now? in effect?
```

Kinds: `civic`, `tech`, `building`, `unit`, `project`, `religion`, `promotion`, `spell`, `improvement` (`@plot:X,Y`), `specialist`. A city or unit is named with `@capital`, `@city:X,Y`, `@every` or `@unit:ID`, a number with `*N`. `--grant-tech TECH_X` gives a tech at the fork, in both branches, to make an option legal. An option is taken when the AI decides something of its kind; `--when now` takes it on the first turn it is legal, which an option needs that the AI never considers.

**Forcing the AI's own pick changes nothing.** The option replaces a pick only where the pick differs, through the rules' call the AI uses, and each replacement is counted as an intervention. Up to the first one the two branches must have the same checksum every turn. `--pair` and `force.py` test that in every comparison (`WRONG: .. part before anything was forced` otherwise).

`force.py identity` tests it with the AI's own next pick of each kind (`KIND:own`). It also requires that the AI takes that pick first: an instrument that mistook every pick for another would intervene at once and pass the checksum test. That is required for civics, religions and city orders; for the other kinds the table's last column gives the count, since their pick can be forced before the AI comes to it. Run `identity` after changing the instrument, `Controller`, or how the AI adopts civics, religions or research.

**Many positions**: `tools/audit/force.py`.

```
tools/audit/force.py identity --bin DIR --player 0,1 --seeds 1-3 --turn 100
tools/audit/force.py find --bin DIR --player CIVILIZATION_INFERNAL --choice civic:CIVIC_GUILDS \
    --grant-tech TECH_GUILDS --seeds 1-22 --from 100 --to 400 --every 20
tools/audit/force.py find --bin DIR --player CIVILIZATION_X --choice civic:all --seeds 1-10
tools/audit/force.py cases --bin DIR --rolls 8 CASES.json
```

`find` plays each seed until the player is alive with a city and the option is legal and not in effect, and forks there. `KIND:all` (civics, techs, religions) forces every legal option but the pick, one game each. `tools/ai-force.sh` does one position by hand.

**How to read it.**
- Rates (`prod`, `research`, `gold_rate`, `culture`) are means over the last 10 turns; the rest is the end's. The horizon is 80 turns for a tech, 35 for the rest.
- `higher/lower of pairs` counts forks (reseeds, with a single fork). `t` is the paired t over the same pairs. Reseeds of one fork are averaged first: they are not independent positions. With fewer than about 10 forks read it as a hint.
- `nothing had to be forced` counts pairs that are one game twice. Their difference of 0 is in the means and dilutes them.
- `the AI's value` stands beside its pick's. A value far below the pick's with a clear gain is a finding for the value function. A gain in production alone is not: look at `score`, `research` and `power` as well, since an option can trade one for another.
- `THE AI'S ORDER AGAINST THE MEASURED ONE` is Spearman's rank correlation over the options of one decision (1 the same order, -1 reversed). One decision has few options; read the mean over many.
- `COVERAGE` names every seed without a fork, every option that never came into effect, every pair whose branches ended on different turns, every pair left out because the player has no city left without the forced choice, and why.

**Limits.**
- The gain is over a fixed horizon, played by an AI that does not know the option was forced: it may not follow it up. An option that pays later than the horizon looks bad.
- A civic waits for the AI's next review, so up to 10 turns of the horizon and any anarchy pass before it works.
- Free techs and promotions, events, votes, crusades, lairs, sliders and trades cannot be forced.
- What the AI decides on a second call within one turn is not foreseen, so a promotion, cast or worker's job can be missed.
- A forced spell with a target takes the first valid one.
- A finding here says that a value is wrong, not which term: `tools/audit/decisions.py` shows the terms.

## Searching by cause

The checks above go through the entities. The other way round found more: take the causes already
fixed, group them by kind (a loop that forgets crusade Hosts, a price shown without its game speed,
a goal chosen without asking for a path), and have a reader look through the whole repository for
each group's other places. A second reader tries to refute every find. Over 1,008 findings in 47
groups this gave 69 finds with 50 faults, where the fourth reading of all entity sheets had given 18
with 12. Repeat it on the causes of the newest round until it finds nothing: the second pass, over
those 50, found 11.

Before a gate, install the WebAssembly target (`rustup target add wasm32-unknown-unknown`): without
it `tools/web-check.sh` passes but skips its three tests of the page's engine worker.
