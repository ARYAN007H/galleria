// ── Spotlight Command Palette Registry & Fuzzy Matcher (Pure Logic) ──

export type CommandGroup = 'Studio' | 'Gallery' | 'Darkroom' | 'Frames' | 'Appearance' | 'Photos';

export interface CommandItem {
    id: string;
    title: string;
    subtitle?: string;
    group: CommandGroup;
    shortcut?: string;
    keywords?: string[];
    run: () => void;
}

/**
 * Scores a single command against a search query (0 = no match, higher = tighter match).
 */
export function scoreCommandMatch(item: Pick<CommandItem, 'title' | 'subtitle' | 'group' | 'keywords'>, query: string): number {
    const q = query.trim().toLowerCase();
    if (!q) return 1;

    const title = item.title.toLowerCase();
    const sub = (item.subtitle || '').toLowerCase();
    const group = item.group.toLowerCase();
    const kw = (item.keywords || []).join(' ').toLowerCase();
    const haystack = `${title} ${sub} ${group} ${kw}`;

    if (title === q) return 120;
    if (title.startsWith(q)) return 95;
    if (title.includes(q)) return 75;
    if (sub.includes(q) || kw.includes(q) || group.includes(q)) return 55;

    // Multi-word token AND match
    const tokens = q.split(/\s+/).filter(Boolean);
    if (tokens.length > 1 && tokens.every((t) => haystack.includes(t))) {
        return 60;
    }

    // Ordered subsequence fuzzy match against title
    let qi = 0;
    let consecutive = 0;
    for (let i = 0; i < title.length && qi < q.length; i++) {
        if (title[i] === q[qi]) {
            qi++;
            consecutive++;
        }
    }
    if (qi === q.length) {
        return 30 + Math.min(20, consecutive);
    }

    return 0;
}

export function filterAndRankCommands<T extends Pick<CommandItem, 'title' | 'subtitle' | 'group' | 'keywords'>>(
    items: T[],
    query: string,
    limit = 14,
): T[] {
    const trimmed = query.trim();
    if (!trimmed) return items.slice(0, limit);

    return items
        .map((item, idx) => ({ item, score: scoreCommandMatch(item, trimmed), idx }))
        .filter((entry) => entry.score > 0)
        .sort((a, b) => b.score - a.score || a.idx - b.idx)
        .slice(0, limit)
        .map((entry) => entry.item);
}
