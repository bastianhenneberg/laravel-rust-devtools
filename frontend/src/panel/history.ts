import { useCallback, useEffect, useRef, useState } from 'react';
import { clear as clearAll, list, type Failure, type TraceSummary } from './api';

/** How often an open panel looks for work of other processes, such as jobs, in milliseconds. */
const EVERY = 5000;
/** When to look again after the pill named a trace: it is written just after the response. */
const AFTER_TRACE = [0, 300, 1000];

export interface History {
    traces: TraceSummary[];
    /** Why the last look gave nothing, if it didn't. */
    failure: Failure | null;
    /** Whether the first look is still running. */
    loading: boolean;
    /** Whether the last clearing failed, until one succeeds. */
    notCleared: boolean;
    refresh: () => void;
    clear: () => Promise<void>;
}

/** The history, kept fresh while the panel is open: on each trace the pill names, and every few seconds. */
export function useHistory(open: boolean, trace: { seen: number } | null): History {
    const [traces, setTraces] = useState<TraceSummary[]>([]);
    const [failure, setFailure] = useState<Failure | null>(null);
    const [loading, setLoading] = useState(true);
    const [notCleared, setNotCleared] = useState(false);
    // Answers can overtake each other; only the newest question's counts.
    const asked = useRef(0);

    const refresh = useCallback(() => {
        const question = ++asked.current;
        void list().then((answer) => {
            if (question !== asked.current) {
                return;
            }
            setLoading(false);
            if (typeof answer === 'string') {
                setFailure(answer);
            } else {
                setFailure(null);
                setTraces(answer);
            }
        });
    }, []);

    useEffect(() => {
        if (!open) {
            return;
        }
        refresh();
        const timer = window.setInterval(() => document.visibilityState === 'visible' && refresh(), EVERY);

        return () => window.clearInterval(timer);
    }, [open, refresh]);

    const seen = trace?.seen;
    // A trace that came while the panel was closed is in the list its opening asks for.
    const followed = useRef(seen);
    useEffect(() => {
        if (!open || seen === followed.current) {
            followed.current = seen;
            return;
        }
        followed.current = seen;
        const timers = AFTER_TRACE.map((delay) => window.setTimeout(refresh, delay));

        return () => timers.forEach((timer) => window.clearTimeout(timer));
    }, [open, seen, refresh]);

    const clear = useCallback(async () => {
        const failed = await clearAll();
        setNotCleared(failed === 'failed');
        if (failed === 'denied') {
            setFailure(failed);
        } else {
            refresh();
        }
    }, [refresh]);

    return { traces, failure, loading, notCleared, refresh, clear };
}
