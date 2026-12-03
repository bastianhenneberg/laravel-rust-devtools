import { useEffect, useState } from 'react';
import type { ToLauncher, ToPanel } from '../protocol';

/** What the launcher sent, if it is one of the messages the panel knows. */
function received(data: unknown): ToPanel | null {
    if (typeof data !== 'object' || data === null) {
        return null;
    }
    const message = data as Record<string, unknown>;
    if (message.source !== 'laravel-rust-devtools') {
        return null;
    }
    if (message.type === 'trace' && typeof message.id === 'string' && /^[0-9a-f]{32}$/.test(message.id)) {
        return message as ToPanel;
    }
    if (message.type === 'shown' && typeof message.open === 'boolean') {
        return message as ToPanel;
    }

    return null;
}

const framed = window.parent !== window;

/** Whether `event` types into a field, where `Escape` is the field's, as it clears a search. */
function typing(event: KeyboardEvent): boolean {
    const { target } = event;

    return (
        target instanceof HTMLElement &&
        (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName))
    );
}

function send(message: ToLauncher): void {
    window.parent.postMessage(message, location.origin);
}

/** What the launcher tells the panel, when the panel runs in its frame. */
interface Launcher {
    /** Whether the panel runs in the launcher's frame, which it can ask to close. */
    framed: boolean;
    /** Whether the panel is shown: always, when it runs on its own. */
    open: boolean;
    /** The trace the page's newest response named, and how often one came, so the same one twice counts. */
    trace: { id: string; seen: number } | null;
    close: () => void;
}

export function useLauncher(): Launcher {
    const [open, setOpen] = useState(!framed);
    const [trace, setTrace] = useState<Launcher['trace']>(null);

    useEffect(() => {
        if (!framed) {
            return;
        }
        const receive = (event: MessageEvent) => {
            // Only the page that framed the panel, on the panel's own origin.
            if (event.source !== window.parent || event.origin !== location.origin) {
                return;
            }
            const message = received(event.data);
            if (message?.type === 'shown') {
                setOpen(message.open);
            } else if (message?.type === 'trace') {
                setTrace((current) => ({ id: message.id, seen: (current?.seen ?? 0) + 1 }));
            }
        };
        const escape = (event: KeyboardEvent) => {
            if (event.key === 'Escape' && !event.defaultPrevented && !typing(event)) {
                send({ source: 'laravel-rust-devtools', type: 'close' });
            }
        };
        window.addEventListener('message', receive);
        window.addEventListener('keydown', escape);
        send({ source: 'laravel-rust-devtools', type: 'ready' });

        return () => {
            window.removeEventListener('message', receive);
            window.removeEventListener('keydown', escape);
        };
    }, []);

    return { framed, open, trace, close: () => send({ source: 'laravel-rust-devtools', type: 'close' }) };
}
