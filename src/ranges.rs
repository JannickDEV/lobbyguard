//! Keeps the Rockstar/Take-Two range list current using RIPEstat's public
//! "announced prefixes" API (no key, no account). Only the AS numbers are sent.

use std::{fs, path::Path, time::Duration};

use anyhow::{Context, Result};

use crate::cidr::{self, Ipv4Net};

pub enum Source {
    Live,
    Cache,
}

fn fetch_asn(asn: u32) -> Result<Vec<Ipv4Net>> {
    let url = format!(
        "https://stat.ripe.net/data/announced-prefixes/data.json?resource=AS{asn}&sourceapp=lobbyguard"
    );
    let json: serde_json::Value = ureq::get(&url)
        .timeout(Duration::from_secs(8))
        .call()
        .with_context(|| format!("querying RIPEstat for AS{asn}"))?
        .into_json()?;
    let list = json["data"]["prefixes"]
        .as_array()
        .context("unexpected RIPEstat response")?;
    // IPv6 prefixes fail to parse as Ipv4Net and are skipped on purpose.
    Ok(list
        .iter()
        .filter_map(|p| p["prefix"].as_str()?.parse().ok())
        .collect())
}

/// Downloads all ASNs; on failure falls back to the cache file.
pub fn refresh(asns: &[u32], cache: &Path) -> Result<(Vec<Ipv4Net>, Source)> {
    let mut all = Vec::new();
    let mut err = None;
    for &asn in asns {
        match fetch_asn(asn) {
            Ok(v) => all.extend(v),
            Err(e) => err = Some(e),
        }
    }
    if err.is_none() && !all.is_empty() {
        let all = cidr::merge(&all, &[]);
        let text: String = all.iter().map(|n| format!("{n}\n")).collect();
        let _ = fs::write(cache, text);
        return Ok((all, Source::Live));
    }

    let text = fs::read_to_string(cache)
        .map_err(|_| err.unwrap_or_else(|| anyhow::anyhow!("RIPEstat returned no prefixes")))?;
    let cached: Vec<Ipv4Net> = text.lines().filter_map(|l| l.parse().ok()).collect();
    Ok((cached, Source::Cache))
}
