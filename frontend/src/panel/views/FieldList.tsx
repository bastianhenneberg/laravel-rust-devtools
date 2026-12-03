import type { ReactNode } from 'react';
import type { Texts } from '@/texts';
import type { Fields } from '@/trace';

/** The collector keeps 4 KiB of a value; a longer one came from elsewhere and is cut where it shows. */
const LONGEST = 4096;
const DEEPEST = 4;
const MOST_ITEMS = 50;

/** A copy of `value` at most `DEEPEST` levels deep and `MOST_ITEMS` wide, for `JSON.stringify`. */
function bounded(value: unknown, depth: number): unknown {
    if (value === null || typeof value !== 'object') {
        return value;
    }
    if (depth >= DEEPEST) {
        return Array.isArray(value) ? '[…]' : '{…}';
    }
    if (Array.isArray(value)) {
        return value.slice(0, MOST_ITEMS).map((item) => bounded(item, depth + 1));
    }
    return Object.fromEntries(
        Object.entries(value)
            .slice(0, MOST_ITEMS)
            .map(([key, item]) => [key, bounded(item, depth + 1)]),
    );
}

/** `value` as text: a string as it is, anything else as JSON. */
function shown(value: unknown): string {
    return typeof value === 'string' ? value : (JSON.stringify(bounded(value, 0)) ?? String(value));
}

interface ValueProps {
    value: unknown;
    texts: Texts;
    /** How to show the text that is kept, as text nodes; as it is without. */
    children?: (kept: string) => ReactNode;
}

/** A field's value, cut at `LONGEST` characters, saying how many it left out. */
export function FieldValue({ value, texts, children }: ValueProps) {
    const whole = shown(value);
    const cut = whole.length - LONGEST;
    const kept = cut > 0 ? whole.slice(0, LONGEST) : whole;

    return (
        <pre className="font-mono text-xs whitespace-pre-wrap wrap-anywhere">
            {children ? children(kept) : kept}
            {cut > 0 && <span className="text-muted-foreground"> {texts.shortened(cut)}</span>}
        </pre>
    );
}

/** Fields by name, each value as text. */
export function FieldList({ fields, texts }: { fields: Fields; texts: Texts }) {
    const entries = Object.entries(fields);
    if (entries.length === 0) {
        return <p className="text-xs text-muted-foreground">{texts.noFields}</p>;
    }

    return (
        <dl className="grid grid-cols-1 gap-x-3 gap-y-1 sm:grid-cols-[minmax(0,12rem)_minmax(0,1fr)]">
            {entries.map(([name, value]) => (
                <div key={name} className="contents">
                    <dt className="truncate font-mono text-xs text-muted-foreground" title={name}>
                        {name}
                    </dt>
                    <dd className="min-w-0">
                        <FieldValue value={value} texts={texts} />
                    </dd>
                </div>
            ))}
        </dl>
    );
}
