// ── Google Drive & Google Picker Cloud Photo Integration ──
// Uses Firebase Auth for Google Sign-In with strictly in-memory OAuth access token
// caching (never stored in localStorage/sessionStorage). Supports both Google Picker
// file selection and Drive Photos listing + 1-click local download & library import.

import { initializeApp, getApps, type FirebaseApp } from 'firebase/app';
import {
    getAuth,
    signInWithPopup,
    GoogleAuthProvider,
    onAuthStateChanged,
    type Auth,
    type User,
} from 'firebase/auth';
import firebaseConfig from '../../../firebase-applet-config.json';
import {
    validateDriveFileId,
    validateCloudDownloadUrl,
    sanitizeFilename,
    sniffMediaMagicBytes,
    MAX_SINGLE_MEDIA_BYTES,
} from '../security/sanitize';

export const GOOGLE_DRIVE_SCOPES = [
    'https://www.googleapis.com/auth/drive.file',
    'https://www.googleapis.com/auth/drive.metadata.readonly',
    'https://www.googleapis.com/auth/drive.photos.readonly',
] as const;

export interface CloudMediaItem {
    id: string;
    name: string;
    mimeType: string;
    sizeBytes: number;
    thumbnailUrl: string | null;
    modifiedTime: string | null;
    width: number | null;
    height: number | null;
    source: 'google-drive' | 'google-picker';
}

let firebaseApp: FirebaseApp | null = null;
let firebaseAuth: Auth | null = null;
let googleProvider: GoogleAuthProvider | null = null;

// Strictly in-memory OAuth token cache — NEVER persisted to web storage.
let cachedAccessToken: string | null = null;
let isSigningIn = false;
let pickerScriptPromise: Promise<void> | null = null;

function ensureFirebaseAuth(): { auth: Auth; provider: GoogleAuthProvider } {
    if (!firebaseApp) {
        const existing = getApps();
        firebaseApp = existing.length > 0 ? existing[0] : initializeApp(firebaseConfig);
    }
    if (!firebaseAuth) {
        firebaseAuth = getAuth(firebaseApp);
    }
    if (!googleProvider) {
        googleProvider = new GoogleAuthProvider();
        for (const scope of GOOGLE_DRIVE_SCOPES) {
            googleProvider.addScope(scope);
        }
    }
    return { auth: firebaseAuth, provider: googleProvider };
}

/** Initialize Firebase Auth state listener; automatically clears in-memory token on sign-out. */
export function initGoogleCloudAuth(
    onSignedIn?: (user: User, token: string) => void,
    onSignedOut?: () => void,
): () => void {
    const { auth } = ensureFirebaseAuth();
    return onAuthStateChanged(auth, (user) => {
        if (user) {
            if (cachedAccessToken) {
                onSignedIn?.(user, cachedAccessToken);
            } else if (!isSigningIn) {
                cachedAccessToken = null;
                onSignedOut?.();
            }
        } else {
            cachedAccessToken = null;
            onSignedOut?.();
        }
    });
}

/** Trigger Google Sign-In popup (must be called directly from a user click handler). */
export async function signInWithGoogleCloud(): Promise<{ user: User; accessToken: string }> {
    const { auth, provider } = ensureFirebaseAuth();
    try {
        isSigningIn = true;
        const result = await signInWithPopup(auth, provider);
        const credential = GoogleAuthProvider.credentialFromResult(result);
        if (!credential?.accessToken) {
            throw new Error('Google sign-in completed, but no Drive access token was returned.');
        }
        cachedAccessToken = credential.accessToken;
        return { user: result.user, accessToken: cachedAccessToken };
    } finally {
        isSigningIn = false;
    }
}

export function getGoogleAccessToken(): string | null {
    return cachedAccessToken;
}

export async function signOutGoogleCloud(): Promise<void> {
    cachedAccessToken = null;
    if (firebaseAuth) {
        await firebaseAuth.signOut();
    }
}

/** Dynamically load the official Google Picker client script once. */
function loadGooglePickerApi(): Promise<void> {
    if (typeof window === 'undefined') {
        return Promise.reject(new Error('Google Picker requires a browser environment.'));
    }
    const w = window as unknown as {
        gapi?: { load: (api: string, cb: () => void) => void };
        google?: { picker?: unknown };
    };
    if (w.google?.picker) return Promise.resolve();
    if (pickerScriptPromise) return pickerScriptPromise;

    pickerScriptPromise = new Promise<void>((resolve, reject) => {
        const script = document.createElement('script');
        script.src = 'https://apis.google.com/js/api.js';
        script.async = true;
        script.defer = true;
        script.onload = () => {
            if (!w.gapi) {
                reject(new Error('Google API loader did not initialize.'));
                return;
            }
            w.gapi.load('picker', () => resolve());
        };
        script.onerror = () => {
            pickerScriptPromise = null;
            reject(new Error('Could not load Google Picker script.'));
        };
        document.head.appendChild(script);
    });
    return pickerScriptPromise;
}

/**
 * Open the official Google Picker widget filtered to photos & videos.
 * Follows the AI Studio Picker pattern (OAuth token + origin, no developer key).
 */
export async function openGooglePhotoPicker(): Promise<CloudMediaItem[]> {
    const token = cachedAccessToken;
    if (!token) {
        throw new Error('Sign in with Google first to open Google Picker.');
    }

    await loadGooglePickerApi();

    const g = (window as unknown as { google?: any }).google;
    if (!g?.picker?.PickerBuilder) {
        throw new Error('Google Picker is unavailable in this environment.');
    }

    const pickerOrigin =
        window.location.ancestorOrigins && window.location.ancestorOrigins.length > 0
            ? window.location.ancestorOrigins[window.location.ancestorOrigins.length - 1]
            : window.location.origin;

    return new Promise<CloudMediaItem[]>((resolve) => {
        const docsView = new g.picker.DocsView(g.picker.ViewId.DOCS_IMAGES_AND_VIDEOS)
            .setIncludeFolders(true)
            .setSelectFolderEnabled(false);

        const picker = new g.picker.PickerBuilder()
            .enableFeature(g.picker.Feature.MULTISELECT_ENABLED)
            .addView(docsView)
            .addView(g.picker.ViewId.PHOTOS)
            .setOAuthToken(token)
            .setOrigin(pickerOrigin)
            .setCallback((data: any) => {
                if (data.action === g.picker.Action.PICKED) {
                    const picked: CloudMediaItem[] = (data.docs || [])
                        .filter((d: any) => typeof d?.id === 'string' && validateDriveFileId(d.id))
                        .map((d: any) => ({
                            id: String(d.id),
                            name: sanitizeFilename(String(d.name || 'google_photo.jpg')),
                            mimeType: String(d.mimeType || 'image/jpeg'),
                            sizeBytes: Number(d.sizeBytes) || 0,
                            thumbnailUrl:
                                typeof d.thumbnails?.[0]?.url === 'string' &&
                                validateCloudDownloadUrl(d.thumbnails[0].url).valid
                                    ? d.thumbnails[0].url
                                    : null,
                            modifiedTime: d.lastEditedUtc
                                ? new Date(Number(d.lastEditedUtc)).toISOString()
                                : null,
                            width: null,
                            height: null,
                            source: 'google-picker' as const,
                        }));
                    resolve(picked);
                } else if (data.action === g.picker.Action.CANCEL) {
                    resolve([]);
                }
            })
            .build();

        picker.setVisible(true);
    });
}

/**
 * List recent photos and videos visible to the authorized Google Drive session.
 */
export async function listGoogleCloudPhotos(pageSize = 24): Promise<CloudMediaItem[]> {
    const token = cachedAccessToken;
    if (!token) {
        throw new Error('Sign in with Google first to browse your cloud photos.');
    }

    const safeLimit = Math.max(1, Math.min(50, Math.floor(pageSize)));
    const q = encodeURIComponent(
        "(mimeType contains 'image/' or mimeType contains 'video/') and mimeType != 'image/svg+xml' and trashed = false",
    );
    const fields = encodeURIComponent(
        'files(id,name,mimeType,size,thumbnailLink,modifiedTime,imageMediaMetadata(width,height))',
    );
    const endpoint = `https://www.googleapis.com/drive/v3/files?q=${q}&pageSize=${safeLimit}&orderBy=modifiedTime%20desc&fields=${fields}`;

    const check = validateCloudDownloadUrl(endpoint);
    if (!check.valid) {
        throw new Error(check.reason);
    }

    const res = await fetch(check.url.toString(), {
        headers: {
            Authorization: `Bearer ${token}`,
            Accept: 'application/json',
        },
    });

    if (res.status === 401) {
        cachedAccessToken = null;
        throw new Error('Google session expired. Please sign in again.');
    }
    if (!res.ok) {
        throw new Error(`Google Drive returned status ${res.status}.`);
    }

    const data = await res.json();
    const files: any[] = Array.isArray(data?.files) ? data.files : [];

    return files
        .filter((f) => typeof f?.id === 'string' && validateDriveFileId(f.id))
        .map((f) => {
            const thumb = typeof f.thumbnailLink === 'string' ? f.thumbnailLink : null;
            const validThumb = thumb && validateCloudDownloadUrl(thumb).valid ? thumb : null;
            return {
                id: String(f.id),
                name: sanitizeFilename(String(f.name || 'cloud_photo.jpg')),
                mimeType: String(f.mimeType || 'image/jpeg'),
                sizeBytes: Number(f.size) || 0,
                thumbnailUrl: validThumb,
                modifiedTime: typeof f.modifiedTime === 'string' ? f.modifiedTime : null,
                width: Number(f.imageMediaMetadata?.width) || null,
                height: Number(f.imageMediaMetadata?.height) || null,
                source: 'google-drive' as const,
            };
        });
}

/**
 * 1-Click Local Download: securely fetches a verified cloud photo from Google Drive,
 * inspects binary magic bytes, saves a local copy to the user's device, and returns
 * a `File` ready to be indexed directly into Galleria's local library.
 */
export async function downloadGoogleMediaToDevice(
    item: CloudMediaItem,
    saveCopyToDisk = true,
): Promise<File> {
    const token = cachedAccessToken;
    if (!token) {
        throw new Error('Sign in with Google to download this file.');
    }
    if (!validateDriveFileId(item.id)) {
        throw new Error('Invalid cloud file identifier.');
    }

    const mediaUrl = `https://www.googleapis.com/drive/v3/files/${encodeURIComponent(item.id)}?alt=media`;
    const check = validateCloudDownloadUrl(mediaUrl);
    if (!check.valid) {
        throw new Error(check.reason);
    }

    const res = await fetch(check.url.toString(), {
        headers: {
            Authorization: `Bearer ${token}`,
        },
    });
    if (res.status === 401) {
        cachedAccessToken = null;
        throw new Error('Google session expired. Please sign in again.');
    }
    if (!res.ok) {
        throw new Error(`Could not download "${item.name}" (HTTP ${res.status}).`);
    }

    const contentLength = Number(res.headers.get('content-length') || 0);
    if (contentLength > MAX_SINGLE_MEDIA_BYTES) {
        throw new Error(`"${item.name}" exceeds the 50 MB download safety cap.`);
    }

    const buffer = await res.arrayBuffer();
    if (buffer.byteLength > MAX_SINGLE_MEDIA_BYTES) {
        throw new Error(`"${item.name}" exceeds the 50 MB download safety cap.`);
    }

    const bytes = new Uint8Array(buffer);
    const safeName = sanitizeFilename(item.name, `google_photo_${item.id.slice(0, 8)}.jpg`);
    const sniff = sniffMediaMagicBytes(bytes, safeName);
    if (!sniff.safe || !sniff.detectedMime) {
        throw new Error(`Security check blocked "${safeName}": ${sniff.reason || 'unsupported binary content'}.`);
    }

    const blob = new Blob([bytes], { type: sniff.detectedMime });
    const file = new File([blob], safeName, {
        type: sniff.detectedMime,
        lastModified: item.modifiedTime ? new Date(item.modifiedTime).getTime() || Date.now() : Date.now(),
    });

    if (saveCopyToDisk && typeof document !== 'undefined') {
        const dlUrl = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = dlUrl;
        a.download = safeName;
        a.rel = 'noopener noreferrer';
        document.body.appendChild(a);
        a.click();
        a.remove();
        setTimeout(() => URL.revokeObjectURL(dlUrl), 4000);
    }

    return file;
}
