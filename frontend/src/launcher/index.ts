import { Pill } from './pill';
import { page, summary, watch, type Seen } from './requests';

const TAG = 'laravel-rust-devtools';

/** The launcher's element. It holds nothing but its shadow root, which the pill fills. */
class Launcher extends HTMLElement {}

// A page that loads the script twice gets one pill.
if (!customElements.get(TAG)) {
    customElements.define(TAG, Launcher);
    const pill = new Pill(document.createElement(TAG));
    let fetcher: typeof fetch = window.fetch;
    const observe = (seen: Seen) => {
        pill.show(seen);
        void summary(fetcher, seen.id).then((found) => found && pill.complete(seen.id, found));
    };
    fetcher = watch(observe);
    document.addEventListener('inertia:navigate', () => pill.navigated());

    const first = page();
    if (first) {
        observe(first);
    }
}
