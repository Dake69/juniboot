use anyhow::{Result, ensure};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{API, GAME, Nexus};

const PAGE_SIZE: usize = 24;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::desktop) enum BrowseSort {
    Endorsed,
    Updated,
    Newest,
    Downloads,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::desktop) struct BrowsePage {
    items: Vec<BrowseMod>,
    total: u64,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BrowseMod {
    id: u32,
    name: String,
    author: String,
    summary: Option<String>,
    category: Option<String>,
    version: Option<String>,
    thumbnail: Option<String>,
    downloads: u64,
    updated_at: String,
}

#[derive(Deserialize)]
struct SearchResponse {
    data: SearchData,
    meta: SearchMeta,
}

#[derive(Deserialize)]
struct SearchData {
    mods: Vec<SearchMod>,
}

#[derive(Deserialize)]
struct SearchMeta {
    total_count: u64,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
struct SearchMod {
    game_scoped_id: String,
    game: SearchGame,
    name: String,
    author: Named,
    summary: Option<String>,
    category: Option<Named>,
    version: Option<String>,
    thumbnail_url: Option<String>,
    downloads: u64,
    updated_at: String,
}

#[derive(Deserialize)]
struct SearchGame {
    domain_name: String,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

fn request(query: &str, sort: BrowseSort, cursor: Option<&str>) -> Result<Value> {
    let query = query.trim();
    ensure!(
        query.is_empty()
            || (query.chars().count() <= 100
                && query.chars().filter(|ch| !ch.is_whitespace()).count() >= 2),
        "Use 2 to 100 characters to search mod names"
    );
    ensure!(
        cursor.is_none_or(|value| !value.is_empty() && value.len() <= 512),
        "The Nexus page cursor is invalid. Start the search again."
    );
    let field = match sort {
        BrowseSort::Endorsed => "endorsements",
        BrowseSort::Updated => "updated",
        BrowseSort::Newest => "new",
        BrowseSort::Downloads => "downloads",
    };
    let mut body = json!({
        "filters": { "games": [GAME] },
        "sort": { "field": field, "direction": "desc" },
        "pagination": { "type": "cursor", "page_size": PAGE_SIZE }
    });
    if !query.is_empty() {
        body["query"] = json!(query);
    }
    if let Some(cursor) = cursor {
        body["pagination"]["cursor"] = json!(cursor);
    }
    Ok(body)
}

pub(in crate::desktop) fn search(
    connection: Option<&Nexus>,
    query: &str,
    sort: BrowseSort,
    cursor: Option<&str>,
) -> Result<BrowsePage> {
    let anonymous;
    let client = match connection {
        Some(client) => client,
        None => {
            anonymous = Nexus::new(None)?;
            &anonymous
        }
    };
    let payload: SearchResponse = client.read(
        client
            .api
            .post(format!("{API}/v3/mods/search"))
            .json(&request(query, sort, cursor)?),
    )?;
    Ok(payload.into())
}

impl From<SearchResponse> for BrowsePage {
    fn from(response: SearchResponse) -> Self {
        let items = response
            .data
            .mods
            .into_iter()
            .filter_map(|item| {
                let id = item.game_scoped_id.parse::<u32>().ok()?;
                if id == 0 || item.game.domain_name != GAME {
                    return None;
                }
                Some(BrowseMod {
                    id,
                    name: item.name,
                    author: item.author.name,
                    summary: item.summary,
                    category: item.category.map(|category| category.name),
                    version: item.version,
                    thumbnail: item.thumbnail_url.filter(|raw| {
                        Url::parse(raw).is_ok_and(|url| {
                            url.scheme() == "https"
                                && url.username().is_empty()
                                && url.password().is_none()
                                && matches!(
                                    url.host_str(),
                                    Some("staticdelivery.nexusmods.com" | "images.nexusmods.com")
                                )
                        })
                    }),
                    downloads: item.downloads,
                    updated_at: item.updated_at,
                })
            })
            .collect();
        Self {
            items,
            total: response.meta.total_count,
            next_cursor: response.meta.next_cursor,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_cursor_and_filters_on_the_same_catalog_query() -> Result<()> {
        let body = request("  expanded  ", BrowseSort::Downloads, Some("next-page"))?;
        assert_eq!(body["filters"]["games"], json!(["stardewvalley"]));
        assert_eq!(body["query"], "expanded");
        assert_eq!(body["sort"]["field"], "downloads");
        assert_eq!(body["pagination"]["cursor"], "next-page");
        assert!(
            request("", BrowseSort::Newest, None)?
                .get("query")
                .is_none()
        );
        assert!(request("x", BrowseSort::Newest, None).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "uses the public Nexus Mods API"]
    fn public_catalog_finds_expanded_and_loads_a_second_page() -> Result<()> {
        let page = search(None, "expanded", BrowseSort::Endorsed, None)?;
        assert!(page.items.iter().any(|item| item.id == 3753));
        assert!(page.total as usize > page.items.len());
        let cursor = page
            .next_cursor
            .as_deref()
            .expect("another Nexus catalog page");
        let next = search(None, "expanded", BrowseSort::Endorsed, Some(cursor))?;
        assert!(!next.items.is_empty());
        assert_ne!(page.items[0].id, next.items[0].id);
        Ok(())
    }
}
