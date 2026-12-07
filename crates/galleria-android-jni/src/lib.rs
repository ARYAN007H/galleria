//! Safe JNI bridge exposing `galleria_core::develop::DevelopSession` to Kotlin on Android.
//!
//! Security & FFI invariants:
//! - Every exported `extern "system"` symbol is wrapped in `std::panic::catch_unwind` so Rust
//!   panics never unwind across the JNI boundary.
//! - Strict byte-size limits are enforced on all untrusted buffers (images <= 150 MiB, JSON
//!   settings <= 1 MiB, XMP sidecars <= 512 KiB).
//! - Errors are surfaced cleanly as Kotlin/Java `RuntimeException` messages without leaking
//!   memory or corrupting session state.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::OnceLock;

use galleria_core::develop::{
    DevelopSession, ExportFormatOptions, BINARY_FRAME_MAGIC, MAX_INPUT_IMAGE_BYTES, MAX_XMP_BYTES,
    MOBILE_PROXY_EDGE,
};
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jboolean, jbyteArray, jint, jlong, jstring, JNI_TRUE};
use jni::JNIEnv;

const MAX_SETTINGS_JSON_BYTES: usize = 1024 * 1024;
const MAX_SOURCE_KEY_BYTES: usize = 2048;
const MAX_MOBILE_INPUT_BYTES: usize = 100 * 1024 * 1024;

static SESSION: OnceLock<DevelopSession> = OnceLock::new();

fn session() -> &'static DevelopSession {
    SESSION.get_or_init(DevelopSession::default)
}

fn throw_runtime(env: &mut JNIEnv, msg: &str) {
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    let _ = env.throw_new("java/lang/RuntimeException", msg);
}

fn read_jstring_bounded(
    env: &mut JNIEnv,
    input: &JString,
    max_bytes: usize,
    label: &str,
) -> Result<String, String> {
    if input.is_null() {
        return Err(format!("{label} must not be null"));
    }
    let jstr = env
        .get_string(input)
        .map_err(|e| format!("Failed to read {label}: {e}"))?;
    let s: String = jstr.into();
    if s.len() > max_bytes {
        return Err(format!("{label} exceeds maximum allowed size"));
    }
    Ok(s)
}

fn read_byte_array_bounded(
    env: &JNIEnv,
    arr: &JByteArray,
    max_bytes: usize,
    label: &str,
) -> Result<Vec<u8>, String> {
    if arr.is_null() {
        return Err(format!("{label} must not be null"));
    }
    let len = env
        .get_array_length(arr)
        .map_err(|e| format!("Failed to inspect {label} length: {e}"))?;
    if len <= 0 || (len as usize) > max_bytes {
        return Err(format!(
            "{label} size {len} is outside allowed bounds (1..={max_bytes})"
        ));
    }
    env.convert_byte_array(arr)
        .map_err(|e| format!("Failed to copy {label}: {e}"))
}

#[no_mangle]
pub extern "system" fn Java_com_galleria_android_engine_NativeLightCraftBridge_nativeEngineVersion<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    let result = catch_unwind(AssertUnwindSafe(|| {
        env.new_string("lightcraft-0.22.0-android")
    }));
    match result {
        Ok(Ok(s)) => s.into_raw(),
        _ => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_galleria_android_engine_NativeLightCraftBridge_nativeNextTicket<
    'local,
>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jlong {
    match catch_unwind(AssertUnwindSafe(|| session().next_ticket() as jlong)) {
        Ok(v) => v,
        Err(_) => 0,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_galleria_android_engine_NativeLightCraftBridge_nativeLoadBytes<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    source_key: JString<'local>,
    image_bytes: JByteArray<'local>,
    max_edge: jint,
) -> jstring {
    let outcome = catch_unwind(AssertUnwindSafe(|| -> Result<String, String> {
        let key = read_jstring_bounded(&mut env, &source_key, MAX_SOURCE_KEY_BYTES, "sourceKey")?;
        let cap = MAX_INPUT_IMAGE_BYTES.min(MAX_MOBILE_INPUT_BYTES);
        let bytes = read_byte_array_bounded(&env, &image_bytes, cap, "imageBytes")?;
        let edge = if max_edge > 0 {
            (max_edge as usize).clamp(256, 2560)
        } else {
            MOBILE_PROXY_EDGE
        };
        let meta = session().load_source_bytes(&key, &bytes, edge)?;
        serde_json::to_string(&meta).map_err(|e| format!("Failed to serialize metadata: {e}"))
    }));

    match outcome {
        Ok(Ok(json)) => match env.new_string(json) {
            Ok(s) => s.into_raw(),
            Err(e) => {
                throw_runtime(&mut env, &format!("JNI string alloc error: {e}"));
                std::ptr::null_mut()
            }
        },
        Ok(Err(msg)) => {
            throw_runtime(&mut env, &msg);
            std::ptr::null_mut()
        }
        Err(_) => {
            throw_runtime(&mut env, "Native panic while decoding image");
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_galleria_android_engine_NativeLightCraftBridge_nativeUnload<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) {
    let outcome = catch_unwind(AssertUnwindSafe(|| session().unload_source()));
    if let Ok(Err(msg)) = outcome {
        throw_runtime(&mut env, &msg);
    }
}

/// Renders a preview from the currently loaded proxy and packs:
/// `[0..4] = "GLRF"`, `[4..8] = width u32 LE`, `[8..12] = height u32 LE`,
/// `[12..16] = histJsonLen u32 LE`, `[16..16+histLen] = histogram UTF-8 JSON`,
/// `[16+histLen..] = raw RGBA8 pixel bytes`.
#[no_mangle]
pub extern "system" fn Java_com_galleria_android_engine_NativeLightCraftBridge_nativeRenderPreview<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    ticket: jlong,
    settings_json: JString<'local>,
    draft: jboolean,
    max_preview_edge: jint,
    apply_crop: jboolean,
) -> jbyteArray {
    let outcome = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, String> {
        let raw_json = read_jstring_bounded(
            &mut env,
            &settings_json,
            MAX_SETTINGS_JSON_BYTES,
            "settingsJson",
        )?;
        let parsed: serde_json::Value = serde_json::from_str(&raw_json)
            .map_err(|e| format!("Invalid settings JSON: {e}"))?;
        let edge = (max_preview_edge.max(64) as usize).min(4096);
        let (w, h, rgba, hist) = session().render_preview_rgba_for_loaded(
            ticket.max(0) as u64,
            &parsed,
            draft == JNI_TRUE,
            edge,
            apply_crop == JNI_TRUE,
        )?;
        if w == 0 || h == 0 {
            return Ok(Vec::new());
        }
        let hist_bytes = serde_json::to_vec(&hist).unwrap_or_default();
        let mut packet = Vec::with_capacity(16 + hist_bytes.len() + rgba.len());
        packet.extend_from_slice(&BINARY_FRAME_MAGIC);
        packet.extend_from_slice(&(w as u32).to_le_bytes());
        packet.extend_from_slice(&(h as u32).to_le_bytes());
        packet.extend_from_slice(&(hist_bytes.len() as u32).to_le_bytes());
        packet.extend_from_slice(&hist_bytes);
        packet.extend_from_slice(&rgba);
        Ok(packet)
    }));

    match outcome {
        Ok(Ok(packet)) => match env.byte_array_from_slice(&packet) {
            Ok(arr) => arr.into_raw(),
            Err(e) => {
                throw_runtime(&mut env, &format!("JNI preview alloc error: {e}"));
                std::ptr::null_mut()
            }
        },
        Ok(Err(msg)) => {
            throw_runtime(&mut env, &msg);
            std::ptr::null_mut()
        }
        Err(_) => {
            throw_runtime(&mut env, "Native panic while rendering preview");
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_galleria_android_engine_NativeLightCraftBridge_nativeAutoEnhance<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    settings_json: JString<'local>,
) -> jstring {
    let outcome = catch_unwind(AssertUnwindSafe(|| -> Result<String, String> {
        let raw_json = read_jstring_bounded(
            &mut env,
            &settings_json,
            MAX_SETTINGS_JSON_BYTES,
            "settingsJson",
        )?;
        let parsed: serde_json::Value = serde_json::from_str(&raw_json)
            .map_err(|e| format!("Invalid settings JSON: {e}"))?;
        let patch = session().auto_enhance_loaded(&parsed)?;
        serde_json::to_string(&patch).map_err(|e| format!("Serialize auto patch failed: {e}"))
    }));

    match outcome {
        Ok(Ok(json)) => match env.new_string(json) {
            Ok(s) => s.into_raw(),
            Err(e) => {
                throw_runtime(&mut env, &format!("JNI string alloc error: {e}"));
                std::ptr::null_mut()
            }
        },
        Ok(Err(msg)) => {
            throw_runtime(&mut env, &msg);
            std::ptr::null_mut()
        }
        Err(_) => {
            throw_runtime(&mut env, "Native panic during auto enhance");
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_galleria_android_engine_NativeLightCraftBridge_nativeExportBytes<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    source_bytes: JByteArray<'local>,
    settings_json: JString<'local>,
    options_json: JString<'local>,
) -> jbyteArray {
    let outcome = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, String> {
        let cap = MAX_INPUT_IMAGE_BYTES.min(MAX_MOBILE_INPUT_BYTES);
        let bytes = read_byte_array_bounded(&env, &source_bytes, cap, "sourceBytes")?;
        let raw_settings = read_jstring_bounded(
            &mut env,
            &settings_json,
            MAX_SETTINGS_JSON_BYTES,
            "settingsJson",
        )?;
        let raw_opts =
            read_jstring_bounded(&mut env, &options_json, 16 * 1024, "optionsJson")?;
        let settings: serde_json::Value = serde_json::from_str(&raw_settings)
            .map_err(|e| format!("Invalid settings JSON: {e}"))?;
        let options: ExportFormatOptions = serde_json::from_str(&raw_opts)
            .map_err(|e| format!("Invalid export options JSON: {e}"))?;
        session().export_bytes(&bytes, &settings, &options)
    }));

    match outcome {
        Ok(Ok(encoded)) => match env.byte_array_from_slice(&encoded) {
            Ok(arr) => arr.into_raw(),
            Err(e) => {
                throw_runtime(&mut env, &format!("JNI export alloc error: {e}"));
                std::ptr::null_mut()
            }
        },
        Ok(Err(msg)) => {
            throw_runtime(&mut env, &msg);
            std::ptr::null_mut()
        }
        Err(_) => {
            throw_runtime(&mut env, "Native panic during export");
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_galleria_android_engine_NativeLightCraftBridge_nativeSerializeXmp<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    settings_json: JString<'local>,
) -> jstring {
    let outcome = catch_unwind(AssertUnwindSafe(|| -> Result<String, String> {
        let raw_settings = read_jstring_bounded(
            &mut env,
            &settings_json,
            MAX_SETTINGS_JSON_BYTES,
            "settingsJson",
        )?;
        let settings: serde_json::Value = serde_json::from_str(&raw_settings)
            .map_err(|e| format!("Invalid settings JSON: {e}"))?;
        session().serialize_xmp_sidecar(&settings)
    }));

    match outcome {
        Ok(Ok(xmp)) => match env.new_string(xmp) {
            Ok(s) => s.into_raw(),
            Err(e) => {
                throw_runtime(&mut env, &format!("JNI string alloc error: {e}"));
                std::ptr::null_mut()
            }
        },
        Ok(Err(msg)) => {
            throw_runtime(&mut env, &msg);
            std::ptr::null_mut()
        }
        Err(_) => {
            throw_runtime(&mut env, "Native panic while serializing XMP");
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_galleria_android_engine_NativeLightCraftBridge_nativeParseXmp<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    xmp_content: JString<'local>,
) -> jstring {
    let outcome = catch_unwind(AssertUnwindSafe(|| -> Result<String, String> {
        let xmp = read_jstring_bounded(&mut env, &xmp_content, MAX_XMP_BYTES, "xmpContent")?;
        let parsed = session().parse_xmp_sidecar(&xmp)?;
        serde_json::to_string(&parsed).map_err(|e| format!("Serialize XMP JSON failed: {e}"))
    }));

    match outcome {
        Ok(Ok(json)) => match env.new_string(json) {
            Ok(s) => s.into_raw(),
            Err(e) => {
                throw_runtime(&mut env, &format!("JNI string alloc error: {e}"));
                std::ptr::null_mut()
            }
        },
        Ok(Err(msg)) => {
            throw_runtime(&mut env, &msg);
            std::ptr::null_mut()
        }
        Err(_) => {
            throw_runtime(&mut env, "Native panic while parsing XMP");
            std::ptr::null_mut()
        }
    }
}
