import test from 'node:test';
import assert from 'node:assert/strict';
import {
    isDangerousExtension,
    sanitizeFilename,
    isSafeZipEntryPath,
    validateDriveFileId,
    validateCloudDownloadUrl,
    validateExternalHref,
    safeJsonParse,
    sniffMediaMagicBytes,
} from './sanitize';

test('isDangerousExtension blocks SVG, HTML, scripts, and executables', () => {
    for (const bad of ['payload.svg', 'xss.SVGZ', 'index.html', 'run.exe', 'dropper.sh', 'shell.php', 'evil.js']) {
        assert.equal(isDangerousExtension(bad), true, `Expected ${bad} to be blocked`);
    }
    for (const good of ['photo.jpg', 'RAW_001.DNG', 'portrait.heic', 'clip.mp4', 'still.webp']) {
        assert.equal(isDangerousExtension(good), false, `Expected ${good} to be allowed`);
    }
});

test('sanitizeFilename strips traversal, null bytes, Windows device names, and oversize strings', () => {
    assert.equal(sanitizeFilename('../../etc/passwd'), 'passwd');
    assert.equal(sanitizeFilename('..\\..\\Windows\\System32\\cmd.exe'), 'cmd.exe');
    assert.equal(sanitizeFilename('CON.jpg'), 'file_CON.jpg');
    assert.equal(sanitizeFilename('nul'), 'file_nul');
    assert.equal(sanitizeFilename('photo\u0000.jpg'), 'photo.jpg');
    assert.equal(sanitizeFilename('...'), 'untitled.jpg');
    assert.ok(sanitizeFilename(`${'a'.repeat(300)}.jpg`).length <= 180);
    assert.ok(sanitizeFilename(`${'a'.repeat(300)}.jpg`).endsWith('.jpg'));
});

test('isSafeZipEntryPath blocks Zip Slip traversal, drive letters, backslashes, and resource forks', () => {
    assert.equal(isSafeZipEntryPath('Takeout/Google Photos/Kyoto/IMG_01.jpg'), true);
    assert.equal(isSafeZipEntryPath('../../../etc/cron.d/pwn.jpg'), false);
    assert.equal(isSafeZipEntryPath('album/../../escape.jpg'), false);
    assert.equal(isSafeZipEntryPath('/etc/passwd'), false);
    assert.equal(isSafeZipEntryPath('C:/Windows/win.ini'), false);
    assert.equal(isSafeZipEntryPath('album\\nested.jpg'), false);
    assert.equal(isSafeZipEntryPath('photo.jpg\u0000.png'), false);
    assert.equal(isSafeZipEntryPath('__MACOSX/._IMG_01.jpg'), false);
    assert.equal(isSafeZipEntryPath('Album/._IMG_01.jpg'), false);
});

test('validateDriveFileId blocks injection and allows valid Drive IDs', () => {
    assert.equal(validateDriveFileId('1AbCdEfGhIjKlMnOpQrStUvWxYz_0123'), true);
    assert.equal(validateDriveFileId('../users/me'), false);
    assert.equal(validateDriveFileId('abc12345?alt=media&evil=1'), false);
    assert.equal(validateDriveFileId('short'), false);
    assert.equal(validateDriveFileId('id with spaces 123456'), false);
});

test('validateCloudDownloadUrl blocks SSRF, metadata IPs, non-HTTPS, credentials, and untrusted hosts', () => {
    assert.equal(
        validateCloudDownloadUrl('https://www.googleapis.com/drive/v3/files/123456789?alt=media').valid,
        true,
    );
    assert.equal(
        validateCloudDownloadUrl('https://lh3.googleusercontent.com/d/123456789=s400').valid,
        true,
    );
    // Attack vectors
    assert.equal(validateCloudDownloadUrl('http://www.googleapis.com/drive/v3/files').valid, false);
    assert.equal(validateCloudDownloadUrl('https://169.254.169.254/latest/meta-data/').valid, false);
    assert.equal(validateCloudDownloadUrl('https://127.0.0.1:8080/admin').valid, false);
    assert.equal(validateCloudDownloadUrl('https://localhost/secret').valid, false);
    assert.equal(validateCloudDownloadUrl('https://evil.com/www.googleapis.com/drive').valid, false);
    assert.equal(validateCloudDownloadUrl('https://www.googleapis.com.evil.com/file').valid, false);
    assert.equal(validateCloudDownloadUrl('https://user:pass@www.googleapis.com/drive/v3/files').valid, false);
    assert.equal(validateCloudDownloadUrl('javascript:alert(1)').valid, false);
    assert.equal(validateCloudDownloadUrl('file:///etc/passwd').valid, false);
});

test('validateExternalHref allows only https URLs', () => {
    assert.equal(validateExternalHref('https://photos.google.com/'), 'https://photos.google.com/');
    assert.equal(validateExternalHref('javascript:alert(document.domain)'), null);
    assert.equal(validateExternalHref('data:text/html,<script>alert(1)</script>'), null);
    assert.equal(validateExternalHref('http://insecure.example.com'), null);
});

test('safeJsonParse strips __proto__, constructor, and prototype pollution gadgets', () => {
    const payload = '{"theme":"dark","__proto__":{"polluted":"yes"},"constructor":{"prototype":{"pwned":true}}}';
    const parsed = safeJsonParse<Record<string, unknown>>(payload);
    assert.ok(parsed);
    assert.equal(parsed.theme, 'dark');
    assert.equal(Object.prototype.hasOwnProperty.call(parsed, '__proto__'), false);
    assert.equal(({} as Record<string, unknown>).polluted, undefined);
    assert.equal(({} as Record<string, unknown>).pwned, undefined);
    // Oversized JSON rejected
    assert.equal(safeJsonParse('{"a":"' + 'x'.repeat(200) + '"}', 64), null);
});

test('sniffMediaMagicBytes blocks disguised SVG/HTML/ELF/PE executables and accepts genuine media', () => {
    const enc = new TextEncoder();
    // Disguised XSS SVG renamed to .jpg
    const svgAsJpg = enc.encode('<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"></svg>');
    assert.equal(sniffMediaMagicBytes(svgAsJpg, 'sunset.jpg').safe, false);

    // Disguised HTML renamed to .png
    const htmlAsPng = enc.encode('<!DOCTYPE html><script>alert(1)</script>');
    assert.equal(sniffMediaMagicBytes(htmlAsPng, 'portrait.png').safe, false);

    // Windows PE executable renamed to .jpg
    const peBytes = new Uint8Array([0x4d, 0x5a, 0x90, 0x00, 0x03, 0x00, 0x00, 0x00]);
    assert.equal(sniffMediaMagicBytes(peBytes, 'dropper.jpg').safe, false);

    // Linux ELF executable renamed to .webp
    const elfBytes = new Uint8Array([0x7f, 0x45, 0x4c, 0x46, 0x02, 0x01, 0x01, 0x00]);
    assert.equal(sniffMediaMagicBytes(elfBytes, 'elf.webp').safe, false);

    // Genuine JPEG header with dangerous filename extension still blocked
    const jpegBytes = new Uint8Array([0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46]);
    assert.equal(sniffMediaMagicBytes(jpegBytes, 'polyglot.svg').safe, false);

    // Genuine JPEG, PNG, WebP, MP4 accepted
    const jpegRes = sniffMediaMagicBytes(jpegBytes, 'photo.jpg');
    assert.equal(jpegRes.safe, true);
    assert.equal(jpegRes.detectedMime, 'image/jpeg');

    const pngBytes = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00]);
    assert.equal(sniffMediaMagicBytes(pngBytes, 'photo.png').detectedMime, 'image/png');

    const webpBytes = new Uint8Array([
        0x52, 0x49, 0x46, 0x46, 0x24, 0x00, 0x00, 0x00,
        0x57, 0x45, 0x42, 0x50,
    ]);
    assert.equal(sniffMediaMagicBytes(webpBytes, 'photo.webp').detectedMime, 'image/webp');
});
