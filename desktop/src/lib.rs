use http::{Method, StatusCode, Uri};
use percent_encoding::percent_decode_str;
use std::path::{Component, Path};

/// Resolve the original Electron protocol's method, host and encoded path
/// before touching the filesystem. The query belongs to the game, not its filename.
pub fn asset_path(method: &Method, uri: &Uri) -> Result<String, StatusCode> {
    if uri.scheme_str() != Some("showdown")
        || uri.authority().map(|a| a.as_str()) != Some("game")
        || !matches!(*method, Method::GET | Method::HEAD)
    {
        return Err(StatusCode::FORBIDDEN);
    }
    let raw = uri.path().strip_prefix('/').ok_or(StatusCode::NOT_FOUND)?;
    for (i, byte) in raw.bytes().enumerate() {
        if byte == b'%'
            && !raw
                .as_bytes()
                .get(i + 1..i + 3)
                .is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit))
        {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    let path = percent_decode_str(raw)
        .decode_utf8()
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    for part in path.split('/') {
        if part.contains([':', '\\', '\0'])
            || part.ends_with(['.', ' '])
            || !matches!(
                Path::new(part).components().next(),
                Some(Component::Normal(_))
            )
        {
            return Err(StatusCode::NOT_FOUND);
        }
    }
    Ok(path.into_owned())
}
