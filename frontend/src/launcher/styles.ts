/** The pill's styles. They live in its shadow root, so nothing of them reaches the page. */
export const STYLES = `
:host { all: initial; }
.pill, .panel {
    --surface: rgb(255 255 255 / 0.78); --edge: rgb(0 0 0 / 0.1); --ink: #18181b; --muted: #52525b;
    --ok: #15803d; --moved: #1d4ed8; --warn: #b45309; --bad: #b91c1c; --focus: #2563eb; --solid: #fff;
}
.pill {
    position: fixed; left: 0; top: 0; box-sizing: border-box; display: flex; align-items: center;
    gap: 10px; height: 34px; max-width: calc(100vw - 16px); padding: 0 12px 0 4px; margin: 0;
    font: 500 12px/1 ui-sans-serif, system-ui, -apple-system, "Segoe UI", sans-serif;
    font-variant-numeric: tabular-nums; letter-spacing: normal; text-transform: none; color: var(--ink);
    background: var(--surface); border: 1px solid var(--edge); border-radius: 999px;
    box-shadow: 0 8px 24px -8px rgb(0 0 0 / 0.25), 0 1px 2px rgb(0 0 0 / 0.08);
    -webkit-backdrop-filter: blur(12px) saturate(1.4); backdrop-filter: blur(12px) saturate(1.4);
    cursor: grab; user-select: none; touch-action: none; white-space: nowrap;
    transition: transform 0.25s ease, opacity 0.25s ease;
}
@media (prefers-color-scheme: dark) {
    .pill, .panel {
        --surface: rgb(24 24 27 / 0.78); --edge: rgb(255 255 255 / 0.12); --ink: #f4f4f5; --muted: #a1a1aa;
        --ok: #4ade80; --moved: #93c5fd; --warn: #fbbf24; --bad: #fca5a5; --focus: #93c5fd; --solid: #0a0a0a;
    }
}
.pill[hidden] { display: none; }
.pill.dragging { cursor: grabbing; transition: none; }
.pill.vertical { flex-direction: column; height: auto; width: 34px; padding: 4px 0 10px; }
.pill.vertical .request { display: none; }
.pill.vertical .duration { white-space: normal; text-align: center; line-height: 1.2; }
/* Short, the pill is as long as the buttons it keeps, so each sits in the middle of its own circle. */
.pill.collapsed { padding: 3px; gap: 0; }
.pill.collapsed > :not(.logo, .fold) { display: none; }
.pill.collapsed .fold svg { transform: none; }
/* Folded on a phone, the pill is a tab on the window's edge, inside the margin a page keeps there. */
.pill.folded { width: 16px; height: 44px; padding: 0; gap: 0; }
.pill.folded.right { border-right: 0; border-radius: 8px 0 0 8px; }
.pill.folded.left { border-left: 0; border-radius: 0 8px 8px 0; }
.pill.folded > :not(.logo) { display: none; }
.pill.folded .logo { width: 100%; height: 100%; border-radius: inherit; }
.pill.folded .logo svg { width: 8px; height: 8px; }
.fold svg { transform: rotate(180deg); }
.pill.vertical .fold svg { transform: rotate(270deg); }
.pill.vertical.collapsed .fold svg { transform: rotate(90deg); }
/* Resting, the pill shrinks toward its edge and keeps its distance from it, so the pointer doesn't move it. */
.pill.resting { transform: scale(0.85); opacity: 0.6; }
/* The tab keeps its size, so a finger still finds it. */
.pill.folded.resting { transform: none; }
.pill.bottom { transform-origin: bottom; }
.pill.top { transform-origin: top; }
.pill.left { transform-origin: left; }
.pill.right { transform-origin: right; }
/* What the device covers at each edge, such as a phone's home indicator; the pill keeps clear of it. */
.safe-area {
    position: fixed; visibility: hidden; pointer-events: none;
    padding: env(safe-area-inset-top, 0px) env(safe-area-inset-right, 0px)
        env(safe-area-inset-bottom, 0px) env(safe-area-inset-left, 0px);
}
.panel {
    position: fixed; left: 12px; right: 12px; box-sizing: border-box; display: flex; flex-direction: column;
    overflow: hidden; background: var(--solid); border: 1px solid var(--edge); border-radius: 12px;
    box-shadow: 0 24px 48px -12px rgb(0 0 0 / 0.35), 0 1px 2px rgb(0 0 0 / 0.08);
}
.panel[hidden] { display: none; }
.panel.full { inset: 0; border: 0; border-radius: 0; }
.panel.full .grip { display: none; }
.grip { flex: none; display: grid; place-items: center; height: 10px; cursor: ns-resize; touch-action: none; }
.grip::before { content: ""; width: 40px; height: 4px; border-radius: 2px; background: var(--edge); }
.grip:hover::before, .grip:focus-visible::before { background: var(--muted); }
.grip:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
/* While the edge moves, the frame mustn't take the pointer away from it. */
.panel.resizing iframe { pointer-events: none; }
iframe { flex: 1; display: block; width: 100%; min-height: 0; border: 0; background: var(--solid); }
@media (prefers-reduced-motion: reduce) { .pill { transition: none; } }
@media print { .pill, .panel { display: none !important; } }
button {
    all: unset; box-sizing: border-box; display: grid; place-items: center; flex: none;
    width: 26px; height: 26px; border-radius: 999px; color: var(--ink); cursor: pointer;
}
button:hover { background: var(--edge); }
button:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
svg { display: block; width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 2;
    stroke-linecap: round; stroke-linejoin: round; }
.logo svg { fill: currentColor; stroke: none; width: 12px; height: 12px; }
.request { display: flex; gap: 6px; min-width: 0; }
.method { font-weight: 700; }
.path { overflow: hidden; text-overflow: ellipsis; max-width: 32ch; }
.status { font-weight: 700; }
.s2 { color: var(--ok); } .s3 { color: var(--moved); } .s4 { color: var(--warn); } .s5 { color: var(--bad); }
.metric { display: flex; align-items: center; gap: 4px; color: var(--muted); }
.hints { color: var(--warn); }
.hints.bad { color: var(--bad); }
.more { padding: 3px 6px; border-radius: 999px; background: var(--edge); color: var(--muted); }
[data-empty] { display: none !important; }
`;
