import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
    computeStoryboardSlots,
    defaultStoryboardConfig,
    STORYBOARD_TEMPLATES,
} from './storyboardLayout';

describe('Editorial Storyboard slot layout engine', () => {
    it('generates exact non-overlapping slot counts within canvas bounds for every template', () => {
        for (const tmpl of STORYBOARD_TEMPLATES) {
            const res = computeStoryboardSlots(
                { ...defaultStoryboardConfig, template: tmpl.id },
                1920,
            );
            assert.equal(res.slots.length, tmpl.slotCount, `Template ${tmpl.id} slot count`);
            for (const slot of res.slots) {
                assert.ok(slot.width > 0 && slot.height > 0, `Positive dimensions in ${tmpl.id}`);
                assert.ok(slot.x >= 0 && slot.y >= 0, `Non-negative origin in ${tmpl.id}`);
                assert.ok(slot.x + slot.width <= res.canvasW, `Within width in ${tmpl.id}`);
                assert.ok(slot.y + slot.height <= res.canvasH, `Within height in ${tmpl.id}`);
            }
            // Pairwise non-overlap check
            for (let i = 0; i < res.slots.length; i++) {
                for (let j = i + 1; j < res.slots.length; j++) {
                    const a = res.slots[i];
                    const b = res.slots[j];
                    const overlaps =
                        a.x < b.x + b.width &&
                        a.x + a.width > b.x &&
                        a.y < b.y + b.height &&
                        a.y + a.height > b.y;
                    assert.equal(overlaps, false, `Slots ${i} and ${j} overlap in ${tmpl.id}`);
                }
            }
        }
    });

    it('gives the lead hero slot a wider footprint in asymmetric triptych-hero', () => {
        const res = computeStoryboardSlots(
            { ...defaultStoryboardConfig, template: 'triptych-hero' },
            1920,
        );
        assert.ok(res.slots[0].width > res.slots[1].width);
        assert.ok(res.slots[0].height > res.slots[1].height);
    });

    it('adjusts outer margin and gutter gap cleanly and defaults cornerRadius to 0', () => {
        assert.equal(defaultStoryboardConfig.cornerRadius, 0);

        const tight = computeStoryboardSlots(
            { ...defaultStoryboardConfig, template: 'diptych-h', marginPct: 2, gapPct: 0.5 },
            1920,
        );
        const airy = computeStoryboardSlots(
            { ...defaultStoryboardConfig, template: 'diptych-h', marginPct: 12, gapPct: 5 },
            1920,
        );
        assert.ok(airy.slots[0].x > tight.slots[0].x, 'Larger marginPct should push slots inward');
        const tightGap = tight.slots[1].x - (tight.slots[0].x + tight.slots[0].width);
        const airyGap = airy.slots[1].x - (airy.slots[0].x + airy.slots[0].width);
        assert.ok(airyGap > tightGap, 'Larger gapPct should widen slot gutter');
    });
});
