import { CheckIcon, ClipboardCopyIcon, DownloadIcon } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Button } from '@/components/ui/button';
import { markdown } from '@/markdown';
import type { Texts } from '@/texts';
import type { Trace } from '@/trace';

interface Props {
    trace: Trace;
    /** The API's answer as it came, which the export saves unchanged. */
    body: string;
    texts: Texts;
    lang: string;
}

/** How long the button says what copying did. */
const SAID_MS = 2_500;

/** Copying the trace as Markdown for an AI, and saving it as the JSON the API gave. */
export function TraceActions({ trace, body, texts, lang }: Props) {
    const [copied, setCopied] = useState<'copied' | 'failed' | null>(null);
    useEffect(() => {
        if (copied === null) {
            return undefined;
        }
        const timer = window.setTimeout(() => setCopied(null), SAID_MS);
        return () => window.clearTimeout(timer);
    }, [copied]);

    const copy = () => {
        // Outside a secure context, such as an application served over plain HTTP, there is no clipboard.
        if (!window.isSecureContext) {
            setCopied('failed');
            return;
        }
        navigator.clipboard.writeText(markdown(trace, texts, lang)).then(
            () => setCopied('copied'),
            () => setCopied('failed'),
        );
    };
    const save = () => {
        const link = document.createElement('a');
        link.href = URL.createObjectURL(new Blob([body], { type: 'application/json' }));
        link.download = `trace-${trace.id}.json`;
        link.click();
        window.setTimeout(() => URL.revokeObjectURL(link.href));
    };

    return (
        <div className="flex shrink-0 flex-wrap items-center gap-2">
            <Button variant="outline" size="sm" onClick={copy}>
                {copied === 'copied' ? (
                    <CheckIcon data-icon="inline-start" />
                ) : (
                    <ClipboardCopyIcon data-icon="inline-start" />
                )}
                {texts.copyForAi}
            </Button>
            <Button variant="outline" size="sm" onClick={save}>
                <DownloadIcon data-icon="inline-start" />
                {texts.exportJson}
            </Button>
            <span role="status" className="text-xs text-muted-foreground">
                {copied === 'copied' ? texts.copied : copied === 'failed' ? texts.copyFailed : ''}
            </span>
        </div>
    );
}
