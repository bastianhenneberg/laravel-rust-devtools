import { ClockIcon, GlobeIcon, LayersIcon, type LucideIcon, TerminalIcon, TimerIcon, WorkflowIcon } from 'lucide-react';
import type { TraceKind } from '@/api';

/** The symbol of each kind of work. */
export const KIND_ICONS: Record<TraceKind, LucideIcon> = {
    request: GlobeIcon,
    command: TerminalIcon,
    job: LayersIcon,
    scheduled_task: ClockIcon,
    workflow: WorkflowIcon,
    tick: TimerIcon,
};
