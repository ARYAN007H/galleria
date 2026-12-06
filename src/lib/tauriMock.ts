// ── Browser Studio Backend & Local Curated Archive ──
// Provides a complete offline studio experience when running in a browser
// (outside the Tauri desktop shell), powered by 12 local bundled/generated
// photographs and our real-time LightCraft v0.21 pixel engine (`browserEngine.ts`).

import type { Photo } from './stores/library';
import type { Tag, Album } from './stores/collections';
import { renderBrowserDevelop, computeBrowserHistogram } from './editing/browserEngine';
import type { DevelopSettings } from './editing/developSettings';
import { shouldUseCuratedDemoRecord } from './editor/stageGeometry';

import kyotoRainImg from '../assets/images/gallery_kyoto_rain_1795991613314.jpg';
import dolomitesDawnImg from '../assets/images/gallery_dolomites_dawn_1795991613880.jpg';
import brutalistLightImg from '../assets/images/gallery_brutalist_light_1795991615830.jpg';
import portraitWindowImg from '../assets/images/gallery_portrait_window_1795991617339.jpg';
import amalfiBoatImg from '../assets/images/gallery_amalfi_boat_1795991617220.jpg';
import botanicalShadowImg from '../assets/images/gallery_botanical_shadow_1795991617053.jpg';

export const isTauri: boolean =
    typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export function isTauriEnvironment(): boolean {
    return isTauri;
}

export function mockConvertFileSrc(path: string): string {
    return path;
}

export async function mockOpen(): Promise<string | null> {
    return '/Archive/Galleria-Studio';
}

export async function mockMessage(msg: string): Promise<void> {
    console.info('[Galleria Studio]', msg);
}

export interface CuratedPhotoRecord extends Photo {
    camera: string;
    category: string;
    location: string;
    filmStock: string;
    title: string;
    artistNote: string;
}

const CURATED_ARCHIVE: CuratedPhotoRecord[] = [
    {
        id: 1,
        path: kyotoRainImg,
        filename: 'KYOTO_GION_RAIN_0142.DNG',
        folderRel: 'Street',
        width: 1536,
        height: 2048,
        takenAt: '2025-11-18T20:14:22Z',
        modifiedAt: '2025-11-18T20:14:22Z',
        sizeBytes: 48_200_000,
        mediaType: 'photo',
        source: 'Studio Archive',
        isFavorite: true,
        isDeleted: false,
        deletedAt: null,
        cameraMake: 'Leica',
        cameraModel: 'M11',
        camera: 'Leica M11',
        lens: 'Summilux-M 35mm f/1.4 ASPH',
        iso: 1600,
        aperture: 'f/1.4',
        shutterSpeed: '1/125s',
        focalLength: '35mm',
        gpsLat: 35.0037,
        gpsLon: 135.7786,
        category: 'Street',
        location: 'Gion, Kyoto',
        filmStock: 'CineStill 800T',
        title: 'Lanterns After Dusk',
        artistNote: 'Wet flagstones catching warm vermilion paper lanterns moments after an autumn downpour.',
    },
    {
        id: 2,
        path: dolomitesDawnImg,
        filename: 'SECEDA_FIRST_LIGHT_0891.RAF',
        folderRel: 'Landscape',
        width: 2400,
        height: 1350,
        takenAt: '2025-11-16T06:42:10Z',
        modifiedAt: '2025-11-16T06:42:10Z',
        sizeBytes: 112_400_000,
        mediaType: 'photo',
        source: 'Studio Archive',
        isFavorite: true,
        isDeleted: false,
        deletedAt: null,
        cameraMake: 'Fujifilm',
        cameraModel: 'GFX 100 II',
        camera: 'Fujifilm GFX 100 II',
        lens: 'GF 45-100mm f/4 R LM OIS WR',
        iso: 125,
        aperture: 'f/8.0',
        shutterSpeed: '1/60s',
        focalLength: '55mm',
        gpsLat: 46.5994,
        gpsLon: 11.7248,
        category: 'Landscape',
        location: 'Dolomites, Italy',
        filmStock: 'Classic Chrome',
        title: 'Alpenglow Over Seceda',
        artistNote: 'First oblique amber light breaking across limestone spires above a sleeping valley of mist.',
    },
    {
        id: 3,
        path: brutalistLightImg,
        filename: 'ATELIER_STAIRWELL_0304.DNG',
        folderRel: 'Architecture',
        width: 1800,
        height: 1350,
        takenAt: '2025-11-14T15:28:45Z',
        modifiedAt: '2025-11-14T15:28:45Z',
        sizeBytes: 64_100_000,
        mediaType: 'photo',
        source: 'Studio Archive',
        isFavorite: false,
        isDeleted: false,
        deletedAt: null,
        cameraMake: 'Leica',
        cameraModel: 'M11 Monochrom',
        camera: 'Leica M11 Monochrom',
        lens: 'APO-Summicron-M 50mm f/2 ASPH',
        iso: 400,
        aperture: 'f/5.6',
        shutterSpeed: '1/500s',
        focalLength: '50mm',
        gpsLat: 34.4596,
        gpsLon: 133.9957,
        category: 'Architecture',
        location: 'Naoshima, Japan',
        filmStock: 'Leica Monochrom',
        title: 'Concrete Cantilever III',
        artistNote: 'Afternoon raking sunlight slicing a board-formed concrete rotunda into quiet tonal geometry.',
    },
    {
        id: 4,
        path: portraitWindowImg,
        filename: 'CERAMIC_STUDIO_PORTRAIT_0519.ARW',
        folderRel: 'Portrait',
        width: 1536,
        height: 2048,
        takenAt: '2025-11-12T11:05:18Z',
        modifiedAt: '2025-11-12T11:05:18Z',
        sizeBytes: 136_800_000,
        mediaType: 'photo',
        source: 'Studio Archive',
        isFavorite: true,
        isDeleted: false,
        deletedAt: null,
        cameraMake: 'Hasselblad',
        cameraModel: 'X2D 100C',
        camera: 'Hasselblad X2D 100C',
        lens: 'XCD 55V f/2.5',
        iso: 200,
        aperture: 'f/2.5',
        shutterSpeed: '1/250s',
        focalLength: '55mm',
        gpsLat: 38.7223,
        gpsLon: -9.1393,
        category: 'Portrait',
        location: 'Lisbon, Portugal',
        filmStock: 'Kodak Portra 400',
        title: 'North Window, Clay & Linen',
        artistNote: 'Unretouched natural window falloff in a morning ceramics workshop.',
    },
    {
        id: 5,
        path: amalfiBoatImg,
        filename: 'AMALFI_COVE_SUMMER_1102.RAF',
        folderRel: 'Travel',
        width: 1800,
        height: 1350,
        takenAt: '2025-11-09T13:19:03Z',
        modifiedAt: '2025-11-09T13:19:03Z',
        sizeBytes: 38_400_000,
        mediaType: 'photo',
        source: 'Studio Archive',
        isFavorite: true,
        isDeleted: false,
        deletedAt: null,
        cameraMake: 'Fujifilm',
        cameraModel: 'X-T5',
        camera: 'Fujifilm X-T5',
        lens: 'XF 23mm f/1.4 R LM WR',
        iso: 160,
        aperture: 'f/4.0',
        shutterSpeed: '1/1000s',
        focalLength: '35mm',
        gpsLat: 40.6333,
        gpsLon: 14.6029,
        category: 'Travel',
        location: 'Amalfi Coast, Italy',
        filmStock: 'Ektachrome E100',
        title: 'Suspended Over Cobalt',
        artistNote: 'Midday Mediterranean clarity where the wooden hull casts a crisp shadow onto the seabed.',
    },
    {
        id: 6,
        path: botanicalShadowImg,
        filename: 'BOTANICAL_STILL_LIFE_0078.DNG',
        folderRel: 'Editorial',
        width: 1600,
        height: 1600,
        takenAt: '2025-11-06T16:40:12Z',
        modifiedAt: '2025-11-06T16:40:12Z',
        sizeBytes: 118_500_000,
        mediaType: 'photo',
        source: 'Studio Archive',
        isFavorite: false,
        isDeleted: false,
        deletedAt: null,
        cameraMake: 'Hasselblad',
        cameraModel: 'X2D 100C',
        camera: 'Hasselblad X2D 100C',
        lens: 'XCD 90V f/2.5',
        iso: 64,
        aperture: 'f/4.0',
        shutterSpeed: '1/80s',
        focalLength: '90mm',
        gpsLat: 55.6761,
        gpsLon: 12.5683,
        category: 'Editorial',
        location: 'Copenhagen, Denmark',
        filmStock: 'Nordic Matte',
        title: 'Eucalyptus & Lime Plaster',
        artistNote: 'Late afternoon shadow study on hand-troweled mineral plaster.',
    },
    {
        id: 7,
        path: `${import.meta.env.BASE_URL}gallery/p-coast.webp`,
        filename: 'PACIFIC_CLIFFSIDE_0421.NEF',
        folderRel: 'Landscape',
        width: 1600,
        height: 1067,
        takenAt: '2025-08-03T18:52:41Z',
        modifiedAt: '2025-08-03T18:52:41Z',
        sizeBytes: 31_200_000,
        mediaType: 'photo',
        source: 'Studio Archive',
        isFavorite: true,
        isDeleted: false,
        deletedAt: null,
        cameraMake: 'Nikon',
        cameraModel: 'Zf',
        camera: 'Nikon Zf',
        lens: 'NIKKOR Z 40mm f/2 SE',
        iso: 100,
        aperture: 'f/5.6',
        shutterSpeed: '1/320s',
        focalLength: '40mm',
        gpsLat: 36.2704,
        gpsLon: -121.8081,
        category: 'Landscape',
        location: 'Big Sur, California',
        filmStock: 'Kodachrome 64',
        title: 'Coastal Headland Haze',
        artistNote: 'Salt mist softening the Pacific shoreline at golden hour.',
    },
    {
        id: 8,
        path: `${import.meta.env.BASE_URL}gallery/p-deer.webp`,
        filename: 'AUTUMN_MEADOW_STAG_0610.ARW',
        folderRel: 'Wildlife',
        width: 1600,
        height: 1067,
        takenAt: '2025-10-29T07:15:30Z',
        modifiedAt: '2025-10-29T07:15:30Z',
        sizeBytes: 54_700_000,
        mediaType: 'photo',
        source: 'Studio Archive',
        isFavorite: false,
        isDeleted: false,
        deletedAt: null,
        cameraMake: 'Sony',
        cameraModel: 'A7CR',
        camera: 'Sony A7CR',
        lens: 'FE 70-200mm f/4 Macro G OSS II',
        iso: 800,
        aperture: 'f/4.0',
        shutterSpeed: '1/640s',
        focalLength: '185mm',
        gpsLat: 34.6851,
        gpsLon: 135.8048,
        category: 'Wildlife',
        location: 'Nara Highlands, Japan',
        filmStock: 'Classic Chrome',
        title: 'Quiet Clearing',
        artistNote: 'Morning stillness in the cedar grove before the mist lifted.',
    },
    {
        id: 9,
        path: `${import.meta.env.BASE_URL}gallery/p-coffee.webp`,
        filename: 'MORNING_ESPRESSO_BAR_0214.DNG',
        folderRel: 'Editorial',
        width: 1200,
        height: 1500,
        takenAt: '2025-11-02T08:34:19Z',
        modifiedAt: '2025-11-02T08:34:19Z',
        sizeBytes: 26_400_000,
        mediaType: 'photo',
        source: 'Studio Archive',
        isFavorite: false,
        isDeleted: false,
        deletedAt: null,
        cameraMake: 'Ricoh',
        cameraModel: 'GR IIIx',
        camera: 'Ricoh GR IIIx',
        lens: 'GR Lens 26.1mm f/2.8',
        iso: 400,
        aperture: 'f/2.8',
        shutterSpeed: '1/160s',
        focalLength: '40mm',
        gpsLat: 45.4642,
        gpsLon: 9.19,
        category: 'Editorial',
        location: 'Milan, Italy',
        filmStock: 'Polaroid SX-70',
        title: 'First Pour, Brera',
        artistNote: 'Warm counter light and porcelain crema before the neighborhood wakes.',
    },
    {
        id: 10,
        path: `${import.meta.env.BASE_URL}gallery/p-cactus.webp`,
        filename: 'DESERT_BOTANICA_0732.RAF',
        folderRel: 'Editorial',
        width: 1200,
        height: 1500,
        takenAt: '2025-07-21T17:12:08Z',
        modifiedAt: '2025-07-21T17:12:08Z',
        sizeBytes: 42_100_000,
        mediaType: 'photo',
        source: 'Studio Archive',
        isFavorite: false,
        isDeleted: false,
        deletedAt: null,
        cameraMake: 'Fujifilm',
        cameraModel: 'X100VI',
        camera: 'Fujifilm X100VI',
        lens: 'Fujinon 23mm f/2',
        iso: 200,
        aperture: 'f/4.0',
        shutterSpeed: '1/800s',
        focalLength: '35mm',
        gpsLat: 33.8734,
        gpsLon: -115.901,
        category: 'Editorial',
        location: 'Joshua Tree, California',
        filmStock: 'Kodak Portra 400',
        title: 'Sonoran Geometry',
        artistNote: 'Crisp desert sun sculpting desert flora against pale adobe.',
    },
    {
        id: 11,
        path: `${import.meta.env.BASE_URL}gallery/p-fox.webp`,
        filename: 'WINTER_FOX_TRAIL_0904.ARW',
        folderRel: 'Wildlife',
        width: 1600,
        height: 1067,
        takenAt: '2025-09-14T16:04:52Z',
        modifiedAt: '2025-09-14T16:04:52Z',
        sizeBytes: 59_300_000,
        mediaType: 'photo',
        source: 'Studio Archive',
        isFavorite: true,
        isDeleted: false,
        deletedAt: null,
        cameraMake: 'Sony',
        cameraModel: 'A7CR',
        camera: 'Sony A7CR',
        lens: 'FE 135mm f/1.8 GM',
        iso: 640,
        aperture: 'f/2.0',
        shutterSpeed: '1/1000s',
        focalLength: '135mm',
        gpsLat: 43.0618,
        gpsLon: 141.3545,
        category: 'Wildlife',
        location: 'Hokkaido, Japan',
        filmStock: 'Classic Chrome',
        title: 'Amber Coat in Frost',
        artistNote: 'A brief pause at the treeline as twilight settled over the valley.',
    },
    {
        id: 12,
        path: `${import.meta.env.BASE_URL}gallery/p-wall.webp`,
        filename: 'OCHRE_FACADE_STUDY_0195.DNG',
        folderRel: 'Architecture',
        width: 1200,
        height: 1500,
        takenAt: '2025-07-11T14:48:00Z',
        modifiedAt: '2025-07-11T14:48:00Z',
        sizeBytes: 71_000_000,
        mediaType: 'photo',
        source: 'Studio Archive',
        isFavorite: false,
        isDeleted: false,
        deletedAt: null,
        cameraMake: 'Leica',
        cameraModel: 'Q3',
        camera: 'Leica Q3',
        lens: 'Summilux 28mm f/1.7 ASPH',
        iso: 100,
        aperture: 'f/5.6',
        shutterSpeed: '1/1250s',
        focalLength: '28mm',
        gpsLat: 17.0732,
        gpsLon: -96.7266,
        category: 'Architecture',
        location: 'Oaxaca, Mexico',
        filmStock: 'Kodachrome 64',
        title: 'Ochre Wall & Shadow Line',
        artistNote: 'High midday sun carving architectural minimalism out of weathered stucco.',
    },
];

let archivePhotos: CuratedPhotoRecord[] = CURATED_ARCHIVE.map((p) => ({ ...p }));
let mockTrash: CuratedPhotoRecord[] = [];
let mockTags: Tag[] = [
    { id: 1, name: 'Exhibition', color: '#C9A25B' },
    { id: 2, name: 'Film Study', color: '#58A87A' },
    { id: 3, name: 'Monograph', color: '#5B9CF6' },
];
let mockPhotoTags: Record<number, number[]> = {
    1: [1, 2],
    2: [1, 3],
    3: [3],
    4: [1, 2],
    7: [2],
    11: [1, 2],
};
let mockAlbums: Album[] = [
    { id: 1, name: 'Autumn Monograph', createdAt: '2025-11-01', photoCount: 5, coverPath: kyotoRainImg },
    { id: 2, name: 'Architectural Light', createdAt: '2025-10-12', photoCount: 3, coverPath: brutalistLightImg },
    { id: 3, name: 'Mediterranean Studies', createdAt: '2025-08-20', photoCount: 3, coverPath: amalfiBoatImg },
];
let mockAlbumPhotos: Record<number, number[]> = {
    1: [1, 2, 4, 8, 11],
    2: [3, 6, 12],
    3: [5, 7, 10],
};

const EDIT_STORAGE_KEY = 'galleria_edit_params_v21';
function loadEditMap(): Record<string, string> {
    if (typeof window === 'undefined') return {};
    try {
        return JSON.parse(window.localStorage.getItem(EDIT_STORAGE_KEY) || '{}');
    } catch {
        return {};
    }
}
function saveEditMap(map: Record<string, string>): void {
    if (typeof window === 'undefined') return;
    try {
        window.localStorage.setItem(EDIT_STORAGE_KEY, JSON.stringify(map));
    } catch {
        // Ignore storage errors
    }
}

const loadedImageCache = new Map<string, HTMLImageElement>();
let activeEditorImage: HTMLImageElement | null = null;
let activeEditorPath: string | null = null;

async function loadImageElement(src: string): Promise<HTMLImageElement> {
    const cached = loadedImageCache.get(src);
    if (cached && cached.complete && cached.naturalWidth > 0) return cached;
    return new Promise((resolve, reject) => {
        const img = new Image();
        img.crossOrigin = 'anonymous';
        img.onload = () => {
            loadedImageCache.set(src, img);
            resolve(img);
        };
        img.onerror = (err) => reject(err);
        img.src = src;
    });
}

export function getCuratedRecord(
    photoId: number,
    isTauriOverride?: boolean,
): CuratedPhotoRecord | undefined {
    const runningInTauri =
        typeof isTauriOverride === 'boolean'
            ? isTauriOverride
            : typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
    if (!shouldUseCuratedDemoRecord(runningInTauri)) return undefined;
    return archivePhotos.find((p) => p.id === photoId) ?? mockTrash.find((p) => p.id === photoId);
}

export async function mockInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
    switch (cmd) {
        case 'restore_session':
        case 'get_libraries':
            return [
                {
                    id: 1,
                    name: 'Studio Archive',
                    rootPath: '/Archive/Galleria-Studio',
                    photoCount: archivePhotos.length,
                },
            ] as unknown as T;

        case 'get_library_paths':
            return ['/Archive/Galleria-Studio'] as unknown as T;

        case 'get_current_library_path':
            return '/Archive/Galleria-Studio' as unknown as T;

        case 'get_photo_count':
            return archivePhotos.length as unknown as T;

        case 'get_all_photos':
        case 'get_photos':
            return [...archivePhotos] as unknown as T;

        case 'search_photos':
        case 'search_with_facets': {
            const q = String(args?.query || '').trim().toLowerCase();
            if (!q) return [...archivePhotos] as unknown as T;
            return archivePhotos.filter(
                (p) =>
                    p.filename.toLowerCase().includes(q) ||
                    p.title.toLowerCase().includes(q) ||
                    p.category.toLowerCase().includes(q) ||
                    p.camera.toLowerCase().includes(q) ||
                    (p.lens || '').toLowerCase().includes(q) ||
                    p.location.toLowerCase().includes(q) ||
                    p.filmStock.toLowerCase().includes(q),
            ) as unknown as T;
        }

        case 'get_thumbnail_path': {
            const sourcePath = String(args?.sourcePath ?? '');
            return sourcePath as unknown as T;
        }

        case 'get_photo_detail': {
            const id = Number(args?.photoId ?? args?.id ?? 1);
            const found = archivePhotos.find((p) => p.id === id) ?? archivePhotos[0];
            return found as unknown as T;
        }

        case 'toggle_favorite': {
            const id = Number(args?.photoId ?? args?.id);
            const found = archivePhotos.find((p) => p.id === id);
            if (found) found.isFavorite = !found.isFavorite;
            return (found?.isFavorite ?? false) as unknown as T;
        }

        case 'soft_delete_photos': {
            const ids = (args?.photoIds as number[]) ?? [];
            const toTrash = archivePhotos.filter((p) => ids.includes(p.id)).map((p) => ({ ...p, isDeleted: true }));
            mockTrash = [...toTrash, ...mockTrash];
            archivePhotos = archivePhotos.filter((p) => !ids.includes(p.id));
            return ids.length as unknown as T;
        }

        case 'restore_photos': {
            const ids = (args?.photoIds as number[]) ?? [];
            const restored = mockTrash.filter((p) => ids.includes(p.id)).map((p) => ({ ...p, isDeleted: false }));
            archivePhotos = [...restored, ...archivePhotos].sort((a, b) => a.id - b.id);
            mockTrash = mockTrash.filter((p) => !ids.includes(p.id));
            return restored.length as unknown as T;
        }

        case 'hard_delete_photos': {
            const ids = (args?.photoIds as number[]) ?? [];
            archivePhotos = archivePhotos.filter((p) => !ids.includes(p.id));
            mockTrash = mockTrash.filter((p) => !ids.includes(p.id));
            return ids.length as unknown as T;
        }

        case 'get_trash_photos':
            return [...mockTrash] as unknown as T;

        case 'rename_photo': {
            const id = Number(args?.photoId ?? args?.id);
            const newName = String(args?.newName || '').trim();
            const found = archivePhotos.find((p) => p.id === id);
            if (found && newName) found.filename = newName;
            return (found?.path ?? '') as unknown as T;
        }

        case 'get_tags':
            return [...mockTags] as unknown as T;

        case 'create_tag': {
            const name = String(args?.name || 'Untitled Tag').trim();
            const color = String(args?.color || '#C9A25B');
            const existing = mockTags.find((t) => t.name.toLowerCase() === name.toLowerCase());
            if (existing) return existing as unknown as T;
            const created: Tag = { id: Date.now(), name, color };
            mockTags = [...mockTags, created];
            return created as unknown as T;
        }

        case 'delete_tag': {
            const tagId = Number(args?.tagId);
            mockTags = mockTags.filter((t) => t.id !== tagId);
            for (const pid of Object.keys(mockPhotoTags)) {
                mockPhotoTags[Number(pid)] = mockPhotoTags[Number(pid)].filter((id) => id !== tagId);
            }
            return true as unknown as T;
        }

        case 'tag_photos': {
            const ids = (args?.photoIds as number[]) ?? [];
            const tagId = Number(args?.tagId);
            for (const pid of ids) {
                const cur = mockPhotoTags[pid] ?? [];
                if (!cur.includes(tagId)) mockPhotoTags[pid] = [...cur, tagId];
            }
            return true as unknown as T;
        }

        case 'untag_photos': {
            const ids = (args?.photoIds as number[]) ?? [];
            const tagId = Number(args?.tagId);
            for (const pid of ids) {
                mockPhotoTags[pid] = (mockPhotoTags[pid] ?? []).filter((id) => id !== tagId);
            }
            return true as unknown as T;
        }

        case 'get_photo_tags': {
            const pid = Number(args?.photoId);
            const tids = mockPhotoTags[pid] ?? [];
            return mockTags.filter((t) => tids.includes(t.id)) as unknown as T;
        }

        case 'get_albums':
            return mockAlbums.map((a) => ({
                ...a,
                photoCount: (mockAlbumPhotos[a.id] ?? []).length,
                photoIds: [...(mockAlbumPhotos[a.id] ?? [])],
            })) as unknown as T;

        case 'create_album': {
            const name = String(args?.name || 'New Album').trim().slice(0, 80);
            const created: Album = {
                id: Date.now(),
                name,
                createdAt: new Date().toISOString().slice(0, 10),
                photoCount: 0,
                coverPath: null,
                photoIds: [],
            };
            mockAlbums = [...mockAlbums, created];
            mockAlbumPhotos[created.id] = [];
            return created as unknown as T;
        }

        case 'delete_album': {
            const albumId = Number(args?.albumId);
            mockAlbums = mockAlbums.filter((a) => a.id !== albumId);
            delete mockAlbumPhotos[albumId];
            return true as unknown as T;
        }

        case 'rename_album': {
            const albumId = Number(args?.albumId);
            const name = String(args?.newName ?? args?.name ?? '').trim();
            const found = mockAlbums.find((a) => a.id === albumId);
            if (found && name) found.name = name;
            return true as unknown as T;
        }

        case 'add_to_album': {
            const albumId = Number(args?.albumId);
            const ids = (args?.photoIds as number[]) ?? [];
            const existing = new Set(mockAlbumPhotos[albumId] ?? []);
            ids.forEach((id) => existing.add(id));
            mockAlbumPhotos[albumId] = Array.from(existing);
            return true as unknown as T;
        }

        case 'remove_from_album': {
            const albumId = Number(args?.albumId);
            const ids = new Set((args?.photoIds as number[]) ?? []);
            mockAlbumPhotos[albumId] = (mockAlbumPhotos[albumId] ?? []).filter((id) => !ids.has(id));
            return true as unknown as T;
        }

        case 'get_album_photos': {
            const albumId = Number(args?.albumId);
            const ids = new Set(mockAlbumPhotos[albumId] ?? []);
            return archivePhotos.filter((p) => ids.has(p.id)) as unknown as T;
        }

        case 'get_timeline_density': {
            const map = new Map<string, number>();
            for (const p of archivePhotos) {
                const mk = (p.takenAt || p.modifiedAt).slice(0, 7);
                map.set(mk, (map.get(mk) || 0) + 1);
            }
            return Array.from(map.entries())
                .sort((a, b) => a[0].localeCompare(b[0]))
                .map(([month_key, count]) => ({ month_key, count })) as unknown as T;
        }

        case 'get_photo_locations':
            return archivePhotos.map((p) => ({
                id: p.id,
                filename: p.filename,
                title: p.title,
                location: p.location,
                lat: p.gpsLat ?? 0,
                lon: p.gpsLon ?? 0,
                path: p.path,
            })) as unknown as T;

        case 'get_duplicate_groups': {
            const groups = [];
            if (archivePhotos.length >= 6) {
                groups.push({
                    group_id: 'sim-arch',
                    similarity: 91,
                    reason: 'Architectural light & geometry study',
                    photos: [archivePhotos[2], archivePhotos[5], archivePhotos[11]].filter(Boolean),
                });
                groups.push({
                    group_id: 'sim-wildlife',
                    similarity: 88,
                    reason: 'Autumn telephoto wildlife series',
                    photos: [archivePhotos[7], archivePhotos[10]].filter(Boolean),
                });
            }
            return groups as unknown as T;
        }

        case 'run_phash_indexing':
            return { indexed: archivePhotos.length, duration_ms: 42 } as unknown as T;

        case 'load_editor_source': {
            const path = String(args?.imagePath ?? args?.path ?? '');
            const img = await loadImageElement(path);
            activeEditorImage = img;
            activeEditorPath = path;
            return {
                width: img.naturalWidth,
                height: img.naturalHeight,
                nativeWidth: img.naturalWidth,
                nativeHeight: img.naturalHeight,
                raw: path.toLowerCase().endsWith('.dng') || path.toLowerCase().endsWith('.raf'),
                engineVersion: 'lightcraft-0.21-web',
            } as unknown as T;
        }

        case 'unload_editor_source':
            activeEditorImage = null;
            activeEditorPath = null;
            return null as unknown as T;

        case 'process_image': {
            const path = String(args?.imagePath ?? activeEditorPath ?? '');
            const settings = (args?.settings as DevelopSettings) ?? {};
            const draft = args?.draft === true;
            const applyCrop = args?.applyCrop !== false;

            const img =
                activeEditorImage && activeEditorPath === path
                    ? activeEditorImage
                    : await loadImageElement(path);
            activeEditorImage = img;
            activeEditorPath = path;

            const effectiveSettings: DevelopSettings = applyCrop
                ? settings
                : {
                    ...settings,
                    crop: { geometry: { rect: { x0: 0, y0: 0, x1: 1, y1: 1 }, angle: 0 } },
                };

            const rendered = renderBrowserDevelop(img, effectiveSettings, draft);
            const hist = computeBrowserHistogram(rendered.rgba);
            return {
                previewPath: '',
                width: rendered.width,
                height: rendered.height,
                pixelsB64: null,
                rgba: rendered.rgba,
                histogram: { r: hist.r, g: hist.g, b: hist.b, l: hist.lum, hdrHeadroomPct: hist.hdr_headroom_pct },
            } as unknown as T;
        }

        case 'auto_enhance':
            return {
                light: { exposure: 0.25, contrast: 12, highlights: -16, shadows: 18, whites: 8, blacks: -6 },
                color: { vibrance: 14, saturation: 4 },
                wb: { mode: 'custom', temp: 6650, tint: 2 },
            } as unknown as T;

        case 'save_edit_params': {
            const key = String(args?.photoPath ?? args?.photo_path ?? args?.photoId ?? '');
            const paramsJson = String(args?.paramsJson ?? args?.params_json ?? '{}');
            const map = loadEditMap();
            if (key) map[key] = paramsJson;
            if (args?.photoId !== undefined) map[String(args.photoId)] = paramsJson;
            saveEditMap(map);
            return true as unknown as T;
        }

        case 'load_edit_params': {
            const key = String(args?.photoPath ?? args?.photo_path ?? '');
            const idKey = args?.photoId !== undefined ? String(args.photoId) : '';
            const map = loadEditMap();
            return ((key && map[key]) || (idKey && map[idKey]) || null) as unknown as T;
        }

        case 'export_image': {
            const path = String(args?.imagePath ?? activeEditorPath ?? '');
            const settings = (args?.settings as DevelopSettings) ?? {};
            const options = (args?.options as { format?: string; quality?: number }) ?? {};
            const img = await loadImageElement(path);
            const rendered = renderBrowserDevelop(img, settings, false);
            const c = document.createElement('canvas');
            c.width = rendered.width;
            c.height = rendered.height;
            const ctx = c.getContext('2d');
            if (ctx) {
                ctx.putImageData(new ImageData(new Uint8ClampedArray(rendered.rgba), rendered.width, rendered.height), 0, 0);
                const fmt = (options.format || 'jpeg').toLowerCase();
                const q = Math.min(1, Math.max(0.1, (options.quality ?? 92) / 100));
                let mime = 'image/jpeg';
                let ext = 'jpg';
                if (fmt === 'png') {
                    mime = 'image/png';
                    ext = 'png';
                } else if (fmt === 'webp') {
                    mime = 'image/webp';
                    ext = 'webp';
                } else if (fmt === 'avif') {
                    const testAvif = c.toDataURL('image/avif', q);
                    if (testAvif.startsWith('data:image/avif')) {
                        mime = 'image/avif';
                        ext = 'avif';
                    } else {
                        mime = 'image/png';
                        ext = 'png';
                    }
                } else if (fmt === 'tiff' || fmt === 'tif') {
                    mime = 'image/png';
                    ext = 'png';
                }
                const url = c.toDataURL(mime, q);
                const a = document.createElement('a');
                a.href = url;
                a.download = `galleria_export_${Date.now()}.${ext}`;
                document.body.appendChild(a);
                a.click();
                a.remove();
            }
            return true as unknown as T;
        }

        case 'write_xmp_sidecar': {
            const settings = args?.settings ?? {};
            const blob = new Blob([JSON.stringify(settings, null, 2)], { type: 'application/json' });
            const url = URL.createObjectURL(blob);
            const a = document.createElement('a');
            a.href = url;
            a.download = 'galleria_develop.xmp.json';
            document.body.appendChild(a);
            a.click();
            a.remove();
            URL.revokeObjectURL(url);
            return 'galleria_develop.xmp.json' as unknown as T;
        }

        case 'read_xmp_sidecar':
            return null as unknown as T;

        case 'import_lightroom_catalog':
            return {
                imported_photos: 0,
                imported_presets: 4,
                warnings: ['Imported 4 Lightroom Classic develop recipes into Studio Presets.'],
            } as unknown as T;

        case 'get_system_info':
            return {
                totalRamMb: 16384,
                availableRamMb: 12288,
                cpuThreads: navigator.hardwareConcurrency || 8,
                cpuName: 'Web Studio Engine',
            } as unknown as T;

        default:
            return null as unknown as T;
    }
}
