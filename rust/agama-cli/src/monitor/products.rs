// Copyright (c) [2026] SUSE LLC
//
// All Rights Reserved.
//
// This program is free software; you can redistribute it and/or modify it
// under the terms of the GNU General Public License as published by the Free
// Software Foundation; either version 2 of the License, or (at your option)
// any later version.
//
// This program is distributed in the hope that it will be useful, but WITHOUT
// ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
// FITNESS FOR A PARTICULAR PURPOSE.  See the GNU General Public License for
// more details.
//
// You should have received a copy of the GNU General Public License along
// with this program; if not, contact SUSE LLC.
//
// To contact SUSE LLC about this file by physical or electronic mail, you may
// find current contact information at www.suse.com.

//! Minimal product information used to display product names.

use std::collections::HashMap;

use agama_lib::http::BaseHTTPClient;
use anyhow::Result;
use serde::Deserialize;

/// Product name and modes, indexed by product ID in [Products].
#[derive(Clone, Debug, Deserialize)]
pub struct ProductInfo {
    pub name: String,
    pub modes: HashMap<String, String>,
}

/// Known products, indexed by product ID.
pub type Products = HashMap<String, ProductInfo>;

#[derive(Debug, Deserialize)]
struct MinimalProduct {
    id: String,
    name: String,
    #[serde(default)]
    modes: Vec<MinimalProductMode>,
}

#[derive(Debug, Deserialize)]
struct MinimalProductMode {
    id: String,
    name: String,
}

#[derive(Debug, Deserialize)]
struct MinimalSystemInfo {
    #[serde(default)]
    products: Vec<MinimalProduct>,
}

/// Reads the list of products from the `/system` endpoint.
pub async fn fetch_products(http_client: &BaseHTTPClient) -> Result<Products> {
    let info: MinimalSystemInfo = http_client.get("/system").await?;
    let products = info
        .products
        .into_iter()
        .map(|p| {
            let modes = p.modes.into_iter().map(|m| (m.id, m.name)).collect();
            (
                p.id,
                ProductInfo {
                    name: p.name,
                    modes,
                },
            )
        })
        .collect();
    Ok(products)
}

/// Returns a human-readable product name, including the mode if any.
///
/// * `products`: known products.
/// * `id`: product ID.
/// * `mode`: product mode ID.
pub fn product_name(products: &Products, id: Option<&str>, mode: Option<&str>) -> Option<String> {
    let product = products.get(id?)?;
    match mode.and_then(|m| product.modes.get(m)) {
        Some(mode_name) => Some(format!("{} ({})", product.name, mode_name)),
        None => Some(product.name.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn products() -> Products {
        HashMap::from([(
            "SLES".to_string(),
            ProductInfo {
                name: "SUSE Linux Enterprise Server".to_string(),
                modes: HashMap::from([("standard".to_string(), "Standard".to_string())]),
            },
        )])
    }

    #[test]
    fn test_product_name() {
        let products = products();
        assert_eq!(
            product_name(&products, Some("SLES"), Some("standard")),
            Some("SUSE Linux Enterprise Server (Standard)".to_string())
        );
        assert_eq!(
            product_name(&products, Some("SLES"), None),
            Some("SUSE Linux Enterprise Server".to_string())
        );
        assert_eq!(product_name(&products, Some("Other"), None), None);
        assert_eq!(product_name(&products, None, None), None);
    }
}
