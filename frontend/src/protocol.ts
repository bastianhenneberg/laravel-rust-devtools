// What the launcher and the panel tell each other through `postMessage`. Types only: each side
// checks what it receives on its own, so the launcher stays one file, without a chunk it shares
// with the panel.

/** Marks a message as the developer tools' own among whatever else a page posts. */
type Source = 'laravel-rust-devtools';

/** From the launcher to the panel. */
export type ToPanel =
    /** The page's newest response named this trace. */
    | { source: Source; type: 'trace'; id: string }
    /** The panel was shown or hidden. */
    | { source: Source; type: 'shown'; open: boolean };

/** From the panel to the launcher. */
export type ToLauncher =
    /** The panel runs and listens. */
    | { source: Source; type: 'ready' }
    /** The panel asks to be closed. */
    | { source: Source; type: 'close' };
