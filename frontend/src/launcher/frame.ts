import type { ToLauncher, ToPanel } from '../protocol';
import { texts } from './texts';

const STORAGE = 'laravel-rust-devtools:dock';
/** Below this width the panel fills the window, and a resting pill folds to its logo. */
export const NARROW = '(max-width: 767px)';
const MARGIN = 12;
const MIN_HEIGHT = 160;
/** How far an arrow key moves the panel's edge. */
const STEP = 40;

/** The panel's height, as a part of the window's, as the browser keeps it. */
function load(): number {
    try {
        const kept = (JSON.parse(localStorage.getItem(STORAGE) ?? '{}') as { height?: unknown }).height;
        if (typeof kept === 'number' && kept > 0 && kept <= 1) {
            return kept;
        }
    } catch {
        // Storage the page or the browser denies keeps the default.
    }

    return 0.45;
}

function save(height: number): void {
    try {
        localStorage.setItem(STORAGE, JSON.stringify({ height }));
    } catch {
        // Without storage the height lasts as long as the page.
    }
}

/** What the panel sent, if it is one of the messages the launcher knows. */
function received(data: unknown): ToLauncher | null {
    if (typeof data !== 'object' || data === null) {
        return null;
    }
    const message = data as Record<string, unknown>;
    if (message.source !== 'laravel-rust-devtools') {
        return null;
    }

    return message.type === 'ready' || message.type === 'close' ? (message as ToLauncher) : null;
}

/**
 * The panel: the page `/_devtools` in a frame, docked to the bottom of the window, or filling a
 * narrow one. The frame is made the first time the panel opens, so a page nobody opens it on loads
 * nothing of it.
 */
export class Frame {
    readonly box: HTMLElement;
    private readonly grip: HTMLElement;
    private frame: HTMLIFrameElement | null = null;
    private ready = false;
    private trace: string | null = null;
    private height = load();
    private readonly narrow = matchMedia(NARROW);
    isOpen = false;
    /** How much room the pill needs below the panel. */
    private below = MARGIN;

    constructor(
        root: ShadowRoot,
        private readonly changed: (open: boolean) => void,
    ) {
        this.box = document.createElement('div');
        this.box.className = 'panel';
        this.box.id = 'panel';
        this.box.hidden = true;
        this.grip = document.createElement('div');
        this.grip.className = 'grip';
        this.grip.tabIndex = 0;
        this.grip.setAttribute('role', 'separator');
        this.grip.setAttribute('aria-orientation', 'horizontal');
        this.grip.setAttribute('aria-valuemin', '0');
        this.grip.setAttribute('aria-valuemax', '100');
        this.box.append(this.grip);
        root.prepend(this.box);

        window.addEventListener('message', (event) => this.receive(event));
        window.addEventListener('resize', () => this.layout());
        this.narrow.addEventListener('change', () => this.layout());
        this.resize();
    }

    /** Opens the panel if it is closed, else closes it. */
    toggle(): void {
        if (this.isOpen) {
            this.close();
        } else {
            this.open();
        }
    }

    open(): void {
        if (!this.frame) {
            this.frame = document.createElement('iframe');
            this.frame.referrerPolicy = 'no-referrer';
            this.frame.src = `/_devtools?lang=${texts().lang}`;
            this.box.append(this.frame);
        }
        this.isOpen = true;
        this.layout();
        this.send({ source: 'laravel-rust-devtools', type: 'shown', open: true });
        this.frame.focus();
        this.changed(true);
    }

    close(): void {
        if (!this.isOpen) {
            return;
        }
        this.isOpen = false;
        this.layout();
        this.send({ source: 'laravel-rust-devtools', type: 'shown', open: false });
        this.changed(false);
    }

    /** The page's newest response named the trace with `id`. */
    follow(id: string): void {
        this.trace = id;
        this.send({ source: 'laravel-rust-devtools', type: 'trace', id });
    }

    /** Whether the panel fills the window, as it does on a narrow one. */
    fills(): boolean {
        return this.narrow.matches;
    }

    /** Leaves `room` pixels below the panel, for the pill on the bottom edge. */
    leave(room: number): void {
        this.below = room;
        this.layout();
    }

    private send(message: ToPanel): void {
        if (this.ready) {
            this.frame?.contentWindow?.postMessage(message, location.origin);
        }
    }

    /** Takes a message only from the panel's own frame, on the page's own origin. */
    private receive(event: MessageEvent): void {
        if (!this.frame || event.source !== this.frame.contentWindow || event.origin !== location.origin) {
            return;
        }
        const message = received(event.data);
        if (message?.type === 'ready') {
            this.ready = true;
            this.send({ source: 'laravel-rust-devtools', type: 'shown', open: this.isOpen });
            if (this.trace) {
                this.send({ source: 'laravel-rust-devtools', type: 'trace', id: this.trace });
            }
        } else if (message?.type === 'close') {
            this.close();
        }
    }

    private layout(): void {
        const t = texts();
        const { box, grip } = this;
        box.hidden = !this.isOpen;
        box.classList.toggle('full', this.fills());
        if (this.frame) {
            this.frame.title = t.panel;
        }
        grip.setAttribute('aria-label', t.resize);
        grip.title = t.resize;
        if (this.fills()) {
            box.style.removeProperty('bottom');
            box.style.removeProperty('height');
            return;
        }
        const space = innerHeight - this.below - MARGIN;
        const height = Math.round(Math.min(Math.max(this.height * innerHeight, MIN_HEIGHT), space));
        // Set through the style object, which a page's policy allows, never as an attribute.
        box.style.setProperty('bottom', `${this.below}px`);
        box.style.setProperty('height', `${height}px`);
        grip.setAttribute('aria-valuenow', String(Math.round((height / innerHeight) * 100)));
    }

    /** Lets the pointer and the arrow keys move the panel's upper edge. */
    private resize(): void {
        const { grip } = this;
        const set = (pixels: number) => {
            this.height = Math.min(Math.max(pixels, MIN_HEIGHT), innerHeight - this.below - MARGIN) / innerHeight;
            save(this.height);
            this.layout();
        };
        let start: { y: number; height: number } | null = null;

        grip.addEventListener('pointerdown', (event) => {
            if (event.button === 0) {
                start = { y: event.clientY, height: this.box.offsetHeight };
                grip.setPointerCapture(event.pointerId);
                this.box.classList.add('resizing');
            }
        });
        grip.addEventListener('pointermove', (event) => {
            if (start) {
                set(start.height + start.y - event.clientY);
            }
        });
        const stop = () => {
            start = null;
            this.box.classList.remove('resizing');
        };
        grip.addEventListener('pointerup', stop);
        grip.addEventListener('pointercancel', stop);
        grip.addEventListener('keydown', (event) => {
            const current = this.height * innerHeight;
            const next = (
                {
                    ArrowUp: current + STEP,
                    ArrowDown: current - STEP,
                    Home: innerHeight,
                    End: MIN_HEIGHT,
                } as Record<string, number>
            )[event.key];
            if (next !== undefined) {
                event.preventDefault();
                set(next);
            }
        });
    }
}
