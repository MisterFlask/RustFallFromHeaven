// The battle screens' look under trial (the aesthetic pass of 2026-11-29: a spike, the owner picks).
// Two switches, read once from the page's address when the overlay first opens:
//
//   ?layout=side   the two lines side by side (the attacker on the left facing right, the defender
//                  on the right facing left; ranks are columns, lanes are rows) instead of the
//                  isometric diamond (`diag`, the default);
//   ?punch=1       the snap's punch pack (battle_snap.js: a dash-in, a hit-stop, a recoil, a
//                  directional shake scaled by the blow, an impact frame on crits and kills; the
//                  delayed chunk on the HP bars and the dissolve of the fallen) instead of the snap
//                  as it was (`0`, the default).
//
// Both go when the pick is made: the look kept becomes the only one. No DOM here.

export const LOOK = { layout: "diag", punch: 0 };

/** Sets the look from an address's query string (`?layout=side&punch=1`); unknown values keep the
 *  defaults. Returns LOOK. */
export function setLook(search) {
  const q = new URLSearchParams(search ?? "");
  LOOK.layout = q.get("layout") === "side" ? "side" : "diag";
  LOOK.punch = q.get("punch") === "1" ? 1 : 0;
  return LOOK;
}

export const side = () => LOOK.layout === "side";
export const punch = () => LOOK.punch > 0;
