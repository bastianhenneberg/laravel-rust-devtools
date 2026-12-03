import { clsx, type ClassValue } from 'clsx';
import { twMerge } from 'tailwind-merge';

/** shadcn/ui's class helper: joins classes, the later Tailwind class winning a conflict. */
export function cn(...inputs: ClassValue[]): string {
    return twMerge(clsx(inputs));
}
