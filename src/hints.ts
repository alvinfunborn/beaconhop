import type { CSSProperties } from "react";
import type { HintStyle } from "./types";

export function hintVariables(style: HintStyle): CSSProperties {
  const alpha = Math.round(style.opacity * 255 / 100).toString(16).padStart(2, "0");
  return {
    "--hint-font-size": `${style.fontSize}px`,
    "--hint-weight": style.fontWeight,
    "--hint-color": style.color,
    "--hint-background": style.background + alpha,
    "--hint-radius": `${style.radius}px`,
    "--hint-border-color": style.borderColor,
    "--hint-border-width": `${style.borderWidth}px`,
    "--hint-shadow": style.shadow ? "0 0 0 2px #fff9, 0 3px 12px #0009" : "none",
  } as CSSProperties;
}

// DWM sits above the WebView and only supports rectangles. Use horizontal
// bands in physical pixels, merging equal spans to limit thumbnail handles.
export function nativeHintRegions(badge: HTMLElement, selected: boolean, scale: number) {
  const rect = badge.getBoundingClientRect();
  const css = getComputedStyle(badge);
  const width = rect.width * scale, height = rect.height * scale;
  const radius = Math.min(parseFloat(css.borderTopLeftRadius) * scale, width / 2, height / 2);
  const center = (rect.left + rect.width / 2) * scale;
  const top = rect.top * scale;
  const regions: { x: number; y: number; width: number; height: number }[] = [];
  function band(start: number, end: number, halfWidth: number) {
    const y = Math.round(top + start), bottom = Math.round(top + end);
    const x = Math.round(center - halfWidth), span = Math.round(center + halfWidth) - x;
    if (bottom <= y || span <= 0) return;
    const last = regions[regions.length - 1];
    if (last && last.x === x && last.width === span && last.y + last.height === y)
      last.height += bottom - y;
    else regions.push({ x, y, width: span, height: bottom - y });
  }
  // Sample more closely near the steep ends of each quarter circle.
  const steps = Math.min(6, Math.ceil(radius));
  const edge = (i: number) => radius * (1 - Math.cos(i / steps * Math.PI / 2));
  function corner(i: number, lower: boolean) {
    const a = edge(i), b = edge(i + 1);
    const inset = radius - Math.sqrt(radius ** 2 - (radius - (a + b) / 2) ** 2);
    band(lower ? height - b : a, lower ? height - a : b, width / 2 - inset);
  }
  for (let i = 0; i < steps; i++) corner(i, false);
  band(radius, height - radius, width / 2);
  for (let i = steps - 1; i >= 0; i--) corner(i, true);
  if (selected) {
    const arrow = getComputedStyle(badge, "::after");
    const base = height - parseFloat(css.borderBottomWidth) * scale;
    const tip = base + parseFloat(arrow.borderTopWidth) * scale;
    const half = parseFloat(arrow.borderLeftWidth) * scale;
    for (let y = Math.round(top + height); y < Math.round(top + tip); y++) {
      const offset = y - top;
      band(offset, offset + 1, half * (tip - offset - .5) / (tip - base));
    }
  }
  return regions;
}
