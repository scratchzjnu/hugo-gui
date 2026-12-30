// Drop-position mapping for "drop an image where the pointer is" on the page editor.
// Kept free of DOM globals so it can be unit-tested in Node; the DOM lookup itself
// lives in main.ts and only feeds a CaretRange-shaped object into caretIndexFromRange.

export interface DropPoint {
  x: number;
  y: number;
}

export interface RectLike {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export interface CaretRangeLike {
  startContainer: unknown;
  startOffset: number;
}

/**
 * Convert a Tauri drag-drop `position` (physical pixels) to CSS pixels and return it
 * only when it lands inside `rect`; outside points fall back to the editor caret.
 */
export function dropPointInRect(position: unknown, dpr: number, rect: RectLike): DropPoint | null {
  if (!position || typeof position !== "object") return null;
  const { x, y } = position as { x?: unknown; y?: unknown };
  if (typeof x !== "number" || typeof y !== "number" || !Number.isFinite(x) || !Number.isFinite(y)) return null;
  const scale = Number.isFinite(dpr) && dpr > 0 ? dpr : 1;
  const cx = x / scale;
  const cy = y / scale;
  if (cx < rect.left || cx > rect.right || cy < rect.top || cy > rect.bottom) return null;
  return { x: cx, y: cy };
}

/**
 * Turn a caret range measured at the drop point into an offset into the textarea value.
 * WebKit returns the textarea itself or its inner text node; any other element (a
 * preview pane, toolbar, …) is not a text caret for this editor and yields null.
 */
export function caretIndexFromRange(range: CaretRangeLike | null | undefined, textarea: unknown, textLength: number): number | null {
  if (!range || typeof range.startOffset !== "number" || !Number.isFinite(range.startOffset)) return null;
  const container = range.startContainer as { nodeType?: number } | null;
  const isTextNode = !!container && container.nodeType === 3;
  if (range.startContainer !== textarea && !isTextNode) return null;
  return Math.max(0, Math.min(Math.trunc(range.startOffset), textLength));
}
