import { ClockIcon, GlobeIcon, LayersIcon, type LucideIcon, TerminalIcon, TimerIcon, WorkflowIcon } from 'lucide-react';
import type { TraceKind } from '@/api';
import type { Level, SpanKind } from '@/trace';

/** The symbol of each kind of work. */
export const KIND_ICONS: Record<TraceKind, LucideIcon> = {
    request: GlobeIcon,
    command: TerminalIcon,
    job: LayersIcon,
    scheduled_task: ClockIcon,
    workflow: WorkflowIcon,
    tick: TimerIcon,
};

/** The colour of each kind of span, for its bar and its mark; its name says it, too. */
export const SPAN_TONES: Record<SpanKind, string> = {
    query: 'fill-chart-1 text-chart-1',
    cache: 'fill-chart-2 text-chart-2',
    redis: 'fill-chart-2 text-chart-2',
    http: 'fill-chart-3 text-chart-3',
    mail: 'fill-chart-4 text-chart-4',
    sms: 'fill-chart-4 text-chart-4',
    work: 'fill-chart-5 text-chart-5',
    other: 'fill-muted-foreground text-muted-foreground',
};

/** The colour of each log level, for its name and its mark in the timeline. */
export const LEVEL_TONES: Record<Level, string> = {
    debug: 'stroke-muted-foreground text-muted-foreground',
    info: 'stroke-foreground text-foreground',
    warn: 'stroke-warning text-warning',
    error: 'stroke-destructive text-destructive',
};
