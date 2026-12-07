//! Receipt / photo uploads with per-use access control
//! (收据仅让本人、收款者与获授权财务查看).

use axum::{
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::Response,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::io::AsyncReadExt;

use crate::auth::CurrentUser;
use crate::error::{bad, forbidden, not_found, too_many_requests, AppError, AppResult};
use crate::i18n::ErrorKey;
use crate::perms::{Act, Page};
use crate::state::AppState;
use crate::util::{audit, in_hours, now};

pub fn router() -> Router<AppState> {
    Router::new()
        // Uploads are the one route allowed a large body; every other API request is
        // capped at `crate::MAX_JSON_BODY` by the app-wide limit.
        .route(
            "/files",
            post(upload).layer(DefaultBodyLimit::max(MAX_BYTES + 1024 * 1024)),
        )
        .route("/files/{id}", get(download))
        .route("/files/{id}/extract-ref", post(extract_ref))
}

const MAX_BYTES: usize = 8 * 1024 * 1024;
/// Files one active member may upload in 24 hours.
pub const MAX_UPLOADS_PER_DAY: i64 = 100;
/// Unapproved `pending` accounts are restricted to a small image quota for profile avatars.
pub const MAX_PENDING_UPLOADS_PER_DAY: i64 = 5;

fn max_user_storage_bytes() -> i64 {
    std::env::var("MAX_USER_STORAGE_BYTES")
        .ok()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|&v| v > 0)
        .unwrap_or(100 * 1024 * 1024)
}

fn max_total_storage_bytes() -> i64 {
    std::env::var("MAX_TOTAL_STORAGE_BYTES")
        .ok()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|&v| v > 0)
        .unwrap_or(5 * 1024 * 1024 * 1024)
}

/// Identify allowed file types by magic bytes.
pub fn sniff(b: &[u8]) -> Option<(&'static str, &'static str)> {
    graceride_core::media::sniff_media_mime(b)
}

/// Validate and resolve a stored upload filename strictly inside `upload_dir` without symlinks (sync).
pub fn safe_upload_path(
    upload_dir: &std::path::Path,
    stored_name: &str,
) -> anyhow::Result<std::path::PathBuf> {
    if stored_name.is_empty()
        || !stored_name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    {
        anyhow::bail!("invalid stored upload filename");
    }
    let mut comps = std::path::Path::new(stored_name).components();
    match (comps.next(), comps.next()) {
        (Some(std::path::Component::Normal(_)), None) => {}
        _ => anyhow::bail!("non-local upload path component"),
    }
    let candidate = upload_dir.join(stored_name);
    if let Ok(meta) = std::fs::symlink_metadata(&candidate) {
        if meta.file_type().is_symlink() {
            anyhow::bail!("refusing symlink in upload directory");
        }
    }
    Ok(candidate)
}

/// Async variant of [`safe_upload_path`] using `tokio::fs::symlink_metadata` so async workers never block.
pub async fn safe_upload_path_async(
    upload_dir: &std::path::Path,
    stored_name: &str,
) -> anyhow::Result<std::path::PathBuf> {
    if stored_name.is_empty()
        || !stored_name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    {
        anyhow::bail!("invalid stored upload filename");
    }
    let mut comps = std::path::Path::new(stored_name).components();
    match (comps.next(), comps.next()) {
        (Some(std::path::Component::Normal(_)), None) => {}
        _ => anyhow::bail!("non-local upload path component"),
    }
    let candidate = upload_dir.join(stored_name);
    if let Ok(meta) = tokio::fs::symlink_metadata(&candidate).await {
        if meta.file_type().is_symlink() {
            anyhow::bail!("refusing symlink in upload directory");
        }
    }
    Ok(candidate)
}

fn media_semaphore() -> &'static tokio::sync::Semaphore {
    static SEM: std::sync::OnceLock<tokio::sync::Semaphore> = std::sync::OnceLock::new();
    SEM.get_or_init(|| tokio::sync::Semaphore::new(2))
}

async fn strip_and_verify_image(
    mime: &'static str,
    data: Bytes,
    check_residual_markers: bool,
) -> Result<Vec<u8>, ()> {
    let Ok(_permit) = media_semaphore().acquire().await else {
        return Err(());
    };
    tokio::task::spawn_blocking(move || {
        let stripped = match mime {
            "image/jpeg" => strip_jpeg_metadata_strict(&data),
            "image/png" => strip_png_metadata_strict(&data),
            "image/webp" => strip_webp_metadata_strict(&data),
            _ => return Err(()),
        }?;
        let out = stripped.unwrap_or_else(|| data.to_vec());
        if check_residual_markers {
            let recheck = match mime {
                "image/jpeg" => strip_jpeg_metadata_strict(&out),
                "image/png" => strip_png_metadata_strict(&out),
                "image/webp" => strip_webp_metadata_strict(&out),
                _ => return Err(()),
            };
            if !matches!(recheck, Ok(None)) || contains_metadata_markers(mime, &out) {
                return Err(());
            }
        }
        Ok(out)
    })
    .await
    .map_err(|_| ())?
}

/// A JPEG without APP1 (Exif/XMP), APP2 (MPF/extended ICC), APP13 (IPTC), COM comments, or
/// trailing post-EOI bytes (e.g. embedded secondary Motion Photo / MPF images).
/// Returns `Ok(None)` when the image is clean, `Ok(Some(clean))` when metadata was stripped,
/// and `Err(())` when the buffer is not valid JPEG framing.
#[allow(clippy::result_unit_err)]
pub fn strip_jpeg_metadata_strict(data: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    graceride_core::media::strip_jpeg_metadata_strict(data)
}

/// Legacy convenience wrapper returning `Some(clean)` when JPEG metadata was stripped and `None`
/// when the input is already clean or invalid. Callers that must fail closed use `strip_jpeg_metadata_strict`.
pub fn strip_jpeg_metadata(data: &[u8]) -> Option<Vec<u8>> {
    graceride_core::media::strip_jpeg_metadata(data)
}

/// Strip PNG ancillary text/metadata chunks (`eXIf`, `tEXt`, `zTXt`, `iTXt`).
/// Returns `Err(())` when the buffer lacks valid PNG chunk framing, or `Ok(None)` if clean.
#[allow(clippy::result_unit_err)]
pub fn strip_png_metadata_strict(data: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    graceride_core::media::strip_png_metadata_strict(data)
}

/// Legacy convenience wrapper returning `Some(clean)` when PNG metadata was stripped and `None`
/// when the input is already clean or invalid. Callers that must fail closed use `strip_png_metadata_strict`.
pub fn strip_png_metadata(data: &[u8]) -> Option<Vec<u8>> {
    graceride_core::media::strip_png_metadata(data)
}

/// Strip WebP `EXIF` and `XMP ` RIFF chunks and clear matching `VP8X` feature bits.
/// Returns `Err(())` when not valid RIFF/WEBP, or `Ok(None)` when no metadata chunks exist.
#[allow(clippy::result_unit_err)]
pub fn strip_webp_metadata_strict(data: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    graceride_core::media::strip_webp_metadata_strict(data)
}

/// Legacy convenience wrapper returning `Some(clean)` when WebP metadata was stripped and `None`
/// when the input is already clean or invalid. Callers that must fail closed use `strip_webp_metadata_strict`.
pub fn strip_webp_metadata(data: &[u8]) -> Option<Vec<u8>> {
    graceride_core::media::strip_webp_metadata(data)
}

fn contains_metadata_markers(mime: &str, data: &[u8]) -> bool {
    const COMMON_PATTERNS: &[&[u8]] = &[
        b"Exif\0\0",
        b"Exif\0",
        b"http://ns.adobe.com/xap",
        b"eXIf",
        b"XMP ",
        b"XMP DataXMP",
    ];
    if COMMON_PATTERNS
        .iter()
        .any(|pat| data.windows(pat.len()).any(|w| w == *pat))
    {
        return true;
    }
    match mime {
        "image/png" => [b"tEXt".as_slice(), b"zTXt".as_slice(), b"iTXt".as_slice()]
            .iter()
            .any(|pat| data.windows(pat.len()).any(|w| w == *pat)),
        "image/gif" => data.windows(2).any(|w| w == [0x21, 0xFE]),
        "image/heic" => data.windows(4).any(|w| w == b"Exif"),
        _ => false,
    }
}

async fn upload(
    State(st): State<AppState>,
    u: CurrentUser,
    mut mp: Multipart,
) -> AppResult<Json<Value>> {
    let max_uploads = if u.status == "pending" {
        MAX_PENDING_UPLOADS_PER_DAY
    } else {
        MAX_UPLOADS_PER_DAY
    };
    let (today,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM files WHERE owner_id=$1 AND created_at >= $2")
            .bind(u.id)
            .bind(in_hours(-24))
            .fetch_one(&st.db)
            .await?;
    if today >= max_uploads {
        return Err(too_many_requests(u.lang, ErrorKey::UploadQuotaReached));
    }
    while let Some(field) = mp
        .next_field()
        .await
        .map_err(|_| bad(u.lang, ErrorKey::UploadFailed))?
    {
        if field.name() != Some("file") {
            continue;
        }
        let original = field.file_name().unwrap_or("upload").to_string();
        let data = field
            .bytes()
            .await
            .map_err(|_| bad(u.lang, ErrorKey::UploadFailed))?;
        if data.len() > MAX_BYTES {
            return Err(bad(u.lang, ErrorKey::FileTooLarge));
        }
        // Trust the bytes, not the browser-supplied Content-Type.
        let (mime, ext) = sniff(&data).ok_or_else(|| bad(u.lang, ErrorKey::InvalidFileType))?;
        if u.status == "pending" && !mime.starts_with("image/") {
            return Err(bad(u.lang, ErrorKey::InvalidFileType));
        }
        // Strip EXIF/XMP/IPTC/text metadata across JPEG, PNG, and WebP in blocking pool
        // (bounded by `MEDIA_SEM` to cap peak RAM); fail closed on invalid/unstripped images.
        let owned_payload: Option<Vec<u8>> = if mime.starts_with("image/") {
            Some(
                strip_and_verify_image(mime, data.clone(), true)
                    .await
                    .map_err(|()| bad(u.lang, ErrorKey::InvalidFileType))?,
            )
        } else {
            None
        };
        let payload: &[u8] = owned_payload.as_deref().unwrap_or(&data);
        let (user_bytes, total_bytes): (i64, i64) = sqlx::query_as(
            "SELECT COALESCE(SUM(size) FILTER (WHERE owner_id = $1), 0)::BIGINT,
                    COALESCE(SUM(size), 0)::BIGINT
             FROM files",
        )
        .bind(u.id)
        .fetch_one(&st.db)
        .await?;
        let next_size = payload.len() as i64;
        if user_bytes.saturating_add(next_size) > max_user_storage_bytes()
            || total_bytes.saturating_add(next_size) > max_total_storage_bytes()
        {
            return Err(bad(u.lang, ErrorKey::FileTooLarge));
        }

        let mime = mime.to_string();
        let stored = format!("{}.{}", uuid::Uuid::new_v4(), ext);
        st.storage
            .put(&stored, payload)
            .await
            .map_err(AppError::Other)?;
        let inserted: Result<(i64,), sqlx::Error> = sqlx::query_as(
            "INSERT INTO files (owner_id, stored_name, mime, original_name, size, created_at) VALUES ($1,$2,$3,$4,$5,$6) RETURNING id",
        )
        .bind(u.id)
        .bind(&stored)
        .bind(&mime)
        .bind(original.chars().take(120).collect::<String>())
        .bind(payload.len() as i64)
        .bind(now())
        .fetch_one(&st.db)
        .await;
        let (id,) = match inserted {
            Ok(row) => row,
            Err(e) => {
                let _ = st.storage.delete(&stored).await;
                return Err(e.into());
            }
        };
        audit(
            &st.db,
            Some(u.id),
            "file.upload",
            "file",
            Some(id),
            format!("{mime}, {} bytes", payload.len()),
        )
        .await;
        return Ok(Json(json!({ "id": id, "mime": mime, "name": original })));
    }
    Err(bad(u.lang, ErrorKey::NoFileReceived))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FileAccess {
    Denied,
    Private,
    CacheableMedia,
}

type FileMeta = (String, String, String, i64);

async fn load_file_and_access(
    st: &AppState,
    u: &CurrentUser,
    file_id: i64,
) -> AppResult<(FileAccess, Option<FileMeta>)> {
    let row: Option<(i64, String, String, String, i64)> = sqlx::query_as(
        "SELECT owner_id, stored_name, mime, original_name, size FROM files WHERE id=$1",
    )
    .bind(file_id)
    .fetch_optional(&st.db)
    .await?;
    let Some((owner, stored_name, mime, original_name, size)) = row else {
        return Err(forbidden(u.lang, ErrorKey::CannotViewFile));
    };
    let meta = Some((stored_name, mime, original_name, size));
    // Pending (unapproved) accounts can only access files they uploaded themselves.
    if u.status != "active" {
        return Ok((
            if owner == u.id {
                FileAccess::Private
            } else {
                FileAccess::Denied
            },
            meta,
        ));
    }
    // Public/cacheable media: profile photos, pickup-area photos, guide screenshots, and event cover photos.
    let needle = json!([{"image_file_id": file_id}]).to_string();
    let (is_public_media, events): (bool, Vec<i64>) = sqlx::query_as(
        "SELECT
            (EXISTS (SELECT 1 FROM users WHERE photo_file_id = $1)
             OR EXISTS (SELECT 1 FROM area_photos WHERE file_id = $1)
             OR ($2 AND EXISTS (
                 SELECT 1 FROM guide_workflows
                 WHERE steps @> $3::jsonb AND ($4 OR published) AND ($5 OR audience = 'member')
             ))),
            COALESCE(ARRAY(SELECT id FROM events WHERE photo_file_id = $1), '{}'::BIGINT[])",
    )
    .bind(file_id)
    .bind(u.can(Page::Help, Act::View))
    .bind(needle)
    .bind(u.can(Page::AdminHelp, Act::Update))
    .bind(crate::routes::community::any_admin_page(u))
    .fetch_one(&st.db)
    .await?;
    if is_public_media {
        return Ok((FileAccess::CacheableMedia, meta));
    }
    for ev in events {
        if crate::routes::events::can_see_event(st, u, ev).await? {
            return Ok((FileAccess::CacheableMedia, meta));
        }
    }
    if owner == u.id {
        return Ok((FileAccess::Private, meta));
    }
    let bills = u.can(Page::AdminBills, Act::View);
    let has_private_access: bool = sqlx::query_scalar(
        "SELECT
            ($2 AND EXISTS (SELECT 1 FROM settlement_items WHERE receipt_file_id = $1))
         OR EXISTS (
             SELECT 1 FROM settlement_items si
             JOIN settlements s ON s.id = si.settlement_id
             JOIN settlement_shares sh ON sh.settlement_id = s.id
             WHERE si.receipt_file_id = $1 AND sh.user_id = $3 AND s.status <> 'draft'
         )
         OR EXISTS (
             SELECT 1 FROM settlement_shares sh JOIN settlements s ON s.id = sh.settlement_id
             WHERE sh.proof_file_id = $1 AND (s.created_by = $3 OR $2)
         )
         OR EXISTS (
             SELECT 1 FROM settlements s LEFT JOIN settlement_shares sh ON sh.settlement_id = s.id
             WHERE s.payee_qr_file_id = $1 AND ((sh.user_id = $3 AND s.status <> 'draft') OR $2)
         )
         OR EXISTS (
             SELECT 1 FROM help_replies r JOIN help_tickets t ON t.id = r.ticket_id
             WHERE r.file_id = $1 AND (t.user_id = $3 OR $4)
         )
         OR EXISTS (
             SELECT 1 FROM settlement_revisions sr
             JOIN settlements s ON s.id = sr.settlement_id
             WHERE (
                 sr.snapshot @> jsonb_build_object('payee_qr_file_id', $1)
                 OR sr.snapshot->'items' @> jsonb_build_array(jsonb_build_object('receipt_file_id', $1))
                 OR sr.snapshot->'shares' @> jsonb_build_array(jsonb_build_object('proof_file_id', $1))
             )
             AND ($2 OR s.created_by = $3)
         )
         OR EXISTS (
             SELECT 1 FROM reimbursements
             WHERE (
                 (receipt_file_id = $1 AND (user_id = $3 OR $5 OR ($6 AND status IN ('approved', 'paid'))))
                 OR
                 (paid_proof_file_id = $1 AND (user_id = $3 OR ($6 AND status IN ('approved', 'paid'))))
             )
         )",
    )
    .bind(file_id)
    .bind(bills)
    .bind(u.id)
    .bind(u.can(Page::AdminHelp, Act::View))
    .bind(u.can(Page::AdminReimbReview, Act::View))
    .bind(u.can(Page::AdminReimbPay, Act::View))
    .fetch_one(&st.db)
    .await?;
    Ok((
        if has_private_access {
            FileAccess::Private
        } else {
            FileAccess::Denied
        },
        meta,
    ))
}

pub async fn can_access_file(st: &AppState, u: &CurrentUser, file_id: i64) -> AppResult<bool> {
    Ok(load_file_and_access(st, u, file_id).await?.0 != FileAccess::Denied)
}

fn etag_matches(headers: &HeaderMap, etag: &str) -> bool {
    let Some(raw) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    else {
        return false;
    };
    raw.split(',')
        .map(str::trim)
        .any(|tag| tag == "*" || tag == etag || tag.strip_prefix("W/") == Some(etag))
}

#[derive(Deserialize, Default)]
struct DownloadQuery {
    thumb: Option<String>,
}

async fn download(
    State(st): State<AppState>,
    u: CurrentUser,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<DownloadQuery>,
) -> AppResult<Response> {
    let (access, meta) = load_file_and_access(&st, &u, id).await?;
    let Some((stored, mime, name, size)) = meta.filter(|_| access != FileAccess::Denied) else {
        return Err(forbidden(u.lang, ErrorKey::CannotViewFile));
    };
    let want_thumb = q
        .thumb
        .as_deref()
        .is_some_and(|v| matches!(v.trim(), "1" | "true"));
    let is_thumb = want_thumb && matches!(mime.as_str(), "image/jpeg" | "image/png" | "image/webp");
    let etag = if is_thumb {
        format!("\"{stored}-thumb-{size}\"")
    } else {
        format!("\"{stored}-{size}\"")
    };
    let cache_control = match (access, is_thumb) {
        (FileAccess::CacheableMedia, true) => "private, max-age=31536000, immutable",
        (FileAccess::CacheableMedia, false) => "private, no-cache",
        _ => "private, no-store",
    };
    if access == FileAccess::CacheableMedia && etag_matches(&headers, &etag) {
        return Response::builder()
            .status(StatusCode::NOT_MODIFIED)
            .header(header::ETAG, &etag)
            .header(header::CACHE_CONTROL, cache_control)
            .header("X-Content-Type-Options", "nosniff")
            .header(
                "Content-Security-Policy",
                "default-src 'none'; img-src 'self'; frame-ancestors 'none'; sandbox",
            )
            .body(Body::empty())
            .map_err(|e| AppError::Other(anyhow::anyhow!(e)));
    }
    let mut file = if is_thumb {
        if !st.storage.exists_thumb(&stored).await.unwrap_or(false) {
            let orig = st
                .storage
                .read_bytes(&stored)
                .await
                .map_err(|_| not_found(u.lang))?;
            let static_mime: &'static str = match mime.as_str() {
                "image/jpeg" => "image/jpeg",
                "image/png" => "image/png",
                "image/webp" => "image/webp",
                _ => "application/octet-stream",
            };
            let clean = if static_mime != "application/octet-stream" {
                let Ok(_permit) = media_semaphore().acquire().await else {
                    return Err(not_found(u.lang));
                };
                tokio::task::spawn_blocking(move || {
                    let stripped = match static_mime {
                        "image/jpeg" => strip_jpeg_metadata_strict(&orig),
                        "image/png" => strip_png_metadata_strict(&orig),
                        "image/webp" => strip_webp_metadata_strict(&orig),
                        _ => return Err(()),
                    }?;
                    Ok(stripped.unwrap_or(orig))
                })
                .await
                .map_err(|_| not_found(u.lang))?
                .map_err(|()| bad(u.lang, ErrorKey::InvalidFileType))?
            } else {
                orig
            };
            st.storage
                .put_thumb(&stored, &clean)
                .await
                .map_err(AppError::Other)?;
        }
        st.storage
            .open_thumb(&stored)
            .await
            .map_err(|_| not_found(u.lang))?
    } else {
        st.storage
            .open(&stored)
            .await
            .map_err(|_| not_found(u.lang))?
    };
    let content_len = file
        .metadata()
        .await
        .map(|m| m.len())
        .unwrap_or_else(|_| size.max(0) as u64);
    let stream = async_stream::stream! {
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match file.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => yield Ok::<Bytes, std::io::Error>(Bytes::copy_from_slice(&buf[..n])),
                Err(e) => {
                    yield Err(e);
                    break;
                }
            }
        }
    };
    let safe_name: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let safe_name = if safe_name.is_empty() {
        "file".to_string()
    } else {
        safe_name
    };
    // Images render inline (receipt previews). PDFs are downloaded rather than rendered
    // on our origin, and every file response is sandboxed so it can never run script.
    let disposition = if mime.starts_with("image/") {
        "inline"
    } else {
        "attachment"
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_LENGTH, content_len.to_string())
        .header(header::ETAG, &etag)
        .header(header::CACHE_CONTROL, cache_control)
        .header("X-Content-Type-Options", "nosniff")
        .header(
            "Content-Security-Policy",
            "default-src 'none'; img-src 'self'; frame-ancestors 'none'; sandbox",
        )
        .header(
            header::CONTENT_DISPOSITION,
            format!("{disposition}; filename=\"{safe_name}\""),
        )
        .body(Body::from_stream(stream))
        .map_err(|e| AppError::Other(anyhow::anyhow!(e)))
}

#[derive(Deserialize)]
struct ExtractRefIn {
    text: Option<String>,
}

pub fn extract_receipt_ref(
    data: &[u8],
    original_name: &str,
    extra_text: Option<&str>,
) -> Vec<String> {
    graceride_core::receipt::extract_receipt_ref(data, original_name, extra_text)
}

async fn extract_ref(
    State(st): State<AppState>,
    u: CurrentUser,
    Path(id): Path<i64>,
    body: Bytes,
) -> AppResult<Json<Value>> {
    use tokio::io::AsyncReadExt;

    let file_row: Option<(i64, String, String)> =
        sqlx::query_as("SELECT owner_id, stored_name, original_name FROM files WHERE id=$1")
            .bind(id)
            .fetch_optional(&st.db)
            .await?;
    let Some((owner_id, stored, name)) = file_row else {
        return Err(forbidden(u.lang, ErrorKey::CannotViewFile));
    };
    if u.status != "active" && owner_id != u.id {
        return Err(forbidden(u.lang, ErrorKey::CannotViewFile));
    }

    let mut allowed = owner_id == u.id;
    if !allowed
        && (u.can(Page::AdminBills, Act::View)
            || u.can(Page::AdminReimbReview, Act::View)
            || u.can(Page::AdminReimbPay, Act::View))
        && can_access_file(&st, &u, id).await?
    {
        let finance_doc: i64 = sqlx::query_scalar(
            "SELECT (SELECT COUNT(*) FROM reimbursements WHERE receipt_file_id=$1 OR paid_proof_file_id=$1)
                  + (SELECT COUNT(*) FROM settlement_items WHERE receipt_file_id=$1)
                  + (SELECT COUNT(*) FROM settlement_shares WHERE proof_file_id=$1)",
        )
        .bind(id)
        .fetch_one(&st.db)
        .await?;
        allowed = finance_doc > 0;
    }
    if !allowed {
        let organizer_doc: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM settlement_shares sh JOIN settlements s ON s.id=sh.settlement_id
             WHERE sh.proof_file_id=$1 AND s.created_by=$2",
        )
        .bind(id)
        .bind(u.id)
        .fetch_one(&st.db)
        .await?;
        allowed = organizer_doc > 0;
    }
    if !allowed {
        return Err(forbidden(u.lang, ErrorKey::CannotViewFile));
    }

    let extra = serde_json::from_slice::<ExtractRefIn>(&body)
        .ok()
        .and_then(|v| v.text);
    let mut data = Vec::new();
    if let Ok(f) = st.storage.open(&stored).await {
        let _ = f.take(512 * 1024).read_to_end(&mut data).await;
    }
    let safe_name: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                ' '
            }
        })
        .collect();
    let _permit = media_semaphore()
        .acquire()
        .await
        .map_err(|e| AppError::Other(anyhow::anyhow!(e)))?;
    let candidates = tokio::task::spawn_blocking(move || {
        extract_receipt_ref(&data, &safe_name, extra.as_deref())
    })
    .await
    .map_err(|e| AppError::Other(anyhow::anyhow!(e)))?;
    let best = candidates.first().cloned().unwrap_or_default();
    Ok(Json(json!({
        "ref": best,
        "candidates": candidates,
    })))
}

#[cfg(test)]
mod tests {
    use super::{strip_jpeg_metadata, strip_jpeg_metadata_strict};

    #[test]
    fn strips_exif_and_keeps_the_image() {
        let app0 = [0xFF, 0xE0, 0x00, 0x04, 0x4A, 0x46];
        let exif = [0xFF, 0xE1, 0x00, 0x06, b'E', b'x', b'i', b'f'];
        let scan = [0xFF, 0xDA, 0x00, 0x02, 0x11, 0x22, 0xFF, 0xD9];
        let mut jpg = vec![0xFF, 0xD8];
        jpg.extend_from_slice(&app0);
        jpg.extend_from_slice(&exif);
        jpg.extend_from_slice(&scan);
        let clean = strip_jpeg_metadata_strict(&jpg)
            .expect("valid jpeg")
            .expect("exif removed");
        let mut want = vec![0xFF, 0xD8];
        want.extend_from_slice(&app0);
        want.extend_from_slice(&scan);
        assert_eq!(clean, want);
        assert_eq!(strip_jpeg_metadata(&jpg), Some(want));
    }

    #[test]
    fn leaves_clean_or_broken_files_alone() {
        let clean = [0xFF, 0xD8, 0xFF, 0xDA, 0x00, 0x02, 0xFF, 0xD9];
        assert_eq!(strip_jpeg_metadata_strict(&clean), Ok(None));
        assert_eq!(
            strip_jpeg_metadata_strict(&[0xFF, 0xD8, 0xFF, 0xE1, 0xFF]),
            Err(())
        );
        assert_eq!(strip_jpeg_metadata_strict(b"\x89PNG"), Err(()));
        assert_eq!(strip_jpeg_metadata(b"\x89PNG"), None);
    }
}
