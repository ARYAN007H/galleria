// ── Collections ──
// Tags, albums, edit variants, favorites/trash, and file operations — the
// actions that mutate the library through backend commands and patch the
// photo store in place.

import { writable, get } from 'svelte/store'
import { invokeCommand as invoke } from './ipc'
import { photos, selectedPhoto, patchPhoto, activeSection, activeAlbumId, albumPhotoMap } from './library'
import { clearSelection } from './selection'

// ── Tags ──

export interface Tag {
    id: number
    name: string
    color: string
}

export const tags = writable<Tag[]>([])

export async function loadTags() {
    try {
        const result = await invoke<Tag[]>('get_tags')
        tags.set(result || [])
    } catch (err) {
        console.error('Failed to load tags:', err)
    }
}

export async function createTag(name: string, color: string = '#0071e3'): Promise<Tag | null> {
    try {
        const tag = await invoke<Tag>('create_tag', { name, color })
        tags.update(list => [...list, tag])
        return tag
    } catch (err) {
        console.error('Failed to create tag:', err)
        return null
    }
}

export async function deleteTag(tagId: number) {
    try {
        await invoke('delete_tag', { tagId })
        tags.update(list => list.filter(t => t.id !== tagId))
    } catch (err) {
        console.error('Failed to delete tag:', err)
    }
}

export async function tagPhotos(photoIds: number[], tagId: number) {
    try {
        await invoke('tag_photos', { photoIds, tagId })
    } catch (err) {
        console.error('Failed to tag photos:', err)
    }
}

export async function untagPhotos(photoIds: number[], tagId: number) {
    try {
        await invoke('untag_photos', { photoIds, tagId })
    } catch (err) {
        console.error('Failed to untag photos:', err)
    }
}

export async function getPhotoTags(photoId: number): Promise<Tag[]> {
    try {
        return await invoke<Tag[]>('get_photo_tags', { photoId })
    } catch (err) {
        console.error('Failed to get photo tags:', err)
        return []
    }
}

// ── Albums ──

export interface Album {
    id: number
    name: string
    createdAt: string
    photoCount: number
    coverPath: string | null
    photoIds?: number[]
}

export const albums = writable<Album[]>([])

export async function loadAlbums() {
    try {
        const result = await invoke<Album[]>('get_albums')
        const list = result || []
        albums.set(list)
        albumPhotoMap.update(prev => {
            const next = { ...prev }
            for (const a of list) {
                if (Array.isArray(a.photoIds)) {
                    next[a.id] = a.photoIds
                }
            }
            return next
        })
    } catch (err) {
        console.error('Failed to load albums:', err)
    }
}

export async function createAlbum(name: string, initialPhotoIds: number[] = []): Promise<Album | null> {
    try {
        const trimmed = name.trim().slice(0, 80)
        if (!trimmed) return null
        const album = await invoke<Album>('create_album', { name: trimmed })
        if (initialPhotoIds.length > 0) {
            await invoke('add_to_album', { albumId: album.id, photoIds: initialPhotoIds })
            album.photoCount = initialPhotoIds.length
            album.photoIds = [...initialPhotoIds]
            const firstPhoto = get(photos).find(p => p.id === initialPhotoIds[0])
            if (firstPhoto) album.coverPath = firstPhoto.path
        }
        albums.update(list => [album, ...list])
        albumPhotoMap.update(prev => ({ ...prev, [album.id]: [...initialPhotoIds] }))
        return album
    } catch (err) {
        console.error('Failed to create album:', err)
        return null
    }
}

export async function deleteAlbum(albumId: number) {
    try {
        await invoke('delete_album', { albumId })
        albums.update(list => list.filter(a => a.id !== albumId))
        albumPhotoMap.update(prev => {
            const next = { ...prev }
            delete next[albumId]
            return next
        })
        if (get(activeAlbumId) === albumId) {
            activeAlbumId.set(null)
        }
    } catch (err) {
        console.error('Failed to delete album:', err)
    }
}

export async function renameAlbum(albumId: number, newName: string) {
    try {
        const trimmed = newName.trim().slice(0, 80)
        if (!trimmed) return
        await invoke('rename_album', { albumId, newName: trimmed })
        albums.update(list => list.map(a => a.id === albumId ? { ...a, name: trimmed } : a))
    } catch (err) {
        console.error('Failed to rename album:', err)
    }
}

export async function addToAlbum(albumId: number, photoIds: number[]) {
    try {
        await invoke('add_to_album', { albumId, photoIds })
        const existingMap = get(albumPhotoMap)
        const merged = Array.from(new Set([...(existingMap[albumId] ?? []), ...photoIds]))
        albumPhotoMap.update(prev => ({ ...prev, [albumId]: merged }))
        const allPhotos = get(photos)
        const firstMember = allPhotos.find(p => merged.includes(p.id))
        albums.update(list =>
            list.map(a =>
                a.id === albumId
                    ? { ...a, photoCount: merged.length, photoIds: merged, coverPath: firstMember?.path ?? a.coverPath }
                    : a
            )
        )
    } catch (err) {
        console.error('Failed to add to album:', err)
    }
}

export async function removeFromAlbum(albumId: number, photoIds: number[]) {
    try {
        await invoke('remove_from_album', { albumId, photoIds })
        const removeSet = new Set(photoIds)
        const existingMap = get(albumPhotoMap)
        const remaining = (existingMap[albumId] ?? []).filter(id => !removeSet.has(id))
        albumPhotoMap.update(prev => ({ ...prev, [albumId]: remaining }))
        const allPhotos = get(photos)
        const firstMember = allPhotos.find(p => remaining.includes(p.id))
        albums.update(list =>
            list.map(a =>
                a.id === albumId
                    ? { ...a, photoCount: remaining.length, photoIds: remaining, coverPath: firstMember?.path ?? null }
                    : a
            )
        )
    } catch (err) {
        console.error('Failed to remove from album:', err)
    }
}

export async function selectAlbum(albumId: number | null) {
    if (albumId === null) {
        activeAlbumId.set(null)
        return
    }
    // Ensure album membership is hydrated from backend if not cached yet
    const cached = get(albumPhotoMap)[albumId]
    if (!cached) {
        try {
            const albumPhotos = await invoke<import('./library').Photo[]>('get_album_photos', { albumId })
            const ids = (albumPhotos || []).map(p => p.id)
            albumPhotoMap.update(prev => ({ ...prev, [albumId]: ids }))
        } catch {
            albumPhotoMap.update(prev => ({ ...prev, [albumId]: [] }))
        }
    }
    activeAlbumId.set(albumId)
}

export function clearActiveAlbum() {
    activeAlbumId.set(null)
}

export async function loadAlbumPhotos(albumId: number) {
    try {
        const result = await invoke<import('./library').Photo[]>('get_album_photos', { albumId })
        const ids = (result || []).map(p => p.id)
        albumPhotoMap.update(prev => ({ ...prev, [albumId]: ids }))
        activeAlbumId.set(albumId)
        return result
    } catch (err) {
        console.error('Failed to load album photos:', err)
        return []
    }
}

export async function loadTagPhotos(tagName: string) {
    try {
        // Search for #tagName
        const result = await invoke<import('./library').Photo[]>('search_photos', { query: `#${tagName}` })
        photos.set(result || [])
    } catch (err) {
        console.error('Failed to load tag photos:', err)
    }
}

// ── Edit variants ──

export interface PhotoVariant {
    id: number
    photoId: number
    name: string
    editParams: string
    createdAt: string
}

export async function createPhotoVariant(photoId: number, name: string, editParams: string) {
    return invoke<PhotoVariant>('create_photo_variant', { photoId, name, editParams })
}

export async function getPhotoVariants(photoId: number) {
    return invoke<PhotoVariant[]>('get_photo_variants', { photoId })
}

// ── Favorites / Trash / File operations ──

export async function toggleFavorite(photoId: number): Promise<boolean> {
    try {
        const isFav = await invoke<boolean>('toggle_favorite', { photoId })
        patchPhoto(photoId, { isFavorite: isFav })
        selectedPhoto.update(p =>
            p && p.id === photoId ? { ...p, isFavorite: isFav } : p
        )
        return isFav
    } catch (err) {
        console.error('Failed to toggle favorite:', err)
        return false
    }
}

export async function deletePhotos(photoIds: number[]) {
    try {
        await invoke('soft_delete_photos', { photoIds })
        if (get(activeSection) === 'trash') {
            photoIds.forEach(id => patchPhoto(id, { isDeleted: true }))
        } else {
            photos.update(list => list.filter(p => !photoIds.includes(p.id)))
        }
        selectedPhoto.update(p => p && photoIds.includes(p.id) ? null : p)
        clearSelection()
    } catch (err) {
        console.error('Failed to delete photos:', err)
    }
}

export async function restorePhotos(photoIds: number[]) {
    try {
        await invoke('restore_photos', { photoIds })
        photos.update(list => list.filter(p => !photoIds.includes(p.id)))
        clearSelection()
    } catch (err) {
        console.error('Failed to restore photos:', err)
    }
}

export async function hardDeletePhotos(photoIds: number[], deleteFromDisk: boolean = false) {
    try {
        await invoke('hard_delete_photos', { photoIds, deleteFromDisk })
        photos.update(list => list.filter(p => !photoIds.includes(p.id)))
        selectedPhoto.update(p => p && photoIds.includes(p.id) ? null : p)
        clearSelection()
    } catch (err) {
        console.error('Failed to hard delete photos:', err)
    }
}

export async function renamePhoto(photoId: number, newFilename: string) {
    try {
        const newPath = await invoke<string>('rename_photo', { photoId, newFilename })
        photos.update(list => list.map(p =>
            p.id === photoId ? { ...p, filename: newFilename, path: newPath } : p
        ))
        selectedPhoto.update(p =>
            p && p.id === photoId ? { ...p, filename: newFilename, path: newPath } : p
        )
    } catch (err) {
        console.error('Failed to rename photo:', err)
    }
}
