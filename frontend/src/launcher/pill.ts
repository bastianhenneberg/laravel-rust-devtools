import { Frame, NARROW } from './frame';
import type { Seen, Summary } from './requests';
import { STYLES } from './styles';
import { texts } from './texts';

type Edge = 'top' | 'right' | 'bottom' | 'left';

/** Where the pill sits and how it shows, as the browser keeps it. */
interface Place {
    edge: Edge;
    /** Where along the edge its middle is, from 0 to 1. */
    at: number;
    collapsed: boolean;
    hidden: boolean;
}

const STORAGE = 'laravel-rust-devtools:place';
const MARGIN = 12;
/** How close to an edge's middle the pill snaps to it, in pixels. */
const SNAP = 48;
/** How long the pill waits without the pointer before it rests, smaller and paler. */
const REST_AFTER = 5000;

const ICONS = {
    logo: '<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M6 0 12 6 6 12 0 6Z"/></svg>',
    queries:
        '<svg viewBox="0 0 24 24" aria-hidden="true"><ellipse cx="12" cy="5" rx="8" ry="3"/><path d="M4 5v14c0 1.7 3.6 3 8 3s8-1.3 8-3V5"/><path d="M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3"/></svg>',
    hints: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3 2 21h20Z"/><path d="M12 10v5M12 18h.01"/></svg>',
    fold: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m9 6 6 6-6 6"/></svg>',
};

const across = (edge: Edge) => edge === 'top' || edge === 'bottom';

/**
 * The edge the pill shows on. On a phone a pill along the upper or lower edge sits on the bars and
 * buttons a page begins and ends with, even folded, whatever edge the browser keeps from a wider
 * window or an older version; on the side it covers only what scrolls past.
 */
const shownEdge = (edge: Edge, narrow: boolean): Edge => (narrow && across(edge) ? 'right' : edge);

/** The width and height the page shows in, without its scrollbars, which the pill keeps clear of. */
const viewport = () => [document.documentElement.clientWidth, document.documentElement.clientHeight] as const;

/**
 * Where the pill begins: on the right side, as across a page it would lie over every field that scrolls past it,
 * while the side keeps a margin free of them.
 */
function load(): Place {
    const place: Place = { edge: 'right', at: 0.5, collapsed: false, hidden: false };
    try {
        const kept = JSON.parse(localStorage.getItem(STORAGE) ?? '{}') as Partial<Place>;
        if (kept.edge && ['top', 'right', 'bottom', 'left'].includes(kept.edge)) {
            place.edge = kept.edge;
        }
        if (typeof kept.at === 'number' && kept.at >= 0 && kept.at <= 1) {
            place.at = kept.at;
        }
        place.collapsed = kept.collapsed === true;
        place.hidden = kept.hidden === true;
    } catch {
        // Storage the page or the browser denies keeps the defaults.
    }

    return place;
}

function save(place: Place): void {
    try {
        localStorage.setItem(STORAGE, JSON.stringify(place));
    } catch {
        // Without storage the place lasts as long as the page.
    }
}

/** Whether `event` types into a field of the page, where the keys are the page's. */
function typing(event: KeyboardEvent): boolean {
    const [target] = event.composedPath();

    return (
        target instanceof HTMLElement &&
        (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName))
    );
}

/**
 * Milliseconds in `lang`, as the panel writes durations: below a tenth of one as microseconds, which
 * would read 0. The panel's own function would put a chunk both files share into the launcher.
 */
function elapsed(ms: number, lang: string): string {
    if (ms > 0 && ms < 0.1) {
        return `${new Intl.NumberFormat(lang, { maximumFractionDigits: 0 }).format(ms * 1000)} µs`;
    }
    return `${new Intl.NumberFormat(lang, { maximumFractionDigits: 1 }).format(ms)} ms`;
}

const clamp = (value: number, min: number, max: number) => Math.min(Math.max(value, min), Math.max(min, max));

/** The pill: what the last request of the page was, in a shadow root of its own element. */
export class Pill {
    private readonly pill: HTMLElement;
    private readonly parts: Record<
        'logo' | 'method' | 'path' | 'status' | 'duration' | 'queries' | 'hints' | 'more' | 'fold',
        HTMLElement
    >;
    private place = load();
    private shown: (Seen & Partial<Pick<Summary, 'serverError' | 'warnings' | 'repeated'>>) | null = null;
    private more = 0;
    private rest = 0;
    private resting = false;
    private readonly narrow = matchMedia(NARROW);
    private readonly frame: Frame;
    private readonly safeArea: HTMLElement;

    constructor(host: HTMLElement) {
        // A page's styles reach the element itself, and inline declarations marked important beat
        // every one of them.
        host.style.cssText =
            'all: initial !important; position: fixed !important; left: 0 !important; top: 0 !important; ' +
            'width: 0 !important; height: 0 !important; display: block !important; z-index: 2147483647 !important;';
        const root = host.attachShadow({ mode: 'open' });
        // An adopted sheet, unlike a `<style>`, needs no `'unsafe-inline'` in the page's policy.
        const sheet = new CSSStyleSheet();
        sheet.replaceSync(STYLES);
        root.adoptedStyleSheets = [sheet];
        root.innerHTML = `<div class="pill" role="group">
            <button class="logo" type="button">${ICONS.logo}</button>
            <span class="request"><span class="method"></span><span class="path"></span></span>
            <span class="status"></span><span class="duration metric"></span>
            <span class="queries metric"><span>${ICONS.queries}</span><span></span></span>
            <span class="hints metric"><span>${ICONS.hints}</span><span></span></span>
            <span class="more"></span><button class="fold" type="button">${ICONS.fold}</button></div>
            <div class="safe-area"></div>`;
        const find = (selector: string) => root.querySelector(selector) as HTMLElement;
        this.pill = find('.pill');
        this.safeArea = find('.safe-area');
        this.parts = {
            logo: find('.logo'),
            method: find('.method'),
            path: find('.path'),
            status: find('.status'),
            duration: find('.duration'),
            queries: find('.queries'),
            hints: find('.hints'),
            more: find('.more'),
            fold: find('.fold'),
        };
        this.frame = new Frame(root, (open) => {
            this.render();
            if (!open) {
                this.parts.logo.focus();
            }
        });

        this.parts.logo.addEventListener('click', () => this.frame.toggle());
        this.parts.fold.addEventListener('click', () => this.update({ collapsed: !this.place.collapsed }));
        this.parts.logo.addEventListener('keydown', (event) => {
            const edge = ({ ArrowUp: 'top', ArrowRight: 'right', ArrowDown: 'bottom', ArrowLeft: 'left' } as const)[
                event.key as 'ArrowUp'
            ];
            if (edge) {
                event.preventDefault();
                this.update({ edge, at: 0.5 });
            }
        });
        window.addEventListener('keydown', (event) => {
            if (
                event.shiftKey &&
                event.altKey &&
                !event.ctrlKey &&
                !event.metaKey &&
                event.code === 'KeyD' &&
                !event.defaultPrevented &&
                !event.repeat &&
                !event.isComposing &&
                !typing(event)
            ) {
                event.preventDefault();
                this.frame.close();
                this.update({ hidden: !this.place.hidden });
            } else if (event.key === 'Escape' && this.frame.isOpen && !event.defaultPrevented && !typing(event)) {
                this.frame.close();
            }
        });
        window.addEventListener('resize', () => this.position());
        this.narrow.addEventListener('change', () => this.render());
        this.drag();
        // A finger wakes nothing: unfolded under it, the logo would move away before the tap lands.
        this.pill.addEventListener('pointerenter', (event) => event.pointerType !== 'touch' && this.wake());
        this.pill.addEventListener('pointerleave', () => this.sleep());
        this.pill.addEventListener(
            'focusin',
            (event) => (event.target as Element).matches(':focus-visible') && this.wake(),
        );
        this.pill.addEventListener('focusout', () => this.sleep());
        // Between `<head>` and `<body>`, each stays its parent's first or last child, as the page's
        // rules may expect.
        document.documentElement.insertBefore(host, document.body);
        // On a side the pill begins folded: unfolded, it lies over the page's fields.
        this.resting = !across(shownEdge(this.place.edge, this.narrow.matches));
        this.render();
        this.sleep();
    }

    /** Shows `seen`, the page's newest response. */
    show(seen: Seen): void {
        if (this.shown) {
            this.more += 1;
        }
        this.shown = seen;
        this.frame.follow(seen.id);
        this.render();
    }

    /** Adds what the trace with `id` told, if it is still the one shown; the status the browser saw stays. */
    complete(id: string, summary: Summary): void {
        if (this.shown?.id === id) {
            this.shown = { ...this.shown, ...summary, status: this.shown.status ?? summary.status };
            this.render();
        }
    }

    /** A new page began, which Inertia's last visit brought: no more requests since. */
    navigated(): void {
        this.more = 0;
        this.render();
    }

    private update(change: Partial<Place>): void {
        this.place = { ...this.place, ...change };
        save(this.place);
        this.render();
    }

    private render(): void {
        const t = texts();
        const { pill, parts, place } = this;
        const shown = this.shown;
        const set = (part: HTMLElement, text: string, label?: string) => {
            const target = (part.lastElementChild as HTMLElement | null) ?? part;
            target.textContent = text;
            part.toggleAttribute('data-empty', text === '');
            if (label === undefined) {
                part.removeAttribute('title');
                part.removeAttribute('aria-label');
                part.removeAttribute('role');
            } else {
                part.title = label;
                part.setAttribute('aria-label', label);
                part.setAttribute('role', 'img');
            }
        };

        pill.lang = t.lang;
        // A panel that fills the window covers the pill; its own button closes it.
        pill.hidden = place.hidden || (this.frame.isOpen && this.frame.fills());
        pill.setAttribute('aria-label', t.toolbar);
        const edge = shownEdge(place.edge, this.narrow.matches);
        pill.className = `pill ${edge}`;
        pill.classList.toggle('vertical', !across(edge));
        pill.classList.toggle('collapsed', place.collapsed);
        // On a side, a pill at full length covers the right or left end of the page's fields; resting, it keeps
        // to its logo.
        pill.classList.toggle('folded', this.resting && !across(edge));
        pill.classList.toggle('resting', this.resting);
        parts.logo.setAttribute('aria-label', this.frame.isOpen ? t.close : t.open);
        parts.logo.setAttribute('aria-expanded', String(this.frame.isOpen));
        parts.logo.setAttribute('aria-controls', 'panel');
        parts.logo.title = `${t.toolbar}: ${t.help}`;
        parts.fold.setAttribute('aria-label', place.collapsed ? t.expand : t.collapse);
        parts.fold.setAttribute('aria-expanded', String(!place.collapsed));
        parts.fold.title = place.collapsed ? t.expand : t.collapse;

        const status = shown?.status ?? null;
        set(parts.method, shown?.method ?? '');
        set(parts.path, shown?.path ?? '');
        set(parts.status, status === null ? '' : String(status), status === null ? undefined : t.status(status));
        parts.status.className = `status s${status === null ? '' : String(status)[0]}`;
        const duration = shown?.durationMs;
        set(
            parts.duration,
            shown ? (duration === undefined || duration === null ? '…' : elapsed(duration, t.lang)) : '',
            shown && (duration === undefined || duration === null) ? t.pending : undefined,
        );
        const queries = shown?.queries ?? null;
        set(parts.queries, queries === null ? '' : String(queries), queries === null ? undefined : t.queries(queries));
        const hints = [
            shown?.serverError ? t.serverError : '',
            shown?.warnings ? t.logs(shown.warnings) : '',
            shown?.repeated ? t.repeated(shown.repeated) : '',
        ].filter(Boolean);
        set(parts.hints, hints.length ? String(hints.length) : '', hints.length ? hints.join(', ') : undefined);
        parts.hints.classList.toggle('bad', Boolean(shown?.serverError));
        set(parts.more, this.more ? `+${this.more}` : '', this.more ? t.more(this.more) : undefined);

        this.position();
    }

    /** Puts the pill on its edge, where along it the place says, clear of what the device covers. */
    private position(): void {
        const { pill, place } = this;
        const edge = shownEdge(place.edge, this.narrow.matches);
        const width = pill.offsetWidth;
        const height = pill.offsetHeight;
        const area = getComputedStyle(this.safeArea);
        const [viewWidth, viewHeight] = viewport();
        // On a side the pill lies on the edge itself: folded, it keeps to the margin a page leaves there, and
        // unfolded under the pointer it stays under it.
        const side = across(edge) ? MARGIN : 0;
        const top = MARGIN + parseFloat(area.paddingTop);
        const right = viewWidth - width - side - parseFloat(area.paddingRight);
        const bottom = viewHeight - height - MARGIN - parseFloat(area.paddingBottom);
        const left = side + parseFloat(area.paddingLeft);
        const x = across(edge) ? clamp(place.at * viewWidth - width / 2, left, right) : edge === 'left' ? left : right;
        const y = across(edge)
            ? edge === 'top'
                ? top
                : bottom
            : clamp(place.at * viewHeight - height / 2, top, bottom);
        pill.style.left = `${x}px`;
        pill.style.top = `${y}px`;
        // The docked panel ends above a pill on the bottom edge.
        this.frame.leave(edge === 'bottom' && !pill.hidden ? viewHeight - bottom + MARGIN : MARGIN);
    }

    /** Lets the pointer drag the pill to any edge; a short move is still a click. */
    private drag(): void {
        const { pill } = this;
        let start: { x: number; y: number; left: number; top: number } | null = null;
        let moved = false;

        pill.addEventListener('pointerdown', (event) => {
            if (event.button !== 0) {
                return;
            }
            start = { x: event.clientX, y: event.clientY, left: pill.offsetLeft, top: pill.offsetTop };
            moved = false;
        });
        // On the window: the first move of a quick drag may already leave the pill.
        window.addEventListener('pointermove', (event) => {
            if (!start) {
                return;
            }
            const dx = event.clientX - start.x;
            const dy = event.clientY - start.y;
            if (!moved && Math.hypot(dx, dy) < 4) {
                return;
            }
            if (!moved) {
                // Only now: a captured pointer's click would reach the pill, not the logo under it.
                pill.setPointerCapture(event.pointerId);
            }
            moved = true;
            pill.classList.add('dragging');
            pill.style.left = `${start.left + dx}px`;
            pill.style.top = `${start.top + dy}px`;
        });
        const drop = () => {
            if (!start) {
                return;
            }
            start = null;
            pill.classList.remove('dragging');
            if (!moved) {
                return;
            }
            const x = pill.offsetLeft + pill.offsetWidth / 2;
            const y = pill.offsetTop + pill.offsetHeight / 2;
            const [viewWidth, viewHeight] = viewport();
            const distances: [Edge, number][] = [
                ['top', y],
                ['right', viewWidth - x],
                ['bottom', viewHeight - y],
                ['left', x],
            ];
            const [edge] = distances
                .filter(([side]) => shownEdge(side, this.narrow.matches) === side)
                .reduce((nearest, next) => (next[1] < nearest[1] ? next : nearest));
            const along = across(edge) ? [x, viewWidth] : [y, viewHeight];
            const [position = 0, length = 1] = along;
            const at = Math.abs(position - length / 2) < SNAP ? 0.5 : clamp(position / length, 0, 1);
            this.update({ edge, at });
        };
        window.addEventListener('pointerup', drop);
        window.addEventListener('pointercancel', drop);
        // The click that ends a drag isn't one on the logo.
        pill.addEventListener(
            'click',
            (event) => {
                if (moved) {
                    event.stopPropagation();
                    moved = false;
                }
            },
            true,
        );
    }

    private wake(): void {
        clearTimeout(this.rest);
        if (this.resting) {
            this.resting = false;
            this.render();
        }
    }

    private sleep(): void {
        clearTimeout(this.rest);
        this.rest = window.setTimeout(() => {
            if (!this.pill.matches(':hover, :focus-within')) {
                this.resting = true;
                this.render();
            }
        }, REST_AFTER);
    }
}
