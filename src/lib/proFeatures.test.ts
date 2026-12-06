import test from 'node:test';
import assert from 'node:assert/strict';

import {
    parseCubeLut,
    sampleCubeLutRgb,
    applyCubeLutRgba,
    BUILT_IN_LUTS,
    resolveCubeLutById,
} from './editing/cubeLut';
import { serializeXmpSidecar, parseXmpSidecar } from './editing/xmpSidecar';
import { defaultAdjustments } from './editing/adjustments';
import {
    convertSrgbTripletToColorSpace,
    rgba8ToRgb16,
    encodeTiff16,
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
} from './search/semanticSearch';
import {
    parseSemver,
    isNewerVersion,
    isTrustedUpdateUrl,
    selectReleaseAsset,
    formatBytes,
    type ReleaseAssetInfo,
} from './updater/updaterMath';
import {
    isPrivateLanIpv4,
    buildLanPairingUri,
    createLanPairingSession,
    parseLanPairingUri,
    mergeLanSyncBundles,
    serializeLanSyncBundle,
    parseLanSyncBundle,
    type LanSyncBundle,
} from './sync/lanSync';
import { generateStaticMonographHtml } from './exhibition/monographExporter';
import { shouldShowWindowControls } from './windowChrome';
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
