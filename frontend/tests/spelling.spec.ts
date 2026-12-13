import { expect, test } from '@playwright/test';
import { TEXTS } from '../src/panel/texts';

const BRITISH =
    /\b\w*(recognis|organis|authoris|normalis|colour|behaviour|favour|neighbour|licence|cancell(ed|ing)|centre)\w*/i;

/** Every English text of the panel, a function's by its source, which holds its words. */
function englishTexts(texts: unknown): string[] {
    if (typeof texts === 'string' || typeof texts === 'function') {
        return [String(texts)];
    }

    return Object.values(texts as Record<string, unknown>).flatMap(englishTexts);
}

test('the panel writes American English', () => {
    expect(englishTexts(TEXTS.en).filter((text) => BRITISH.test(text))).toEqual([]);
});
