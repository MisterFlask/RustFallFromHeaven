// The battle screens' dev fixture (docs/HUMAN.md, "The battle screens"; `?battle=field` opens it, or
// forest, hills, city): previews, forecasts and battle logs of formation battles in the protocol's
// shapes (battle_log.js lists them). Made by the owner's formation-battle prototype (its engine and
// sample armies), not by the engine: the numbers are the prototype's. Type-valued fields hold type
// names where the protocol sends indices (the screens take either). Generated: do not edit;
// `node crates/ffh-play/assets/test/make_battle_fixtures.mjs` makes it again.
export const FIXTURES = {
 "field": {
  "scenario": "The 1st Army (Grigori) meets a Calabim host on open grassland: five places a side, a Hill Giant filling two.",
  "preview": {
   "v": 1,
   "viewer_side": 0,
   "plot": {"x":31,"y":18,"terrain":"TERRAIN_GRASS","feature":null,"hills":false,"river_crossing":false,"city":null},
   "from": {"x":30,"y":18,"terrain":"TERRAIN_GRASS","feature":null,"hills":false,"river_crossing":false,"city":null},
   "ground": {"city":false,"forest":false,"hills":false,"flanking":true,"rules":[{"kind":"ChargeFirstRound","pct":200,"side":null,"kinds":["Charge"],"first_round":true}]},
   "params": {"bolt_pct":60,"splash_pct":50,"large_hp_pct":150,"first_strike_speed":2,"extra_action_tier":4,"extra_actions":1},
   "slots": [
    {"base":5,"changes":[],"total":5,"river_only":false},
    {"base":5,"changes":[],"total":5,"river_only":false}
   ],
   "lanes": [3,3],
   "sides": [
    {"player":0,"shown_player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","army":3,"garrison_of":null},
    {"player":1,"shown_player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Calabim host","army":9,"garrison_of":null}
   ],
   "fighters": [
    {"b":0,"unit":4101,"unit_type":"UNIT_CHAMPION","name":"Champion","owner":0,"side":0,"level":4,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":2,"row":0,"max_hp":120,"hp_start":12000,"a_x100":780,"dv_x100":780,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":1,"unit":4102,"unit_type":"UNIT_WAR_ELEPHANT","name":"War Elephant","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":true,"lane":0,"row":0,"max_hp":150,"hp_start":15000,"a_x100":770,"dv_x100":560,"speed":6,"actions":[{"kind":"Charge","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":10,"crit":10,"anti_flank":false,"withdraw_pct":25,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":2,"unit":4103,"unit_type":"UNIT_LONGBOWMAN","name":"Longbowman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":500,"dv_x100":360,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":3,"unit":4104,"unit_type":"UNIT_MAGE","name":"Mage","owner":0,"side":0,"level":1,"hero":false,"promotions":["PROMOTION_AIR2"],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":"SPELL_MAELSTROM","accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":4,"unit":4105,"unit_type":"UNIT_CATAPULT","name":"Catapult","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":400,"dv_x100":180,"speed":1,"actions":[{"kind":"None","n":0},{"kind":"Bombard","n":1},{"kind":"Bombard","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":80,"combat_limit":75,"splash":true,"first_strikes":0},
    {"b":5,"unit":4106,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":6,"unit":4107,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":7,"unit":5201,"unit_type":"UNIT_HILL_GIANT","name":"Hill Giant","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":true,"lane":0,"row":0,"max_hp":180,"hp_start":18000,"a_x100":700,"dv_x100":700,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":8,"unit":5202,"unit_type":"UNIT_SWORDSMAN","name":"Swordsman","owner":1,"side":1,"level":2,"hero":false,"promotions":["PROMOTION_FORMATION","PROMOTION_COMBAT1"],"large":false,"lane":2,"row":0,"max_hp":120,"hp_start":12000,"a_x100":440,"dv_x100":484,"speed":3,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":true,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":9,"unit":5203,"unit_type":"UNIT_LONGBOWMAN","name":"Longbowman","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":500,"dv_x100":360,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":10,"unit":5204,"unit_type":"UNIT_ADEPT","name":"Adept","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":300,"dv_x100":150,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":11,"unit":5205,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":12,"unit":5206,"unit_type":"UNIT_HUNTER","name":"Hunter","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0}
   ],
   "formation": [
    {"unit":4101,"lane":2,"row":0},
    {"unit":4102,"lane":0,"row":0},
    {"unit":4103,"lane":1,"row":1},
    {"unit":4104,"lane":1,"row":2}
   ],
   "auto_formation": [
    {"unit":4101,"lane":2,"row":0},
    {"unit":4102,"lane":0,"row":0},
    {"unit":4103,"lane":1,"row":1},
    {"unit":4104,"lane":1,"row":2}
   ],
   "forecast": {
    "runs": 200,
    "lost_x100": [131,327],
    "line_wiped_permille": 285,
    "plot_falls_permille": 0,
    "attackers_wiped_permille": 0,
    "per": [
     {"b":0,"fall_pct":47},
     {"b":1,"fall_pct":0},
     {"b":2,"fall_pct":3},
     {"b":3,"fall_pct":82},
     {"b":7,"fall_pct":29},
     {"b":8,"fall_pct":100},
     {"b":9,"fall_pct":99},
     {"b":10,"fall_pct":100}
    ]
   },
   "declare_war": null,
   "errors": []
  },
  "forecasts": {
   "4101:2:0,4102:0:0,4103:1:1,4104:1:2": {
    "runs": 200,
    "lost_x100": [131,327],
    "line_wiped_permille": 285,
    "plot_falls_permille": 0,
    "attackers_wiped_permille": 0,
    "per": [
     {"b":0,"fall_pct":47},
     {"b":1,"fall_pct":0},
     {"b":2,"fall_pct":3},
     {"b":3,"fall_pct":82},
     {"b":7,"fall_pct":29},
     {"b":8,"fall_pct":100},
     {"b":9,"fall_pct":99},
     {"b":10,"fall_pct":100}
    ]
   }
  },
  "logs": [
   {
    "formation": [
     {"unit":4101,"lane":2,"row":0},
     {"unit":4102,"lane":0,"row":0},
     {"unit":4103,"lane":1,"row":1},
     {"unit":4104,"lane":1,"row":2}
    ],
    "log": {
     "v": 1,
     "id": 12,
     "turn": 87,
     "viewer_side": 0,
     "plot": {"x":31,"y":18,"terrain":"TERRAIN_GRASS","feature":null,"hills":false,"river_crossing":false,"city":null},
     "from": {"x":30,"y":18,"terrain":"TERRAIN_GRASS","feature":null,"hills":false,"river_crossing":false,"city":null},
     "ground": {"city":false,"forest":false,"hills":false,"flanking":true,"rules":[{"kind":"ChargeFirstRound","pct":200,"side":null,"kinds":["Charge"],"first_round":true}]},
     "params": {"bolt_pct":60,"splash_pct":50,"large_hp_pct":150,"first_strike_speed":2,"extra_action_tier":4,"extra_actions":1},
     "slots": [
      {"base":5,"changes":[],"total":5,"river_only":false},
      {"base":5,"changes":[],"total":5,"river_only":false}
     ],
     "lanes": [3,3],
     "sides": [
      {"player":0,"shown_player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","army":3,"garrison_of":null},
      {"player":1,"shown_player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Calabim host","army":9,"garrison_of":null}
     ],
     "fighters": [
      {"b":0,"unit":4101,"unit_type":"UNIT_CHAMPION","name":"Champion","owner":0,"side":0,"level":4,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":2,"row":0,"max_hp":120,"hp_start":12000,"a_x100":780,"dv_x100":780,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":1,"unit":4102,"unit_type":"UNIT_WAR_ELEPHANT","name":"War Elephant","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":true,"lane":0,"row":0,"max_hp":150,"hp_start":15000,"a_x100":770,"dv_x100":560,"speed":6,"actions":[{"kind":"Charge","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":10,"crit":10,"anti_flank":false,"withdraw_pct":25,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":2,"unit":4103,"unit_type":"UNIT_LONGBOWMAN","name":"Longbowman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":500,"dv_x100":360,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":3,"unit":4104,"unit_type":"UNIT_MAGE","name":"Mage","owner":0,"side":0,"level":1,"hero":false,"promotions":["PROMOTION_AIR2"],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":"SPELL_MAELSTROM","accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":4,"unit":4105,"unit_type":"UNIT_CATAPULT","name":"Catapult","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":400,"dv_x100":180,"speed":1,"actions":[{"kind":"None","n":0},{"kind":"Bombard","n":1},{"kind":"Bombard","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":80,"combat_limit":75,"splash":true,"first_strikes":0},
      {"b":5,"unit":4106,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":6,"unit":4107,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":7,"unit":5201,"unit_type":"UNIT_HILL_GIANT","name":"Hill Giant","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":true,"lane":0,"row":0,"max_hp":180,"hp_start":18000,"a_x100":700,"dv_x100":700,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":8,"unit":5202,"unit_type":"UNIT_SWORDSMAN","name":"Swordsman","owner":1,"side":1,"level":2,"hero":false,"promotions":["PROMOTION_FORMATION","PROMOTION_COMBAT1"],"large":false,"lane":2,"row":0,"max_hp":120,"hp_start":12000,"a_x100":440,"dv_x100":484,"speed":3,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":true,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":9,"unit":5203,"unit_type":"UNIT_LONGBOWMAN","name":"Longbowman","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":500,"dv_x100":360,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":10,"unit":5204,"unit_type":"UNIT_ADEPT","name":"Adept","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":300,"dv_x100":150,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":11,"unit":5205,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":12,"unit":5206,"unit_type":"UNIT_HUNTER","name":"Hunter","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0}
     ],
     "events": [
      {"round":1,"pass":1,"actor":1,"kind":"Charge","target":8,"hits":[{"target":8,"dmg":5500}]},
      {"round":1,"pass":1,"actor":2,"kind":"Shoot","target":10,"hits":[{"target":10,"dmg":2500}]},
      {"round":1,"pass":1,"actor":9,"kind":"Shoot","target":3,"hits":[{"target":3,"dmg":2600}]},
      {"round":1,"pass":1,"actor":7,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":2000}]},
      {"round":1,"pass":1,"actor":0,"kind":"Strike","target":8,"hits":[{"target":8,"dmg":2600}]},
      {"round":1,"pass":1,"actor":10,"kind":"Spell","spell":null,"target":3,"hits":[{"target":3,"dmg":1700}]},
      {"round":1,"pass":1,"actor":8,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":0,"miss":true}]},
      {"round":1,"pass":1,"actor":3,"kind":"Spell","spell":"SPELL_MAELSTROM","target":10,"hits":[{"target":10,"dmg":3300},{"target":9,"dmg":1200}]},
      {"round":1,"pass":2,"actor":9,"kind":"Shoot","target":3,"hits":[{"target":3,"dmg":2700,"crit":true,"killed":true}]},
      {"round":1,"pass":2,"actor":1,"kind":"Charge","target":8,"hits":[{"target":8,"dmg":3900,"killed":true}]},
      {"round":1,"pass":2,"actor":2,"kind":"Shoot","target":10,"hits":[{"target":10,"dmg":1200,"killed":true}]},
      {"round":1,"pass":2,"actor":7,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":1600}]},
      {"round":1,"pass":2,"actor":0,"kind":"Strike","target":7,"hits":[{"target":7,"dmg":2400}]},
      {"round":2,"pass":1,"actor":1,"kind":"Charge","target":9,"hits":[{"target":9,"dmg":2400}]},
      {"round":2,"pass":1,"actor":9,"kind":"Shoot","target":2,"hits":[{"target":2,"dmg":1900}]},
      {"round":2,"pass":1,"actor":2,"kind":"Shoot","target":9,"hits":[{"target":9,"dmg":2500}]},
      {"round":2,"pass":1,"actor":0,"kind":"Strike","target":7,"hits":[{"target":7,"dmg":2100}]},
      {"round":2,"pass":1,"actor":7,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":2200}]},
      {"round":2,"pass":2,"actor":1,"kind":"Charge","target":9,"hits":[{"target":9,"dmg":1900,"killed":true}]},
      {"round":2,"pass":2,"actor":2,"kind":"Shoot","target":7,"hits":[{"target":7,"dmg":1500}]},
      {"round":2,"pass":2,"actor":7,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":0,"miss":true}]},
      {"round":2,"pass":2,"actor":0,"kind":"Strike","target":7,"hits":[{"target":7,"dmg":1900}]},
      {"round":3,"pass":1,"actor":2,"kind":"Shoot","target":7,"hits":[{"target":7,"dmg":1700}]},
      {"round":3,"pass":1,"actor":1,"kind":"Charge","target":7,"hits":[{"target":7,"dmg":0,"miss":true}]},
      {"round":3,"pass":1,"actor":0,"kind":"Strike","target":7,"hits":[{"target":7,"dmg":1700}]},
      {"round":3,"pass":1,"actor":7,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":1900}]},
      {"round":3,"pass":2,"actor":2,"kind":"Shoot","target":7,"hits":[{"target":7,"dmg":1500}]},
      {"round":3,"pass":2,"actor":1,"kind":"Charge","target":7,"hits":[{"target":7,"dmg":1800}]},
      {"round":3,"pass":2,"actor":7,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":1600}]},
      {"round":3,"pass":2,"actor":0,"kind":"Strike","target":7,"hits":[{"target":7,"dmg":2300}]}
     ],
     "outcome": {"plot_taken":false,"city_captured":null,"rounds":3,"defenders_left":3,"sides":[{"fallen":1,"escaped":0,"standing":3},{"fallen":3,"escaped":0,"standing":1}]},
     "after": [
      {"kind":"Xp","unit":0,"amount":1},
      {"kind":"Xp","unit":1,"amount":5},
      {"kind":"Xp","unit":2,"amount":3},
      {"kind":"Xp","unit":7,"amount":1}
     ],
     "summary": {
      "id": 12,
      "turn": 87,
      "x": 31,
      "y": 18,
      "from": {"x":30,"y":18},
      "place": null,
      "city": null,
      "viewer_side": 0,
      "plot_taken": false,
      "city_captured": null,
      "rounds": 3,
      "defenders_left": 3,
      "has_log": true,
      "sides": [
       {"player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","slots":5,"lanes":3,"committed":4,"lost":1,"lost_types":[["UNIT_MAGE",1]],"escaped":0,"sat_out":0,"fled":0,"standing":3},
       {"player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Calabim host","slots":5,"lanes":3,"committed":4,"lost":3,"lost_types":[["UNIT_SWORDSMAN",1],["UNIT_LONGBOWMAN",1],["UNIT_ADEPT",1]],"escaped":0,"sat_out":0,"fled":0,"standing":1}
      ]
     }
    }
   }
  ]
 },
 "forest": {
  "scenario": "The 1st Army attacks a Calabim warband holding a forest: arrows deal half, no flanking.",
  "preview": {
   "v": 1,
   "viewer_side": 0,
   "plot": {"x":31,"y":18,"terrain":"TERRAIN_GRASS","feature":"FEATURE_FOREST","hills":false,"river_crossing":false,"city":null},
   "from": {"x":30,"y":18,"terrain":"TERRAIN_GRASS","feature":null,"hills":false,"river_crossing":false,"city":null},
   "ground": {
    "city": false,
    "forest": true,
    "hills": false,
    "flanking": false,
    "rules": [
     {"kind":"ForestRanged","pct":50,"side":null,"kinds":["Shoot","Bombard"],"first_round":false}
    ]
   },
   "params": {"bolt_pct":60,"splash_pct":50,"large_hp_pct":150,"first_strike_speed":2,"extra_action_tier":4,"extra_actions":1},
   "slots": [
    {"base":5,"changes":[],"total":5,"river_only":false},
    {"base":5,"changes":[],"total":5,"river_only":false}
   ],
   "lanes": [3,3],
   "sides": [
    {"player":0,"shown_player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","army":3,"garrison_of":null},
    {"player":1,"shown_player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Calabim warband","army":11,"garrison_of":null}
   ],
   "fighters": [
    {"b":0,"unit":4101,"unit_type":"UNIT_CHAMPION","name":"Champion","owner":0,"side":0,"level":4,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":780,"dv_x100":780,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":1,"unit":4102,"unit_type":"UNIT_LONGBOWMAN","name":"Longbowman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":500,"dv_x100":360,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":2,"unit":4103,"unit_type":"UNIT_MAGE","name":"Mage","owner":0,"side":0,"level":1,"hero":false,"promotions":["PROMOTION_AIR2"],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":"SPELL_MAELSTROM","accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":3,"unit":4104,"unit_type":"UNIT_PRIEST_OF_THE_ORDER","name":"Priest of the Order","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":1,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Heal","n":1},{"kind":"Heal","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":4,"unit":4105,"unit_type":"UNIT_ASSASSIN","name":"Assassin","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":2,"row":1,"max_hp":60,"hp_start":6000,"a_x100":600,"dv_x100":180,"speed":9,"actions":[{"kind":"Stab","n":1},{"kind":"Stab","n":2},{"kind":"Stab","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":15,"crit":25,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":5,"unit":4106,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":6,"unit":5201,"unit_type":"UNIT_RANGER","name":"Ranger","owner":1,"side":1,"level":3,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":840,"dv_x100":840,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":7,"unit":5202,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":8,"unit":5203,"unit_type":"UNIT_DISCIPLE_FELLOWSHIP_OF_LEAVES","name":"Disciple of Leaves","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":1,"max_hp":70,"hp_start":7000,"a_x100":300,"dv_x100":150,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Heal","n":1},{"kind":"Heal","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":9,"unit":5204,"unit_type":"UNIT_HORSE_ARCHER","name":"Horse Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":0,"max_hp":100,"hp_start":10000,"a_x100":660,"dv_x100":480,"speed":8,"actions":[{"kind":"Charge","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":10,"crit":10,"anti_flank":false,"withdraw_pct":35,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":10,"unit":5205,"unit_type":"UNIT_HUNTER","name":"Hunter","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":2,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":11,"unit":5206,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1}
   ],
   "formation": [
    {"unit":4101,"lane":1,"row":0},
    {"unit":4102,"lane":1,"row":1},
    {"unit":4103,"lane":1,"row":2},
    {"unit":4104,"lane":0,"row":1},
    {"unit":4105,"lane":2,"row":1}
   ],
   "auto_formation": [
    {"unit":4101,"lane":1,"row":0},
    {"unit":4102,"lane":1,"row":1},
    {"unit":4103,"lane":1,"row":2},
    {"unit":4104,"lane":0,"row":1},
    {"unit":4105,"lane":2,"row":1}
   ],
   "forecast": {
    "runs": 200,
    "lost_x100": [346,245],
    "line_wiped_permille": 0,
    "plot_falls_permille": 0,
    "attackers_wiped_permille": 140,
    "per": [
     {"b":0,"fall_pct":91},
     {"b":1,"fall_pct":41},
     {"b":2,"fall_pct":14},
     {"b":3,"fall_pct":100},
     {"b":4,"fall_pct":100},
     {"b":6,"fall_pct":0},
     {"b":7,"fall_pct":88},
     {"b":8,"fall_pct":100},
     {"b":9,"fall_pct":47,"escape_pct":26},
     {"b":10,"fall_pct":10}
    ]
   },
   "declare_war": null,
   "errors": []
  },
  "forecasts": {
   "4101:1:0,4102:1:1,4103:1:2,4104:0:1,4105:2:1": {
    "runs": 200,
    "lost_x100": [346,245],
    "line_wiped_permille": 0,
    "plot_falls_permille": 0,
    "attackers_wiped_permille": 140,
    "per": [
     {"b":0,"fall_pct":91},
     {"b":1,"fall_pct":41},
     {"b":2,"fall_pct":14},
     {"b":3,"fall_pct":100},
     {"b":4,"fall_pct":100},
     {"b":6,"fall_pct":0},
     {"b":7,"fall_pct":88},
     {"b":8,"fall_pct":100},
     {"b":9,"fall_pct":47,"escape_pct":26},
     {"b":10,"fall_pct":10}
    ]
   }
  },
  "logs": [
   {
    "formation": [
     {"unit":4101,"lane":1,"row":0},
     {"unit":4102,"lane":1,"row":1},
     {"unit":4103,"lane":1,"row":2},
     {"unit":4104,"lane":0,"row":1},
     {"unit":4105,"lane":2,"row":1}
    ],
    "log": {
     "v": 1,
     "id": 14,
     "turn": 87,
     "viewer_side": 0,
     "plot": {"x":31,"y":18,"terrain":"TERRAIN_GRASS","feature":"FEATURE_FOREST","hills":false,"river_crossing":false,"city":null},
     "from": {"x":30,"y":18,"terrain":"TERRAIN_GRASS","feature":null,"hills":false,"river_crossing":false,"city":null},
     "ground": {
      "city": false,
      "forest": true,
      "hills": false,
      "flanking": false,
      "rules": [
       {"kind":"ForestRanged","pct":50,"side":null,"kinds":["Shoot","Bombard"],"first_round":false}
      ]
     },
     "params": {"bolt_pct":60,"splash_pct":50,"large_hp_pct":150,"first_strike_speed":2,"extra_action_tier":4,"extra_actions":1},
     "slots": [
      {"base":5,"changes":[],"total":5,"river_only":false},
      {"base":5,"changes":[],"total":5,"river_only":false}
     ],
     "lanes": [3,3],
     "sides": [
      {"player":0,"shown_player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","army":3,"garrison_of":null},
      {"player":1,"shown_player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Calabim warband","army":11,"garrison_of":null}
     ],
     "fighters": [
      {"b":0,"unit":4101,"unit_type":"UNIT_CHAMPION","name":"Champion","owner":0,"side":0,"level":4,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":780,"dv_x100":780,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":1,"unit":4102,"unit_type":"UNIT_LONGBOWMAN","name":"Longbowman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":500,"dv_x100":360,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":2,"unit":4103,"unit_type":"UNIT_MAGE","name":"Mage","owner":0,"side":0,"level":1,"hero":false,"promotions":["PROMOTION_AIR2"],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":"SPELL_MAELSTROM","accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":3,"unit":4104,"unit_type":"UNIT_PRIEST_OF_THE_ORDER","name":"Priest of the Order","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":1,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Heal","n":1},{"kind":"Heal","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":4,"unit":4105,"unit_type":"UNIT_ASSASSIN","name":"Assassin","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":2,"row":1,"max_hp":60,"hp_start":6000,"a_x100":600,"dv_x100":180,"speed":9,"actions":[{"kind":"Stab","n":1},{"kind":"Stab","n":2},{"kind":"Stab","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":15,"crit":25,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":5,"unit":4106,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":6,"unit":5201,"unit_type":"UNIT_RANGER","name":"Ranger","owner":1,"side":1,"level":3,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":840,"dv_x100":840,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":7,"unit":5202,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":8,"unit":5203,"unit_type":"UNIT_DISCIPLE_FELLOWSHIP_OF_LEAVES","name":"Disciple of Leaves","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":1,"max_hp":70,"hp_start":7000,"a_x100":300,"dv_x100":150,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Heal","n":1},{"kind":"Heal","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":9,"unit":5204,"unit_type":"UNIT_HORSE_ARCHER","name":"Horse Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":0,"max_hp":100,"hp_start":10000,"a_x100":660,"dv_x100":480,"speed":8,"actions":[{"kind":"Charge","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":10,"crit":10,"anti_flank":false,"withdraw_pct":35,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":10,"unit":5205,"unit_type":"UNIT_HUNTER","name":"Hunter","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":2,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":11,"unit":5206,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1}
     ],
     "events": [
      {"round":1,"pass":1,"actor":4,"kind":"Stab","target":8,"hits":[{"target":8,"dmg":5500,"crit":true}]},
      {"round":1,"pass":1,"actor":9,"kind":"Charge","target":4,"hits":[{"target":4,"dmg":0,"miss":true}]},
      {"round":1,"pass":1,"actor":1,"kind":"Shoot","target":8,"hits":[{"target":8,"dmg":1500,"killed":true}]},
      {"round":1,"pass":1,"actor":7,"kind":"Shoot","target":4,"hits":[{"target":4,"dmg":1200}]},
      {"round":1,"pass":1,"actor":0,"kind":"Strike","target":9,"hits":[{"target":9,"dmg":2000}]},
      {"round":1,"pass":1,"actor":10,"kind":"Strike","target":4,"hits":[{"target":4,"dmg":3100}]},
      {"round":1,"pass":1,"actor":6,"kind":"Strike","target":4,"hits":[{"target":4,"dmg":0,"miss":true}]},
      {"round":1,"pass":1,"actor":2,"kind":"Spell","spell":"SPELL_MAELSTROM","target":7,"hits":[{"target":7,"dmg":2400},{"target":6,"dmg":700}]},
      {"round":1,"pass":1,"actor":3,"kind":"Heal","target":4,"hits":[],"heal":{"target":4,"amount":1600}},
      {"round":1,"pass":2,"actor":4,"kind":"Stab","target":7,"hits":[{"target":7,"dmg":2600}]},
      {"round":1,"pass":2,"actor":9,"kind":"Charge","target":4,"hits":[{"target":4,"dmg":0,"miss":true}]},
      {"round":1,"pass":2,"actor":1,"kind":"Shoot","target":7,"hits":[{"target":7,"dmg":0,"miss":true}]},
      {"round":1,"pass":2,"actor":7,"kind":"Shoot","target":4,"hits":[{"target":4,"dmg":1400}]},
      {"round":1,"pass":2,"actor":10,"kind":"Strike","target":4,"hits":[{"target":4,"dmg":1900,"killed":true}]},
      {"round":1,"pass":2,"actor":0,"kind":"Strike","target":9,"hits":[{"target":9,"dmg":0,"miss":true}]},
      {"round":1,"pass":2,"actor":6,"kind":"Strike","target":3,"hits":[{"target":3,"dmg":2600}]},
      {"round":1,"pass":2,"actor":2,"kind":"Spell","spell":"SPELL_MAELSTROM","target":7,"hits":[{"target":7,"dmg":2000},{"target":6,"dmg":700}]},
      {"round":2,"pass":1,"actor":9,"kind":"Charge","target":3,"hits":[{"target":3,"dmg":3400}]},
      {"round":2,"pass":1,"actor":7,"kind":"Shoot","target":3,"hits":[{"target":3,"dmg":1000,"killed":true}]},
      {"round":2,"pass":1,"actor":1,"kind":"Shoot","target":7,"hits":[{"target":7,"dmg":1000,"killed":true}]},
      {"round":2,"pass":1,"actor":0,"kind":"Strike","target":9,"hits":[{"target":9,"dmg":2700}]},
      {"round":2,"pass":1,"actor":6,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":2400}]},
      {"round":2,"pass":1,"actor":10,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":1300}]},
      {"round":2,"pass":1,"actor":2,"kind":"Spell","spell":"SPELL_MAELSTROM","target":6,"hits":[{"target":6,"dmg":1200},{"target":9,"dmg":800},{"target":10,"dmg":1100}]},
      {"round":2,"pass":2,"actor":9,"kind":"Charge","target":0,"hits":[{"target":0,"dmg":2200,"crit":true}]},
      {"round":2,"pass":2,"actor":1,"kind":"Shoot","target":9,"hits":[{"target":9,"dmg":1000}]},
      {"round":2,"pass":2,"actor":0,"kind":"Strike","target":9,"hits":[{"target":9,"dmg":2800}]},
      {"round":2,"pass":2,"actor":6,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":3100,"crit":true}]},
      {"round":2,"pass":2,"actor":10,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":1400}]},
      {"round":2,"pass":2,"actor":2,"kind":"Spell","spell":"SPELL_MAELSTROM","target":6,"hits":[{"target":6,"dmg":1300},{"target":9,"dmg":0,"withdrew":true},{"target":10,"dmg":1000}]},
      {"round":3,"pass":1,"actor":1,"kind":"Shoot","target":10,"hits":[{"target":10,"dmg":1000}]},
      {"round":3,"pass":1,"actor":0,"kind":"Strike","target":10,"hits":[{"target":10,"dmg":2500}]},
      {"round":3,"pass":1,"actor":6,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":1600,"killed":true}]},
      {"round":3,"pass":1,"actor":10,"kind":"Strike","target":1,"hits":[{"target":1,"dmg":2100}]},
      {"round":3,"pass":1,"actor":2,"kind":"Spell","spell":"SPELL_MAELSTROM","target":10,"hits":[{"target":10,"dmg":1800},{"target":6,"dmg":700}]},
      {"round":3,"pass":2,"actor":1,"kind":"Shoot","target":10,"hits":[{"target":10,"dmg":1100}]},
      {"round":3,"pass":2,"actor":10,"kind":"Strike","target":1,"hits":[{"target":1,"dmg":0,"miss":true}]},
      {"round":3,"pass":2,"actor":6,"kind":"Strike","target":1,"hits":[{"target":1,"dmg":2600}]},
      {"round":3,"pass":2,"actor":2,"kind":"Spell","spell":"SPELL_MAELSTROM","target":10,"hits":[{"target":10,"dmg":2300},{"target":6,"dmg":600}]}
     ],
     "outcome": {"plot_taken":false,"city_captured":null,"rounds":3,"defenders_left":3,"sides":[{"fallen":3,"escaped":0,"standing":2},{"fallen":2,"escaped":1,"standing":2}]},
     "after": [
      {"kind":"Xp","unit":1,"amount":5},
      {"kind":"Xp","unit":2,"amount":1},
      {"kind":"Xp","unit":6,"amount":3},
      {"kind":"Xp","unit":10,"amount":3}
     ],
     "summary": {
      "id": 14,
      "turn": 87,
      "x": 31,
      "y": 18,
      "from": {"x":30,"y":18},
      "place": null,
      "city": null,
      "viewer_side": 0,
      "plot_taken": false,
      "city_captured": null,
      "rounds": 3,
      "defenders_left": 3,
      "has_log": true,
      "sides": [
       {"player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","slots":5,"lanes":3,"committed":5,"lost":3,"lost_types":[["UNIT_CHAMPION",1],["UNIT_PRIEST_OF_THE_ORDER",1],["UNIT_ASSASSIN",1]],"escaped":0,"sat_out":0,"fled":0,"standing":2},
       {"player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Calabim warband","slots":5,"lanes":3,"committed":5,"lost":2,"lost_types":[["UNIT_ARCHER",1],["UNIT_DISCIPLE_FELLOWSHIP_OF_LEAVES",1]],"escaped":1,"sat_out":0,"fled":1,"standing":2}
      ]
     }
    }
   }
  ]
 },
 "hills": {
  "scenario": "The 1st Army attacks a Calabim warband on a hill: the attackers deal 25% less, the defenders' arrows 25% more.",
  "preview": {
   "v": 1,
   "viewer_side": 0,
   "plot": {"x":31,"y":18,"terrain":"TERRAIN_PLAINS","feature":null,"hills":true,"river_crossing":false,"city":null},
   "from": {"x":30,"y":18,"terrain":"TERRAIN_GRASS","feature":null,"hills":false,"river_crossing":false,"city":null},
   "ground": {
    "city": false,
    "forest": false,
    "hills": true,
    "flanking": true,
    "rules": [
     {"kind":"HillsAttacker","pct":75,"side":0,"kinds":null,"first_round":false},
     {"kind":"HillsDefenderRanged","pct":125,"side":1,"kinds":["Shoot","Bombard"],"first_round":false},
     {"kind":"ChargeFirstRound","pct":200,"side":null,"kinds":["Charge"],"first_round":true}
    ]
   },
   "params": {"bolt_pct":60,"splash_pct":50,"large_hp_pct":150,"first_strike_speed":2,"extra_action_tier":4,"extra_actions":1},
   "slots": [
    {"base":5,"changes":[],"total":5,"river_only":false},
    {"base":5,"changes":[],"total":5,"river_only":false}
   ],
   "lanes": [3,3],
   "sides": [
    {"player":0,"shown_player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","army":3,"garrison_of":null},
    {"player":1,"shown_player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Calabim warband","army":11,"garrison_of":null}
   ],
   "fighters": [
    {"b":0,"unit":4101,"unit_type":"UNIT_CHAMPION","name":"Champion","owner":0,"side":0,"level":4,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":780,"dv_x100":780,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":1,"unit":4102,"unit_type":"UNIT_LONGBOWMAN","name":"Longbowman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":500,"dv_x100":360,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":2,"unit":4103,"unit_type":"UNIT_MAGE","name":"Mage","owner":0,"side":0,"level":1,"hero":false,"promotions":["PROMOTION_AIR2"],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":"SPELL_MAELSTROM","accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":3,"unit":4104,"unit_type":"UNIT_PRIEST_OF_THE_ORDER","name":"Priest of the Order","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":1,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Heal","n":1},{"kind":"Heal","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":4,"unit":4105,"unit_type":"UNIT_ASSASSIN","name":"Assassin","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":2,"row":1,"max_hp":60,"hp_start":6000,"a_x100":600,"dv_x100":180,"speed":9,"actions":[{"kind":"Stab","n":1},{"kind":"Stab","n":2},{"kind":"Stab","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":15,"crit":25,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":5,"unit":4106,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":6,"unit":5201,"unit_type":"UNIT_RANGER","name":"Ranger","owner":1,"side":1,"level":3,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":840,"dv_x100":840,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":7,"unit":5202,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":8,"unit":5203,"unit_type":"UNIT_DISCIPLE_FELLOWSHIP_OF_LEAVES","name":"Disciple of Leaves","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":1,"max_hp":70,"hp_start":7000,"a_x100":300,"dv_x100":150,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Heal","n":1},{"kind":"Heal","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":9,"unit":5204,"unit_type":"UNIT_HORSE_ARCHER","name":"Horse Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":0,"max_hp":100,"hp_start":10000,"a_x100":660,"dv_x100":480,"speed":8,"actions":[{"kind":"Charge","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":10,"crit":10,"anti_flank":false,"withdraw_pct":35,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":10,"unit":5205,"unit_type":"UNIT_HUNTER","name":"Hunter","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":2,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":11,"unit":5206,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1}
   ],
   "formation": [
    {"unit":4101,"lane":1,"row":0},
    {"unit":4102,"lane":1,"row":1},
    {"unit":4103,"lane":1,"row":2},
    {"unit":4104,"lane":0,"row":1},
    {"unit":4105,"lane":2,"row":1}
   ],
   "auto_formation": [
    {"unit":4101,"lane":1,"row":0},
    {"unit":4102,"lane":1,"row":1},
    {"unit":4103,"lane":1,"row":2},
    {"unit":4104,"lane":0,"row":1},
    {"unit":4105,"lane":2,"row":1}
   ],
   "forecast": {
    "runs": 200,
    "lost_x100": [466,178],
    "line_wiped_permille": 0,
    "plot_falls_permille": 0,
    "attackers_wiped_permille": 785,
    "per": [
     {"b":0,"fall_pct":99},
     {"b":1,"fall_pct":85},
     {"b":2,"fall_pct":83},
     {"b":3,"fall_pct":100},
     {"b":4,"fall_pct":100},
     {"b":6,"fall_pct":0},
     {"b":7,"fall_pct":67},
     {"b":8,"fall_pct":99},
     {"b":9,"fall_pct":12,"escape_pct":7},
     {"b":10,"fall_pct":0}
    ]
   },
   "declare_war": null,
   "errors": []
  },
  "forecasts": {
   "4101:1:0,4102:1:1,4103:1:2,4104:0:1,4105:2:1": {
    "runs": 200,
    "lost_x100": [466,178],
    "line_wiped_permille": 0,
    "plot_falls_permille": 0,
    "attackers_wiped_permille": 785,
    "per": [
     {"b":0,"fall_pct":99},
     {"b":1,"fall_pct":85},
     {"b":2,"fall_pct":83},
     {"b":3,"fall_pct":100},
     {"b":4,"fall_pct":100},
     {"b":6,"fall_pct":0},
     {"b":7,"fall_pct":67},
     {"b":8,"fall_pct":99},
     {"b":9,"fall_pct":12,"escape_pct":7},
     {"b":10,"fall_pct":0}
    ]
   }
  },
  "logs": [
   {
    "formation": [
     {"unit":4101,"lane":1,"row":0},
     {"unit":4102,"lane":1,"row":1},
     {"unit":4103,"lane":1,"row":2},
     {"unit":4104,"lane":0,"row":1},
     {"unit":4105,"lane":2,"row":1}
    ],
    "log": {
     "v": 1,
     "id": 16,
     "turn": 87,
     "viewer_side": 0,
     "plot": {"x":31,"y":18,"terrain":"TERRAIN_PLAINS","feature":null,"hills":true,"river_crossing":false,"city":null},
     "from": {"x":30,"y":18,"terrain":"TERRAIN_GRASS","feature":null,"hills":false,"river_crossing":false,"city":null},
     "ground": {
      "city": false,
      "forest": false,
      "hills": true,
      "flanking": true,
      "rules": [
       {"kind":"HillsAttacker","pct":75,"side":0,"kinds":null,"first_round":false},
       {"kind":"HillsDefenderRanged","pct":125,"side":1,"kinds":["Shoot","Bombard"],"first_round":false},
       {"kind":"ChargeFirstRound","pct":200,"side":null,"kinds":["Charge"],"first_round":true}
      ]
     },
     "params": {"bolt_pct":60,"splash_pct":50,"large_hp_pct":150,"first_strike_speed":2,"extra_action_tier":4,"extra_actions":1},
     "slots": [
      {"base":5,"changes":[],"total":5,"river_only":false},
      {"base":5,"changes":[],"total":5,"river_only":false}
     ],
     "lanes": [3,3],
     "sides": [
      {"player":0,"shown_player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","army":3,"garrison_of":null},
      {"player":1,"shown_player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Calabim warband","army":11,"garrison_of":null}
     ],
     "fighters": [
      {"b":0,"unit":4101,"unit_type":"UNIT_CHAMPION","name":"Champion","owner":0,"side":0,"level":4,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":780,"dv_x100":780,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":1,"unit":4102,"unit_type":"UNIT_LONGBOWMAN","name":"Longbowman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":500,"dv_x100":360,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":2,"unit":4103,"unit_type":"UNIT_MAGE","name":"Mage","owner":0,"side":0,"level":1,"hero":false,"promotions":["PROMOTION_AIR2"],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":"SPELL_MAELSTROM","accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":3,"unit":4104,"unit_type":"UNIT_PRIEST_OF_THE_ORDER","name":"Priest of the Order","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":1,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Heal","n":1},{"kind":"Heal","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":4,"unit":4105,"unit_type":"UNIT_ASSASSIN","name":"Assassin","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":2,"row":1,"max_hp":60,"hp_start":6000,"a_x100":600,"dv_x100":180,"speed":9,"actions":[{"kind":"Stab","n":1},{"kind":"Stab","n":2},{"kind":"Stab","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":15,"crit":25,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":5,"unit":4106,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":6,"unit":5201,"unit_type":"UNIT_RANGER","name":"Ranger","owner":1,"side":1,"level":3,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":840,"dv_x100":840,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":7,"unit":5202,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":8,"unit":5203,"unit_type":"UNIT_DISCIPLE_FELLOWSHIP_OF_LEAVES","name":"Disciple of Leaves","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":1,"max_hp":70,"hp_start":7000,"a_x100":300,"dv_x100":150,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Heal","n":1},{"kind":"Heal","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":9,"unit":5204,"unit_type":"UNIT_HORSE_ARCHER","name":"Horse Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":0,"max_hp":100,"hp_start":10000,"a_x100":660,"dv_x100":480,"speed":8,"actions":[{"kind":"Charge","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":10,"crit":10,"anti_flank":false,"withdraw_pct":35,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":10,"unit":5205,"unit_type":"UNIT_HUNTER","name":"Hunter","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":2,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":11,"unit":5206,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1}
     ],
     "events": [
      {"round":1,"pass":1,"actor":4,"kind":"Stab","target":8,"hits":[{"target":8,"dmg":2400}]},
      {"round":1,"pass":1,"actor":9,"kind":"Charge","target":4,"hits":[{"target":4,"dmg":6000,"killed":true}]},
      {"round":1,"pass":1,"actor":7,"kind":"Shoot","target":3,"hits":[{"target":3,"dmg":0,"miss":true}]},
      {"round":1,"pass":1,"actor":1,"kind":"Shoot","target":8,"hits":[{"target":8,"dmg":2400}]},
      {"round":1,"pass":1,"actor":10,"kind":"Strike","target":3,"hits":[{"target":3,"dmg":2800}]},
      {"round":1,"pass":1,"actor":6,"kind":"Strike","target":3,"hits":[{"target":3,"dmg":4200,"crit":true,"killed":true}]},
      {"round":1,"pass":1,"actor":0,"kind":"Strike","target":9,"hits":[{"target":9,"dmg":0,"miss":true}]},
      {"round":1,"pass":1,"actor":8,"kind":"Heal","target":8,"hits":[],"heal":{"target":8,"amount":2200}},
      {"round":1,"pass":1,"actor":2,"kind":"Spell","spell":"SPELL_MAELSTROM","target":8,"hits":[{"target":8,"dmg":2500},{"target":9,"dmg":700},{"target":7,"dmg":900}]},
      {"round":1,"pass":2,"actor":9,"kind":"Charge","target":0,"hits":[{"target":0,"dmg":3500}]},
      {"round":1,"pass":2,"actor":1,"kind":"Shoot","target":8,"hits":[{"target":8,"dmg":0,"miss":true}]},
      {"round":1,"pass":2,"actor":7,"kind":"Shoot","target":2,"hits":[{"target":2,"dmg":3100}]},
      {"round":1,"pass":2,"actor":0,"kind":"Strike","target":9,"hits":[{"target":9,"dmg":0,"miss":true}]},
      {"round":1,"pass":2,"actor":6,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":1800}]},
      {"round":1,"pass":2,"actor":10,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":1500}]},
      {"round":1,"pass":2,"actor":2,"kind":"Spell","spell":"SPELL_MAELSTROM","target":8,"hits":[{"target":8,"dmg":1900,"killed":true},{"target":9,"dmg":600},{"target":7,"dmg":700}]},
      {"round":2,"pass":1,"actor":9,"kind":"Charge","target":0,"hits":[{"target":0,"dmg":2000}]},
      {"round":2,"pass":1,"actor":7,"kind":"Shoot","target":2,"hits":[{"target":2,"dmg":0,"miss":true}]},
      {"round":2,"pass":1,"actor":1,"kind":"Shoot","target":7,"hits":[{"target":7,"dmg":2200}]},
      {"round":2,"pass":1,"actor":6,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":3200,"crit":true,"killed":true}]},
      {"round":2,"pass":1,"actor":10,"kind":"Strike","target":1,"hits":[{"target":1,"dmg":2000}]},
      {"round":2,"pass":1,"actor":2,"kind":"Spell","spell":"SPELL_MAELSTROM","target":7,"hits":[{"target":7,"dmg":1900},{"target":6,"dmg":500}]},
      {"round":2,"pass":2,"actor":9,"kind":"Charge","target":2,"hits":[{"target":2,"dmg":2500}]},
      {"round":2,"pass":2,"actor":1,"kind":"Shoot","target":7,"hits":[{"target":7,"dmg":1800}]},
      {"round":2,"pass":2,"actor":7,"kind":"Shoot","target":2,"hits":[{"target":2,"dmg":0,"miss":true}]},
      {"round":2,"pass":2,"actor":10,"kind":"Strike","target":1,"hits":[{"target":1,"dmg":2300}]},
      {"round":2,"pass":2,"actor":6,"kind":"Strike","target":1,"hits":[{"target":1,"dmg":3100}]},
      {"round":2,"pass":2,"actor":2,"kind":"Spell","spell":"SPELL_MAELSTROM","target":10,"hits":[{"target":10,"dmg":1200},{"target":6,"dmg":400}]},
      {"round":3,"pass":1,"actor":9,"kind":"Charge","target":1,"hits":[{"target":1,"dmg":600,"killed":true}]},
      {"round":3,"pass":1,"actor":7,"kind":"Shoot","target":2,"hits":[{"target":2,"dmg":1400,"killed":true}]}
     ],
     "outcome": {"plot_taken":false,"city_captured":null,"rounds":3,"defenders_left":5,"sides":[{"fallen":5,"escaped":0,"standing":0},{"fallen":1,"escaped":0,"standing":4}]},
     "after": [
      {"kind":"Xp","unit":6,"amount":5},
      {"kind":"Xp","unit":7,"amount":3},
      {"kind":"Xp","unit":9,"amount":5},
      {"kind":"Xp","unit":10,"amount":1}
     ],
     "summary": {
      "id": 16,
      "turn": 87,
      "x": 31,
      "y": 18,
      "from": {"x":30,"y":18},
      "place": null,
      "city": null,
      "viewer_side": 0,
      "plot_taken": false,
      "city_captured": null,
      "rounds": 3,
      "defenders_left": 5,
      "has_log": true,
      "sides": [
       {"player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","slots":5,"lanes":3,"committed":5,"lost":5,"lost_types":[["UNIT_CHAMPION",1],["UNIT_LONGBOWMAN",1],["UNIT_MAGE",1],["UNIT_PRIEST_OF_THE_ORDER",1],["UNIT_ASSASSIN",1]],"escaped":0,"sat_out":0,"fled":0,"standing":0},
       {"player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Calabim warband","slots":5,"lanes":3,"committed":5,"lost":1,"lost_types":[["UNIT_DISCIPLE_FELLOWSHIP_OF_LEAVES",1]],"escaped":0,"sat_out":0,"fled":0,"standing":4}
      ]
     }
    }
   }
  ]
 },
 "raid": {
  "scenario": "The 1st Army storms Strages, held by three units behind walls at 20%: the city should fall.",
  "preview": {
   "v": 1,
   "viewer_side": 0,
   "plot": {
    "x": 31,
    "y": 18,
    "terrain": "TERRAIN_PLAINS",
    "feature": null,
    "hills": false,
    "river_crossing": false,
    "city": {"id":7,"name":"Strages","owner":1,"size":3,"defense_pct":20}
   },
   "from": {"x":30,"y":18,"terrain":"TERRAIN_GRASS","feature":null,"hills":false,"river_crossing":false,"city":null},
   "ground": {"city":true,"forest":false,"hills":false,"flanking":false,"rules":[{"kind":"CityShots","pct":50,"side":0,"kinds":["Shoot"],"first_round":false}]},
   "params": {"bolt_pct":60,"splash_pct":50,"large_hp_pct":150,"first_strike_speed":2,"extra_action_tier":4,"extra_actions":1},
   "slots": [
    {"base":5,"changes":[],"total":5,"river_only":false},
    {"base":5,"changes":[],"total":5,"river_only":false}
   ],
   "lanes": [3,3],
   "sides": [
    {"player":0,"shown_player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","army":3,"garrison_of":null},
    {"player":1,"shown_player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Strages","army":null,"garrison_of":7}
   ],
   "fighters": [
    {"b":0,"unit":4101,"unit_type":"UNIT_CHAMPION","name":"Champion","owner":0,"side":0,"level":4,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":780,"dv_x100":780,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":1,"unit":4102,"unit_type":"UNIT_LONGBOWMAN","name":"Longbowman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":500,"dv_x100":360,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":2,"unit":4103,"unit_type":"UNIT_CATAPULT","name":"Catapult","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":2,"max_hp":80,"hp_start":8000,"a_x100":400,"dv_x100":180,"speed":1,"actions":[{"kind":"None","n":0},{"kind":"Bombard","n":1},{"kind":"Bombard","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":80,"combat_limit":75,"splash":true,"first_strikes":0},
    {"b":3,"unit":4104,"unit_type":"UNIT_MAGE","name":"Mage","owner":0,"side":0,"level":1,"hero":false,"promotions":["PROMOTION_AIR2"],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":"SPELL_MAELSTROM","accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":4,"unit":4105,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":5,"unit":4106,"unit_type":"UNIT_CATAPULT","name":"Catapult","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":400,"dv_x100":180,"speed":1,"actions":[{"kind":"None","n":0},{"kind":"Bombard","n":1},{"kind":"Bombard","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":80,"combat_limit":75,"splash":true,"first_strikes":0},
    {"b":6,"unit":4107,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":7,"unit":5201,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":8,"unit":5202,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":9,"unit":5203,"unit_type":"UNIT_DISCIPLE_FELLOWSHIP_OF_LEAVES","name":"Disciple of Leaves","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":1,"max_hp":70,"hp_start":7000,"a_x100":300,"dv_x100":150,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Heal","n":1},{"kind":"Heal","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0}
   ],
   "formation": [
    {"unit":4101,"lane":1,"row":0},
    {"unit":4102,"lane":1,"row":1},
    {"unit":4103,"lane":0,"row":2},
    {"unit":4104,"lane":1,"row":2},
    {"unit":4105,"lane":0,"row":0}
   ],
   "auto_formation": [
    {"unit":4101,"lane":1,"row":0},
    {"unit":4102,"lane":1,"row":1},
    {"unit":4103,"lane":0,"row":2},
    {"unit":4104,"lane":1,"row":2},
    {"unit":4105,"lane":0,"row":0}
   ],
   "forecast": {
    "runs": 200,
    "lost_x100": [23,300],
    "line_wiped_permille": 1000,
    "plot_falls_permille": 1000,
    "attackers_wiped_permille": 0,
    "per": [
     {"b":0,"fall_pct":0},
     {"b":1,"fall_pct":0},
     {"b":2,"fall_pct":0},
     {"b":3,"fall_pct":22},
     {"b":4,"fall_pct":1},
     {"b":7,"fall_pct":100},
     {"b":8,"fall_pct":100},
     {"b":9,"fall_pct":100}
    ]
   },
   "declare_war": null,
   "errors": []
  },
  "forecasts": {
   "4101:1:0,4102:1:1,4103:0:2,4104:1:2,4105:0:0": {
    "runs": 200,
    "lost_x100": [23,300],
    "line_wiped_permille": 1000,
    "plot_falls_permille": 1000,
    "attackers_wiped_permille": 0,
    "per": [
     {"b":0,"fall_pct":0},
     {"b":1,"fall_pct":0},
     {"b":2,"fall_pct":0},
     {"b":3,"fall_pct":22},
     {"b":4,"fall_pct":1},
     {"b":7,"fall_pct":100},
     {"b":8,"fall_pct":100},
     {"b":9,"fall_pct":100}
    ]
   }
  },
  "logs": [
   {
    "formation": [
     {"unit":4101,"lane":1,"row":0},
     {"unit":4102,"lane":1,"row":1},
     {"unit":4103,"lane":0,"row":2},
     {"unit":4104,"lane":1,"row":2},
     {"unit":4105,"lane":0,"row":0}
    ],
    "log": {
     "v": 1,
     "id": 18,
     "turn": 87,
     "viewer_side": 0,
     "plot": {
      "x": 31,
      "y": 18,
      "terrain": "TERRAIN_PLAINS",
      "feature": null,
      "hills": false,
      "river_crossing": false,
      "city": {"id":7,"name":"Strages","owner":1,"size":3,"defense_pct":20}
     },
     "from": {"x":30,"y":18,"terrain":"TERRAIN_GRASS","feature":null,"hills":false,"river_crossing":false,"city":null},
     "ground": {"city":true,"forest":false,"hills":false,"flanking":false,"rules":[{"kind":"CityShots","pct":50,"side":0,"kinds":["Shoot"],"first_round":false}]},
     "params": {"bolt_pct":60,"splash_pct":50,"large_hp_pct":150,"first_strike_speed":2,"extra_action_tier":4,"extra_actions":1},
     "slots": [
      {"base":5,"changes":[],"total":5,"river_only":false},
      {"base":5,"changes":[],"total":5,"river_only":false}
     ],
     "lanes": [3,3],
     "sides": [
      {"player":0,"shown_player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","army":3,"garrison_of":null},
      {"player":1,"shown_player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Strages","army":null,"garrison_of":7}
     ],
     "fighters": [
      {"b":0,"unit":4101,"unit_type":"UNIT_CHAMPION","name":"Champion","owner":0,"side":0,"level":4,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":780,"dv_x100":780,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":1,"unit":4102,"unit_type":"UNIT_LONGBOWMAN","name":"Longbowman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":500,"dv_x100":360,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":2,"unit":4103,"unit_type":"UNIT_CATAPULT","name":"Catapult","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":2,"max_hp":80,"hp_start":8000,"a_x100":400,"dv_x100":180,"speed":1,"actions":[{"kind":"None","n":0},{"kind":"Bombard","n":1},{"kind":"Bombard","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":80,"combat_limit":75,"splash":true,"first_strikes":0},
      {"b":3,"unit":4104,"unit_type":"UNIT_MAGE","name":"Mage","owner":0,"side":0,"level":1,"hero":false,"promotions":["PROMOTION_AIR2"],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":"SPELL_MAELSTROM","accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":4,"unit":4105,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":5,"unit":4106,"unit_type":"UNIT_CATAPULT","name":"Catapult","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":400,"dv_x100":180,"speed":1,"actions":[{"kind":"None","n":0},{"kind":"Bombard","n":1},{"kind":"Bombard","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":80,"combat_limit":75,"splash":true,"first_strikes":0},
      {"b":6,"unit":4107,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":7,"unit":5201,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":8,"unit":5202,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":9,"unit":5203,"unit_type":"UNIT_DISCIPLE_FELLOWSHIP_OF_LEAVES","name":"Disciple of Leaves","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":1,"max_hp":70,"hp_start":7000,"a_x100":300,"dv_x100":150,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Heal","n":1},{"kind":"Heal","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0}
     ],
     "events": [
      {"round":1,"pass":1,"actor":1,"kind":"Shoot","target":9,"hits":[{"target":9,"dmg":0,"miss":true}]},
      {"round":1,"pass":1,"actor":7,"kind":"Shoot","target":3,"hits":[{"target":3,"dmg":1900}]},
      {"round":1,"pass":1,"actor":8,"kind":"Strike","target":4,"hits":[{"target":4,"dmg":2000}]},
      {"round":1,"pass":1,"actor":4,"kind":"Strike","target":9,"hits":[{"target":9,"dmg":2800}]},
      {"round":1,"pass":1,"actor":0,"kind":"Strike","target":9,"hits":[{"target":9,"dmg":3200}]},
      {"round":1,"pass":1,"actor":9,"kind":"Heal","target":9,"hits":[],"heal":{"target":9,"amount":2200}},
      {"round":1,"pass":1,"actor":3,"kind":"Spell","spell":"SPELL_MAELSTROM","target":7,"hits":[{"target":7,"dmg":2200},{"target":9,"dmg":1700},{"target":8,"dmg":1000}]},
      {"round":1,"pass":1,"actor":2,"kind":"Bombard","target":7,"hits":[{"target":7,"dmg":1900},{"target":8,"dmg":900}]},
      {"round":1,"pass":2,"actor":1,"kind":"Shoot","target":9,"hits":[{"target":9,"dmg":1500,"killed":true}]},
      {"round":1,"pass":2,"actor":7,"kind":"Shoot","target":3,"hits":[{"target":3,"dmg":2100}]},
      {"round":1,"pass":2,"actor":4,"kind":"Strike","target":8,"hits":[{"target":8,"dmg":3500,"crit":true}]},
      {"round":1,"pass":2,"actor":0,"kind":"Strike","target":8,"hits":[{"target":8,"dmg":2200}]},
      {"round":1,"pass":2,"actor":8,"kind":"Strike","target":4,"hits":[{"target":4,"dmg":1800}]},
      {"round":1,"pass":2,"actor":3,"kind":"Spell","spell":"SPELL_MAELSTROM","target":7,"hits":[{"target":7,"dmg":1900},{"target":8,"dmg":1100}]},
      {"round":1,"pass":2,"actor":2,"kind":"Bombard","target":null,"hits":[],"note":"NoTarget"},
      {"round":2,"pass":1,"actor":1,"kind":"Shoot","target":7,"hits":[{"target":7,"dmg":1300}]},
      {"round":2,"pass":1,"actor":7,"kind":"Shoot","target":3,"hits":[{"target":3,"dmg":2800}]},
      {"round":2,"pass":1,"actor":8,"kind":"Strike","target":4,"hits":[{"target":4,"dmg":0,"miss":true}]},
      {"round":2,"pass":1,"actor":4,"kind":"Strike","target":8,"hits":[{"target":8,"dmg":3000,"crit":true}]},
      {"round":2,"pass":1,"actor":0,"kind":"Strike","target":8,"hits":[{"target":8,"dmg":300,"killed":true}]},
      {"round":2,"pass":1,"actor":3,"kind":"Spell","spell":"SPELL_MAELSTROM","target":7,"hits":[{"target":7,"dmg":700,"killed":true}]}
     ],
     "outcome": {"plot_taken":true,"city_captured":7,"rounds":2,"defenders_left":0,"sides":[{"fallen":0,"escaped":0,"standing":5},{"fallen":3,"escaped":0,"standing":0}]},
     "after": [
      {"kind":"Xp","unit":0,"amount":3},
      {"kind":"Xp","unit":1,"amount":3},
      {"kind":"Xp","unit":2,"amount":1},
      {"kind":"Xp","unit":3,"amount":3},
      {"kind":"Xp","unit":4,"amount":1},
      {"kind":"MoveIn","units":[0,1,2,3,4],"city":7}
     ],
     "summary": {
      "id": 18,
      "turn": 87,
      "x": 31,
      "y": 18,
      "from": {"x":30,"y":18},
      "place": "Strages",
      "city": 7,
      "viewer_side": 0,
      "plot_taken": true,
      "city_captured": 7,
      "rounds": 2,
      "defenders_left": 0,
      "has_log": true,
      "sides": [
       {"player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","slots":5,"lanes":3,"committed":5,"lost":0,"lost_types":[],"escaped":0,"sat_out":0,"fled":0,"standing":5},
       {"player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Strages","slots":5,"lanes":3,"committed":3,"lost":3,"lost_types":[["UNIT_ARCHER",1],["UNIT_AXEMAN",1],["UNIT_DISCIPLE_FELLOWSHIP_OF_LEAVES",1]],"escaped":0,"sat_out":0,"fled":0,"standing":0}
      ]
     }
    }
   }
  ]
 },
 "city": {
  "scenario": "The 1st Army assaults Strages, a Calabim city behind walls at 50%: their arrows strike the first attacker as it comes in.",
  "preview": {
   "v": 1,
   "viewer_side": 0,
   "plot": {
    "x": 31,
    "y": 18,
    "terrain": "TERRAIN_PLAINS",
    "feature": null,
    "hills": false,
    "river_crossing": false,
    "city": {"id":7,"name":"Strages","owner":1,"size":6,"defense_pct":50}
   },
   "from": {"x":30,"y":18,"terrain":"TERRAIN_GRASS","feature":null,"hills":false,"river_crossing":false,"city":null},
   "ground": {"city":true,"forest":false,"hills":false,"flanking":false,"rules":[{"kind":"CityShots","pct":50,"side":0,"kinds":["Shoot"],"first_round":false}]},
   "params": {"bolt_pct":60,"splash_pct":50,"large_hp_pct":150,"first_strike_speed":2,"extra_action_tier":4,"extra_actions":1},
   "slots": [
    {"base":5,"changes":[],"total":5,"river_only":false},
    {"base":5,"changes":[],"total":5,"river_only":false}
   ],
   "lanes": [3,3],
   "sides": [
    {"player":0,"shown_player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","army":3,"garrison_of":null},
    {"player":1,"shown_player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Strages","army":null,"garrison_of":7}
   ],
   "fighters": [
    {"b":0,"unit":4101,"unit_type":"UNIT_CHAMPION","name":"Champion","owner":0,"side":0,"level":4,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":780,"dv_x100":780,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":1,"unit":4102,"unit_type":"UNIT_LONGBOWMAN","name":"Longbowman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":500,"dv_x100":360,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":2,"unit":4103,"unit_type":"UNIT_CATAPULT","name":"Catapult","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":2,"max_hp":80,"hp_start":8000,"a_x100":400,"dv_x100":180,"speed":1,"actions":[{"kind":"None","n":0},{"kind":"Bombard","n":1},{"kind":"Bombard","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":80,"combat_limit":75,"splash":true,"first_strikes":0},
    {"b":3,"unit":4104,"unit_type":"UNIT_MAGE","name":"Mage","owner":0,"side":0,"level":1,"hero":false,"promotions":["PROMOTION_AIR2"],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":"SPELL_MAELSTROM","accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":4,"unit":4105,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":5,"unit":4106,"unit_type":"UNIT_CATAPULT","name":"Catapult","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":400,"dv_x100":180,"speed":1,"actions":[{"kind":"None","n":0},{"kind":"Bombard","n":1},{"kind":"Bombard","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":80,"combat_limit":75,"splash":true,"first_strikes":0},
    {"b":6,"unit":4107,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":7,"unit":5201,"unit_type":"UNIT_RANGER","name":"Ranger","owner":1,"side":1,"level":3,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":840,"dv_x100":840,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":8,"unit":5202,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":9,"unit":5203,"unit_type":"UNIT_ADEPT","name":"Adept","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":300,"dv_x100":150,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":10,"unit":5204,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
    {"b":11,"unit":5205,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
    {"b":12,"unit":5206,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":2,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0}
   ],
   "formation": [
    {"unit":4101,"lane":1,"row":0},
    {"unit":4102,"lane":1,"row":1},
    {"unit":4103,"lane":0,"row":2},
    {"unit":4104,"lane":1,"row":2},
    {"unit":4105,"lane":0,"row":0}
   ],
   "auto_formation": [
    {"unit":4101,"lane":1,"row":0},
    {"unit":4102,"lane":1,"row":1},
    {"unit":4103,"lane":0,"row":2},
    {"unit":4104,"lane":1,"row":2},
    {"unit":4105,"lane":0,"row":0}
   ],
   "forecast": {
    "runs": 200,
    "lost_x100": [248,243],
    "line_wiped_permille": 0,
    "plot_falls_permille": 0,
    "attackers_wiped_permille": 70,
    "per": [
     {"b":0,"fall_pct":28},
     {"b":1,"fall_pct":9},
     {"b":2,"fall_pct":19,"escape_pct":82},
     {"b":3,"fall_pct":92},
     {"b":4,"fall_pct":100},
     {"b":7,"fall_pct":0},
     {"b":8,"fall_pct":18},
     {"b":9,"fall_pct":96},
     {"b":11,"fall_pct":99},
     {"b":12,"fall_pct":30}
    ]
   },
   "declare_war": null,
   "errors": []
  },
  "forecasts": {
   "4101:1:0,4102:1:1,4103:0:2,4104:1:2,4105:0:0": {
    "runs": 200,
    "lost_x100": [248,243],
    "line_wiped_permille": 0,
    "plot_falls_permille": 0,
    "attackers_wiped_permille": 70,
    "per": [
     {"b":0,"fall_pct":28},
     {"b":1,"fall_pct":9},
     {"b":2,"fall_pct":19,"escape_pct":82},
     {"b":3,"fall_pct":92},
     {"b":4,"fall_pct":100},
     {"b":7,"fall_pct":0},
     {"b":8,"fall_pct":18},
     {"b":9,"fall_pct":96},
     {"b":11,"fall_pct":99},
     {"b":12,"fall_pct":30}
    ]
   }
  },
  "logs": [
   {
    "formation": [
     {"unit":4101,"lane":1,"row":0},
     {"unit":4102,"lane":1,"row":1},
     {"unit":4103,"lane":0,"row":2},
     {"unit":4104,"lane":1,"row":2},
     {"unit":4105,"lane":0,"row":0}
    ],
    "log": {
     "v": 1,
     "id": 20,
     "turn": 87,
     "viewer_side": 0,
     "plot": {
      "x": 31,
      "y": 18,
      "terrain": "TERRAIN_PLAINS",
      "feature": null,
      "hills": false,
      "river_crossing": false,
      "city": {"id":7,"name":"Strages","owner":1,"size":6,"defense_pct":50}
     },
     "from": {"x":30,"y":18,"terrain":"TERRAIN_GRASS","feature":null,"hills":false,"river_crossing":false,"city":null},
     "ground": {"city":true,"forest":false,"hills":false,"flanking":false,"rules":[{"kind":"CityShots","pct":50,"side":0,"kinds":["Shoot"],"first_round":false}]},
     "params": {"bolt_pct":60,"splash_pct":50,"large_hp_pct":150,"first_strike_speed":2,"extra_action_tier":4,"extra_actions":1},
     "slots": [
      {"base":5,"changes":[],"total":5,"river_only":false},
      {"base":5,"changes":[],"total":5,"river_only":false}
     ],
     "lanes": [3,3],
     "sides": [
      {"player":0,"shown_player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","army":3,"garrison_of":null},
      {"player":1,"shown_player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Strages","army":null,"garrison_of":7}
     ],
     "fighters": [
      {"b":0,"unit":4101,"unit_type":"UNIT_CHAMPION","name":"Champion","owner":0,"side":0,"level":4,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":780,"dv_x100":780,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":1,"unit":4102,"unit_type":"UNIT_LONGBOWMAN","name":"Longbowman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":500,"dv_x100":360,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":2,"unit":4103,"unit_type":"UNIT_CATAPULT","name":"Catapult","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":2,"max_hp":80,"hp_start":8000,"a_x100":400,"dv_x100":180,"speed":1,"actions":[{"kind":"None","n":0},{"kind":"Bombard","n":1},{"kind":"Bombard","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":80,"combat_limit":75,"splash":true,"first_strikes":0},
      {"b":3,"unit":4104,"unit_type":"UNIT_MAGE","name":"Mage","owner":0,"side":0,"level":1,"hero":false,"promotions":["PROMOTION_AIR2"],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":400,"dv_x100":200,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":"SPELL_MAELSTROM","accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":4,"unit":4105,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":5,"unit":4106,"unit_type":"UNIT_CATAPULT","name":"Catapult","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":400,"dv_x100":180,"speed":1,"actions":[{"kind":"None","n":0},{"kind":"Bombard","n":1},{"kind":"Bombard","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":80,"combat_limit":75,"splash":true,"first_strikes":0},
      {"b":6,"unit":4107,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":0,"side":0,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":7,"unit":5201,"unit_type":"UNIT_RANGER","name":"Ranger","owner":1,"side":1,"level":3,"hero":false,"promotions":["PROMOTION_COMBAT1","PROMOTION_COMBAT2"],"large":false,"lane":1,"row":0,"max_hp":120,"hp_start":12000,"a_x100":840,"dv_x100":840,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":8,"unit":5202,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":1,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":9,"unit":5203,"unit_type":"UNIT_ADEPT","name":"Adept","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":1,"row":2,"max_hp":70,"hp_start":7000,"a_x100":300,"dv_x100":150,"speed":3,"actions":[{"kind":"Strike","n":1},{"kind":"Spell","n":1},{"kind":"Spell","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":10,"unit":5204,"unit_type":"UNIT_ARCHER","name":"Archer","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":null,"row":null,"max_hp":80,"hp_start":8000,"a_x100":300,"dv_x100":300,"speed":6,"actions":[{"kind":"Shoot","n":1},{"kind":"Shoot","n":2},{"kind":"Shoot","n":2}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":1},
      {"b":11,"unit":5205,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":0,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0},
      {"b":12,"unit":5206,"unit_type":"UNIT_AXEMAN","name":"Axeman","owner":1,"side":1,"level":1,"hero":false,"promotions":[],"large":false,"lane":2,"row":0,"max_hp":120,"hp_start":12000,"a_x100":400,"dv_x100":400,"speed":4,"actions":[{"kind":"Strike","n":2},{"kind":"Strike","n":1},{"kind":"Strike","n":1}],"bonus_action":false,"spell":null,"accuracy":90,"evasion":0,"crit":10,"anti_flank":false,"withdraw_pct":0,"combat_limit":100,"splash":false,"first_strikes":0}
     ],
     "events": [
      {"round":0,"pass":0,"kind":"DefStrike","actor":8,"target":4,"hits":[{"target":4,"dmg":1800}]},
      {"round":1,"pass":1,"actor":1,"kind":"Shoot","target":9,"hits":[{"target":9,"dmg":1700}]},
      {"round":1,"pass":1,"actor":8,"kind":"Shoot","target":3,"hits":[{"target":3,"dmg":0,"miss":true}]},
      {"round":1,"pass":1,"actor":7,"kind":"Strike","target":4,"hits":[{"target":4,"dmg":2200}]},
      {"round":1,"pass":1,"actor":4,"kind":"Strike","target":11,"hits":[{"target":11,"dmg":1800}]},
      {"round":1,"pass":1,"actor":12,"kind":"Strike","target":4,"hits":[{"target":4,"dmg":2400}]},
      {"round":1,"pass":1,"actor":11,"kind":"Strike","target":4,"hits":[{"target":4,"dmg":1900}]},
      {"round":1,"pass":1,"actor":0,"kind":"Strike","target":11,"hits":[{"target":11,"dmg":2900}]},
      {"round":1,"pass":1,"actor":9,"kind":"Spell","spell":null,"target":3,"hits":[{"target":3,"dmg":1600}]},
      {"round":1,"pass":1,"actor":3,"kind":"Spell","spell":"SPELL_MAELSTROM","target":9,"hits":[{"target":9,"dmg":3500},{"target":8,"dmg":1100}]},
      {"round":1,"pass":1,"actor":2,"kind":"Bombard","target":11,"hits":[{"target":11,"dmg":0,"miss":true}]},
      {"round":1,"pass":2,"actor":8,"kind":"Shoot","target":3,"hits":[{"target":3,"dmg":2100}]},
      {"round":1,"pass":2,"actor":1,"kind":"Shoot","target":9,"hits":[{"target":9,"dmg":0,"miss":true}]},
      {"round":1,"pass":2,"actor":4,"kind":"Strike","target":11,"hits":[{"target":11,"dmg":0,"miss":true}]},
      {"round":1,"pass":2,"actor":7,"kind":"Strike","target":4,"hits":[{"target":4,"dmg":3600,"crit":true}],"knocked":{"unit":4,"from":0,"to":1}},
      {"round":1,"pass":2,"actor":0,"kind":"Strike","target":11,"hits":[{"target":11,"dmg":2600}]},
      {"round":1,"pass":2,"actor":11,"kind":"Strike","target":4,"hits":[{"target":4,"dmg":100,"killed":true}]},
      {"round":1,"pass":2,"actor":12,"kind":"Strike","target":2,"hits":[{"target":2,"dmg":2300}]},
      {"round":1,"pass":2,"actor":3,"kind":"Spell","spell":"SPELL_MAELSTROM","target":9,"hits":[{"target":9,"dmg":1800,"killed":true},{"target":8,"dmg":1000}]},
      {"round":1,"pass":2,"actor":2,"kind":"Bombard","target":8,"hits":[{"target":8,"dmg":2700},{"target":7,"dmg":700}]},
      {"round":2,"pass":1,"actor":1,"kind":"Shoot","target":8,"hits":[{"target":8,"dmg":1200}]},
      {"round":2,"pass":1,"actor":8,"kind":"Shoot","target":3,"hits":[{"target":3,"dmg":2100}]},
      {"round":2,"pass":1,"actor":11,"kind":"Strike","target":2,"hits":[{"target":2,"dmg":3000}]},
      {"round":2,"pass":1,"actor":0,"kind":"Strike","target":11,"hits":[{"target":11,"dmg":3100}]},
      {"round":2,"pass":1,"actor":7,"kind":"Strike","target":2,"hits":[{"target":2,"dmg":2700,"killed":true}]},
      {"round":2,"pass":1,"actor":12,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":1500}]},
      {"round":2,"pass":1,"actor":3,"kind":"Spell","spell":"SPELL_MAELSTROM","target":8,"hits":[{"target":8,"dmg":2000,"killed":true},{"target":7,"dmg":700}]},
      {"round":2,"pass":2,"actor":1,"kind":"Shoot","target":11,"hits":[{"target":11,"dmg":0,"miss":true}]},
      {"round":2,"pass":2,"actor":12,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":1400}]},
      {"round":2,"pass":2,"actor":0,"kind":"Strike","target":11,"hits":[{"target":11,"dmg":0,"miss":true}]},
      {"round":2,"pass":2,"actor":11,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":1300}]},
      {"round":2,"pass":2,"actor":7,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":3000,"crit":true}]},
      {"round":2,"pass":2,"actor":3,"kind":"Spell","spell":"SPELL_MAELSTROM","target":7,"hits":[{"target":7,"dmg":1100},{"target":11,"dmg":1100},{"target":12,"dmg":1000}]},
      {"round":3,"pass":1,"actor":1,"kind":"Shoot","target":11,"hits":[{"target":11,"dmg":500,"killed":true}]},
      {"round":3,"pass":1,"actor":12,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":1200}]},
      {"round":3,"pass":1,"actor":7,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":2400}]},
      {"round":3,"pass":1,"actor":0,"kind":"Strike","target":12,"hits":[{"target":12,"dmg":2200}]},
      {"round":3,"pass":1,"actor":3,"kind":"Spell","spell":"SPELL_MAELSTROM","target":12,"hits":[{"target":12,"dmg":2000},{"target":7,"dmg":800}]},
      {"round":3,"pass":2,"actor":1,"kind":"Shoot","target":12,"hits":[{"target":12,"dmg":1400,"crit":true}]},
      {"round":3,"pass":2,"actor":0,"kind":"Strike","target":12,"hits":[{"target":12,"dmg":2200}]},
      {"round":3,"pass":2,"actor":12,"kind":"Strike","target":0,"hits":[{"target":0,"dmg":1200,"killed":true}]},
      {"round":3,"pass":2,"actor":7,"kind":"Strike","target":1,"hits":[{"target":1,"dmg":2900}]},
      {"round":3,"pass":2,"actor":3,"kind":"Spell","spell":"SPELL_MAELSTROM","target":12,"hits":[{"target":12,"dmg":2000},{"target":7,"dmg":700}]}
     ],
     "outcome": {"plot_taken":false,"city_captured":null,"rounds":3,"defenders_left":3,"sides":[{"fallen":3,"escaped":0,"standing":2},{"fallen":3,"escaped":0,"standing":2}]},
     "after": [
      {"kind":"Xp","unit":1,"amount":3},
      {"kind":"Xp","unit":3,"amount":5},
      {"kind":"Xp","unit":7,"amount":3},
      {"kind":"Xp","unit":12,"amount":3}
     ],
     "summary": {
      "id": 20,
      "turn": 87,
      "x": 31,
      "y": 18,
      "from": {"x":30,"y":18},
      "place": "Strages",
      "city": 7,
      "viewer_side": 0,
      "plot_taken": false,
      "city_captured": null,
      "rounds": 3,
      "defenders_left": 3,
      "has_log": true,
      "sides": [
       {"player":0,"civ":"CIVILIZATION_GRIGORI","leader":"LEADER_CARDITH","label":"1st Army","slots":5,"lanes":3,"committed":5,"lost":3,"lost_types":[["UNIT_CHAMPION",1],["UNIT_CATAPULT",1],["UNIT_AXEMAN",1]],"escaped":0,"sat_out":0,"fled":0,"standing":2},
       {"player":1,"civ":"CIVILIZATION_CALABIM","leader":"LEADER_FLAUROS","label":"Strages","slots":5,"lanes":3,"committed":5,"lost":3,"lost_types":[["UNIT_ARCHER",1],["UNIT_ADEPT",1],["UNIT_AXEMAN",1]],"escaped":0,"sat_out":0,"fled":0,"standing":2}
      ]
     }
    }
   }
  ]
 }
};
