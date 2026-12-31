// The help display: the rules explanations that screens leave out, so that a screen holds only the
// decision at hand. Its topics are listed at its left, the chosen one's article at its right. The
// top bar's ? (and the ? key) opens it at the keys; a dialog's (i) (modals.js `help`) opens it at
// that dialog's topic, over the dialog, which is there again when the help closes. Modules add
// their topics with `addHelp` (crusade.js, screens.js).

import { h } from "./dom.js";
import { openModal } from "./modals.js";
import { S } from "./state.js";

/** The topics in the order they are listed: `{id, group, title, body, order}`, `body()`
 *  making the article's nodes; `order` (default 50) sorts them, ties in the order they were added. */
const topics = [];

/** The topics the display lists. */
function shown() {
  return topics;
}

/** Adds topic `{id, group, title, body, order?}` (a second one with the same id replaces the
 *  first). */
export function addHelp(topic) {
  const i = topics.findIndex((t) => t.id === topic.id);
  if (i >= 0) topics[i] = topic;
  else topics.push(topic);
  topics.sort((a, b) => (a.order ?? 50) - (b.order ?? 50));
}

/** The title of topic `id` (null if there is none). */
export function helpTitle(id) {
  return topics.find((t) => t.id === id)?.title ?? null;
}

/** Opens the help at topic `id` (the first topic when there is no such topic). */
export function openHelp(id = null) {
  const list = shown();
  let current = list.find((t) => t.id === id) ?? list[0] ?? null;
  const article = h("article.help-article");
  const topicButton = (t) => h("button.help-topic", { "data-topic": t.id, onclick: () => ((current = t), draw(), toTop()) }, t.title);
  const groups = new Map();
  for (const t of list) groups.set(t.group, [...(groups.get(t.group) ?? []), topicButton(t)]);
  const nav = h("nav.help-topics", { "aria-label": "Topics" }, [...groups].map(([name, items]) => h("div.help-group", name ? h("div.help-group-name", name) : null, items)));
  const draw = () => {
    for (const b of nav.querySelectorAll(".help-topic")) {
      const on = b.dataset.topic === current?.id;
      b.classList.toggle("on", on);
      if (on) b.setAttribute("aria-current", "true");
      else b.removeAttribute("aria-current");
    }
    article.dataset.topic = current?.id ?? "";
    article.replaceChildren(...(current ? [h("h3", current.title), ...[current.body()].flat(Infinity).filter(Boolean)] : [h("p.dim", "No help yet.")]));
  };
  // The article scrolls by itself beside the topics; under them (a phone) the dialog's body does.
  // The chosen topic comes to the middle of the topics' strip there, or into the list's view.
  const toTop = () => {
    article.scrollTop = 0;
    if (article.parentElement?.parentElement) article.parentElement.parentElement.scrollTop = 0;
    const on = nav.querySelector(".on");
    if (!on) return;
    const [n, o] = [nav.getBoundingClientRect(), on.getBoundingClientRect()];
    nav.scrollLeft += o.left + o.width / 2 - n.left - n.width / 2;
    if (o.top < n.top) nav.scrollTop += o.top - n.top;
    else if (o.bottom > n.bottom) nav.scrollTop += o.bottom - n.bottom;
  };
  draw();
  const m = openModal({ title: "Help", tag: "help", wide: true, className: "help", body: [h("div.help-layout", nav, article)], buttons: [{ label: "Close", value: null }] });
  toTop();
  nav.querySelector(".on")?.focus({ preventScroll: true });
  return m;
}
