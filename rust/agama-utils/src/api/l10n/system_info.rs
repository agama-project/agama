// Copyright (c) [2025] SUSE LLC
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

use agama_locale_data::{KeymapId, LocaleId, TimezoneId};
use gettextrs::dgettext;
use schemars::JsonSchema;
use serde::Serialize;
use serde::{ser::SerializeStruct, Deserialize};
use serde_with::{serde_as, DisplayFromStr};

/// Localization-related information of the system where the installer is running.
#[serde_as]
#[derive(Clone, Default, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "l10n.SystemInfo")]
pub struct SystemInfo {
    /// List of know locales.
    pub locales: Vec<LocaleEntry>,
    /// List of known timezones.
    pub timezones: Vec<TimezoneEntry>,
    /// List of known keymaps.
    pub keymaps: Vec<Keymap>,
    /// Locale of the system where Agama is running.
    #[serde_as(as = "DisplayFromStr")]
    #[schemars(with = "String")]
    pub locale: LocaleId,
    /// Keymap of the system where Agama is running.
    #[serde_as(as = "DisplayFromStr")]
    #[schemars(with = "String")]
    pub keymap: KeymapId,
    /// Timezone of the system where Agama is running.
    #[serde_as(as = "DisplayFromStr")]
    #[schemars(with = "String")]
    pub timezone: TimezoneId,
}

/// Represents a locale, including the localized language and territory.
#[serde_as]
#[derive(Debug, Serialize, Deserialize, Clone, JsonSchema, PartialEq, Eq)]
pub struct LocaleEntry {
    /// The locale code (e.g., "es_ES.UTF-8").
    #[serde_as(as = "DisplayFromStr")]
    #[schemars(with = "String")]
    pub id: LocaleId,
    /// Localized language name (e.g., "Spanish", "Español", etc.)
    pub language: String,
    /// Localized territory name (e.g., "Spain", "España", etc.)
    pub territory: String,
    /// Console font
    #[serde(skip_serializing_if = "Option::is_none")]
    pub consolefont: Option<String>,
}

impl Ord for LocaleEntry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.language
            .cmp(&other.language)
            .then_with(|| self.territory.cmp(&other.territory))
            .then_with(|| self.id.cmp(&other.id))
            .then_with(|| self.consolefont.cmp(&other.consolefont))
    }
}

impl PartialOrd for LocaleEntry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Represents a timezone, including each part as localized.
#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct TimezoneEntry {
    /// Timezone identifier (e.g. "Atlantic/Canary").
    #[serde_as(as = "DisplayFromStr")]
    #[schemars(with = "String")]
    pub id: TimezoneId,
    /// Localized parts (e.g., "Atlántico", "Canarias").
    pub parts: Vec<String>,
    /// Localized name of the territory this timezone is associated to
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
}

impl Ord for TimezoneEntry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.parts
            .cmp(&other.parts)
            .then_with(|| self.country.cmp(&other.country))
            .then_with(|| self.id.cmp(&other.id))
    }
}

impl PartialOrd for TimezoneEntry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

// Minimal representation of a keymap
#[derive(Clone, Debug, JsonSchema, PartialEq, Eq)]
pub struct Keymap {
    /// Keymap identifier (e.g., "us")
    #[schemars(with = "String")]
    pub id: KeymapId,
    /// Keymap description
    pub description: String,
}

impl Ord for Keymap {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.localized_description()
            .cmp(&other.localized_description())
            .then_with(|| self.id.cmp(&other.id))
    }
}

impl PartialOrd for Keymap {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Keymap {
    pub fn new(id: KeymapId, description: &str) -> Self {
        Self {
            id,
            description: description.to_string(),
        }
    }

    pub fn localized_description(&self) -> String {
        dgettext("xkeyboard-config", &self.description)
    }
}

impl Serialize for Keymap {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut state = serializer.serialize_struct("Keymap", 2)?;
        state.serialize_field("id", &self.id.to_string())?;
        state.serialize_field("description", &self.localized_description())?;
        state.end()
    }
}

impl<'de> Deserialize<'de> for Keymap {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct KeymapData {
            id: String,
            description: String,
        }

        let data = KeymapData::deserialize(deserializer)?;
        let id = data.id.parse().map_err(serde::de::Error::custom)?;
        Ok(Keymap::new(id, &data.description))
    }
}
