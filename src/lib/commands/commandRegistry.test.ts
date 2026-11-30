import test from 'node:test';
import assert from 'node:assert/strict';
import { filterAndRankCommands, scoreCommandMatch } from './commandRegistry';

const SAMPLE = [
    { id: '1', title: 'Open Frame Atelier', subtitle: 'EXIF borders', group: 'Studio' as const, keywords: ['leica', 'border'] },
    { id: '2', title: 'Recipe: CineStill 800T', subtitle: 'Film LUT', group: 'Darkroom' as const, keywords: ['800t', 'night'] },
    { id: '3', title: 'Toggle Light / Dark Mode', subtitle: 'Theme switch', group: 'Appearance' as const, keywords: ['theme'] },
    { id: '4', title: 'Lanterns After Dusk', subtitle: 'Leica M11 · Kyoto', group: 'Photos' as const, keywords: ['kyoto'] },
];

test('scoreCommandMatch ranks prefix matches above substring and keyword matches', () => {
    const prefixScore = scoreCommandMatch(SAMPLE[0], 'Open Frame');
    const keywordScore = scoreCommandMatch(SAMPLE[0], 'leica');
    assert.ok(prefixScore > keywordScore);
    assert.equal(scoreCommandMatch(SAMPLE[0], 'zzzzz'), 0);
});

test('filterAndRankCommands finds fuzzy subsequence and multi-word matches', () => {
    const res1 = filterAndRankCommands(SAMPLE, 'cinestill');
    assert.equal(res1[0]?.id, '2');

    const res2 = filterAndRankCommands(SAMPLE, 'kyoto leica');
    assert.equal(res2[0]?.id, '4');

    const res3 = filterAndRankCommands(SAMPLE, 'ofa'); // Open Frame Atelier subsequence
    assert.equal(res3[0]?.id, '1');
});
