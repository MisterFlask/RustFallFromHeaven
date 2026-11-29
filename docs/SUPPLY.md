# Supply lines (removed)

**Removed 2026-11-29** (the owner's decision). Army supply lines are no longer a concept of the
game. The owner's reasons: supply "feels like it's (1) complicated and (2) involves drawing ugly
lines across the UI everywhere that aren't actually relevant most of the time". The alternatives
shown (lines drawn only when relevant, a simpler range rule, a rations counter, supply wagons) were
declined: "just remove supply as a concept". That armies no longer have a reason to have roads
built behind a campaign was accepted with it.

**What the rule was** (built 2026-11-10): every land army outside its owner's borders needed a
supply line, the cheapest path over land back to a city of its team or a transport in an open sea,
within a budget (24: roads cost 1, open country 3). A cut line gave the army two turns of Hunger
(no healing), then Starvation (10% of full HP lost a turn, down to 25%, and 25% less damage
dealt). The line was drawn on the map for every army, and the AI refused moves beyond it, fell back
when hungry and disbanded armies starved for 10 turns with no way home.

**Where to find it:** git history. The last commit with the rule, its spec (this file), its AI
(`crates/ffh-ai/src/supply.rs`), its client and its measures is `b7dade1d`.

**What stays:**
- Siege hunger and starvation of an invested city's units, and armies held in an invested city:
  siege rules, kept **(default)**: docs/SIEGES.md, "Investment and garrison starvation" and
  "Armies held in an invested city". The defines they use are `SIEGE_HUNGER_TURNS` (was
  `SUPPLY_HUNGER_TURNS`), `STARVATION_DAMAGE_PERCENT`, `STARVATION_FLOOR_PERCENT` and
  `STARVATION_DAMAGE_DEALT_PERCENT`.
- The bump rule (a land unit bumped only to a plot connected over land to a city of its owner,
  `unit_jump_to_nearest_valid_plot`), a rule of its own **(default)**: docs/PORTING.md, "Changes
  from FFH2".
- The AI's rescue of armies stranded overseas **(default)**, now for an army overseas with nothing
  to fight: docs/AI.md, "Armies stranded overseas".
- Attrition and no healing for an army in boats out of range (docs/NAVAL.md 3.1, 3.2); out of
  range it is not hungry or starving.
