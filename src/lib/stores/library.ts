// ── Library ──
// The photo store, filters, derived views (filter/sort/group), and the
// paged loader with idle-time hydration and the in-memory cap.

import { writable, derived, get } from 'svelte/store'
import { invokeCommand as invoke, pickDirectory, pickMediaFiles, showMessageBox } from './ipc'
import { isTauri } from '../tauriMock'
import { appSettings, type ExpressiveTier } from './settings'
import { scoreSemanticPhotoMatch } from '../search/semanticSearch'

export type SortBy = 'date-desc' | 'date-asc' | 'name-asc' | 'name-desc' | 'size-desc' | 'size-asc'
export type SidebarSection = 'all' | 'recents' | 'favorites' | 'videos' | 'source' | 'trash' | 'album' | 'albums' | 'tag'

export interface SourceDirectory {
    id: number
    name: string
    rootPath: string
    photoCount: number
}

export interface Photo {
    id: number
    path: string
    filename: string
    folderRel: string
    width: number | null
    height: number | null
    takenAt: string | null
    modifiedAt: string
    sizeBytes: number
    mediaType: string
    source: string
    isFavorite: boolean
    isDeleted: boolean
    deletedAt: string | null
    // EXIF
    cameraMake: string | null
    cameraModel: string | null
    lens: string | null
    iso: number | null
    shutterSpeed: string | null
    aperture: string | null
    focalLength: string | null
    gpsLat: number | null
    gpsLon: number | null
}

export interface FilterState {
    selectedFolder: string | null
    selectedYear: number | null
    selectedMonth: number | null
    selectedMediaTypes: string[]
}

// ── Core stores ──

export const libraryPath = writable<string | null>(null)
export const photos = writable<Photo[]>([])
export const searchQuery = writable<string>('')
export const selectedPhoto = writable<Photo | null>(null)
export const focusedPhotoId = writable<number | null>(null)
export const isIndexing = writable<boolean>(false)
export const hasMorePhotos = writable<boolean>(true)
export const isLoadingMore = writable<boolean>(false)
const PAGE_SIZE = 400
const MAX_PHOTOS_IN_MEMORY = 15000
export const indexProgress = writable<{
    current: number
    total: number
    phase: 'scanning' | 'processing' | 'done'
}>({
    current: 0,
    total: 0,
    phase: 'done'
})

export const sourceDirectories = writable<SourceDirectory[]>([])
export const activeSource = writable<string | null>(null) // null = all sources
export const activeAlbumId = writable<number | null>(null)
export const albumPhotoMap = writable<Record<number, number[]>>({})
export const activeClusterFilter = writable<{ title: string; photoIds: number[] } | null>(null)
export const totalPhotoCount = writable<number>(0)

export const sortBy = writable<SortBy>('date-desc')
export const activeSection = writable<SidebarSection>('all')

export const filters = writable<FilterState>({
    selectedFolder: null,
    selectedYear: null,
    selectedMonth: null,
    selectedMediaTypes: ['photo', 'video']
})

// ── Last-Folder / Last-View Smart Persistence ──
// Remembers the exact folder/section/album the user was viewing when closing Galleria
// and restores it cleanly on next launch (validating that the folder still exists).
let folderPersistenceReady = false

filters.subscribe(($f) => {
    if (!folderPersistenceReady) return
    const cur = get(appSettings)
    if (cur.lastSelectedFolder !== $f.selectedFolder) {
        appSettings.update((s) => ({ ...s, lastSelectedFolder: $f.selectedFolder }))
    }
})

activeSection.subscribe(($sec) => {
    if (!folderPersistenceReady) return
    const cur = get(appSettings)
    if (cur.lastActiveSection !== $sec) {
        appSettings.update((s) => ({ ...s, lastActiveSection: $sec }))
    }
})

activeAlbumId.subscribe(($albId) => {
    if (!folderPersistenceReady) return
    const cur = get(appSettings)
    if (cur.lastActiveAlbumId !== $albId) {
        appSettings.update((s) => ({ ...s, lastActiveAlbumId: $albId }))
    }
})

/**
 * Restore the last active folder/section/album if it still exists in the loaded library.
 */
export function restoreLastOpenedLocation(): void {
    const saved = get(appSettings)
    const validSections: SidebarSection[] = ['all', 'recents', 'favorites', 'videos', 'source', 'trash', 'album', 'albums', 'tag']

    if (saved.lastSelectedFolder) {
        const allPhotos = get(photos)
        const dirs = get(sourceDirectories)
        const folderExists =
            dirs.some((d) => d.name === saved.lastSelectedFolder || d.rootPath === saved.lastSelectedFolder) ||
            allPhotos.some((p) => p.folderRel === saved.lastSelectedFolder || p.source === saved.lastSelectedFolder)
        if (folderExists) {
            filters.update((f) => ({ ...f, selectedFolder: saved.lastSelectedFolder }))
        } else {
            appSettings.update((s) => ({ ...s, lastSelectedFolder: null }))
        }
    }

    if (saved.lastActiveSection && validSections.includes(saved.lastActiveSection as SidebarSection)) {
        const sec = saved.lastActiveSection as SidebarSection
        if (sec !== 'trash') {
            activeSection.set(sec)
        }
    }

    if (saved.lastActiveAlbumId !== null) {
        activeAlbumId.set(saved.lastActiveAlbumId)
    }

    folderPersistenceReady = true
}

// ── Derived stores ──

// Cache timestamps so sort comparisons don't create Date objects every time.
// WeakMap ensures entries are GC'd when photos leave the store.
const timestampCache = new WeakMap<Photo, number>()
function getTimestamp(photo: Photo): number {
    let ts = timestampCache.get(photo)
    if (ts === undefined) {
        ts = new Date(photo.takenAt || photo.modifiedAt).getTime()
        timestampCache.set(photo, ts)
    }
    return ts
}

export const filteredPhotos = derived(
    [photos, filters, searchQuery, sortBy, activeSection, activeSource, activeAlbumId, albumPhotoMap, sourceDirectories, activeClusterFilter],
    ([$photos, $filters, $searchQuery, $sortBy, $activeSection, $activeSource, $activeAlbumId, $albumPhotoMap, $sourceDirectories, $activeClusterFilter]) => {
        let filtered = $photos

        // Smart Cluster filter (exact photoIds membership)
        if ($activeClusterFilter && $activeClusterFilter.photoIds.length > 0) {
            const clusterIds = new Set($activeClusterFilter.photoIds)
            filtered = filtered.filter(p => clusterIds.has(p.id))
        }

        // Non-destructive album filter (preserves local & cloud imported photos in store)
        if ($activeAlbumId !== null) {
            const memberIds = new Set($albumPhotoMap[$activeAlbumId] ?? [])
            filtered = filtered.filter(p => memberIds.has(p.id))
        }

        // Source-based filtering
        if ($activeSection === 'source' && $activeSource) {
            filtered = filtered.filter(p => p.source === $activeSource)
        }

        // Section-based filtering
        if ($activeSection === 'trash') {
            filtered = filtered.filter(p => p.isDeleted)
        } else {
            filtered = filtered.filter(p => !p.isDeleted)
        }

        if ($activeSection === 'favorites') {
            filtered = filtered.filter(p => p.isFavorite)
        } else if ($activeSection === 'videos') {
            filtered = filtered.filter(p => p.mediaType === 'video')
        } else if ($activeSection === 'recents') {
            // Last 30 days
            const cutoff = Date.now() - 30 * 86400000
            filtered = filtered.filter(p => getTimestamp(p) >= cutoff)
        }

        // Offline Keyword + Semantic Search filter
        let semanticScores: Map<number, number> | null = null
        if ($searchQuery && $searchQuery.trim()) {
            const trimmed = $searchQuery.trim()
            const query = trimmed.toLowerCase()
            semanticScores = new Map<number, number>()
            filtered = filtered.filter(p => {
                const direct =
                    p.filename.toLowerCase().includes(query) ||
                    p.path.toLowerCase().includes(query) ||
                    p.folderRel.toLowerCase().includes(query) ||
                    (p.source || '').toLowerCase().includes(query)
                const sem = scoreSemanticPhotoMatch(p, trimmed)
                if (direct || sem > 0) {
                    semanticScores!.set(p.id, (direct ? 20 : 0) + sem)
                    return true
                }
                return false
            })
        }

        // Media type filter
        if ($activeSection !== 'videos') {
            filtered = filtered.filter(p => $filters.selectedMediaTypes.includes(p.mediaType))
        }

        // Connected Source / Folder filter (matches desktop library source, subfolder folderRel, or filesystem rootPath)
        if ($filters.selectedFolder) {
            const target = $filters.selectedFolder
            const matchingDir = $sourceDirectories.find((d) => d.name === target || d.rootPath === target)
            const normRoot = matchingDir && !matchingDir.rootPath.startsWith('local://')
                ? matchingDir.rootPath.replace(/[\\/]+$/, '')
                : ''
            filtered = filtered.filter(p => {
                if (p.source === target || p.folderRel === target) return true
                if (normRoot && (p.path === normRoot || p.path.startsWith(normRoot + '/') || p.path.startsWith(normRoot + '\\'))) {
                    return true
                }
                return false
            })
        }

        // Year filter
        if ($filters.selectedYear) {
            filtered = filtered.filter(p => {
                const year = new Date(getTimestamp(p)).getFullYear()
                return year === $filters.selectedYear
            })
        }

        // Month filter
        if ($filters.selectedMonth !== null && $filters.selectedYear) {
            filtered = filtered.filter(p => {
                const date = new Date(getTimestamp(p))
                return date.getFullYear() === $filters.selectedYear && date.getMonth() === $filters.selectedMonth
            })
        }

        // Sort — semantic relevance first when searching, otherwise cached timestamps
        filtered = [...filtered].sort((a, b) => {
            if (semanticScores) {
                const diff = (semanticScores.get(b.id) ?? 0) - (semanticScores.get(a.id) ?? 0)
                if (Math.abs(diff) > 0.1) return diff
            }
            switch ($sortBy) {
                case 'date-desc':
                    return getTimestamp(b) - getTimestamp(a)
                case 'date-asc':
                    return getTimestamp(a) - getTimestamp(b)
                case 'name-asc':
                    return a.filename.localeCompare(b.filename)
                case 'name-desc':
                    return b.filename.localeCompare(a.filename)
                case 'size-desc':
                    return b.sizeBytes - a.sizeBytes
                case 'size-asc':
                    return a.sizeBytes - b.sizeBytes
                default:
                    return 0
            }
        })

        return filtered
    }
)

// Group photos by date for section headers
export const groupedPhotos = derived(filteredPhotos, ($filtered) => {
    const groups: { label: string; dateKey: string; photos: Photo[] }[] = []
    const now = new Date()
    const today = new Date(now.getFullYear(), now.getMonth(), now.getDate())
    const yesterday = new Date(today.getTime() - 86400000)
    const thisWeekStart = new Date(today.getTime() - today.getDay() * 86400000)
    const thisMonthStart = new Date(now.getFullYear(), now.getMonth(), 1)

    const groupMap = new Map<string, Photo[]>()
    const groupLabels = new Map<string, string>()
    const monthNames = ['January', 'February', 'March', 'April', 'May', 'June',
        'July', 'August', 'September', 'October', 'November', 'December']

    for (const photo of $filtered) {
        const ts = getTimestamp(photo)
        const date = new Date(ts)
        const photoDay = new Date(date.getFullYear(), date.getMonth(), date.getDate())

        let label: string
        let dateKey: string

        if (photoDay.getTime() === today.getTime()) {
            label = 'Today'
            dateKey = 'today'
        } else if (photoDay.getTime() === yesterday.getTime()) {
            label = 'Yesterday'
            dateKey = 'yesterday'
        } else if (photoDay >= thisWeekStart) {
            label = 'This Week'
            dateKey = 'this-week'
        } else if (photoDay >= thisMonthStart) {
            label = 'This Month'
            dateKey = 'this-month'
        } else {
            label = `${monthNames[date.getMonth()]} ${date.getFullYear()}`
            dateKey = `${date.getFullYear()}-${String(date.getMonth()).padStart(2, '0')}`
        }

        if (!groupMap.has(dateKey)) {
            groupMap.set(dateKey, [])
            groupLabels.set(dateKey, label)
        }
        groupMap.get(dateKey)!.push(photo)
    }

    for (const [dateKey, photos] of groupMap) {
        groups.push({
            label: groupLabels.get(dateKey)!,
            dateKey,
            photos,
        })
    }

    return groups
})

// Category stores
export const years = derived(photos, ($photos) => {
    const yearsSet = new Set<number>()
    $photos.forEach(p => {
        const year = p.takenAt ? new Date(p.takenAt).getFullYear() : new Date(p.modifiedAt).getFullYear()
        yearsSet.add(year)
    })
    return Array.from(yearsSet).sort((a, b) => b - a)
})

export const folders = derived(photos, ($photos) => {
    const foldersSet = new Set<string>()
    $photos.forEach(p => {
        if (p.folderRel) foldersSet.add(p.folderRel)
    })
    return Array.from(foldersSet).sort()
})

// Filtered folders based on hiddenFolders/pinnedFolders/maxVisibleFolders
export const visibleFolders = derived(
    [folders, appSettings],
    ([$folders, $settings]) => {
        const hidden = new Set($settings.hiddenFolders)
        const pinned = new Set($settings.pinnedFolders)
        const visible = $folders.filter(f => !hidden.has(f))
        // Sort: pinned first, then alphabetically
        visible.sort((a, b) => {
            const aPinned = pinned.has(a) ? 0 : 1
            const bPinned = pinned.has(b) ? 0 : 1
            if (aPinned !== bPinned) return aPinned - bPinned
            return a.localeCompare(b)
        })
        return visible.slice(0, $settings.maxVisibleFolders)
    }
)

export const months = derived(
    [photos, filters],
    ([$photos, $filters]) => {
        if (!$filters.selectedYear) return []
        const monthsSet = new Set<number>()
        $photos.forEach(p => {
            const date = new Date(p.takenAt || p.modifiedAt)
            if (date.getFullYear() === $filters.selectedYear) {
                monthsSet.add(date.getMonth())
            }
        })
        return Array.from(monthsSet).sort((a, b) => a - b)
    }
)

export const photoCount = derived(photos, ($photos) => $photos.length)
export const filteredCount = derived(filteredPhotos, ($f) => $f.length)

export const favoritesCount = derived(photos, ($photos) => $photos.filter(p => p.isFavorite).length)
export const trashCount = derived(photos, ($photos) => $photos.filter(p => p.isDeleted).length)

// ── Library actions ──

export async function selectLibrary() {
    try {
        const path = await pickDirectory('Select a folder with photos')
        if (path) {
            libraryPath.set(path)
            await indexLibrary()
        }
    } catch (err) {
        console.error('Failed to select library:', err)
        const { reportFailure } = await import('./studio')
        reportFailure('Select photo folder', err)
    }
}

/**
 * Native desktop multi-file picker that indexes the parent folder(s) of picked photos
 * directly into SQLite so imports survive restarts (instead of ephemeral blob: URLs).
 */
export async function importNativePhotoFiles(): Promise<{ importedCount: number; folderCount: number }> {
    try {
        const selectedPaths = await pickMediaFiles('Select Photos or Videos to Add')
        if (!selectedPaths || selectedPaths.length === 0) {
            return { importedCount: 0, folderCount: 0 }
        }
        const parentDirs = new Set<string>()
        for (const p of selectedPaths) {
            const normalized = p.replace(/[\\/]+$/, '')
            const lastSep = Math.max(normalized.lastIndexOf('/'), normalized.lastIndexOf('\\'))
            if (lastSep > 0) {
                parentDirs.add(normalized.slice(0, lastSep))
            }
        }
        if (parentDirs.size === 0) {
            return { importedCount: 0, folderCount: 0 }
        }
        isIndexing.set(true)
        for (const dir of parentDirs) {
            libraryPath.set(dir)
            await invoke<any>('select_and_index', { path: dir })
        }
        await loadAllPhotos()
        try {
            const libs = await invoke<any[]>('get_libraries')
            if (libs) {
                const localDirs = get(sourceDirectories).filter((d) => d.rootPath.startsWith('local://'))
                sourceDirectories.set([...localDirs, ...normalizeLibraries(libs)])
            }
        } catch { /* ignore */ }
        return { importedCount: selectedPaths.length, folderCount: parentDirs.size }
    } catch (err) {
        console.error('Failed to import native photo files:', err)
        const { reportFailure } = await import('./studio')
        reportFailure('Add photos to library', err)
        return { importedCount: 0, folderCount: 0 }
    } finally {
        isIndexing.set(false)
    }
}

function normalizeLibraries(libs: any[] | null | undefined): SourceDirectory[] {
    if (!Array.isArray(libs)) return []
    return libs.map((l: any, idx: number) => {
        const rootPath = l.rootPath || l.root_path || ''
        const fallbackName = rootPath.split(/[\\/]/).filter(Boolean).pop() || `Library ${idx + 1}`
        return {
            id: l.id ?? idx + 1,
            name: l.name || fallbackName,
            rootPath,
            photoCount: l.photoCount ?? l.photo_count ?? 0,
        }
    })
}

export async function indexLibrary() {
    try {
        isIndexing.set(true)
        const path = get(libraryPath)
        if (!path) throw new Error('No folder path was selected')

        await invoke<any>('select_and_index', { path })

        // Reload everything from DB
        await loadAllPhotos()

        // Refresh source directories (preserving any active local session imports)
        try {
            const libs = await invoke<any[]>('get_libraries')
            if (libs) {
                const localDirs = get(sourceDirectories).filter((d) => d.rootPath.startsWith('local://'))
                sourceDirectories.set([...localDirs, ...normalizeLibraries(libs)])
            }
        } catch { /* ignore */ }
    } catch (err) {
        console.error('Failed to index library:', err)
        const { reportFailure } = await import('./studio')
        reportFailure('Scan photo folder', err)
    } finally {
        isIndexing.set(false)
    }
}

function probeImageDimensions(url: string): Promise<{ width: number; height: number }> {
    return new Promise((resolve) => {
        const img = new Image()
        img.onload = () => resolve({ width: img.naturalWidth || 1600, height: img.naturalHeight || 1200 })
        img.onerror = () => resolve({ width: 1600, height: 1200 })
        img.src = url
    })
}

function probeVideoDimensions(url: string): Promise<{ width: number; height: number }> {
    return new Promise((resolve) => {
        const video = document.createElement('video')
        video.preload = 'metadata'
        video.onloadedmetadata = () =>
            resolve({ width: video.videoWidth || 1920, height: video.videoHeight || 1080 })
        video.onerror = () => resolve({ width: 1920, height: 1080 })
        video.src = url
    })
}

export interface LocalImportMetadataOverride {
    takenAt?: string | null
    gpsLat?: number | null
    gpsLon?: number | null
    folderName?: string
}

/**
 * Ingest real local files or a picked folder directly in the browser runtime
 * (via `<input type="file" webkitdirectory>`, multi-file picker, cloud download, or drag-and-drop),
 * enforcing strict magic-byte validation, filename sanitization, and size bounds.
 */
export async function importLocalFiles(
    fileList: FileList | File[],
    customFolderName?: string,
    metadataOverrides?: Map<File, LocalImportMetadataOverride>,
): Promise<{ importedCount: number; skippedUnsafe: number; folderName: string }> {
    const { detectMediaType, deriveFolderLabel } = await import('./libraryImport')
    const { sanitizeFilename, sniffMediaMagicBytes, MAX_SINGLE_MEDIA_BYTES } = await import('../security/sanitize')

    const rawFiles = Array.from(fileList)
    let skippedUnsafe = 0
    const supported: Array<{ file: File; mediaType: 'photo' | 'video'; safeName: string }> = []

    for (const file of rawFiles) {
        if (file.size === 0 || file.size > MAX_SINGLE_MEDIA_BYTES) {
            skippedUnsafe++
            continue
        }
        const safeName = sanitizeFilename(file.name, 'imported_media.jpg')
        const candidateType = detectMediaType(safeName, file.type)
        if (!candidateType) {
            if (/\.(svg|svgz|html?|xhtml|js|mjs|exe|sh|bat|cmd|php)$/i.test(file.name) || file.type.toLowerCase().includes('svg')) {
                skippedUnsafe++
            }
            continue
        }
        // Inspect leading 256 bytes to block disguised HTML/SVG/executables
        try {
            const headBuf = new Uint8Array(await file.slice(0, 256).arrayBuffer())
            const sniff = sniffMediaMagicBytes(headBuf, safeName)
            if (!sniff.safe || !sniff.mediaType) {
                skippedUnsafe++
                continue
            }
            supported.push({ file, mediaType: sniff.mediaType, safeName })
        } catch {
            skippedUnsafe++
        }
    }

    if (supported.length === 0) {
        return { importedCount: 0, skippedUnsafe, folderName: customFolderName || 'Local Imports' }
    }

    isIndexing.set(true)
    try {
        const defaultFolder = deriveFolderLabel(
            supported.map((s) => s.file as unknown as { webkitRelativePath?: string }),
            customFolderName || 'Local Imports',
        )

        const existing = get(photos)
        let nextId = existing.reduce((max, p) => Math.max(max, p.id), 1000) + 1
        const imported: Photo[] = []
        const folderCounts = new Map<string, number>()

        for (const { file, mediaType, safeName } of supported) {
            const override = metadataOverrides?.get(file)
            const folderName = override?.folderName || defaultFolder
            const objectUrl = URL.createObjectURL(file)
            const dims =
                mediaType === 'video'
                    ? await probeVideoDimensions(objectUrl)
                    : await probeImageDimensions(objectUrl)
            const isoDate = override?.takenAt || new Date(file.lastModified || Date.now()).toISOString()

            imported.push({
                id: nextId++,
                path: objectUrl,
                filename: safeName,
                folderRel: folderName,
                width: dims.width,
                height: dims.height,
                takenAt: isoDate,
                modifiedAt: isoDate,
                sizeBytes: file.size,
                mediaType,
                source: folderName,
                isFavorite: false,
                isDeleted: false,
                deletedAt: null,
                cameraMake: null,
                cameraModel: null,
                lens: null,
                iso: null,
                shutterSpeed: null,
                aperture: null,
                focalLength: null,
                gpsLat: override?.gpsLat ?? null,
                gpsLon: override?.gpsLon ?? null,
            })

            folderCounts.set(folderName, (folderCounts.get(folderName) ?? 0) + 1)
        }

        photos.update((list) => [...imported, ...list])
        totalPhotoCount.set(get(photos).length)

        sourceDirectories.update((dirs) => {
            let nextDirs = dirs.slice()
            for (const [folderName, addedCount] of folderCounts.entries()) {
                const existingIdx = nextDirs.findIndex((d) => d.name === folderName)
                if (existingIdx >= 0) {
                    nextDirs[existingIdx] = {
                        ...nextDirs[existingIdx],
                        photoCount: nextDirs[existingIdx].photoCount + addedCount,
                    }
                } else {
                    const nextDirId = nextDirs.reduce((max, d) => Math.max(max, d.id), 0) + 1
                    nextDirs = [
                        {
                            id: nextDirId,
                            name: folderName,
                            rootPath: `local://${folderName}`,
                            photoCount: addedCount,
                        },
                        ...nextDirs,
                    ]
                }
            }
            return nextDirs
        })

        return { importedCount: imported.length, skippedUnsafe, folderName: defaultFolder }
    } finally {
        isIndexing.set(false)
    }
}

/**
 * Safely unpack and import a Google Takeout or Apple Photos `.zip` archive,
 * preserving folder grouping, EXIF/sidecar timestamps, and GPS coordinates while
 * blocking Zip Slip paths, symlinks, zip bombs, and disguised scripts.
 */
export async function importArchiveZip(file: File): Promise<{
    importedCount: number
    skippedUnsafe: number
    metadataMatched: number
    warnings: string[]
    folderName: string
}> {
    const { extractSafePhotoArchive } = await import('../cloud/archiveImporter')
    const { sanitizeFilename } = await import('../security/sanitize')

    const label = sanitizeFilename(file.name.replace(/\.zip$/i, ''), 'Cloud Archive')
    const buf = new Uint8Array(await file.arrayBuffer())
    const report = await extractSafePhotoArchive(buf, label)

    if (report.items.length === 0) {
        return {
            importedCount: 0,
            skippedUnsafe: report.skippedUnsafe,
            metadataMatched: 0,
            warnings: report.warnings,
            folderName: label,
        }
    }

    const overrides = new Map<File, LocalImportMetadataOverride>()
    const extractedFiles: File[] = []
    for (const item of report.items) {
        const ts = item.takenAt ? new Date(item.takenAt).getTime() || Date.now() : Date.now()
        const f = new File([new Uint8Array(item.bytes)], item.filename, {
            type: item.mimeType,
            lastModified: ts,
        })
        extractedFiles.push(f)
        overrides.set(f, {
            takenAt: item.takenAt,
            gpsLat: item.gpsLat,
            gpsLon: item.gpsLon,
            folderName: item.folderName,
        })
    }

    const res = await importLocalFiles(extractedFiles, label, overrides)
    return {
        importedCount: res.importedCount,
        skippedUnsafe: report.skippedUnsafe + res.skippedUnsafe,
        metadataMatched: report.metadataMatched,
        warnings: report.warnings,
        folderName: res.folderName,
    }
}

/** Remove a locally imported folder from the active browser session. */
export function removeLocalSourceFolder(folderName: string): void {
    const removed = get(photos).filter((p) => (p.source === folderName || p.folderRel === folderName) && p.path.startsWith('blob:'))
    removed.forEach((p) => URL.revokeObjectURL(p.path))
    photos.update((list) => list.filter((p) => !((p.source === folderName || p.folderRel === folderName) && p.path.startsWith('blob:'))))
    sourceDirectories.update((dirs) => dirs.filter((d) => d.name !== folderName))
    totalPhotoCount.set(get(photos).length)
    filters.update((f) => (f.selectedFolder === folderName ? { ...f, selectedFolder: null } : f))
}

/** Remove a connected desktop library directory from SQLite & active state. */
export async function removeDesktopSourceFolder(dir: SourceDirectory): Promise<void> {
    if (dir.rootPath.startsWith('local://')) {
        removeLocalSourceFolder(dir.name)
        return
    }
    try {
        await invoke('remove_library_path', { path: dir.rootPath })
        sourceDirectories.update((dirs) => dirs.filter((d) => d.rootPath !== dir.rootPath))
        const normRoot = dir.rootPath.replace(/[\\/]+$/, '')
        photos.update((list) =>
            list.filter(
                (p) =>
                    p.source !== dir.name &&
                    !(normRoot && (p.path === normRoot || p.path.startsWith(normRoot + '/') || p.path.startsWith(normRoot + '\\'))),
            ),
        )
        filters.update((f) => (f.selectedFolder === dir.name ? { ...f, selectedFolder: null } : f))
        await loadAllPhotos()
    } catch (err) {
        console.error('Failed to remove library source:', err)
        throw err
    }
}

/** Re-scan a connected desktop library directory to pick up new or modified files. */
export async function rescanDesktopSourceFolder(rootPath: string): Promise<void> {
    if (!rootPath || rootPath.startsWith('local://')) return
    libraryPath.set(rootPath)
    await indexLibrary()
}

export function searchPhotos(query: string) {
    searchQuery.set(query)
}

export interface SearchFacets {
    query?: string
    cameraMake?: string
    cameraModel?: string
    mediaType?: string
}

export async function searchWithFacets(facets: SearchFacets) {
    try {
        const result = await invoke<Photo[]>('search_with_facets', {
            query: facets.query || null,
            cameraMake: facets.cameraMake || null,
            cameraModel: facets.cameraModel || null,
            mediaType: facets.mediaType || null,
            limit: 200,
        })
        photos.set(result || [])
        hasMorePhotos.set(false)
    } catch (err) {
        console.error('Facet search failed:', err)
    }
}

// Debounced search for input fields
let searchTimer: ReturnType<typeof setTimeout> | null = null
export function debouncedSearch(query: string, delay = 300) {
    if (searchTimer) clearTimeout(searchTimer)
    searchTimer = setTimeout(() => searchQuery.set(query), delay)
}

export async function initAutoScan() {
    try {
        // Restore session from persisted DB — initializes Rust AppState.db + library_roots
        // This is instant: no filesystem scanning, just opens the SQLite file
        let libraries = await invoke<any[]>('restore_session').catch(() => [])

        // Fresh desktop install: auto-scan standard Pictures/Photos folders so users don't land on an empty grid
        if (isTauri && (!libraries || libraries.length === 0)) {
            try {
                isIndexing.set(true)
                await invoke<any>('scan_default_directories')
                libraries = await invoke<any[]>('get_libraries').catch(() => [])
            } catch (scanErr) {
                console.warn('Default directory auto-scan skipped:', scanErr)
            } finally {
                isIndexing.set(false)
            }
        }

        if (libraries && libraries.length > 0) {
            const normalized = normalizeLibraries(libraries)
            sourceDirectories.set(normalized)
            libraryPath.set(normalized[0].rootPath)
            await loadAllPhotos()
        }
        // Smart reopen: restore the exact folder/album the user was browsing before closing
        restoreLastOpenedLocation()
    } catch (err) {
        console.error('Failed to initialize:', err)
        restoreLastOpenedLocation()
        const { reportFailure } = await import('./studio')
        reportFailure('Restore photo library', err)
    }

    // Auto-detect performance mode (always run, even when libraries were restored!)
    try {
        const sysInfo = await invoke<{ totalRamMb: number; availableRamMb: number; cpuThreads: number; cpuName: string }>('get_system_info')
        const current = get(appSettings)
        // Auto-enable if RAM < 6GB or CPU threads <= 4, unless manually overridden
        if (!current.performanceMode && (sysInfo.availableRamMb < 6144 || sysInfo.cpuThreads <= 4)) {
            appSettings.update(s => ({
                ...s,
                performanceMode: true,
                performanceModeAuto: true,
            }))
        }
        if (!current.tierAutoDetected) {
            let tier: ExpressiveTier = 'full'
            if (sysInfo.totalRamMb <= 4096) tier = 'essential'
            else if (sysInfo.totalRamMb <= 8192) tier = 'balanced'
            appSettings.update(s => ({
                ...s,
                expressiveTier: tier,
                tierAutoDetected: true,
                performanceMode: tier !== 'full' ? true : s.performanceMode,
            }))
        }
    } catch (err) {
        console.warn('Failed to get system info for perf mode:', err)
    }

    const { initLibrarySync } = await import('../librarySync')
    await initLibrarySync()
}

let hydrateGeneration = 0
let hydrateIdleScheduled = false
let galleryScrolling = false

/**
 * Notify the library hydrator when the gallery is actively scrolling so background
 * DB page appends never fire mid-fling and trigger synchronous layout recalculations.
 */
export function setGalleryScrolling(active: boolean) {
    const wasScrolling = galleryScrolling
    galleryScrolling = active
    if (wasScrolling && !active && get(hasMorePhotos)) {
        scheduleIdleHydration()
    }
}

function scheduleIdleHydration() {
    if (hydrateIdleScheduled || !get(hasMorePhotos) || galleryScrolling) return
    hydrateIdleScheduled = true
    const gen = hydrateGeneration
    const run = () => {
        hydrateIdleScheduled = false
        if (gen !== hydrateGeneration || galleryScrolling) return
        if (!get(hasMorePhotos) || get(isLoadingMore)) {
            if (get(hasMorePhotos)) scheduleIdleHydration()
            return
        }
        loadMorePhotos().then(() => {
            if (gen === hydrateGeneration && get(hasMorePhotos) && !galleryScrolling) {
                setTimeout(() => scheduleIdleHydration(), 320)
            }
        })
    }
    if (typeof requestIdleCallback !== 'undefined') {
        requestIdleCallback(run, { timeout: 1400 })
    } else {
        setTimeout(run, 320)
    }
}

/** Patch a single photo row in place (shallow update). */
export function patchPhoto(photoId: number, partial: Partial<Photo>) {
    photos.update(list => {
        const i = list.findIndex(p => p.id === photoId)
        if (i < 0) return list
        const next = list.slice()
        next[i] = { ...next[i], ...partial }
        return next
    })
}

export async function loadAllPhotos() {
    try {
        hydrateGeneration++
        const localBlobPhotos = get(photos).filter((p) => p.path.startsWith('blob:'))
        const firstPage = await invoke<Photo[]>('get_all_photos', {
            params: { limit: PAGE_SIZE, offset: 0 }
        })
        const diskPhotos = firstPage || []
        photos.set([...localBlobPhotos, ...diskPhotos])
        hasMorePhotos.set(diskPhotos.length >= PAGE_SIZE)

        try {
            const count = await invoke<number>('get_photo_count')
            totalPhotoCount.set(count + localBlobPhotos.length)
        } catch { /* ignore */ }

        try {
            const libs = await invoke<any[]>('get_libraries')
            if (libs) {
                const localDirs = get(sourceDirectories).filter((d) => d.rootPath.startsWith('local://'))
                sourceDirectories.set([...localDirs, ...normalizeLibraries(libs)])
            }
        } catch { /* ignore */ }

        scheduleIdleHydration()
    } catch (err) {
        console.error('Failed to load photos:', err)
        const { reportFailure } = await import('./studio')
        reportFailure('Load photos', err)
    }
}

export async function loadTrashPhotos() {
    try {
        hydrateGeneration++
        const firstPage = await invoke<Photo[]>('get_trash_photos', {
            params: { limit: PAGE_SIZE, offset: 0 }
        })
        photos.set(firstPage || [])
        hasMorePhotos.set((firstPage || []).length >= PAGE_SIZE)
        scheduleIdleHydration()
    } catch (err) {
        console.error('Failed to load trash:', err)
        const { reportFailure } = await import('./studio')
        reportFailure('Load Trash', err)
    }
}

export async function loadMorePhotos() {
    if (get(isLoadingMore) || !get(hasMorePhotos)) return
    isLoadingMore.set(true)
    try {
        const currentCount = get(photos).length
        const cmd = get(activeSection) === 'trash' ? 'get_trash_photos' : 'get_all_photos'
        const nextPage = await invoke<Photo[]>(cmd, {
            params: { limit: PAGE_SIZE, offset: currentCount }
        })
        if (!nextPage || nextPage.length === 0) {
            hasMorePhotos.set(false)
        } else {
            photos.update(list => {
                const combined = [...list, ...nextPage]
                // Sliding window eviction: keep only the latest MAX_PHOTOS_IN_MEMORY
                if (combined.length > MAX_PHOTOS_IN_MEMORY) {
                    const evicted = combined.slice(combined.length - MAX_PHOTOS_IN_MEMORY)
                    console.log(`[Memory] Evicted ${combined.length - evicted.length} photos from store (cap: ${MAX_PHOTOS_IN_MEMORY})`)
                    return evicted
                }
                return combined
            })
            hasMorePhotos.set(nextPage.length >= PAGE_SIZE)
        }
    } catch (err) {
        console.error('Failed to load more photos:', err)
    } finally {
        isLoadingMore.set(false)
    }
}
