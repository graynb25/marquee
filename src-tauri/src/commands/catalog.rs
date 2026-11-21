use serde::Deserialize;
use tauri::State;

use crate::browse::{validate_browse, BrowseRequest};
use crate::db::catalog;
use crate::db::now_secs;
use crate::db::settings;
use crate::domain::{
    BrowseInput, BrowsePage, HomePayload, ProviderDto, SearchPage, Section, TitleDetail,
    TitleSummary,
};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::tmdb::normalize::NormalizedTitle;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchInput {
    pub query: String,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TitleDetailInput {
    pub id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonDetailInput {
    pub title_id: String,
    pub season: i64,
}

struct PendingSection {
    id: &'static str,
    title: &'static str,
    items: Vec<NormalizedTitle>,
    stale: bool,
}

#[tauri::command]
pub async fn catalog_home(state: State<'_, AppState>) -> AppResult<HomePayload> {
    if !state.tmdb.has_key() {
        return Err(AppError::no_tmdb_key());
    }

    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let (today, week, movies, series) = tokio::join!(
        state.tmdb.trending("all", "day", 1, &settings.language),
        state.tmdb.trending("all", "week", 1, &settings.language),
        state
            .tmdb
            .discover("movie", 1, &settings.language, "popularity.desc"),
        state
            .tmdb
            .discover("tv", 1, &settings.language, "popularity.desc"),
    );

    let mut pending = Vec::new();
    let mut first_error: Option<AppError> = None;

    match today {
        Ok(fetched) => pending.push(PendingSection {
            id: "trending-today",
            title: "TMDB trending today",
            items: fetched.value,
            stale: fetched.stale,
        }),
        Err(error) => {
            tracing::warn!(code = error.code.as_str(), "home trending section failed");
            first_error.get_or_insert(error);
        }
    }

    match week {
        Ok(fetched) => {
            let mut items = fetched.value;
            items.sort_by(|left, right| right.vote_average.total_cmp(&left.vote_average));
            items.truncate(20);
            pending.push(PendingSection {
                id: "top-rated-week",
                title: "TMDB top rated this week",
                items,
                stale: fetched.stale,
            });
        }
        Err(error) => {
            tracing::warn!(code = error.code.as_str(), "home rated section failed");
            first_error.get_or_insert(error);
        }
    }

    match movies {
        Ok(fetched) => pending.push(PendingSection {
            id: "popular-movies",
            title: "Popular movies",
            items: fetched.value,
            stale: fetched.stale,
        }),
        Err(error) => {
            tracing::warn!(code = error.code.as_str(), "home movie section failed");
            first_error.get_or_insert(error);
        }
    }

    match series {
        Ok(fetched) => pending.push(PendingSection {
            id: "popular-series",
            title: "Popular series",
            items: fetched.value,
            stale: fetched.stale,
        }),
        Err(error) => {
            tracing::warn!(code = error.code.as_str(), "home series section failed");
            first_error.get_or_insert(error);
        }
    }

    pending.retain(|section| !section.items.is_empty());
    let had_error = first_error.is_some();
    if pending.is_empty() {
        return Err(first_error.unwrap_or_else(|| {
            AppError::new(
                crate::error::ErrorCode::TmdbError,
                "TMDB returned no catalogue sections.",
            )
        }));
    }

    let region = settings.region.clone();
    let sections = state
        .db
        .run(move |conn| {
            let mut built = Vec::new();
            for section in pending {
                let mut ids = Vec::new();
                for item in &section.items {
                    ids.push(catalog::upsert_title(conn, item)?);
                }
                let items = catalog::load_summaries(conn, &ids, &region)?;
                if items.is_empty() {
                    continue;
                }
                built.push(Section {
                    id: section.id.to_string(),
                    title: section.title.to_string(),
                    kind: "poster".to_string(),
                    items,
                    stale: section.stale,
                });
            }
            Ok(built)
        })
        .await?;

    let stale = had_error || sections.iter().any(|section| section.stale);
    Ok(HomePayload {
        sections,
        region: settings.region,
        generated_at: now_secs(),
        stale,
        demo: false,
    })
}

#[tauri::command]
pub async fn catalog_search(
    input: SearchInput,
    state: State<'_, AppState>,
) -> AppResult<SearchPage> {
    let query = input.query.trim().to_string();
    let page = input.page.unwrap_or(1).clamp(1, 500);
    let kind = input.kind.filter(|kind| !kind.trim().is_empty());

    if query.is_empty() {
        return Ok(SearchPage {
            query,
            page: 1,
            total_pages: 1,
            total_results: 0,
            items: Vec::new(),
            local_only: false,
            stale: false,
            demo: false,
        });
    }
    if query.len() > 200 {
        return Err(AppError::validation(
            "Search queries are limited to 200 characters.",
        ));
    }
    if !state.tmdb.has_key() {
        return Err(AppError::no_tmdb_key());
    }

    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let local = state
        .db
        .run({
            let query = query.clone();
            let region = settings.region.clone();
            move |conn| catalog::search_local(conn, &query, &region, 20)
        })
        .await?;
    let local = filter_kind(local, kind.as_deref());

    let remote = match state.tmdb.search(&query, page, &settings.language).await {
        Ok(fetched) => fetched,
        Err(error) => {
            if local.is_empty() {
                return Err(error);
            }
            tracing::warn!(
                code = error.code.as_str(),
                "remote search failed; returning local"
            );
            return Ok(SearchPage {
                query,
                page,
                total_pages: 1,
                total_results: local.len() as i64,
                items: local,
                local_only: true,
                stale: true,
                demo: false,
            });
        }
    };

    let remote_stale = remote.stale;
    let total_pages = remote.value.total_pages;
    let total_results = remote.value.total_results;
    let items = state
        .db
        .run({
            let remote = remote.value.items;
            let region = settings.region.clone();
            move |conn| {
                let mut ids = Vec::new();
                for item in &remote {
                    ids.push(catalog::upsert_title(conn, item)?);
                }
                catalog::load_summaries(conn, &ids, &region)
            }
        })
        .await?;
    let remote = filter_kind(items, kind.as_deref());

    let mut merged = local;
    for item in remote {
        if !merged.iter().any(|existing| existing.id == item.id) {
            merged.push(item);
        }
    }
    merged.truncate(40);

    Ok(SearchPage {
        query,
        page,
        total_pages,
        total_results,
        items: merged,
        local_only: false,
        stale: remote_stale,
        demo: false,
    })
}

#[tauri::command]
pub async fn catalog_browse(
    input: BrowseInput,
    state: State<'_, AppState>,
) -> AppResult<BrowsePage> {
    if !state.tmdb.has_key() {
        return Err(AppError::no_tmdb_key());
    }

    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let mut request: BrowseRequest = validate_browse(&input, &settings.region, &settings.language)?;
    let provider = state
        .db
        .run({
            let service = input.service.clone();
            move |conn| crate::browse::resolve_provider(conn, service.as_deref())
        })
        .await?;
    request.provider_id = provider;

    let fetched = state
        .tmdb
        .discover_filtered(
            &request.media_type,
            request.page,
            &request.language,
            &request.region,
            request.provider_id,
            request.genre.as_deref(),
            request.year,
            &request.sort_by,
            request.origin_country.as_deref(),
        )
        .await?;

    let stale = fetched.stale;
    let total_pages = fetched.value.total_pages;
    let total_results = fetched.value.total_results;
    let mut items = fetched.value.items;
    if request.db_kind == "anime" {
        for item in &mut items {
            item.db_kind = "anime".to_string();
        }
    }
    items.truncate(request.per_page as usize);

    let region = request.region.clone();
    let summaries = state
        .db
        .run(move |conn| {
            let mut ids = Vec::new();
            for item in &items {
                ids.push(catalog::upsert_title(conn, item)?);
            }
            catalog::load_summaries(conn, &ids, &region)
        })
        .await?;

    Ok(BrowsePage {
        items: summaries,
        page: request.page,
        total_pages,
        total_results,
        has_next: request.page < total_pages,
        per_page: request.per_page,
        kind: request.kind,
        region: request.region,
        source: request.source,
        stale,
        demo: false,
    })
}

#[tauri::command]
pub async fn title_detail(
    input: TitleDetailInput,
    state: State<'_, AppState>,
) -> AppResult<TitleDetail> {
    if !state.tmdb.has_key() {
        return Err(AppError::no_tmdb_key());
    }

    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let existing_id = state
        .db
        .run({
            let id = input.id.clone();
            move |conn| catalog::find_title_id(conn, &id)
        })
        .await?;

    let tmdb_ref = match crate::domain::parse_title_boundary_id(&input.id) {
        Some((kind, id)) => id.parse::<i64>().ok().map(|id| (kind, id)),
        None => match existing_id {
            Some(title_id) => {
                state
                    .db
                    .run(move |conn| catalog::tmdb_ref_for_title(conn, title_id))
                    .await?
            }
            None => None,
        },
    };
    let Some((tmdb_kind, tmdb_id)) = tmdb_ref else {
        return Err(AppError::not_found(
            "That title is not in the local catalogue.",
        ));
    };

    match state
        .tmdb
        .detail(&tmdb_kind, tmdb_id, &settings.language, &settings.region)
        .await
    {
        Ok(fetched) => {
            let stale = fetched.stale;
            let detail = state
                .db
                .run({
                    let settings = settings.clone();
                    let detail = fetched.value;
                    move |conn| {
                        let title_id = catalog::upsert_detail(conn, &detail)?;
                        catalog::load_detail(conn, title_id, &settings)
                    }
                })
                .await?
                .ok_or_else(|| AppError::not_found("The title could not be loaded."))?;
            Ok(TitleDetail {
                stale: stale || detail.stale,
                ..detail
            })
        }
        Err(error) => {
            if let Some(title_id) = existing_id {
                if let Some(mut detail) = state
                    .db
                    .run({
                        let settings = settings.clone();
                        move |conn| catalog::load_detail(conn, title_id, &settings)
                    })
                    .await?
                {
                    tracing::warn!(
                        code = error.code.as_str(),
                        "title refresh failed; serving cached detail"
                    );
                    detail.stale = true;
                    return Ok(detail);
                }
            }
            Err(error)
        }
    }
}

#[tauri::command]
pub async fn season_detail(
    input: SeasonDetailInput,
    state: State<'_, AppState>,
) -> AppResult<crate::domain::SeasonDetailDto> {
    if input.season < 0 {
        return Err(AppError::validation("Season numbers cannot be negative."));
    }
    if !state.tmdb.has_key() {
        return Err(AppError::no_tmdb_key());
    }

    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let title_id = state
        .db
        .run({
            let id = input.title_id.clone();
            move |conn| catalog::resolve_title_id(conn, &id)
        })
        .await?;
    let tmdb_ref = state
        .db
        .run(move |conn| catalog::tmdb_ref_for_title(conn, title_id))
        .await?;
    let Some((tmdb_kind, tmdb_id)) = tmdb_ref else {
        return Err(AppError::not_found("That title has no TMDB record."));
    };
    if tmdb_kind != "tv" {
        return Err(AppError::validation("Only series have seasons."));
    }

    match state
        .tmdb
        .season(tmdb_id, input.season, &settings.language)
        .await
    {
        Ok(fetched) => {
            let stale = fetched.stale;
            state
                .db
                .run({
                    let settings = settings.clone();
                    let season = fetched.value;
                    move |conn| {
                        catalog::upsert_season_detail(conn, title_id, &season)?;
                        catalog::season_detail(conn, title_id, input.season, &settings)
                    }
                })
                .await?
                .map(|mut detail| {
                    detail.stale = stale;
                    detail
                })
                .ok_or_else(|| AppError::not_found("That season is not available."))
        }
        Err(error) => {
            if let Some(mut detail) = state
                .db
                .run({
                    let settings = settings.clone();
                    move |conn| catalog::season_detail(conn, title_id, input.season, &settings)
                })
                .await?
            {
                tracing::warn!(
                    code = error.code.as_str(),
                    "season refresh failed; serving cached episodes"
                );
                detail.stale = true;
                return Ok(detail);
            }
            Err(error)
        }
    }
}

#[tauri::command]
pub async fn providers_list(state: State<'_, AppState>) -> AppResult<Vec<ProviderDto>> {
    let settings = state.db.run(|conn| settings::load(conn)).await?;
    let subscribed = settings.subscribed_providers;
    state
        .db
        .run(move |conn| catalog::providers_list(conn, &subscribed))
        .await
}

fn filter_kind(items: Vec<TitleSummary>, kind: Option<&str>) -> Vec<TitleSummary> {
    let Some(kind) = kind else {
        return items;
    };
    let wanted = if kind == "movie" { "film" } else { kind };
    items
        .into_iter()
        .filter(|item| item.kind == wanted)
        .collect()
}
