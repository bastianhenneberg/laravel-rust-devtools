import { queries, SLOW_US, uncovered } from './analysis';
import { workFailed } from './api';
import type { Texts } from './texts';
import type { Fields, Span, Trace } from './trace';
import { elapsed } from './views/Timeline';

/** The timeline keeps its first spans, and each list its first entries; the rest are counted. */
const SPANS = 60;
const ENTRIES = 30;
/** The Markdown ends, between two entries, before it grows longer than this, and says so. */
const LONGEST_MARKDOWN = 100_000;
/** A field's value or a line's message longer than this is cut, as the panel cuts it. */
const LONGEST = 2_000;

const cut = (text: string) => (text.length > LONGEST ? `${text.slice(0, LONGEST)} …` : text);

/** The longest run of backticks in `text`. */
function longestRun(text: string): number {
    return Math.max(0, ...(text.match(/`+/g) ?? []).map((run) => run.length));
}

/** What Markdown, or a reader of it, takes as the end of a line: CommonMark's `\n`, `\r\n` and `\r`, and Unicode's. */
const LINE_BREAKS = /\r\n?|[\n\u0085\u2028\u2029]/g;

/** `text` as inline code that no backtick or line break in it can end. */
function code(text: string): string {
    const shown = cut(text).replace(LINE_BREAKS, ' ');
    const fence = '`'.repeat(longestRun(shown) + 1);
    const pad = shown.startsWith('`') || shown.endsWith('`') || shown === '' ? ' ' : '';

    return `${fence}${pad}${shown}${pad}${fence}`;
}

/** `text` as a code block whose fence is longer than any backtick run in it, so it can't be broken out of. */
function block(text: string, language = ''): string {
    const fence = '`'.repeat(Math.max(3, longestRun(text) + 1));

    return `${fence}${language}\n${text}\n${fence}`;
}

const fields = (values: Fields) => block(cut(JSON.stringify(values, null, 2)), 'json');

/**
 * The trace as Markdown for an AI to read: what ran, what stood out, what was logged at `warn` or
 * above, and what failed. It holds what the panel shows, masked as the collector masked it.
 */
export function markdown(trace: Trace, texts: Texts, lang: string): string {
    const span = (one: Span) => {
        const time = one.duration_us === null ? texts.openSpan : elapsed(one.duration_us, lang);
        const failed = one.failed ? ` — ${texts.failedSpan}` : '';
        return `${'  '.repeat(Math.min(one.depth, 8))}- ${elapsed(one.start_us, lang)} +${time} ${code(one.name || texts.spanKind[one.kind])} (${texts.spanKind[one.kind]})${failed}`;
    };
    const found = queries(trace);
    const outside = uncovered(trace);
    const lines = trace.logs.filter((log) => log.level === 'warn' || log.level === 'error');
    const failed = trace.spans.filter((one) => one.failed);
    const failedWork = workFailed(trace);

    // Each call adds one entry; the Markdown is only ever cut between two, never inside a code block.
    const entries: string[] = [];
    const add = (...lines: string[]) => entries.push(lines.join('\n'));
    const rest = (count: number) => {
        if (count > 0) {
            add('', `- ${texts.notShown(count)}`);
        }
    };

    add(
        `# ${code(trace.name)} (${texts.kind[trace.kind]})`,
        '',
        [
            trace.status === null ? null : texts.status(trace.status),
            failedWork ? texts.failedWork : null,
            `${texts.duration}: ${elapsed(trace.duration_us, lang)}`,
            `${texts.started}: ${new Date(trace.started_at_ms).toISOString()}`,
        ]
            .filter(Boolean)
            .join(' · '),
    );
    if (trace.dropped.spans + trace.dropped.logs > 0) {
        add('', texts.leftOut(trace.dropped.spans, trace.dropped.logs));
    }
    if (outside !== null) {
        add('', texts.uncovered(elapsed(outside, lang), elapsed(trace.duration_us, lang)));
    }

    add('', `## ${texts.timeline}`, '', ...(trace.spans.length === 0 ? [texts.nothingRan] : []));
    for (const one of trace.spans.slice(0, SPANS)) {
        add(span(one));
    }
    if (trace.spans.length > SPANS) {
        add(`- ${texts.notShown(trace.spans.length - SPANS)}`);
    }

    if (found.rows.length > 0) {
        add('', `## ${texts.sql}`, '', texts.sqlSummary(found.rows.length, elapsed(found.total_us, lang)));
        for (const hint of found.hints) {
            add(
                '',
                `> ${texts.nPlusOne(hint.spans.length, hint.parent ? code(hint.parent.name || texts.spanKind[hint.parent.kind]) : null)}`,
            );
        }
        for (const group of found.groups.slice(0, ENTRIES)) {
            const slow = group.spans.some((one) => (one.duration_us ?? 0) >= SLOW_US) ? `, ${texts.slow}` : '';
            add(
                '',
                `- ${texts.runs(group.spans.length)}, ${texts.total(elapsed(group.total_us, lang))}${slow}`,
                '',
                block(cut(group.statement), 'sql'),
            );
        }
        rest(found.groups.length - ENTRIES);
    }

    if (failed.length > 0 || failedWork) {
        add('', `## ${texts.errors}`, '');
        if (failedWork) {
            add(trace.status === null ? texts.workFailed : texts.workFailedStatus(trace.status), '');
        }
        for (const one of failed.slice(0, ENTRIES)) {
            const type = one.fields['error.type'];
            const kind =
                typeof type === 'string' || typeof type === 'number'
                    ? `, ${texts.errorType}: ${code(String(type))}`
                    : '';
            add(`- ${code(one.name || texts.spanKind[one.kind])} (${texts.spanKind[one.kind]}${kind})`);
        }
        if (failed.length > ENTRIES) {
            add(`- ${texts.notShown(failed.length - ENTRIES)}`);
        }
    }

    if (lines.length > 0) {
        add('', `## ${texts.warnLines}`);
        for (const log of lines.slice(0, ENTRIES)) {
            const where = log.span === null ? '' : ` · ${texts.inSpan} ${code(trace.spans[log.span]?.name ?? '')}`;
            add(
                '',
                `- ${texts.level[log.level]} · ${elapsed(log.at_us, lang)} · ${code(log.target)}${where}`,
                '',
                block(cut(log.message)),
            );
            if (Object.keys(log.fields).length > 0) {
                add('', fields(log.fields));
            }
        }
        rest(lines.length - ENTRIES);
    }

    if (Object.keys(trace.fields).length > 0) {
        add('', `## ${texts.workFields}`, '', fields(trace.fields));
    }

    let markdown = '';
    for (const entry of entries) {
        if (markdown.length + entry.length + 1 > LONGEST_MARKDOWN) {
            return `${markdown}\n\n${texts.markdownCut(new Intl.NumberFormat(lang).format(LONGEST_MARKDOWN))}\n`;
        }
        markdown += markdown === '' ? entry : `\n${entry}`;
    }

    return `${markdown}\n`;
}
