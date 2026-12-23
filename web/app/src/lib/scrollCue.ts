/**
 * Says that a row scrolls. A row that is cut off at the edge looks finished,
 * and a touch screen draws no scrollbar, so the side with more on it fades.
 * It only sets `data-more`; `app.css` draws the fade.
 */
export function moreOn(left: number, visible: number, whole: number): "" | "start" | "end" | "both" {
  const before = left > 4;
  const after = whole - visible - left > 4;
  return before && after ? "both" : before ? "start" : after ? "end" : "";
}

export function scrollCue(row: HTMLElement): { destroy: () => void } {
  const read = (): void => {
    const more = moreOn(row.scrollLeft, row.clientWidth, row.scrollWidth);
    if (more) row.dataset.more = more;
    else delete row.dataset.more;
  };
  row.addEventListener("scroll", read, { passive: true });
  const size = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(read);
  size?.observe(row);
  // What is in the row changes with the vessel and the detail level.
  const content = typeof MutationObserver === "undefined" ? null : new MutationObserver(read);
  content?.observe(row, { childList: true, subtree: true, characterData: true });
  read();
  return {
    destroy() {
      row.removeEventListener("scroll", read);
      size?.disconnect();
      content?.disconnect();
    },
  };
}
