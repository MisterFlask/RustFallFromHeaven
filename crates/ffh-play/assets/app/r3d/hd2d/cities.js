// Which painting a city has (docs/HD2D.md, 5c): the map's dressing and the interface's lists ask here.

/** The population each painting (village, town, city) starts at. Few cities pass 8 in a game, so the
 *  great city's painting starts well below that. */
export const CITY_TIERS = [1, 3, 6];

/** The painting a population has: 0, 1 or 2. */
export function cityTier(size) {
  return size < CITY_TIERS[1] ? 0 : size < CITY_TIERS[2] ? 1 : 2;
}

/** The paintings that suit `city` of civilization `civ` (its short name), the best first: a capital's
 *  own monument where its civilization has one, else the settlement of its size. */
export function cityKeys(civ, city) {
  const tail = `${city.walls ? "walls_" : ""}${cityTier(city.size ?? 1) + 1}`;
  return [...(city.capital ? [`city_${civ}_capital_${tail}`] : []), `city_${civ}_${tail}`];
}
