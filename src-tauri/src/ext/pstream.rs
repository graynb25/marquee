use serde::Deserialize;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PstreamPlanInput {
    pub extension_id: String,
    pub tmdb_id: i64,
    #[serde(rename = "type")]
    pub media_type: String,
    #[serde(default)]
    pub season: Option<i64>,
    #[serde(default)]
    pub episode: Option<i64>,
    #[serde(default)]
    pub stream_index: Option<i64>,
    #[serde(default)]
    pub start_position_sec: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PstreamProgressInput {
    pub extension_id: String,
    pub tmdb_id: i64,
    #[serde(rename = "type")]
    pub media_type: String,
    #[serde(default)]
    pub season: Option<i64>,
    #[serde(default)]
    pub episode: Option<i64>,
    pub event: String,
    pub position_sec: i64,
    pub duration_sec: i64,
    #[serde(default)]
    pub paused: bool,
}

pub fn validate_plan_input(
    input: &PstreamPlanInput,
) -> AppResult<(String, String, i64, i64, usize, Option<i64>)> {
    let extension_id = input.extension_id.trim().to_string();
    if extension_id.is_empty() || extension_id.len() > 128 {
        return Err(AppError::validation("That extension id is not valid."));
    }
    let (media_type, season, episode) = validate_title_parts(
        input.tmdb_id,
        &input.media_type,
        input.season,
        input.episode,
    )?;
    let index = input.stream_index.unwrap_or(0);
    if !(0..=200).contains(&index) {
        return Err(AppError::validation("That stream index is not valid."));
    }
    let start = input
        .start_position_sec
        .map(|value| value.clamp(0, 100 * 60 * 60));
    Ok((
        extension_id,
        media_type,
        season,
        episode,
        index as usize,
        start,
    ))
}

pub fn validate_progress_input(
    input: &PstreamProgressInput,
) -> AppResult<(String, String, i64, i64)> {
    let extension_id = input.extension_id.trim().to_string();
    if extension_id.is_empty() || extension_id.len() > 128 {
        return Err(AppError::validation("That extension id is not valid."));
    }
    let event = input.event.trim();
    if event != "playing" && event != "progress" && event != "stopped" {
        return Err(AppError::validation(
            "The playback event must be playing, progress or stopped.",
        ));
    }
    let (_, _, season, episode) = validate_title_parts_full(
        input.tmdb_id,
        &input.media_type,
        input.season,
        input.episode,
    )?;
    Ok((extension_id, event.to_string(), season, episode))
}

fn validate_title_parts(
    tmdb_id: i64,
    media_type: &str,
    season: Option<i64>,
    episode: Option<i64>,
) -> AppResult<(String, i64, i64)> {
    let (_, media_type, season, episode) =
        validate_title_parts_full(tmdb_id, media_type, season, episode)?;
    Ok((media_type, season, episode))
}

fn validate_title_parts_full(
    tmdb_id: i64,
    media_type: &str,
    season: Option<i64>,
    episode: Option<i64>,
) -> AppResult<(i64, String, i64, i64)> {
    if tmdb_id <= 0 || tmdb_id > 100_000_000 {
        return Err(AppError::validation("A TMDB id is required."));
    }
    let media_type = media_type.trim();
    if media_type != "movie" && media_type != "series" {
        return Err(AppError::validation(
            "A type of movie or series is required.",
        ));
    }
    if media_type == "movie" {
        if let Some(s) = season {
            if s != 0 {
                return Err(AppError::validation("A film takes no season."));
            }
        }
        if let Some(e) = episode {
            if e != 0 {
                return Err(AppError::validation("A film takes no episode."));
            }
        }
        return Ok((tmdb_id, "movie".to_string(), 0, 0));
    }
    let s = season.ok_or_else(|| AppError::validation("A series needs a season number."))?;
    let e = episode.ok_or_else(|| AppError::validation("A series needs an episode number."))?;
    if !(0..=99).contains(&s) {
        return Err(AppError::validation("A season must be 0 to 99."));
    }
    if !(1..=999).contains(&e) {
        return Err(AppError::validation("An episode must be 1 to 999."));
    }
    Ok((tmdb_id, "series".to_string(), s, e))
}

pub fn tmdb_kind_for(media_type: &str) -> &'static str {
    if media_type == "series" {
        "tv"
    } else {
        "movie"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_input_rejects_bad_ids() {
        let bad = PstreamPlanInput {
            extension_id: "".to_string(),
            tmdb_id: 0,
            media_type: "clip".to_string(),
            season: None,
            episode: None,
            stream_index: None,
            start_position_sec: None,
        };
        assert!(validate_plan_input(&bad).is_err());
    }

    #[test]
    fn plan_input_accepts_film_and_series() {
        let film = PstreamPlanInput {
            extension_id: "app.marquee.test".to_string(),
            tmdb_id: 550,
            media_type: "movie".to_string(),
            season: None,
            episode: None,
            stream_index: Some(0),
            start_position_sec: None,
        };
        let (id, kind, season, episode, index, _) = validate_plan_input(&film).expect("film");
        assert_eq!(id, "app.marquee.test");
        assert_eq!(kind, "movie");
        assert_eq!(season, 0);
        assert_eq!(episode, 0);
        assert_eq!(index, 0);

        let series = PstreamPlanInput {
            extension_id: "app.marquee.test".to_string(),
            tmdb_id: 1396,
            media_type: "series".to_string(),
            season: Some(1),
            episode: Some(2),
            stream_index: Some(1),
            start_position_sec: Some(10),
        };
        let (_, kind, season, episode, index, start) =
            validate_plan_input(&series).expect("series");
        assert_eq!(kind, "series");
        assert_eq!(season, 1);
        assert_eq!(episode, 2);
        assert_eq!(index, 1);
        assert_eq!(start, Some(10));
    }

    #[test]
    fn progress_events_are_bounded() {
        let input = PstreamProgressInput {
            extension_id: "app.marquee.test".to_string(),
            tmdb_id: 550,
            media_type: "movie".to_string(),
            season: None,
            episode: None,
            event: "paused".to_string(),
            position_sec: 10,
            duration_sec: 100,
            paused: false,
        };
        assert!(validate_progress_input(&input).is_err());
    }
}
