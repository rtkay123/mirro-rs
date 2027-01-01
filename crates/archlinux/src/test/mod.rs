use reqwest::{Response, StatusCode};

use super::Result;

use crate::{RawMirrorList, get_client};

const ARCHLINUX_MIRRORS: &str = "https://archlinux.org/mirrors/status/json/";
const LOCAL_SOURCE: &str = include_str!("../../sample/archlinux.json");

async fn response() -> Result<Response> {
    let client = get_client(None)?;

    let response = client.get(ARCHLINUX_MIRRORS).send().await;

    Ok(response?)
}

#[tokio::test]
async fn arch_mirrors_ok() -> Result<()> {
    assert!(response().await.is_ok());
    assert_eq!(response().await?.status(), StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn archlinux_parse_body_remote() -> Result<()> {
    assert!(response().await.is_ok());

    let root = response().await?.json::<RawMirrorList>().await;

    assert!(root.is_ok());

    Ok(())
}

#[tokio::test]
async fn archlinux_parse_body_local() -> Result<()> {
    assert!(serde_json::from_str::<RawMirrorList>(LOCAL_SOURCE).is_ok());
    Ok(())
}

#[tokio::test]
async fn check_mirrors() -> Result<()> {
    let mirrors = crate::get_mirrors(ARCHLINUX_MIRRORS, None);
    let response = crate::get_response(ARCHLINUX_MIRRORS, None);
    let (mirrors, response) = tokio::join!(mirrors, response);
    assert!(mirrors.is_ok());
    assert!(response.is_ok());
    Ok(())
}

#[tokio::test]
async fn check_mirrors_raw() -> Result<()> {
    let mirrors = crate::get_mirrors_with_raw(ARCHLINUX_MIRRORS, None).await;
    assert!(mirrors.is_ok());
    Ok(())
}

#[tokio::test]
async fn check_local_parse() -> Result<()> {
    let json = include_str!("../../sample/archlinux.json");

    let mirrors = crate::parse_local(json);
    assert!(mirrors.is_ok());
    Ok(())
}

#[test]
fn active_during_conversion() -> Result<()> {
    let raw = crate::parse_raw(LOCAL_SOURCE)?;
    let active_by_url: std::collections::HashMap<_, _> = raw
        .urls
        .iter()
        .map(|mirror| (mirror.url.clone(), mirror.active))
        .collect();
    let mirrors = crate::ArchLinux::from(raw);

    for mirror in mirrors
        .countries
        .iter()
        .flat_map(|country| &country.mirrors)
    {
        assert_eq!(
            mirror.active, active_by_url[&mirror.url],
            "active status changed for {}",
            mirror.url
        );
    }

    Ok(())
}

#[tokio::test]
#[cfg(feature = "time")]
async fn check_last_sync() -> Result<()> {
    let client = get_client(None)?;
    let urls = [
        "https://mirror.ufs.ac.za/archlinux/",
        "https://cloudflaremirrors.com/archlinux/",
        "https://mirror.lesviallon.fr/archlinux/",
    ];

    let mut futures = Vec::with_capacity(urls.len());

    for i in urls.iter() {
        let handle = tokio::spawn({
            let client = client.clone();
            let mirror = String::from(*i);
            async move { crate::get_last_sync(mirror, client.clone()).await }
        });

        futures.push(handle);
    }

    let result = futures::future::try_join_all(futures).await;

    assert!(result.is_ok());

    Ok(())
}

#[tokio::test]
#[cfg(feature = "time")]
async fn rate_mirror() -> Result<()> {
    let client = get_client(None)?;
    let url = "https://mirror.ufs.ac.za/archlinux/";

    let res = crate::rate_mirror(url.into(), client).await;
    assert!(res.is_ok());
    Ok(())
}

#[test]
fn null_completion_pct_parses_as_zero() -> Result<()> {
    let mut value: serde_json::Value = serde_json::from_str(LOCAL_SOURCE)?;
    value["urls"][0]["completion_pct"] = serde_json::Value::Null;
    let json = serde_json::to_string(&value)?;

    let raw = crate::parse_raw(&json)?;
    assert_eq!(raw.urls[0].completion_pct, 0.0);

    let mirrors = crate::parse_local(&json)?;
    let first = mirrors
        .countries
        .iter()
        .flat_map(|country| &country.mirrors)
        .find(|mirror| mirror.url == raw.urls[0].url)
        .expect("mirror survives conversion");
    assert_eq!(first.completion_pct, 0.0);
    Ok(())
}
