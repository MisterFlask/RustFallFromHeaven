//! Personal abilities that travel with a fighter. No map or promotion ids in the resolver.
macro_rules! choices {
    ($name:ident { $($variant:ident => $key:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub enum $name { $($variant),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub fn parse(key: &str) -> Option<Self> {
                match key { $($key => Some(Self::$variant),)+ _ => None }
            }
            pub fn key(self) -> &'static str {
                match self { $(Self::$variant => $key,)+ }
            }
        }
    }
}

choices!(Archetype {
    Air => "AIR", Body => "BODY", Chaos => "CHAOS", Death => "DEATH",
    Earth => "EARTH", Enchantment => "ENCHANTMENT", Entropy => "ENTROPY", Fire => "FIRE",
    Ice => "ICE", Law => "LAW", Life => "LIFE", Metamagic => "METAMAGIC",
    Mind => "MIND", Nature => "NATURE", Shadow => "SHADOW", Spirit => "SPIRIT",
    Sun => "SUN", Water => "WATER",
    Juggernaut => "JUGGERNAUT", Bulwark => "BULWARK", Duelist => "DUELIST",
    Mauler => "MAULER", Harpoonist => "HARPOONIST", Abductor => "ABDUCTOR",
    WitchHunter => "WITCH_HUNTER", Pikeman => "PIKEMAN", Berserker => "BERSERKER",
    Marksman => "MARKSMAN", Skirmisher => "SKIRMISHER", Breacher => "BREACHER",
    Reaper => "REAPER", Fusillade => "FUSILLADE", Physician => "PHYSICIAN",
    // A role (`Training::Role`) whose rule is the unit's own: its spell, its explosion.
    Own => "OWN",
});

choices!(Mutation {
    Tentacle => "TENTACLE", Venom => "VENOM", Maw => "MAW", Eyes => "EYES",
    Spines => "SPINES", Proboscis => "PROBOSCIS", Scythes => "SCYTHES", Warp => "WARP",
});

use super::{ActionKind, AttackPattern, BattleRng, Event, Extra, FighterIdx, Formation, Heal, Hit, Knock, Note, Run, Side, State};
use Archetype as A;

/// Juggernaut: the most one hit takes, centi-HP. A flat cap, so that it measures the blow and
/// not the body: a share of maximum HP protected a frail healer better than a soldier.
const JUGGERNAUT_CAP: i32 = 3000;
/// Bulwark: what its cover takes off each physical hit on an ally behind it in its lane, centi-HP.
const COVER: i32 = 300;
/// Duelist: evasion against melee attacks (strikes, charges, stabs).
const PARRY: i32 = 20;
/// Skirmisher: accuracy each enemy it hits loses for the battle, once.
const HARASSED: i32 = 35;
/// Abductor: the damage of the blow that seizes an enemy, percent.
const SEIZE: i32 = 60;
/// Harpoonist: more damage taken by the enemy it pulled, percent, for the battle.
const EXPOSED: i32 = 10;

// Modifiers that do not require a battle in progress. The unit card and the resolver
// use the same rules for the reference hits, including the wizard's fallback attacks.
pub fn can_crit(primary: Option<A>, kind: ActionKind) -> bool {
    kind.can_crit() || (primary == Some(A::Chaos) && kind == ActionKind::Spell)
}

pub fn effective_defense(primary: Option<A>, value: i32) -> i32 {
    if primary == Some(A::Entropy) {
        (value as i64 * 65 / 100).max(1) as i32
    } else {
        value
    }
}

fn hand_to_hand(kind: ActionKind) -> bool {
    kind.melee() || kind == ActionKind::Stab
}

fn pulls(a: A) -> bool {
    matches!(a, A::Water | A::Harpoonist | A::Abductor)
}

pub fn healing_percent(primary: Option<A>) -> i32 {
    if primary == Some(A::Physician) {
        150
    } else {
        100
    }
}

/// MAG for each point of damage a sphere adds to a hit (Enchantment) or returns (Nature).
const MAG_PER_DAMAGE: i32 = 8;

/// Extra centi-HP on a direct hit. Magic is in stat points.
pub fn direct_bonus(primary: Option<A>, magic: i32) -> i32 {
    if primary == Some(A::Enchantment) {
        (magic / MAG_PER_DAMAGE).saturating_mul(100)
    } else {
        0
    }
}

/// The primary belongs to the body. Only offensive effects follow a commanded attack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skills {
    pub primary: Option<A>,
    pub sphere: bool,
    pub mutation: Option<Mutation>,
    /// A tag, not a vector index. Morale and the opening can remove the commander.
    pub commander: Option<u32>,
    pub magic: i32,
    pub fire_resist: i32,
    pub poison_resist: i32,
    /// A Widow can feed on existing poison or follow up a venomous hit in this fight.
    pub venomous: bool,
    pub poisoned: bool,
    pub living: bool,
    pub widow: bool,
    /// A Witch Hunter's prey, as class bits: it reaches them in any row. (`Fighter::prefer` only
    /// ranks the targets in reach.)
    pub hunt: u64,
}

#[derive(Clone, Default)]
pub(super) struct Once {
    ward: bool,
    death_door: Option<u32>,
    moved: bool,
    frosted: bool,
    harassed: bool,
    chained: bool,
    mutated: bool,
    resonance: i32,
    controller: Option<usize>,
}

#[derive(Default)]
pub(super) struct Effects {
    once: Vec<Once>,
    burning: Vec<(usize, usize, i32)>,
    /// The fallen that have yet to explode, in the order they fell.
    pub(super) bursts: Vec<usize>,
}

impl Effects {
    pub(super) fn new(f: &Formation) -> Self {
        let mut once = vec![Once::default(); f.len()];
        for (i, x) in f.fighters.iter().enumerate() {
            once[i].controller = x.skills.commander.and_then(|tag| {
                f.fighters
                    .iter()
                    .position(|c| c.tag == tag && c.side == x.side && c.skills.commander.is_none())
            });
            if x.skills.primary == Some(A::Metamagic) {
                let mut others = Vec::new();
                for a in f.fighters.iter().filter(|a| a.side == x.side && a.skills.sphere) {
                    if a.skills.primary != x.skills.primary && !others.contains(&a.skills.primary) {
                        others.push(a.skills.primary);
                    }
                }
                once[i].resonance = others.len().min(3) as i32 * 10;
            }
        }
        Self { once, ..Self::default() }
    }
}

impl Formation {
    pub(super) fn anchored(&self, target: usize) -> bool {
        let x = &self.fighters[target];
        x.fixed || matches!(x.skills.primary, Some(A::Bulwark | A::Earth))
    }

    pub(super) fn priority_reach(&self, s: &State, h: usize, enemy: Side) -> Vec<usize> {
        let x = &self.fighters[h];
        (0..self.len())
            .filter(|&t| {
                let y = &self.fighters[t];
                t != h && y.side == enemy && s.on_field(t) && s.hp[t] > self.floor(h, t) && x.skills.hunt & y.class_bit != 0
            })
            .collect()
    }
}

impl Run<'_> {
    fn owner(&self, h: usize) -> usize {
        self.effects.once[h].controller.unwrap_or(h)
    }

    pub(super) fn offensive(&self, h: usize) -> Option<A> {
        self.f.fighters[self.owner(h)].skills.primary
    }

    pub(super) fn initiative(&self, h: usize) -> i32 {
        self.s.speed[h]
            + if self.begun == 1 && self.f.fighters[h].skills.primary == Some(A::Air) {
                6
            } else {
                0
            }
    }

    /// What `t`'s career adds to its evasion against an attack of `kind`: the Duelist answers
    /// melee and nothing else.
    pub(super) fn guard(&self, t: usize, kind: ActionKind) -> i32 {
        match self.f.fighters[t].skills.primary {
            Some(A::Duelist) if hand_to_hand(kind) => PARRY,
            _ => 0,
        }
    }

    /// Centi-HP a Bulwark on the field takes off a physical hit on `t`, behind it in its lane.
    /// One covers as much as two.
    pub(super) fn cover(&self, t: usize) -> i32 {
        let x = &self.f.fighters[t];
        let covered = (0..self.f.len()).any(|i| {
            let y = &self.f.fighters[i];
            y.skills.primary == Some(A::Bulwark)
                && y.side == x.side
                && self.s.on_field(i)
                && self.s.row[i] < self.s.row[t]
                && y.lanes().any(|l| x.lanes().contains(&l))
        });
        if covered { COVER } else { 0 }
    }

    /// Mirror Image always stops one attack. A Duelist instead makes the first melee
    /// attack pass an extra accuracy check, so precise attackers can still get through.
    pub(super) fn first_dodge(&mut self, h: usize, t: usize, kind: ActionKind, rng: &mut impl BattleRng) -> bool {
        if self.effects.once[t].ward {
            return false;
        }
        match self.f.fighters[t].skills.primary {
            Some(A::Mind) => {
                self.effects.once[t].ward = true;
                true
            }
            Some(A::Duelist) if hand_to_hand(kind) => {
                self.effects.once[t].ward = true;
                rng.rand(100, "Duelist dodge") < self.miss_chance(kind, h, t)
            }
            _ => false,
        }
    }

    /// Spend ONE action on the entire group. Never recurse into a second set of orders.
    pub(super) fn command(&mut self, h: usize, rng: &mut impl BattleRng) -> bool {
        let mut commanded = false;
        for i in 0..self.f.len() {
            if self.effects.once[i].controller != Some(h) || !self.s.on_field(i) || !self.s.on_field(h) {
                continue;
            }
            commanded = true;
            let kind = self.f.actions_at(i, self.s.row[i]).kind;
            if kind != ActionKind::None && !self.magic_skip(i) {
                self.act_kind(i, Some(kind), rng);
            }
        }
        commanded
    }

    pub(super) fn roll_floor(&self, h: usize, r: i32) -> i32 {
        if self.offensive(h) == Some(A::Spirit) {
            r.max(100)
        } else {
            r
        }
    }

    pub(super) fn healing_pct(&self, h: usize) -> i32 {
        match self.offensive(h) {
            Some(A::Metamagic) => 100 + self.effects.once[self.owner(h)].resonance,
            primary => healing_percent(primary),
        }
    }

    pub(super) fn personal_damage_pct(&self, h: usize, t: usize, kind: ActionKind) -> i64 {
        let hp = |i: usize| self.s.hp[i] / self.f.fighters[i].max_hp.max(1);
        let primary = self.offensive(h);
        if primary == Some(A::Abductor) && !self.effects.once[self.owner(h)].moved && self.pullable(t, primary, false) && !self.f.anchored(t) {
            return SEIZE as i64;
        }
        let extra = match primary {
            Some(A::Death) => self.kills.len().min(3) as i32 * 10,
            Some(A::Metamagic) if kind == ActionKind::Spell => self.effects.once[self.owner(h)].resonance,
            Some(A::Sun) => (self.f.fighters[t].evasion + self.s.eva_mod[t]).clamp(0, 30),
            Some(A::Berserker) => (2 * (100 - hp(h))).clamp(0, 100),
            Some(A::Reaper) if hp(t) < 50 => 20,
            _ => 0,
        };
        // Persistent Poisoned is rolled after combat. Within a fight actual damage
        // from a venomous opponent marks the target, without another RNG draw.
        let fighters = &self.f.fighters;
        let prey = fighters[t].skills;
        let feast = fighters[h].skills.widow && prey.living && prey.poison_resist < 100
            && (prey.poisoned || fighters.iter().enumerate().any(|(i, f)| {
                f.side != fighters[t].side && f.skills.venomous && self.dealt[i * fighters.len() + t] > 0
            }));
        (100 + extra + if feast { 50 } else { 0 }) as i64
    }

    pub(super) fn forged(&self, h: usize, extra: Extra) -> i32 {
        if extra == Extra::Target {
            let skills = self.f.fighters[self.owner(h)].skills;
            direct_bonus(skills.primary, skills.magic)
        } else {
            0
        }
    }

    /// Applied once to both ordinary and delayed damage, before checking withdrawal.
    pub(super) fn protected_damage(&mut self, t: usize, amount: i32) -> i32 {
        match self.f.fighters[t].skills.primary {
            Some(A::Juggernaut) => amount.min(JUGGERNAUT_CAP),
            Some(A::Life) if amount >= self.s.hp[t] => {
                let first = self.effects.once[t].death_door.get_or_insert(self.begun);
                if *first == self.begun {
                    (self.s.hp[t] - 100).max(0)
                } else {
                    amount
                }
            }
            _ => amount,
        }
    }

    fn event(&self, actor: usize, t: usize, kind: ActionKind, note: Note) -> Event {
        Event {
            round: self.round,
            pass: self.pass,
            actor: actor as FighterIdx,
            kind,
            spell: None,
            target: Some(t as FighterIdx),
            hits: Vec::new(),
            heal: None,
            knocked: None,
            note: Some(note),
            entered: Vec::new(),
            charmed: Vec::new(),
        }
    }

    pub(super) fn recover(&mut self, h: usize, amount: i32) {
        if !self.s.on_field(h) || self.f.fighters[h].healing_blocked {
            return;
        }
        let got = amount.min(self.f.fighters[h].max_hp * 100 - self.s.hp[h]);
        if got <= 0 {
            return;
        }
        self.s.hp[h] += got;
        self.healed[h] += got;
        self.was_healed[h] += got;
        let mut ev = self.event(h, h, ActionKind::Heal, Note::Recovery);
        ev.heal = Some(Heal {
            target: h as FighterIdx,
            amount: got,
            r: 100,
        });
        self.push(ev);
    }

    /// Cross-row swaps are atomic. Never split a large unit, move an anchor or overwrite a cell.
    fn displace(&mut self, t: usize, to: u8) -> Option<Knock> {
        let f = self.f;
        let from = self.s.row[t];
        if from == to || !self.s.on_field(t) || f.anchored(t) {
            return None;
        }
        let target = &f.fighters[t];
        let other = (0..f.len()).find(|&i| {
            self.s.on_field(i)
                && self.s.row[i] == to
                && f.fighters[i].side == target.side
                && target.lanes().any(|l| f.fighters[i].lanes().contains(&l))
        });
        if let Some(i) = other {
            if f.anchored(i) || f.fighters[i].lanes() != target.lanes() {
                return None;
            }
            self.s.row[i] = from;
        }
        self.s.row[t] = to;
        Some(Knock {
            unit: t as FighterIdx,
            from,
            to,
            swap: other.map(|i| i as FighterIdx),
        })
    }

    pub(super) fn finish_attack(&mut self, mut ev: Event, mutation: Option<Mutation>, rng: &mut impl BattleRng) {
        let h = ev.actor as usize;
        let owner = self.owner(h);
        let a = self.offensive(h);
        let mut thorns = Vec::new();
        let mut drain = 0;
        for hit in &ev.hits {
            if hit.dmg <= 0 || hit.miss || hit.withdrew {
                continue;
            }
            let t = hit.target as usize;
            if self.f.fighters[t].skills.primary == Some(A::Nature) {
                thorns.push(t);
            }
            if a == Some(A::Ice) && !self.effects.once[t].frosted {
                self.effects.once[t].frosted = true;
                self.s.acc_mod[t] -= 15;
                self.s.speed[t] -= 4;
                if ev.note.is_none() {
                    ev.note = Some(Note::Frostbite);
                }
            }
            if a == Some(A::Skirmisher) && !self.effects.once[t].harassed {
                self.effects.once[t].harassed = true;
                self.s.acc_mod[t] -= HARASSED;
                if ev.note.is_none() {
                    ev.note = Some(Note::Harassed);
                }
            }
            if hit.splash {
                continue;
            }
            if a == Some(A::Fire) && !hit.killed {
                self.effects.burning.push((h, t, hit.dmg / 4));
            }
            if mutation == Some(Mutation::Proboscis) {
                drain = hit.dmg;
            }
            let tentacle = mutation == Some(Mutation::Tentacle);
            let to = if tentacle || (!self.effects.once[owner].moved && a.is_some_and(pulls)) {
                self.pullable(t, a, tentacle).then_some(0)
            } else if a == Some(A::Mauler) && !self.effects.once[owner].moved {
                Some(2)
            } else {
                None
            };
            if let Some(knock) = to.and_then(|row| self.displace(t, row)) {
                if !tentacle {
                    self.effects.once[owner].moved = true;
                    match a {
                        Some(A::Harpoonist) => {
                            self.s.taken_mod[t] += EXPOSED;
                            ev.note = Some(Note::Exposed);
                        }
                        Some(A::Abductor) => {
                            self.s.mx.skip[t] += 1;
                            ev.note = Some(Note::Seized);
                        }
                        _ => {}
                    }
                }
                ev.knocked = Some(knock);
            } else if hit.crit && ev.kind.melee() {
                ev.knocked = self.knock_back(t);
            }
        }
        let killed = ev.hits.iter().any(|hit| hit.killed);
        self.push(ev);
        if drain != 0 {
            self.recover(h, drain);
        }
        for t in thorns {
            self.thorns(t, h, rng);
        }
        // A Reaper's first kill in its passes gives it another attack at once.
        if a == Some(A::Reaper) && killed && self.begun > 0 && !self.effects.once[h].chained && self.s.on_field(h) {
            self.effects.once[h].chained = true;
            if !self.f.side_down(&self.s, self.f.fighters[h].side.other()) {
                // It has no room to charge again: a rider strikes instead.
                let charges = self.f.actions_at(h, self.s.row[h]).kind == ActionKind::Charge;
                self.act_kind(h, charges.then_some(ActionKind::Strike), rng);
            }
        }
    }

    fn thorns(&mut self, h: usize, t: usize, rng: &mut impl BattleRng) {
        let raw = (self.f.fighters[h].skills.magic / MAG_PER_DAMAGE).max(1) * (100 - self.f.fighters[t].skills.poison_resist).max(0);
        self.effect_damage(h, t, raw, Note::Bramblehide, rng);
    }

    fn effect_damage(&mut self, h: usize, t: usize, raw: i32, note: Note, rng: &mut impl BattleRng) {
        if !self.s.on_field(t) || raw <= 0 {
            return;
        }
        let mut ev = self.event(h, t, ActionKind::Spell, note);
        let hit = self.apply_hit(
            h,
            t,
            Hit {
                target: t as FighterIdx,
                dmg: raw,
                expected: raw,
                r: 100,
                crit: false,
                miss: false,
                killed: false,
                withdrew: false,
                splash: false,
                guarded: None,
            },
            rng,
        );
        ev.hits.push(hit);
        self.push(ev);
    }

    pub(super) fn finish_burns(&mut self, rng: &mut impl BattleRng) {
        for (h, t, dmg) in std::mem::take(&mut self.effects.burning) {
            let raw = dmg * (100 - self.f.fighters[t].skills.fire_resist).max(0) / 100;
            self.effect_damage(h, t, raw, Note::Ignition, rng);
        }
    }

    /// Each fighter that fell and explodes ([`super::Fighter::death_burst`]) burns every enemy
    /// standing in the front row, less its fire resistance. One that falls to it and explodes too
    /// does so next.
    pub(super) fn finish_bursts(&mut self, rng: &mut impl BattleRng) {
        while !self.effects.bursts.is_empty() {
            let h = self.effects.bursts.remove(0);
            let side = self.f.fighters[h].side;
            let targets: Vec<usize> = (0..self.f.len()).filter(|&t| self.f.fighters[t].side != side && self.s.on_field(t) && self.s.row[t] == 0).collect();
            let mut ev: Option<Event> = None;
            for t in targets {
                let raw = self.f.fighters[h].death_burst * (100 - self.f.fighters[t].skills.fire_resist).max(0) / 100;
                if raw <= 0 {
                    continue;
                }
                let splash = ev.is_some();
                let hit = Hit { target: t as FighterIdx, dmg: raw, expected: raw, r: 100, crit: false, miss: false, killed: false, withdrew: false, splash, guarded: None };
                let hit = self.apply_hit(h, t, hit, rng);
                if ev.is_none() {
                    ev = Some(self.event(h, t, ActionKind::Spell, Note::Burst));
                }
                if let Some(e) = &mut ev {
                    e.hits.push(hit);
                }
            }
            if let Some(e) = ev {
                self.push(e);
            }
        }
    }
}

impl Run<'_> {
    /// Whether a pull can bring `t` forward: Harpoonists and Abductors reach any enemy behind
    /// the front row, Undertow and a tentacle the rear row.
    fn pullable(&self, t: usize, a: Option<A>, tentacle: bool) -> bool {
        let from = if !tentacle && matches!(a, Some(A::Harpoonist | A::Abductor)) { 1 } else { 2 };
        self.s.row[t] >= from
    }

    /// A pull is useful only when it brings a rear fighter forward. Prefer such a
    /// target when reachable, respecting walls and anti-flank interception.
    pub(super) fn attack_targets(&self, h: usize, kind: ActionKind, tentacle: bool) -> Vec<usize> {
        let skill = self.offensive(h);
        let pending = !self.effects.once[self.owner(h)].moved;
        let pull = tentacle || pending && skill.is_some_and(pulls);
        let reach = match skill {
            Some(A::Abductor) if pending => ActionKind::Shoot,
            _ => kind,
        };
        let mut targets = self.f.reach(&self.s, h, reach);
        if pull {
            if self.f.fighters[h].flanker {
                let guards: Vec<_> = self
                    .f
                    .reach(&self.s, h, kind)
                    .into_iter()
                    .filter(|&t| self.f.fighters[t].anti_flank)
                    .collect();
                if !guards.is_empty() {
                    return guards;
                }
            }
            let useful = |t: usize| self.pullable(t, skill, tentacle) && !self.f.anchored(t);
            if targets.iter().any(|&t| useful(t)) {
                targets.retain(|&t| useful(t));
            }
        }
        targets
    }

    pub(super) fn critical(&self, h: usize, t: usize, kind: ActionKind, rng: &mut impl BattleRng) -> bool {
        if self.f.fighters[t].skills.primary == Some(A::Law) {
            return false;
        }
        let primary = self.offensive(h);
        if !can_crit(primary, kind) {
            return false;
        }
        // The caster's personal 15 is already on its sheet. A bound creature borrows it
        // only while delivering a commanded attack.
        let bonus = if primary == Some(A::Chaos) && self.owner(h) != h { 15 } else { 0 };
        let crit = self.f.fighters[h].crit + self.s.crit_mod[h] + bonus;
        rng.rand(100, "Engagement crit") < super::crit_chance_of(crit)
    }

    /// A permanent Chaos II mutation makes exactly one natural attack, even on a turn
    /// when the owner commanded several creatures. It never rolls Wonder or a new mutation.
    pub(super) fn mutation(&mut self, h: usize, rng: &mut impl BattleRng) {
        use Mutation::*;
        let f = self.f;
        let Some(m) = f.fighters[h].skills.mutation else { return };
        if self.effects.once[h].mutated || (m == Maw && self.s.row[h] != 0) {
            return;
        }
        self.effects.once[h].mutated = true;
        let kind = match m {
            Scythes | Maw => ActionKind::Strike,
            Spines | Tentacle => ActionKind::Shoot,
            _ => ActionKind::Spell,
        };
        let reach = if matches!(m, Eyes | Warp) { ActionKind::Stab } else { kind };
        let targets = if m == Tentacle {
            self.attack_targets(h, reach, true)
        } else {
            f.reach(&self.s, h, reach)
        };
        if targets.is_empty() {
            return;
        }
        let t = match m {
            Eyes => *targets.iter().min_by_key(|&&t| f.pair(h, t).md).unwrap(),
            Warp => targets[rng.rand(targets.len() as i32, "Warped flesh target") as usize],
            _ => f
                .choose_at(&self.s, h, kind, self.round as i32, self.pass as i32, &targets, false)
                .unwrap(),
        };
        let t = self.magic_intercept(h, t, kind);
        let mut event = self.event(h, t, kind, Note::Mutation);
        if self.first_dodge(h, t, kind, rng) || kind.physical() && rng.rand(100, "Mutation miss") < self.miss_chance(kind, h, t) {
            event.hits.push(Hit {
                target: t as FighterIdx,
                dmg: 0,
                expected: 0,
                r: 0,
                crit: false,
                miss: true,
                killed: false,
                withdrew: false,
                splash: false,
                guarded: None,
            });
            self.push(event);
            return;
        }
        let power = match m {
            Maw => 200,
            Venom => 120,
            Tentacle => 70,
            Spines | Scythes | Proboscis => 75,
            Warp => 50 + rng.rand(101, "Warped flesh power"),
            Eyes => 100,
        };
        let pattern = match m {
            Spines => AttackPattern::Volley,
            Scythes => AttackPattern::Cleave,
            _ => AttackPattern::Single,
        };
        let others = f.pattern_targets(&self.s, t, kind, pattern);
        for i in std::iter::once(t).chain(others) {
            let pct = if i == t { 100 } else { f.params.pattern_pct(pattern).unwrap_or(0) };
            let expected = |x: usize| {
                let pair = f.pair(h, x);
                let defense = if kind.physical() { pair.dv } else { pair.md };
                let base = super::mean_damage(pair.ma.max(1) as i64, defense.max(0) as i64);
                let resist = if m == Venom { f.fighters[x].skills.poison_resist } else { 0 };
                (base * power as i64 * pct as i64 * (100 - resist).max(0) as i64 / 1_000_000) as i32
            };
            let crit = i == t && self.critical(h, i, kind, rng);
            let extra = if i == t { Extra::Target } else { Extra::Pattern(pct) };
            event
                .hits
                .push(self.roll_hit(h, i, kind, crit, extra, f.floor(h, i), expected, rng));
        }
        self.finish_attack(event, Some(m), rng);
    }
}
