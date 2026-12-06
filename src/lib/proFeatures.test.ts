import test from 'node:test';
import assert from 'node:assert/strict';

import {
    parseCubeLut,
    sampleCubeLutRgb,
    applyCubeLutRgba,
    BUILT_IN_LUTS,
    resolveCubeLutById,
    resampleCubeLut,
} from './editing/cubeLut';
import { serializeXmpSidecar, parseXmpSidecar } from './editing/xmpSidecar';
import { defaultAdjustments } from './editing/adjustments';
import {
    toDevelopSettings,
    applyDevelopSettings,
    mergeDevelopCategories,
} from './editing/developSettings';
import {
    convertSrgbTripletToColorSpace,
    rgba8ToRgb16,
    encodeTiff16,
    buildRgbIccProfile,
    injectJpegIccProfile,
    injectPngIccProfile,
} from './editing/exportFormats';
import { generateQrMatrix, renderQrSvg } from './editing/qrCode';
import {
    encodeRecipeQrUri,
    decodeRecipeQrUri,
    serializeRecipeJson,
    parseRecipeJson,
} from './editing/recipeCard';
import {
    applySoftProofRgba,
    computePrintLayout,
} from './framing/softProof';
import {
    buildBurstStacks,
    computeFocusPeakingOverlay,
} from './culling/burstStack';
import {
    DEFAULT_SMART_ALBUMS,
    evaluateSmartAlbum,
    computeGearAnalytics,
    clusterGeoLocations,
    projectLatLonToSvg,
} from './albums/smartAlbums';
import {
    expandSemanticQuery,
    scoreSemanticPhotoMatch,
    ONNX_MODEL_CATALOG,
    isTrustedModelUrl,
    getActiveEngineBadge,
} from './search/semanticSearch';
import { computeFrameLayout, defaultFrameRecipe } from './framing/frameEngine';
import {
    parseSemver,
    isNewerVersion,
    isTrustedUpdateUrl,
    selectReleaseAsset,
    formatBytes,
    parseSha256Sums,
    verifyExpectedSha256,
    type ReleaseAssetInfo,
} from './updater/updaterMath';
import {
    isPrivateLanIpv4,
    buildLanPairingUri,
    buildPhotoSyncKey,
    buildLanSyncRecords,
    buildSyncPhotoLookup,
    resolveSyncTargetPhoto,
    normalizeLanAdjustments,
    serializeLanAdjustments,
    createLanPairingSession,
    parseLanPairingUri,
    mergeLanSyncBundles,
    serializeLanSyncBundle,
    parseLanSyncBundle,
    detectLanSyncConflicts,
    applyLanSyncConflictResolutions,
    type LanSyncBundle,
} from './sync/lanSync';
import { buildTripClusters, buildSubjectClusters, haversineKm } from './albums/smartClusters';
import { refineMaskJointBilateral, applyShapeBokeh } from './editing/bokehAndMasks';
import { hasSubstantiveDraftDiff } from './editor/draftRecovery';
import {
    computeFittedStageSize,
    hasActiveCropGeometry,
    shouldUseCuratedDemoRecord,
} from './editor/stageGeometry';
import { generateStaticMonographHtml, sanitizeImageSrc } from './exhibition/monographExporter';
import { shouldShowWindowControls } from './windowChrome';
import { calculateMosaicLayout, isMosaicDateBreak, type MosaicRow } from './mosaicLayout';
import {
    computePillIndicatorRect,
    computeSegmentedTabTransform,
    computePrefetchSlice,
    DecodedUrlTracker,
    createRafCoalescer,
} from './motion/motionEngine';
import type { Photo } from './stores/library';

function makePhoto(id: number, overrides: Partial<Photo> = {}): Photo {
    return {
        id,
        path: `/gallery/p-${id}.webp`,
        filename: `IMG_${String(id).padStart(4, '0')}.jpg`,
        folderRel: 'Travel',
        sizeBytes: 1_500_000,
        mediaType: 'image',
        source: 'Local Archive',
        modifiedAt: '2025-05-01T10:00:00Z',
        takenAt: '2025-05-01T10:00:00Z',
        width: 4000,
        height: 2667,
        cameraMake: 'Fujifilm',
        cameraModel: 'X-T5',
        lens: 'XF 35mm f/1.4 R',
        focalLength: '35mm',
        aperture: 'f/2.0',
        shutterSpeed: '1/500s',
        iso: 200,
        gpsLat: null,
        gpsLon: null,
        isFavorite: false,
        isDeleted: false,
        deletedAt: null,
        ...overrides,
    };
}

test('Window controls auto-hide on Hyprland/tiling WMs and show on Windows/macOS desktop', () => {
    assert.equal(
        shouldShowWindowControls('auto', {
            os: 'linux',
            isTilingWm: true,
            desktopEnv: 'Hyprland',
            preferWindowControls: false,
            isTauri: true,
        }),
        false,
    );
    assert.equal(
        shouldShowWindowControls('auto', {
            os: 'windows',
            isTilingWm: false,
            desktopEnv: 'Windows',
            preferWindowControls: true,
            isTauri: true,
        }),
        true,
    );
    assert.equal(
        shouldShowWindowControls('auto', {
            os: 'macos',
            isTilingWm: false,
            desktopEnv: 'macOS',
            preferWindowControls: true,
            isTauri: true,
        }),
        true,
    );
    assert.equal(
        shouldShowWindowControls('show', {
            os: 'web',
            isTilingWm: false,
            desktopEnv: '',
            preferWindowControls: false,
            isTauri: false,
        }),
        true,
    );
    assert.equal(
        shouldShowWindowControls('hide', {
            os: 'windows',
            isTilingWm: false,
            desktopEnv: 'Windows',
            preferWindowControls: true,
            isTauri: true,
        }),
        false,
    );
});

test('3D .cube LUT parser & trilinear interpolation work accurately', () => {
    const sampleCube = [
        'TITLE "Test Identity Cube"',
        'LUT_3D_SIZE 2',
        '0.0 0.0 0.0',
        '1.0 0.0 0.0',
        '0.0 1.0 0.0',
        '1.0 1.0 0.0',
        '0.0 0.0 1.0',
        '1.0 0.0 1.0',
        '0.0 1.0 1.0',
        '1.0 1.0 1.0',
    ].join('\n');

    const lut = parseCubeLut(sampleCube, 'identity.cube');
    assert.equal(lut.size, 2);
    assert.equal(lut.title, 'Test Identity Cube');

    const [r, g, b] = sampleCubeLutRgb(lut, 0.5, 0.25, 0.75);
    assert.ok(Math.abs(r - 0.5) < 1e-4);
    assert.ok(Math.abs(g - 0.25) < 1e-4);
    assert.ok(Math.abs(b - 0.75) < 1e-4);

    assert.ok(BUILT_IN_LUTS.length >= 4);
    const kodak = resolveCubeLutById('kodak-2383');
    assert.ok(kodak);
    const px = new Uint8ClampedArray([180, 120, 90, 255]);
    applyCubeLutRgba(px, kodak, 1.0);
    assert.equal(px[3], 255);
    assert.notEqual(px[0], 180);
});

test('Adobe CRS/XMP sidecar serialize and parse round-trip', () => {
    const adj = {
        ...defaultAdjustments,
        exposure: 0.65,
        contrast: 18,
        highlights: -32,
        shadows: 24,
        temperature: 7100,
        vibrance: 22,
        grainAmount: 15,
        vignetteAmount: -20,
        lutId: 'kodak-2383',
        lutStrength: 75,
    };
    const xml = serializeXmpSidecar(adj, { rating: 5, flag: 'pick', label: 'Keep' });
    assert.ok(xml.includes('crs:Exposure2012="+0.65"'));
    assert.ok(xml.includes('xmp:Rating="5"'));
    assert.ok(xml.includes('galleria:LutId="kodak-2383"'));

    const parsed = parseXmpSidecar(xml);
    assert.ok(Math.abs((parsed.adjustments.exposure ?? 0) - 0.65) < 0.01);
    assert.equal(parsed.adjustments.contrast, 18);
    assert.equal(parsed.adjustments.highlights, -32);
    assert.equal(parsed.adjustments.lutId, 'kodak-2383');
    assert.equal(parsed.adjustments.lutStrength, 75);
    assert.equal(parsed.metadata.rating, 5);
    assert.equal(parsed.metadata.flag, 'pick');
});

test('16-bit TIFF encoder & wide-gamut color space conversion produce valid TIFF 6.0 header', () => {
    const [pr, pg, pb] = convertSrgbTripletToColorSpace(1, 0, 0, 'display-p3');
    assert.ok(pr < 1 && pg > 0 && pb >= 0);

    const [ar, ag, ab] = convertSrgbTripletToColorSpace(1, 0, 0, 'adobe-rgb');
    assert.ok(ar < 1 && ag === 0 && ab === 0);

    const rgba = new Uint8ClampedArray([
        255, 0, 0, 255,
        0, 255, 0, 255,
        0, 0, 255, 255,
        255, 255, 255, 255,
    ]);
    const rgb16 = rgba8ToRgb16(rgba, 'srgb');
    assert.equal(rgb16.length, 12);
    assert.equal(rgb16[0], 65535);
    assert.equal(rgb16[11], 65535);

    const tiff = encodeTiff16(2, 2, rgba, 'adobe-rgb', 300);
    assert.equal(tiff[0], 0x49);
    assert.equal(tiff[1], 0x49);
    assert.equal(tiff[2], 42);
    assert.equal(tiff[3], 0);
    assert.ok(tiff.byteLength > 100);
});

test('ISO/IEC 18004 QR generator & Recipe Card URI/JSON round-trip', () => {
    const adj = {
        ...defaultAdjustments,
        exposure: 0.4,
        contrast: 20,
        temperature: 7000,
        tint: 12,
    };
    const uri = encodeRecipeQrUri('Golden Coast', adj, 'fuji-3513');
    assert.ok(uri.startsWith('galleria://recipe/v1?'));
    assert.ok(uri.includes('nt=12'));

    const decoded = decodeRecipeQrUri(uri);
    assert.ok(decoded);
    assert.equal(decoded.name, 'Golden Coast');
    assert.equal(decoded.adjustments.tint, 12);
    assert.ok(Math.abs((decoded.adjustments.exposure ?? 0) - 0.4) < 0.01);
    assert.equal(decoded.lutId, 'fuji-3513');

    const qr = generateQrMatrix(uri);
    assert.ok(qr.size >= 21);
    assert.equal(qr.modules[0][0], true);
    assert.equal(qr.modules[6][6], true);

    const svg = renderQrSvg(uri, { sizePx: 160, quietZone: 2 });
    assert.ok(svg.startsWith('<svg'));
    assert.ok(svg.includes('<path'));

    const jsonStr = serializeRecipeJson({
        version: 1,
        name: 'Golden Coast',
        createdAt: '2025-05-01T10:00:00Z',
        lutId: 'fuji-3513',
        lutStrength: 80,
        adjustments: adj,
    });
    const parsedJson = parseRecipeJson(jsonStr);
    assert.ok(parsedJson);
    assert.equal(parsedJson.name, 'Golden Coast');
    assert.equal(parsedJson.adjustments.contrast, 20);
});

test('Print Lab soft proofing detects out-of-gamut pixels & calculates 300 DPI print layout', () => {
    const rgba = new Uint8ClampedArray([0, 255, 255, 255, 128, 128, 128, 255]);
    const stats = applySoftProofRgba(rgba, 'newsprint', true);
    assert.equal(stats.totalPixels, 2);
    assert.equal(stats.outOfGamutPixels, 1);
    assert.equal(stats.outOfGamutPercent, 50);

    const layout8x10 = computePrintLayout('8x10', 3000, 2400, 300, true);
    assert.equal(layout8x10.trimWidthPx, 3000);
    assert.equal(layout8x10.trimHeightPx, 2400);
    assert.equal(layout8x10.bleedPx, 38);
    assert.equal(layout8x10.effectiveDpi, 300);
    assert.equal(layout8x10.qualityVerdict, 'Archival 300+ DPI');

    const draftLayout = computePrintLayout('16x20', 1200, 960, 300, false);
    assert.equal(draftLayout.qualityVerdict, 'Draft <200 DPI');
});

test('Burst auto-stacking groups rapid shots & Sobel focus-peaking detects sharp edges', () => {
    const p1 = makePhoto(1, { takenAt: '2025-05-01T10:00:00Z' });
    const p2 = makePhoto(2, { takenAt: '2025-05-01T10:00:01Z' });
    const p3 = makePhoto(3, { takenAt: '2025-05-01T10:00:02Z' });
    const p4 = makePhoto(4, { takenAt: '2025-05-01T12:00:00Z' });

    const stacks = buildBurstStacks([p1, p2, p3, p4], 4);
    assert.equal(stacks.length, 2);
    assert.equal(stacks[0].members.length, 3);
    assert.equal(stacks[0].cover.id, 1);
    assert.equal(stacks[1].members.length, 1);

    // Expanding stack-1 emits all 3 members individually
    const expanded = buildBurstStacks([p1, p2, p3, p4], 4, new Set(['stack-1']));
    assert.equal(expanded.length, 4);

    // 5x5 image with a razor-sharp vertical black-to-white edge in the center
    const w = 5;
    const h = 5;
    const img = new Uint8ClampedArray(w * h * 4);
    for (let y = 0; y < h; y++) {
        for (let x = 0; x < w; x++) {
            const idx = (y * w + x) * 4;
            const v = x < 2 ? 0 : 255;
            img[idx] = v;
            img[idx + 1] = v;
            img[idx + 2] = v;
            img[idx + 3] = 255;
        }
    }
    const peak = computeFocusPeakingOverlay(img, w, h, { threshold: 40 });
    assert.ok(peak.maxGradient > 100);
    assert.ok(peak.sharpPercent > 0);
});

test('Smart Albums, Gear Analytics & Offline Geo Clustering evaluate library accurately', () => {
    const photos: Photo[] = [
        makePhoto(1, { filename: 'p-coast.webp', cameraMake: 'Leica', cameraModel: 'Q3', focalLength: '28mm', aperture: 'f/2.8', iso: 100 }),
        makePhoto(2, { filename: 'p-deer.webp', cameraMake: 'Sony', cameraModel: 'A7 IV', focalLength: '85mm', aperture: 'f/1.8', iso: 3200 }),
        makePhoto(3, { filename: 'p-wall.webp', cameraMake: 'Leica', cameraModel: 'Q3', focalLength: '28mm', aperture: 'f/5.6', iso: 400 }),
    ];
    const picksAlbum = DEFAULT_SMART_ALBUMS.find((a) => a.id === 'smart-picks');
    assert.ok(picksAlbum);
    const matches = evaluateSmartAlbum(photos, picksAlbum, { 1: { rating: 5 }, 2: { rating: 2 } });
    assert.equal(matches.length, 1);
    assert.equal(matches[0].id, 1);

    const gear = computeGearAnalytics(photos);
    assert.equal(gear.totalPhotos, 3);
    assert.equal(gear.cameras[0].label, 'Q3');
    assert.equal(gear.cameras[0].count, 2);

    const clusters = clusterGeoLocations(photos);
    assert.ok(clusters.length >= 1);
    const pt = projectLatLonToSvg(35.6762, 139.6503, 1000, 500);
    assert.ok(pt.x > 800 && pt.y > 100 && pt.y < 200);
});

test('Offline semantic search expands photographic concepts & ranks matches', () => {
    const exp = expandSemanticQuery('wildlife forest');
    assert.ok(exp.expanded.includes('deer') || exp.expanded.includes('fox'));

    const foxPhoto = makePhoto(10, { filename: 'p-fox.webp', folderRel: 'Nordic Woods' });
    const wallPhoto = makePhoto(11, { filename: 'p-wall.webp', folderRel: 'Architecture' });

    const foxScore = scoreSemanticPhotoMatch(foxPhoto, 'wildlife');
    const wallScore = scoreSemanticPhotoMatch(wallPhoto, 'wildlife');
    assert.ok(foxScore > 0);
    assert.equal(wallScore, 0);
});

test('Zero-Cloud LAN Sync pairing URI, RFC1918 host validation & conflict-free LWW bundle merge', () => {
    assert.equal(isPrivateLanIpv4('192.168.1.42'), true);
    assert.equal(isPrivateLanIpv4('10.0.0.8'), true);
    assert.equal(isPrivateLanIpv4('172.20.10.2'), true);
    assert.equal(isPrivateLanIpv4('8.8.8.8'), false);
    assert.equal(isPrivateLanIpv4('169.254.169.254'), false);
    assert.equal(isPrivateLanIpv4('127.0.0.1'), false);

    const session = createLanPairingSession('Hyprland Workstation', 47831, '192.168.1.42');
    assert.equal(session.host, '192.168.1.42');
    assert.equal(session.qrUri, buildLanPairingUri({
        peerId: session.peerId,
        deviceName: session.deviceName,
        host: session.host,
        port: session.port,
        pin: session.pin,
        token: session.token,
    }));

    const parsed = parseLanPairingUri(session.qrUri);
    assert.ok(parsed);
    assert.equal(parsed.peerId, session.peerId);
    assert.equal(parsed.host, '192.168.1.42');
    assert.equal(parsed.pin, session.pin);

    // Public/metadata hosts in pairing URIs must be stripped/ignored
    const untrustedHost = parseLanPairingUri('galleria-sync://v1?host=169.254.169.254&peer=glr-1&tok=abcdef1234567890&pin=123456');
    assert.ok(untrustedHost);
    assert.equal(untrustedHost.host, undefined);

    const local: LanSyncBundle = {
        schema: 'galleria-lan-sync-v1',
        peerId: 'desk-1',
        deviceName: 'Desktop',
        exportedAt: 1000,
        records: {
            'a.jpg': { filename: 'a.jpg', rating: 3, flag: 'none', updatedAt: 1000 },
            'b.jpg': { filename: 'b.jpg', rating: 5, flag: 'pick', updatedAt: 3000 },
        },
        smartAlbums: [],
        customRecipes: [
            { name: 'Portra Warm', updatedAt: 1000, adjustments: { exposure: 0.2 } },
        ],
    };
    const remote: LanSyncBundle = {
        schema: 'galleria-lan-sync-v1',
        peerId: 'phone-1',
        deviceName: 'Pixel',
        exportedAt: 2000,
        records: {
            'a.jpg': { filename: 'a.jpg', rating: 4, flag: 'pick', updatedAt: 2500 },
            'b.jpg': { filename: 'b.jpg', rating: 1, flag: 'reject', updatedAt: 1500 },
            'c.jpg': { filename: 'c.jpg', rating: 5, flag: 'pick', updatedAt: 2200 },
        },
        smartAlbums: [],
        customRecipes: [
            { name: 'Portra Warm', updatedAt: 2400, adjustments: { exposure: 0.55 } },
            { name: 'Night Noir', updatedAt: 2100, adjustments: { saturation: -100, contrast: 28 } },
        ],
    };

    const raw = serializeLanSyncBundle(remote);
    const reparsed = parseLanSyncBundle(raw);
    assert.ok(reparsed);

    const merged = mergeLanSyncBundles(local, reparsed);
    assert.equal(merged.addedRecords, 1);
    assert.equal(merged.updatedRecords, 1);
    assert.equal(merged.mergedRecipes, 2);
    assert.equal(merged.merged.records['a.jpg'].rating, 4);
    assert.equal(merged.merged.records['b.jpg'].rating, 5);
    assert.equal(merged.merged.records['c.jpg'].rating, 5);
    assert.equal(merged.merged.customRecipes?.length, 2);
    const updatedPortra = merged.merged.customRecipes?.find((r) => r.name === 'Portra Warm');
    assert.equal(updatedPortra?.adjustments.exposure, 0.55);
});

test('Static Monograph HTML exporter escapes untrusted metadata & embeds offline navigation', () => {
    const html = generateStaticMonographHtml({
        title: 'Solstice <script>alert(1)</script>',
        subtitle: '2025 Retrospective',
        mood: 'warm',
        plates: [
            {
                title: 'Dusk & Sea',
                caption: 'Captured at "golden" hour',
                exifLine: 'Leica Q3 · 28mm · f/2.8',
                imageDataUrl: 'data:image/jpeg;base64,AAAA',
            },
        ],
    });
    assert.ok(html.startsWith('<!DOCTYPE html>'));
    assert.ok(!html.includes('<script>alert(1)</script>'));
    assert.ok(html.includes('&lt;script&gt;alert(1)&lt;/script&gt;'));
    assert.ok(html.includes('data:image/jpeg;base64,AAAA'));
    assert.ok(html.includes('ArrowRight'));
});

test('On-device ONNX model catalog lists all 4 quantized models with trusted HTTPS URLs', () => {
    assert.equal(ONNX_MODEL_CATALOG.length, 4);
    const ids = ONNX_MODEL_CATALOG.map((m) => m.id);
    assert.deepEqual(ids, ['semantic-clip', 'subject-seg', 'depth-bokeh', 'neural-denoise']);

    for (const model of ONNX_MODEL_CATALOG) {
        assert.ok(model.expectedBytes > 1_000_000, `${model.id} expectedBytes should exceed 1MB`);
        assert.ok(model.downloadUrl.endsWith('.onnx'), `${model.id} should point to .onnx weights`);
        assert.equal(isTrustedModelUrl(model.downloadUrl), true, `${model.id} URL must be trusted`);
    }

    assert.equal(isTrustedModelUrl('http://huggingface.co/model.onnx'), false);
    assert.equal(isTrustedModelUrl('https://evil.example.com/model.onnx'), false);
    assert.equal(isTrustedModelUrl('file:///etc/passwd'), false);
});

test('Auto-updater SemVer comparison, HTTPS allowlist, and platform binary selection', () => {
    assert.deepEqual(parseSemver('v0.28.0'), { major: 0, minor: 28, patch: 0, isPrerelease: false });
    assert.equal(isNewerVersion('v0.28.0', '0.27.8'), true);
    assert.equal(isNewerVersion('0.27.9', '0.27.8'), true);
    assert.equal(isNewerVersion('0.27.8', '0.27.8'), false);
    assert.equal(isNewerVersion('0.27.7', '0.27.8'), false);
    assert.equal(isNewerVersion('1.0.0', '1.0.0-rc.1'), true);
    assert.equal(isNewerVersion('not-a-version', '0.27.8'), false);

    assert.equal(
        isTrustedUpdateUrl('https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/app.AppImage'),
        true,
    );
    assert.equal(
        isTrustedUpdateUrl('https://objects.githubusercontent.com/github-production-release-asset/123'),
        true,
    );
    assert.equal(isTrustedUpdateUrl('http://github.com/ARYAN007H/galleria/releases/latest'), false);
    assert.equal(isTrustedUpdateUrl('https://github.com.evil.test/app.exe'), false);

    const releaseAssets: ReleaseAssetInfo[] = [
        { name: 'Galleria.Expressive_0.28.0_amd64.AppImage', size: 80_000_000, browser_download_url: 'https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/Galleria.Expressive_0.28.0_amd64.AppImage' },
        { name: 'Galleria.Expressive_0.28.0_amd64.deb', size: 75_000_000, browser_download_url: 'https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/Galleria.Expressive_0.28.0_amd64.deb' },
        { name: 'Galleria.Expressive-0.28.0-1.x86_64.rpm', size: 74_000_000, browser_download_url: 'https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/Galleria.Expressive-0.28.0-1.x86_64.rpm' },
        { name: 'Galleria.Expressive_0.28.0_x64-setup.exe', size: 65_000_000, browser_download_url: 'https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/Galleria.Expressive_0.28.0_x64-setup.exe' },
        { name: 'Galleria.Expressive_0.28.0_aarch64.dmg', size: 70_000_000, browser_download_url: 'https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/Galleria.Expressive_0.28.0_aarch64.dmg' },
        { name: 'Galleria.Expressive_0.28.0_x64.dmg', size: 72_000_000, browser_download_url: 'https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/Galleria.Expressive_0.28.0_x64.dmg' },
        { name: 'Galleria.Expressive_0.28.0_universal.apk', size: 22_000_000, browser_download_url: 'https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/Galleria.Expressive_0.28.0_universal.apk' },
    ];

    assert.equal(selectReleaseAsset(releaseAssets, 'linux-appimage')?.name, 'Galleria.Expressive_0.28.0_amd64.AppImage');
    assert.equal(selectReleaseAsset(releaseAssets, 'linux-deb')?.name, 'Galleria.Expressive_0.28.0_amd64.deb');
    assert.equal(selectReleaseAsset(releaseAssets, 'linux-rpm')?.name, 'Galleria.Expressive-0.28.0-1.x86_64.rpm');
    assert.equal(selectReleaseAsset(releaseAssets, 'windows-installer')?.name, 'Galleria.Expressive_0.28.0_x64-setup.exe');
    assert.equal(selectReleaseAsset(releaseAssets, 'macos-arm64')?.name, 'Galleria.Expressive_0.28.0_aarch64.dmg');
    assert.equal(selectReleaseAsset(releaseAssets, 'macos-x64')?.name, 'Galleria.Expressive_0.28.0_x64.dmg');
    assert.equal(selectReleaseAsset(releaseAssets, 'android')?.name, 'Galleria.Expressive_0.28.0_universal.apk');
    assert.equal(formatBytes(11_846_843), '11.3 MB');
});

test('SHA-256 release checksum manifest parser & verifier enforce exact digests', () => {
    const hashA = 'a'.repeat(64);
    const hashB = '0123456789abcdef'.repeat(4);
    const manifest = [
        '# Galleria Release Checksums',
        `${hashA}  Galleria.Expressive_0.28.0_amd64.AppImage`,
        `${hashB} *dist/Galleria_0.28.0_universal.apk`,
    ].join('\n');

    const table = parseSha256Sums(manifest);
    assert.equal(table['galleria.expressive_0.28.0_amd64.appimage'], hashA);
    assert.equal(table['galleria_0.28.0_universal.apk'], hashB);
    assert.equal(table['nonexistent.dmg'], undefined);

    assert.equal(verifyExpectedSha256(manifest, 'Galleria_0.28.0_universal.apk', hashB.toUpperCase()).status, 'verified');
    assert.equal(verifyExpectedSha256(manifest, 'Galleria_0.28.0_universal.apk', hashA).status, 'mismatch');
    assert.equal(verifyExpectedSha256(manifest, 'missing.dmg', hashB).status, 'missing');
});

test('Offline Trips & Subjects smart clustering groups GPS trips and subject scenes', () => {
    assert.ok(haversineKm(35.6762, 139.6503, 35.6895, 139.6917) < 10);
    assert.ok(haversineKm(35.6762, 139.6503, 48.8566, 2.3522) > 9000);

    const photos: Photo[] = [
        makePhoto(1, { filename: 'kyoto_portrait_01.jpg', folderRel: 'Japan Trip', takenAt: '2025-10-01T09:00:00Z', gpsLat: 35.0116, gpsLon: 135.7681 }),
        makePhoto(2, { filename: 'kyoto_portrait_02.jpg', folderRel: 'Japan Trip', takenAt: '2025-10-02T11:00:00Z', gpsLat: 35.0210, gpsLon: 135.7550 }),
        makePhoto(3, { filename: 'kyoto_temple_03.jpg', folderRel: 'Japan Trip', takenAt: '2025-10-03T15:00:00Z', gpsLat: 35.0040, gpsLon: 135.7780 }),
        makePhoto(4, { filename: 'paris_fox_01.jpg', folderRel: 'Europe', takenAt: '2025-11-15T14:00:00Z', gpsLat: 48.8566, gpsLon: 2.3522 }),
        makePhoto(5, { filename: 'paris_deer_02.jpg', folderRel: 'Europe', takenAt: '2025-11-16T16:00:00Z', gpsLat: 48.8606, gpsLon: 2.3376 }),
    ];

    const trips = buildTripClusters(photos);
    assert.equal(trips.length, 2);
    assert.equal(trips[0].photoIds.length + trips[1].photoIds.length, 5);

    const subjects = buildSubjectClusters(photos);
    const people = subjects.find((s) => s.id === 'subject-people');
    const pets = subjects.find((s) => s.id === 'subject-pets');
    assert.ok(people && people.photoIds.length >= 2);
    assert.ok(pets && pets.photoIds.length >= 2);
});

test('Interactive LAN Sync conflict detection & per-photo resolution choices work accurately', () => {
    const local: LanSyncBundle = {
        schema: 'galleria-lan-sync-v1',
        peerId: 'desk',
        deviceName: 'Desktop',
        exportedAt: 2000,
        records: {
            'shot.jpg': { filename: 'shot.jpg', rating: 4, flag: 'pick', updatedAt: 1500, adjustments: { exposure: 0.5 } },
            'clean.jpg': { filename: 'clean.jpg', rating: 3, flag: 'none', updatedAt: 1200 },
        },
        smartAlbums: [],
        customRecipes: [],
    };
    const remote: LanSyncBundle = {
        schema: 'galleria-lan-sync-v1',
        peerId: 'phone',
        deviceName: 'Pixel',
        exportedAt: 2500,
        records: {
            'shot.jpg': { filename: 'shot.jpg', rating: 5, flag: 'pick', updatedAt: 2200, adjustments: { exposure: -0.3 } },
            'clean.jpg': { filename: 'clean.jpg', rating: 3, flag: 'none', updatedAt: 1200 },
        },
        smartAlbums: [],
        customRecipes: [],
    };

    const conflicts = detectLanSyncConflicts(local, remote);
    assert.equal(conflicts.length, 1);
    assert.equal(conflicts[0].filename, 'shot.jpg');

    const baseMerged = mergeLanSyncBundles(local, remote).merged;
    const keptDesktop = applyLanSyncConflictResolutions(baseMerged, conflicts, { 'shot.jpg': 'desktop' });
    assert.equal(keptDesktop.records['shot.jpg'].rating, 4);
    assert.equal(keptDesktop.records['shot.jpg'].adjustments?.exposure, 0.5);

    const keptBoth = applyLanSyncConflictResolutions(baseMerged, conflicts, { 'shot.jpg': 'both' });
    assert.equal(keptBoth.records['shot.jpg'].rating, 4);
    assert.ok(keptBoth.customRecipes?.some((r) => r.name === 'shot (Phone Copy)'));
});

test('Occlusion-weighted halo-free bokeh suppresses foreground color bleed into background', () => {
    const w = 16;
    const h = 16;
    const data = new Uint8ClampedArray(w * h * 4);
    const luma = new Float32Array(w * h);
    const mask = new Float32Array(w * h);
    // Left half = bright red foreground subject (mask=1), Right half = dark blue background (mask=0)
    for (let y = 0; y < h; y++) {
        for (let x = 0; x < w; x++) {
            const idx = (y * w + x) * 4;
            const isSubject = x < 8;
            data[idx] = isSubject ? 250 : 10;
            data[idx + 1] = isSubject ? 20 : 20;
            data[idx + 2] = isSubject ? 20 : 210;
            data[idx + 3] = 255;
            luma[y * w + x] = (0.2126 * data[idx] + 0.7152 * data[idx + 1] + 0.0722 * data[idx + 2]) / 255;
            mask[y * w + x] = isSubject ? 1 : 0;
        }
    }

    const refined = refineMaskJointBilateral(mask, luma, w, h, 2, 0.14);
    assert.ok(refined[8 * w + 3] > 0.9, 'interior subject mask stays sharp');
    assert.ok(refined[8 * w + 12] < 0.1, 'interior background mask stays low');

    applyShapeBokeh(data, w, h, {
        amount: 85,
        focalRange: 25,
        bokehBoost: 20,
        bokehShape: 'circle',
        focusX: 0.25,
        focusY: 0.5,
        autoSubjectFocus: true,
        visualizeDepth: false,
        subjectMap: { width: w, height: h, data: refined },
    });

    // Pixel just across the boundary into the background (x=9, y=8) should NOT get heavy red subject bleed
    const boundaryIdx = (8 * w + 9) * 4;
    assert.ok(data[boundaryIdx] < 95, `Expected halo-free low red bleed on background boundary, got R=${data[boundaryIdx]}`);
    assert.ok(data[boundaryIdx + 2] > 130, `Expected background blue preserved at boundary, got B=${data[boundaryIdx + 2]}`);
    // Subject interior (x=3, y=8) must remain crisp red
    const subjectIdx = (8 * w + 3) * 4;
    assert.ok(data[subjectIdx] >= 240, `Expected foreground subject crisp red, got R=${data[subjectIdx]}`);
});

test('Darkroom draft recovery detects substantive adjustment diffs cleanly', () => {
    assert.equal(hasSubstantiveDraftDiff(defaultAdjustments, { ...defaultAdjustments }), false);
    assert.equal(
        hasSubstantiveDraftDiff({ ...defaultAdjustments, exposure: 0.65 }, defaultAdjustments),
        true,
    );
});

test('Darkroom stage geometry fits portrait and landscape photos without cropping or overflow', () => {
    // Portrait 2:3 inside 900x600 Darkroom stage
    const portrait = computeFittedStageSize(900, 600, 2 / 3, 16, 16);
    assert.ok(portrait.width <= 884 && portrait.height <= 584);
    assert.ok(Math.abs(portrait.width / portrait.height - 2 / 3) < 0.01);

    // Landscape 3:2 inside 900x600 Darkroom stage
    const landscape = computeFittedStageSize(900, 600, 3 / 2, 16, 16);
    assert.ok(landscape.width <= 884 && landscape.height <= 584);
    assert.ok(Math.abs(landscape.width / landscape.height - 3 / 2) < 0.01);

    // Ultra-wide 16:9 inside narrow 500x700 viewport
    const wide = computeFittedStageSize(500, 700, 16 / 9, 16, 16);
    assert.equal(wide.width, 484);
    assert.ok(Math.abs(wide.width / wide.height - 16 / 9) < 0.02);
});

test('hasActiveCropGeometry skips redundant Crop-tab re-renders when geometry is untouched', () => {
    assert.equal(hasActiveCropGeometry(defaultAdjustments), false);
    assert.equal(hasActiveCropGeometry({ ...defaultAdjustments, cropWidth: 0.8 }), true);
    assert.equal(hasActiveCropGeometry({ ...defaultAdjustments, cropRotation: 4.5 }), true);
    assert.equal(hasActiveCropGeometry({ ...defaultAdjustments, flipH: true }), true);
});

test('shouldUseCuratedDemoRecord disables demo archive metadata inside desktop Tauri runtime', () => {
    assert.equal(shouldUseCuratedDemoRecord(true), false);
    assert.equal(shouldUseCuratedDemoRecord(false), true);
});

test('Expressive mosaic layout keeps 7 mixed photos in generous multi-row editorial bands', () => {
    const sevenPhotos: Photo[] = [
        makePhoto(1, { width: 2000, height: 3000, takenAt: '2026-12-01T10:00:00Z' }),
        makePhoto(2, { width: 3000, height: 2000, takenAt: '2026-12-01T10:01:00Z' }),
        makePhoto(3, { width: 2000, height: 3000, takenAt: '2026-12-01T10:02:00Z' }),
        makePhoto(4, { width: 3000, height: 2000, takenAt: '2026-12-01T10:03:00Z' }),
        makePhoto(5, { width: 2000, height: 3000, takenAt: '2026-12-01T10:04:00Z' }),
        makePhoto(6, { width: 2400, height: 1800, takenAt: '2026-12-01T10:05:00Z' }),
        makePhoto(7, { width: 2000, height: 3000, takenAt: '2026-12-01T10:06:00Z' }),
    ];
    const items = calculateMosaicLayout(sevenPhotos, 1180, 280, 8);
    const rows = items.filter((it): it is MosaicRow<Photo> => !isMosaicDateBreak(it));
    assert.ok(rows.length >= 2, `Expected >=2 balanced rows for 7 photos, got ${rows.length}`);
    for (const r of rows) {
        assert.ok(r.rowHeight >= 190, `Expected generous rowHeight >= 190px, got ${r.rowHeight}`);
    }
});

test('motionEngine computes sliding pill geometry, segmented transforms, prefetch slices, LRU decoded URLs & rAF coalescing', () => {
    const pill = computePillIndicatorRect(104.5, 88.25, 4);
    assert.deepEqual(pill, { x: 100.5, width: 88.25, visible: true });
    assert.equal(computePillIndicatorRect(0, 0, 0).visible, false);

    const seg = computeSegmentedTabTransform(3, 6);
    assert.equal(seg.translatePct, 300);
    assert.ok(Math.abs(seg.widthPct - 100 / 6) < 0.001);

    // Downward scroll prefetches ahead of visibleEnd; upward scroll prefetches before visibleStart
    assert.deepEqual(computePrefetchSlice(10, 24, 100, 1, 12), { start: 24, end: 36 });
    assert.deepEqual(computePrefetchSlice(10, 24, 100, -1, 12), { start: 0, end: 10 });
    assert.deepEqual(computePrefetchSlice(95, 100, 100, 1, 12), { start: 100, end: 100 });

    // Bounded LRU decoded tracker evicts oldest entry when over capacity
    const tracker = new DecodedUrlTracker(16);
    for (let i = 0; i < 18; i++) tracker.markDecoded(`thumb://${i}`);
    assert.equal(tracker.size, 16);
    assert.equal(tracker.has('thumb://0'), false);
    assert.equal(tracker.has('thumb://17'), true);

    // rAF coalescer collapses multiple rapid events into 1 frame delivering only the latest payload
    const delivered: number[] = [];
    const scheduled: { cb: (() => void) | null } = { cb: null };
    const coalescer = createRafCoalescer<number>(
        (v) => delivered.push(v),
        (cb) => {
            scheduled.cb = cb;
            return 1;
        },
        () => {
            scheduled.cb = null;
        },
    );
    coalescer.schedule(10);
    coalescer.schedule(20);
    coalescer.schedule(35);
    assert.equal(coalescer.isPending(), true);
    assert.equal(delivered.length, 0);
    scheduled.cb?.();
    assert.deepEqual(delivered, [35]);
    assert.equal(coalescer.isPending(), false);

    // Flush commits immediately and cancels pending frame
    coalescer.schedule(99);
    coalescer.flush();
    assert.deepEqual(delivered, [35, 99]);
    assert.equal(coalescer.isPending(), false);
});

test('DevelopSettings LUT serialization, deserialization & grading batch-merge round-trip', () => {
    const edited = {
        ...defaultAdjustments,
        lutId: 'kodak-2383',
        lutStrength: 82,
    };
    const dev = toDevelopSettings(edited);
    assert.deepEqual(dev.lut, { id: 'kodak-2383', strength: 82 });

    const restored = applyDevelopSettings(dev);
    assert.equal(restored.lutId, 'kodak-2383');
    assert.equal(restored.lutStrength, 82);

    const merged = mergeDevelopCategories(defaultAdjustments, edited, ['grading']);
    assert.equal(merged.lutId, 'kodak-2383');
    assert.equal(merged.lutStrength, 82);
});

test('Semantic search rejects stop-word-only queries and prevents short-token substring false positives', () => {
    const locationPhoto = makePhoto(101, {
        filename: 'vacation_location_2025.jpg',
        folderRel: 'Vacations',
    });
    const catPhoto = makePhoto(102, {
        filename: 'orange_cat_portrait.jpg',
        folderRel: 'Pets',
    });

    assert.equal(scoreSemanticPhotoMatch(locationPhoto, 'in'), 0);
    assert.equal(scoreSemanticPhotoMatch(locationPhoto, 'the and of'), 0);
    assert.equal(scoreSemanticPhotoMatch(locationPhoto, 'cat'), 0);
    assert.ok(scoreSemanticPhotoMatch(catPhoto, 'cat') > 0);
});

test('Monograph sanitizeImageSrc blocks SVG data URIs and protocol-relative URLs', () => {
    assert.equal(sanitizeImageSrc('data:image/svg+xml;base64,PHN2Zz48L3N2Zz4='), '');
    assert.equal(sanitizeImageSrc('//evil.example.com/tracker.jpg'), '');
    assert.equal(sanitizeImageSrc('javascript:alert(1)'), '');
    assert.equal(sanitizeImageSrc('data:image/jpeg;base64,AAAA'), 'data:image/jpeg;base64,AAAA');
    assert.equal(sanitizeImageSrc('https://cdn.example.com/plate.webp'), 'https://cdn.example.com/plate.webp');
    assert.equal(sanitizeImageSrc('/gallery/p-coast.webp'), '/gallery/p-coast.webp');
});

test('Burst stacking selects highest-rated/picked cover frame while preserving stable stackId', () => {
    const p1 = makePhoto(10, { takenAt: '2025-05-01T10:00:00Z' });
    const p2 = makePhoto(11, { takenAt: '2025-05-01T10:00:01Z' });
    const p3 = makePhoto(12, { takenAt: '2025-05-01T10:00:02Z' });

    const stacks = buildBurstStacks(
        [p1, p2, p3],
        4,
        new Set(),
        { ratings: { 10: 2, 11: 5, 12: 3 }, flags: { 11: 'pick' } },
    );
    assert.equal(stacks.length, 1);
    assert.equal(stacks[0].stackId, 'stack-10');
    assert.equal(stacks[0].cover.id, 11);
});

test('LAN Sync emits collision-safe relative keys, tombstones & merges cleared ratings cleanly', () => {
    const pA = makePhoto(1, { filename: 'IMG_001.jpg', folderRel: 'TripA' });
    const pB = makePhoto(2, { filename: 'IMG_001.jpg', folderRel: 'TripB' });
    assert.equal(buildPhotoSyncKey(pA.filename, pA.folderRel), 'TripA/IMG_001.jpg');
    assert.equal(buildPhotoSyncKey(pB.filename, pB.folderRel), 'TripB/IMG_001.jpg');

    const localRecs = buildLanSyncRecords([pA, pB], { 1: 5, 2: 0 }, { 1: 'pick', 2: 'none' }, { 1: 1000, 2: 2000 });
    assert.equal(localRecs['TripA/IMG_001.jpg'].rating, 5);
    assert.equal(localRecs['TripB/IMG_001.jpg'].rating, 0);
    assert.equal(localRecs['TripB/IMG_001.jpg'].updatedAt, 2000);

    const localBundle: LanSyncBundle = {
        schema: 'galleria-lan-sync-v1',
        peerId: 'desk',
        deviceName: 'Desktop',
        exportedAt: 1000,
        records: localRecs,
        smartAlbums: [],
    };
    const remoteBundle: LanSyncBundle = {
        schema: 'galleria-lan-sync-v1',
        peerId: 'phone',
        deviceName: 'Pixel',
        exportedAt: 3000,
        records: {
            'TripA/IMG_001.jpg': {
                filename: 'IMG_001.jpg',
                relativeKey: 'TripA/IMG_001.jpg',
                rating: 0,
                flag: 'none',
                updatedAt: 3000,
            },
        },
        smartAlbums: [],
    };
    const merged = mergeLanSyncBundles(localBundle, remoteBundle);
    assert.equal(merged.merged.records['TripA/IMG_001.jpg'].rating, 0);
    assert.equal(merged.merged.records['TripA/IMG_001.jpg'].flag, 'none');
});

test('Auto-updater URL allowlist blocks third-party GitHub repos and raw.githubusercontent.com', () => {
    assert.equal(
        isTrustedUpdateUrl('https://github.com/attacker/galleria/releases/download/v1.0.0/evil.exe'),
        false,
    );
    assert.equal(
        isTrustedUpdateUrl('https://api.github.com/repos/attacker/galleria/releases/latest'),
        false,
    );
    assert.equal(
        isTrustedUpdateUrl('https://raw.githubusercontent.com/attacker/repo/main/evil.exe'),
        false,
    );
    assert.equal(
        isTrustedUpdateUrl('https://api.github.com/repos/ARYAN007H/galleria/releases/latest'),
        true,
    );
});

test('Geo clustering never assigns synthetic showcase coordinates to real desktop photos without GPS', () => {
    const realDesktopPhoto = makePhoto(50, {
        path: '/home/aryan/Pictures/p-coast.webp',
        filename: 'p-coast.webp',
        source: 'Pictures',
        gpsLat: null,
        gpsLon: null,
    });
    assert.equal(clusterGeoLocations([realDesktopPhoto]).length, 0);

    const demoShowcasePhoto = makePhoto(51, {
        path: '/gallery/p-coast.webp',
        filename: 'p-coast.webp',
        source: 'Local Archive',
        gpsLat: null,
        gpsLon: null,
    });
    assert.equal(clusterGeoLocations([demoShowcasePhoto]).length, 1);
});

test('Lens Blur engine badge exposes string .label (never renders [object Object])', () => {
    const badge = getActiveEngineBadge('depth-bokeh');
    assert.equal(typeof badge.label, 'string');
    assert.ok(badge.label.length > 5);
    assert.ok(!badge.label.includes('[object Object]'));
});

test('Wide-gamut ICC v2.1 profiles embed cleanly into TIFF (Tag 34675), JPEG (APP2), and PNG (iCCP)', () => {
    for (const cs of ['srgb', 'display-p3', 'adobe-rgb'] as const) {
        const icc = buildRgbIccProfile(cs);
        assert.ok(icc.length > 256);
        const dv = new DataView(icc.buffer);
        assert.equal(dv.getUint32(0, false), icc.length);
        assert.equal(String.fromCharCode(icc[36], icc[37], icc[38], icc[39]), 'acsp');
    }

    // Verify TIFF Tag 34675 (0x8773) is present in IFD0
    const rgba = new Uint8ClampedArray([255, 64, 32, 255, 10, 200, 128, 255]);
    const tiff = encodeTiff16(2, 1, rgba, 'display-p3', 300);
    const tdv = new DataView(tiff.buffer);
    const entryCount = tdv.getUint16(8, true);
    assert.equal(entryCount, 13);
    let foundIccTag = false;
    for (let i = 0; i < entryCount; i++) {
        const tag = tdv.getUint16(10 + i * 12, true);
        if (tag === 34675) {
            foundIccTag = true;
            const iccLen = tdv.getUint32(10 + i * 12 + 4, true);
            const iccOff = tdv.getUint32(10 + i * 12 + 8, true);
            assert.equal(String.fromCharCode(tiff[iccOff + 36], tiff[iccOff + 37], tiff[iccOff + 38], tiff[iccOff + 39]), 'acsp');
            assert.ok(iccLen > 256);
        }
    }
    assert.equal(foundIccTag, true);

    // Verify JPEG APP2 ICC_PROFILE injection
    const fakeJpeg = new Uint8Array([0xff, 0xd8, 0xff, 0xd9]);
    const taggedJpeg = injectJpegIccProfile(fakeJpeg, 'display-p3');
    assert.equal(taggedJpeg[0], 0xff);
    assert.equal(taggedJpeg[1], 0xd8);
    assert.equal(taggedJpeg[2], 0xff);
    assert.equal(taggedJpeg[3], 0xe2);
    assert.equal(String.fromCharCode(...taggedJpeg.slice(6, 17)), 'ICC_PROFILE');

    // Verify PNG iCCP chunk injection right after IHDR
    const fakePng = new Uint8Array(33 + 12);
    fakePng.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a], 0);
    new DataView(fakePng.buffer).setUint32(8, 13, false); // IHDR len=13
    fakePng.set([0x49, 0x48, 0x44, 0x52], 12);
    const taggedPng = injectPngIccProfile(fakePng, 'adobe-rgb');
    assert.equal(String.fromCharCode(...taggedPng.slice(37, 41)), 'iCCP');
});

test('LAN Sync cross-matches Desktop subfolder keys with Android bucket/bare keys and preserves adjustments', () => {
    const p1 = makePhoto(1, { filename: 'IMG_4021.JPG', folderRel: '2025/Kyoto' });
    const localRecs = buildLanSyncRecords(
        [p1],
        { 1: 4 },
        { 1: 'pick' },
        { 1: 1000 },
        { 1: { exposure: 0.35, contrast: 12 } },
    );
    assert.equal(localRecs['2025/Kyoto/IMG_4021.JPG'].adjustments?.exposure, 0.35);

    const localBundle: LanSyncBundle = {
        schema: 'galleria-lan-sync-v1',
        peerId: 'desk',
        deviceName: 'Desktop',
        exportedAt: 1000,
        records: localRecs,
        smartAlbums: [],
    };
    const androidBundle: LanSyncBundle = {
        schema: 'galleria-lan-sync-v1',
        peerId: 'android-1',
        deviceName: 'Pixel',
        exportedAt: 2500,
        records: {
            'Camera/IMG_4021.JPG': {
                filename: 'IMG_4021.JPG',
                relativeKey: 'Camera/IMG_4021.JPG',
                rating: 5,
                flag: 'pick',
                updatedAt: 2500,
                adjustments: { exposure: 0.6 },
            },
        },
        smartAlbums: [],
    };
    const conflicts = detectLanSyncConflicts(localBundle, androidBundle);
    assert.equal(conflicts.length, 1);
    assert.equal(conflicts[0].key, '2025/Kyoto/IMG_4021.JPG');

    const merged = mergeLanSyncBundles(localBundle, androidBundle);
    assert.equal(Object.keys(merged.merged.records).length, 1);
    assert.equal(merged.merged.records['2025/Kyoto/IMG_4021.JPG'].rating, 5);
    assert.equal(merged.merged.records['2025/Kyoto/IMG_4021.JPG'].adjustments?.exposure, 0.6);
});

test('resampleCubeLut downsamples 65^3 LUT cleanly to 33^3 while preserving color response', () => {
    const size = 65;
    const data = new Float32Array(size * size * size * 3);
    let idx = 0;
    for (let b = 0; b < size; b++) {
        for (let g = 0; g < size; g++) {
            for (let r = 0; r < size; r++) {
                data[idx++] = Math.min(1, (r / (size - 1)) * 0.9 + 0.05);
                data[idx++] = g / (size - 1);
                data[idx++] = (b / (size - 1)) * 0.85;
            }
        }
    }
    const big = {
        id: 'custom-65',
        title: 'Cinema 65',
        size,
        domainMin: [0, 0, 0] as [number, number, number],
        domainMax: [1, 1, 1] as [number, number, number],
        data,
    };
    const compact = resampleCubeLut(big, 33);
    assert.equal(compact.size, 33);
    const [r0, g0, b0] = sampleCubeLutRgb(big, 0.5, 0.25, 0.8);
    const [r1, g1, b1] = sampleCubeLutRgb(compact, 0.5, 0.25, 0.8);
    assert.ok(Math.abs(r0 - r1) < 0.01);
    assert.ok(Math.abs(g0 - g1) < 0.01);
    assert.ok(Math.abs(b0 - b1) < 0.01);
});

test('Print Lab customAspectRatio overrides recipe.aspect in computeFrameLayout', () => {
    const layout = computeFrameLayout(3000, 2000, { ...defaultFrameRecipe, aspect: 'original' }, 2400, 4 / 5);
    assert.equal(layout.canvasH, 2400);
    assert.equal(layout.canvasW, Math.round(2400 * (4 / 5)));
});

test('LAN Sync normalizes Android monochrome <-> Desktop treatment and clamps scalars', () => {
    const wire = serializeLanAdjustments({ treatment: 'bw', exposure: 1.25, contrast: 20 });
    assert.equal(wire?.monochrome, true);
    assert.equal(wire?.treatment, 'bw');

    const localFromAndroid = normalizeLanAdjustments({
        monochrome: true,
        exposure: 99,
        temperature: 5200,
        grainAmount: 18,
    });
    assert.equal(localFromAndroid?.treatment, 'bw');
    assert.equal(localFromAndroid?.exposure, 5);
    assert.equal(localFromAndroid?.temperature, 5200);
    assert.equal(localFromAndroid?.grainAmount, 18);
    assert.equal((localFromAndroid as Record<string, unknown>)?.monochrome, undefined);

    // Equivalent default-padded Android payload must not trigger a false conflict with Desktop
    const p1 = makePhoto(1, { filename: 'IMG_001.JPG', folderRel: '2025/Trip' });
    const desktopBundle: LanSyncBundle = {
        schema: 'galleria-lan-sync-v1',
        peerId: 'desk',
        deviceName: 'Desktop',
        exportedAt: 1000,
        records: buildLanSyncRecords([p1], { 1: 4 }, { 1: 'pick' }, { 1: 1000 }, { 1: { exposure: 0.4, treatment: 'bw' } }),
        smartAlbums: [],
    };
    const androidBundle: LanSyncBundle = {
        schema: 'galleria-lan-sync-v1',
        peerId: 'phone',
        deviceName: 'Pixel',
        exportedAt: 1200,
        records: {
            '2025/Trip/IMG_001.JPG': {
                filename: 'IMG_001.JPG',
                relativeKey: '2025/Trip/IMG_001.JPG',
                rating: 4,
                flag: 'pick',
                updatedAt: 1200,
                adjustments: {
                    exposure: 0.4,
                    contrast: 0,
                    highlights: 0,
                    shadows: 0,
                    temperature: 6500,
                    tint: 0,
                    vibrance: 0,
                    saturation: 0,
                    clarity: 0,
                    grainAmount: 0,
                    vignetteAmount: 0,
                    monochrome: true,
                },
            },
        },
        smartAlbums: [],
    };
    assert.equal(detectLanSyncConflicts(desktopBundle, androidBundle).length, 0);
});

test('buildSyncPhotoLookup rejects ambiguous duplicate filenames across folders', () => {
    const a = makePhoto(10, { filename: 'DSC_0001.JPG', folderRel: 'TripA' });
    const b = makePhoto(11, { filename: 'DSC_0001.JPG', folderRel: 'TripB' });
    const unique = makePhoto(12, { filename: 'DSC_9999.JPG', folderRel: 'TripB' });
    const lookup = buildSyncPhotoLookup([a, b, unique]);

    // Exact relativeKey resolves the right duplicate
    assert.equal(resolveSyncTargetPhoto(lookup, 'TripA/DSC_0001.JPG', { filename: 'DSC_0001.JPG', relativeKey: 'TripA/DSC_0001.JPG' })?.id, 10);
    // Ambiguous bare filename / mismatched folder must NOT overwrite the other folder's photo
    assert.equal(resolveSyncTargetPhoto(lookup, 'Camera/DSC_0001.JPG', { filename: 'DSC_0001.JPG', relativeKey: 'Camera/DSC_0001.JPG' }), undefined);
    // Unambiguous filename across folders still resolves cleanly
    assert.equal(resolveSyncTargetPhoto(lookup, 'Camera/DSC_9999.JPG', { filename: 'DSC_9999.JPG', relativeKey: 'Camera/DSC_9999.JPG' })?.id, 12);
});
