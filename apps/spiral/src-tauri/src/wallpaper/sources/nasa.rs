//! NASA Image and Video Library (`images-api.nasa.gov`). No key. The search
//! answer carries the original's size, so the filter costs no extra request.

use std::sync::Arc;

use serde::Deserialize;

use super::super::model::{Credit, ResolvedSearch, StoredItem, StoredPage, UserError, WallId};
use super::super::net::{BoxFuture, Net, Rate};
use super::{grade, pages, plain_text, resolution, simple_source, HostRule, Source, SourceMeta};

const API: &str = "https://images-api.nasa.gov/search";
const PER_PAGE: u64 = 100;
/// NASA stops paging at 10 000 results.
const LAST_PAGE: u32 = (10_000 / PER_PAGE) as u32;
pub const DEFAULT_QUERY: &str = "nebula";

pub static META: SourceMeta = SourceMeta {
    id: "nasa",
    prefix: 'n',
    name: "NASA",
    hosts: &[
        HostRule::exact("images-api.nasa.gov"),
        HostRule::exact("images-assets.nasa.gov"),
    ],
    rate: Rate::per_minute(30),
    licence: "Public domain unless the credit names someone else. NASA does not endorse Spiral.",
};

simple_source!(Nasa, LAST_PAGE);

pub fn params(q: &ResolvedSearch) -> Vec<(String, String)> {
    vec![
        ("q".into(), q.text_or(DEFAULT_QUERY)),
        ("media_type".into(), "image".into()),
        ("page".into(), q.query.page.to_string()),
        ("page_size".into(), PER_PAGE.to_string()),
    ]
}

pub fn parse(bytes: &[u8], q: &ResolvedSearch) -> Result<StoredPage, UserError> {
    let api: Api = serde_json::from_slice(bytes).map_err(|_| UserError::bad())?;
    let floor = q.floor();
    let items = api
        .collection
        .items
        .into_iter()
        .filter_map(|entry| {
            let data = entry.data.into_iter().next()?;
            let original = entry.links.iter().find(|link| link.rel == "canonical")?;
            let (width, height) = (original.width?, original.height?);
            let lower = original.href.to_ascii_lowercase();
            if !grade(width, height, floor)
                || !(lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".png"))
            {
                return None;
            }
            let small = entry
                .links
                .iter()
                .find(|link| link.href.contains("~small") || link.rel == "preview")?;
            let large = entry
                .links
                .iter()
                .find(|link| link.href.contains("~large"))
                .or_else(|| {
                    entry
                        .links
                        .iter()
                        .find(|link| link.href.contains("~medium"))
                })
                .unwrap_or(small);
            let named = [data.secondary_creator, data.photographer]
                .into_iter()
                .flatten()
                .find(|text| !text.trim().is_empty());
            let licence = if named.is_some() {
                "Public domain unless the credit names someone else"
            } else {
                "Public domain (NASA)"
            };
            let line =
                named.unwrap_or_else(|| format!("NASA/{}", data.center.as_deref().unwrap_or("HQ")));
            Some(StoredItem {
                id: WallId::make('n', &data.nasa_id)?,
                resolution: resolution(width, height),
                thumb_small: META.own(&small.href)?,
                thumb_large: META.own(&large.href)?,
                full: META.own(&original.href)?,
                title: Some(plain_text(&data.title, 120)),
                credit: Some(Credit {
                    line: plain_text(&line, 160),
                    licence: licence.into(),
                    page: Some(format!("images.nasa.gov/details/{}", data.nasa_id)),
                }),
            })
        })
        .collect();
    let total = api.collection.metadata.map_or(0, |meta| meta.total_hits);
    let last = pages(total, PER_PAGE).min(LAST_PAGE);
    Ok(StoredPage::new(q.query.page, last, items))
}

#[derive(Deserialize)]
struct Api {
    collection: Collection,
}

#[derive(Deserialize)]
struct Collection {
    #[serde(default)]
    items: Vec<Entry>,
    metadata: Option<Metadata>,
}

#[derive(Deserialize)]
struct Metadata {
    total_hits: u64,
}

#[derive(Deserialize)]
struct Entry {
    #[serde(default)]
    data: Vec<Data>,
    #[serde(default)]
    links: Vec<Link>,
}

#[derive(Deserialize)]
struct Data {
    nasa_id: String,
    #[serde(default)]
    title: String,
    center: Option<String>,
    secondary_creator: Option<String>,
    photographer: Option<String>,
}

#[derive(Deserialize)]
struct Link {
    href: String,
    #[serde(default)]
    rel: String,
    width: Option<u32>,
    height: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{fixture, net, query};
    use super::*;

    #[test]
    fn only_landscape_originals_at_wallpaper_grade_survive() {
        let page = parse(&fixture("nasa_search.json"), &query("space", "nebula", 1)).unwrap();
        // Four results: 2800x1400 landscape, 1072x708 too small, one without a
        // size, one portrait. Only the first is a wallpaper.
        assert_eq!(page.items.len(), 1);
        let item = &page.items[0];
        assert_eq!(item.id.as_str(), "n-PIA14417");
        assert_eq!(item.resolution, "2800x1400");
        assert!(item.full.ends_with("PIA14417~orig.jpg"));
        assert!(item.thumb_small.contains("~small"));
        assert!(item.thumb_large.contains("~medium"));
        let credit = item.credit.as_ref().unwrap();
        assert_eq!(credit.line, "NASA/JPL-Caltech/Harvard-Smithsonian CfA");
        assert_eq!(
            credit.licence,
            "Public domain unless the credit names someone else"
        );
        assert_eq!(page.last_page, 4);
    }

    #[test]
    fn a_blank_creator_does_not_hide_the_photographer() {
        let credit = |creator: &str, photographer: &str| {
            let mut value: serde_json::Value =
                serde_json::from_slice(&fixture("nasa_search.json")).unwrap();
            for item in value["collection"]["items"].as_array_mut().unwrap() {
                item["data"][0]["secondary_creator"] = creator.into();
                item["data"][0]["photographer"] = photographer.into();
            }
            let bytes = serde_json::to_vec(&value).unwrap();
            let page = parse(&bytes, &query("space", "nebula", 1)).unwrap();
            page.items[0].credit.clone().unwrap()
        };
        assert_eq!(credit("", "Bill Ingalls").line, "Bill Ingalls");
        let own = credit("", " ");
        assert!(own.line.starts_with("NASA/"));
        assert_eq!(own.licence, "Public domain (NASA)");
    }

    #[test]
    fn an_empty_search_asks_for_the_default_subject() {
        let pairs = params(&query("space", "", 2));
        assert!(pairs.contains(&("q".into(), DEFAULT_QUERY.into())));
        assert!(pairs.contains(&("page".into(), "2".into())));
        assert!(pairs.contains(&("media_type".into(), "image".into())));
    }

    #[tokio::test]
    async fn search_logs_one_request() {
        let (fixtures, net, dir) = net("nasa", vec![(API, fixture("nasa_search.json"))]);
        let page = Nasa
            .search(&query("space", "nebula", 1), &net)
            .await
            .unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(fixtures.hits(), 1);
        assert_eq!(
            net.activity().list(5)[0].host.as_deref(),
            Some("images-api.nasa.gov")
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
