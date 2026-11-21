use serde::Deserialize;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::availability::{choose_offer_link, provider_link, tmdb_watch_url, OfferLinkKind};
use crate::db::{catalog, settings};
use crate::domain::OfferOpenResult;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferOpenInput {
    pub title_id: String,
    pub provider_id: String,
    #[serde(default)]
    pub offer_link: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
}

/// Open a streaming offer in the default browser.
///
/// The URL is chosen and validated in Rust. Nothing from the WebView is opened
/// directly, and the opener plugin is not exposed as a WebView command.
#[tauri::command]
pub async fn offer_open(
    input: OfferOpenInput,
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<OfferOpenResult> {
    let kind = OfferLinkKind::parse(input.kind.as_deref())?;
    let provider = provider_link(input.provider_id.trim()).ok_or_else(|| {
        AppError::offer_unavailable("Marquee has no verified browser link for this provider yet.")
    })?;

    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let region = settings.region.clone();

    let title_id = state
        .db
        .run({
            let id = input.title_id.clone();
            move |conn| catalog::find_title_id(conn, &id)
        })
        .await?;

    let provided_link = input
        .offer_link
        .as_deref()
        .map(str::trim)
        .filter(|link| !link.is_empty());

    let (title, stored_link, tmdb_watch) = match title_id {
        Some(title_id) => {
            state
                .db
                .run(move |conn| {
                    let title = catalog::title_display_name(conn, title_id)?;
                    let stored =
                        catalog::stored_offer_link(conn, title_id, provider.slug, &region)?;
                    let tmdb_watch = catalog::tmdb_ref_for_title(conn, title_id)?
                        .map(|(kind, id)| tmdb_watch_url(&region, &kind, id))
                        .transpose()?;
                    Ok((title, stored, tmdb_watch))
                })
                .await?
        }
        None if provided_link.is_some() => (String::new(), None, None),
        None => {
            return Err(AppError::not_found(
                "That title is not in the local catalogue yet.",
            ))
        }
    };

    let resolved = choose_offer_link(
        provider,
        &title,
        &settings.region,
        provided_link,
        stored_link.as_deref(),
        tmdb_watch.as_deref(),
        kind,
    )?;

    app.opener()
        .open_url(resolved.url.clone(), None::<&str>)
        .map_err(|_| AppError::opener_error("Your default browser could not be opened."))?;

    tracing::info!(
        provider = provider.slug,
        kind = resolved.kind.as_str(),
        host = %resolved.display_host,
        "opened an offer link"
    );

    Ok(OfferOpenResult {
        url: resolved.url,
        display_host: resolved.display_host,
        provider: provider.slug.to_string(),
        provider_name: resolved.provider_name.to_string(),
        kind: resolved.kind.as_str().to_string(),
    })
}
