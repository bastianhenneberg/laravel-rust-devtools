import type { Texts } from './texts';
import type { Span } from './trace';

/** Microseconds in `lang`: as elapsed, or as microseconds below a tenth of one, which would read 0. */
export function elapsed(us: number, lang: string): string {
    if (us > 0 && us < 100) {
        return `${new Intl.NumberFormat(lang, { maximumFractionDigits: 0 }).format(us)} µs`;
    }
    return `${new Intl.NumberFormat(lang, { maximumFractionDigits: 1 }).format(us / 1000)} ms`;
}

/** How long `span` ran, or that it was still open. */
export const lasted = (span: Span, texts: Texts, lang: string) =>
    span.duration_us === null ? texts.openSpan : elapsed(span.duration_us, lang);

/** A span's name, or its kind's when it has none. */
export const named = (span: Span, texts: Texts) => span.name || texts.spanKind[span.kind];
