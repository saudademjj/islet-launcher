export function toHant(text: string): string;
export function addHant(code: string, file: string): string | null;
export function rustStrings(source: string, file?: string): string[];
export function rustTable(): string;
export function tableIsCurrent(): boolean;
export function hantUiChars(webDir?: string): Set<string>;
