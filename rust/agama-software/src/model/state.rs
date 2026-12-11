// Copyright (c) [2025-2026] SUSE LLC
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

//! This module implements a mechanism to build the wanted software
//! configuration and a mechanism to build it starting from the product
//! definition, the user configuration, etc.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use agama_utils::{
    api::{
        self,
        software::{Config, PatternsConfig, ProductConfig, RepositoryConfig, SoftwareConfig},
    },
    kernel_cmdline::KernelCmdline,
    products::{ProductSpec, UserPatternSpec},
};
use url::Url;

use crate::{
    model::software_selection::SoftwareSelection, probe::RepoProber, Resolvable, ResolvableType,
};

#[derive(Clone, Debug)]
pub struct RepoKey {
    pub alias: String,
    pub fingerprint: String,
}

/// Represents the wanted software configuration.
///
/// It includes the list of repositories, selected resolvables, configuration
/// options, etc. This configuration is later applied by a model adapter.
///
/// The SoftwareState is built by the [SoftwareStateBuilder] using different
/// sources (the product specification, the user configuration, etc.).
#[derive(Clone, Debug)]
pub struct SoftwareState {
    pub product: String,
    pub repositories: Vec<Repository>,
    pub resolvables: ResolvablesState,
    pub options: SoftwareOptions,
    pub registration: Option<RegistrationState>,
    pub allow_registration: bool,
    pub trusted_gpg_keys: Vec<RepoKey>,
    pub unsigned_repos: Vec<String>,
}

impl SoftwareState {
    /// Builds an empty software state for the given product.
    pub fn new(product: &str) -> Self {
        SoftwareState {
            product: product.to_string(),
            repositories: Default::default(),
            resolvables: Default::default(),
            options: Default::default(),
            registration: None,
            allow_registration: false,
            trusted_gpg_keys: vec![],
            unsigned_repos: vec![],
        }
    }
}

/// Alias prefix reserved for the installation repositories created by Agama corresponding to the
/// product definition (see [`SoftwareStateBuilder::build_repo`]). They are named `agama-0`,
/// `agama-1`, etc. and must not be copied to the target system.
pub(crate) const AGAMA_REPO_PREFIX: &str = "agama-";

/// Builder to create a [SoftwareState] struct from different sources.
///
/// At this point it uses the following sources:
///
/// * [Product specification](ProductSpec).
/// * [Software user configuration](Config).
/// * [System information](SystemInfo).
/// * [Agama software selection](SoftwareSelection).
pub struct SoftwareStateBuilder<'a> {
    /// Product specification.
    product: &'a ProductSpec,
    /// Configuration.
    config: Option<&'a Config>,
    /// Agama's software selection.
    selection: Option<&'a SoftwareSelection>,
    /// Kernel command-line options.
    kernel_cmdline: KernelCmdline,
    /// List of predefined repositories.
    predefined_repositories: Vec<api::software::Repository>,
    /// Reachability prober for remote repositories.
    prober: Arc<dyn RepoProber>,
}

impl<'a> SoftwareStateBuilder<'a> {
    /// Creates a builder for the given product specification.
    pub fn for_product(product: &'a ProductSpec) -> Self {
        Self {
            product,
            config: None,
            selection: None,
            kernel_cmdline: KernelCmdline::default(),
            predefined_repositories: vec![],
            prober: Arc::new(crate::probe::DefaultRepoProber),
        }
    }

    /// Adds the user configuration to use.
    ///
    /// The configuration may contain user-selected patterns and packages, extra repositories, etc.
    pub fn with_config(mut self, config: &'a Config) -> Self {
        self.config = Some(config);
        self
    }

    /// Adds the software selection from the installer.
    ///
    /// Agama might require the installation of patterns and packages.
    pub fn with_selection(mut self, selection: &'a SoftwareSelection) -> Self {
        self.selection = Some(selection);
        self
    }

    /// Adds the kernel command-line options.
    pub fn with_kernel_cmdline(mut self, kernel_cmdline: KernelCmdline) -> Self {
        self.kernel_cmdline = kernel_cmdline;
        self
    }

    pub fn with_predefined_repositories(
        mut self,
        predefined_repositories: Vec<api::software::Repository>,
    ) -> Self {
        self.predefined_repositories = predefined_repositories;
        self
    }

    /// Sets a custom reachability prober.
    pub fn with_prober(mut self, prober: Arc<dyn RepoProber>) -> Self {
        self.prober = prober;
        self
    }

    /// Builds the [SoftwareState] combining all the sources.
    ///
    /// If local installation media is present, candidate remote repositories are probed
    /// concurrently and only reachable ones are added.
    pub async fn build(self) -> SoftwareState {
        let repositories = self.build_repositories().await;
        let mut state = self.to_software_state_with_repositories(repositories);

        if let Some(config) = self.config {
            self.add_user_config(&mut state, config);
        }

        if let Some(selection) = self.selection {
            self.add_selection(&mut state, selection);
        }

        state
    }

    /// Adds the elements from the user configuration.
    fn add_user_config(&self, state: &mut SoftwareState, config: &Config) {
        if let Some(product) = &config.product {
            self.add_user_product_config(state, product);
        }

        if let Some(software) = &config.software {
            self.add_user_software_config(state, software);
        }
    }

    /// Adds the elements from the user product configuration.
    fn add_user_product_config(&self, state: &mut SoftwareState, config: &ProductConfig) {
        if !state.allow_registration {
            return;
        }

        if config.registration_code.is_none() && config.registration_url.is_none() {
            return;
        }

        let product = self.product.id.clone();
        let version = self.product.version.clone().unwrap_or("1".to_string());

        let addons: Vec<_> = if let Some(addons_config) = &config.addons {
            addons_config
                .iter()
                .map(|c| Addon::new(&c.id, c.version.clone(), c.registration_code.clone()))
                .collect()
        } else {
            vec![]
        };

        state.registration = Some(RegistrationState {
            product,
            version,
            code: config.registration_code.clone(),
            email: config.registration_email.clone(),
            url: config.registration_url.clone(),
            addons,
        });
    }

    /// Adds the elements from the user software configuration.
    fn add_user_software_config(&self, state: &mut SoftwareState, config: &SoftwareConfig) {
        if let Some(repositories) = &config.extra_repositories {
            let extra = repositories.iter().map(Repository::from);
            state.repositories.extend(extra);

            // create map for gpg signatures
            for repo in repositories {
                if let Some(gpg_fingerprints) = &repo.gpg_fingerprints {
                    for fingerprint in gpg_fingerprints {
                        state.trusted_gpg_keys.push(RepoKey {
                            alias: repo.alias.clone(),
                            // remove all whitespaces to sanitize input
                            fingerprint: fingerprint.replace(" ", ""),
                        });
                    }
                }

                if repo.allow_unsigned == Some(true) {
                    state.unsigned_repos.push(repo.alias.clone());
                }
            }
        }

        if let Some(patterns) = &config.patterns {
            match patterns {
                PatternsConfig::PatternsList(list) => {
                    // reset list of product preselected patterns
                    state.resolvables.reset_user_patterns();
                    state.resolvables.extend_resolvables(
                        list,
                        ResolvableType::Pattern,
                        ResolvableSelection::Selected,
                    );
                }
                PatternsConfig::PatternsMap(map) => {
                    if let Some(add) = &map.add {
                        state.resolvables.extend_resolvables(
                            add,
                            ResolvableType::Pattern,
                            ResolvableSelection::Selected,
                        );
                    }

                    if let Some(remove) = &map.remove {
                        state.resolvables.extend_resolvables(
                            remove,
                            ResolvableType::Pattern,
                            ResolvableSelection::Removed,
                        );
                    }
                }
            }
        }

        if let Some(packages) = &config.packages {
            state.resolvables.extend_resolvables(
                packages,
                ResolvableType::Package,
                ResolvableSelection::Selected,
            );
        }

        if let Some(only_required) = config.only_required {
            state.options.only_required = only_required;
        }
    }

    /// It adds the software selection from Agama modules.
    fn add_selection(&self, state: &mut SoftwareState, selection: &SoftwareSelection) {
        for resolvable in selection.resolvables() {
            state.resolvables.add_or_replace_resolvable(
                &resolvable,
                ResolvableSelection::AutoSelected {
                    skip_if_missing: resolvable.optional,
                },
            );
        }
    }

    fn build_repo(i: usize, url: String) -> Repository {
        let alias = format!("{AGAMA_REPO_PREFIX}{i}");
        Repository {
            name: alias.clone(),
            alias,
            url,
            enabled: true,
            priority: None,
            autorefresh: true,
        }
    }

    /// Whether a predefined repository for the local (off-line) installation media is present.
    fn has_local_install_media(&self) -> bool {
        self.predefined_repositories
            .iter()
            .any(|repo| repo.alias == crate::service::INSTALLATION_REPO_ALIAS)
    }

    async fn build_repositories(&self) -> Vec<Repository> {
        let kernel_repos = self.kernel_cmdline.get_last("inst.install_url");
        let urls: Vec<&str> = if let Some(kernel_repos) = kernel_repos.as_deref() {
            kernel_repos.split(",").collect()
        } else {
            let product_urls: Vec<&str> = self
                .product
                .software
                .repositories()
                .iter()
                .map(|r| r.url.as_str())
                .collect();
            if self.has_local_install_media() {
                tracing::info!(
                    "Local installation media found; concurrently probing candidate remote repositories"
                );
                crate::probe::filter_reachable_urls(product_urls, self.prober.as_ref()).await
            } else {
                product_urls
            }
        };

        let mut repositories: Vec<_> = urls
            .into_iter()
            .enumerate()
            .map(|(i, url)| Self::build_repo(i, url.to_string()))
            .collect();

        // add all predefined repositories here
        for repo in self.predefined_repositories.iter() {
            repositories.push(Repository::from(repo));
        }

        repositories
    }

    fn add_patterns(&self, resolvables: &mut ResolvablesState) {
        let software = &self.product.software;
        resolvables.extend_resolvables(
            &software.mandatory_patterns,
            ResolvableType::Pattern,
            ResolvableSelection::AutoSelected {
                skip_if_missing: false,
            },
        );

        resolvables.extend_resolvables(
            &software.optional_patterns,
            ResolvableType::Pattern,
            ResolvableSelection::AutoSelected {
                skip_if_missing: true,
            },
        );

        for pattern in &software.user_patterns {
            if let UserPatternSpec::Object(user_pattern) = pattern {
                if user_pattern.selected {
                    resolvables.add_or_replace(
                        &user_pattern.name,
                        ResolvableType::Pattern,
                        ResolvableSelection::Selected,
                    )
                }
            }
        }

        // FIPS enabled, so add fips pattern
        if self.kernel_cmdline.get_last("fips") == Some("1".to_string()) {
            tracing::info!("fips detected, adding fips pattern");
            resolvables.add_or_replace(
                "fips",
                ResolvableType::Pattern,
                ResolvableSelection::AutoSelected {
                    skip_if_missing: false,
                },
            );
        }
    }

    fn add_packages(&self, resolvables: &mut ResolvablesState) {
        let software = &self.product.software;
        resolvables.extend_resolvables(
            &software.mandatory_packages,
            ResolvableType::Package,
            ResolvableSelection::AutoSelected {
                skip_if_missing: false,
            },
        );

        resolvables.extend_resolvables(
            &software.optional_packages,
            ResolvableType::Package,
            ResolvableSelection::AutoSelected {
                skip_if_missing: true,
            },
        );

        // hardcode here kernel as it is not in basic dependencies due to
        // containers, but for agama usage, it does not make sense to skip kernel
        // If needs arise, we can always add more smarter kernel selection later.
        resolvables.add_or_replace(
            software.kernel(),
            ResolvableType::Package,
            ResolvableSelection::AutoSelected {
                skip_if_missing: false,
            },
        );
    }

    fn build_resolvables(&self) -> ResolvablesState {
        let mut resolvables = ResolvablesState::default();
        self.add_patterns(&mut resolvables);
        self.add_packages(&mut resolvables);
        resolvables
    }

    fn to_software_state_with_repositories(&self, repositories: Vec<Repository>) -> SoftwareState {
        SoftwareState {
            product: self
                .product
                .software
                .base_product
                .clone()
                .expect("Expected a base product to be defined"),
            repositories,
            resolvables: self.build_resolvables(),
            registration: None,
            options: Default::default(),
            allow_registration: self.product.registration,
            trusted_gpg_keys: vec![],
            unsigned_repos: vec![],
        }
    }
}

impl SoftwareState {
    pub async fn build_from(
        product: &ProductSpec,
        config: &Config,
        selection: &SoftwareSelection,
        predefined_repositories: Vec<api::software::Repository>,
    ) -> Self {
        SoftwareStateBuilder::for_product(product)
            .with_config(config)
            .with_selection(selection)
            .with_kernel_cmdline(KernelCmdline::parse().unwrap_or_default())
            .with_predefined_repositories(predefined_repositories)
            .build()
            .await
    }
}

/// Defines a repository.
#[derive(Clone, Debug, PartialEq)]
pub struct Repository {
    pub alias: String,
    pub name: String,
    pub url: String,
    pub enabled: bool,
    pub priority: Option<u32>,
    pub autorefresh: bool,
}

impl From<&RepositoryConfig> for Repository {
    fn from(value: &RepositoryConfig) -> Self {
        Repository {
            name: value.name.as_ref().unwrap_or(&value.alias).clone(),
            alias: value.alias.clone(),
            url: value.url.clone(),
            enabled: value.enabled.unwrap_or(true),
            priority: value.priority.and_then(|p| u32::try_from(p).ok()),
            autorefresh: true, // extra repositories is always with autorefresh enabled
        }
    }
}

impl From<&agama_utils::api::software::Repository> for Repository {
    fn from(value: &agama_utils::api::software::Repository) -> Self {
        Repository {
            name: value.name.clone(),
            alias: value.alias.clone(),
            url: value.url.clone(),
            enabled: value.enabled,
            priority: None,
            autorefresh: value.autorefresh,
        }
    }
}

/// Holds states for resolvables.
///
/// Check the [ResolvableSelection] enum for possible states.
#[derive(Clone, Debug, Default)]
pub struct ResolvablesState(HashMap<(String, ResolvableType), ResolvableSelection>);

impl ResolvablesState {
    /// Add or replace the state for the resolvable with the given name and type.
    ///
    /// If the resolvable is auto selected and mandatory, it does not update the
    /// state.
    ///
    /// * `name`: resolvable name.
    /// * `r#type`: resolvable type.
    /// * `selection`: selection state.
    pub fn add_or_replace(
        &mut self,
        name: &str,
        r#type: ResolvableType,
        selection: ResolvableSelection,
    ) {
        if let Some(ResolvableSelection::AutoSelected { .. }) =
            self.0.get(&(name.to_string(), r#type))
        {
            tracing::debug!("Could not modify the {name} state because it is auto selected.");
            return;
        }
        self.0.insert((name.to_string(), r#type), selection);
    }

    /// Add or replace the state for the given resolvable.
    ///
    /// If the resolvable is auto selected and mandatory, it does not update the
    /// state.
    ///
    /// * `resolvable`: resolvable.
    /// * `selection`: selection state.
    pub fn add_or_replace_resolvable(
        &mut self,
        resolvable: &Resolvable,
        selection: ResolvableSelection,
    ) {
        self.add_or_replace(&resolvable.name, resolvable.r#type, selection);
    }

    /// Add or replace the state for multiple resolvables with the given type and selection.
    pub fn extend_resolvables<I, S>(
        &mut self,
        iter: I,
        r#type: ResolvableType,
        selection: ResolvableSelection,
    ) where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for name in iter {
            self.add_or_replace(name.as_ref(), r#type, selection);
        }
    }

    /// Reset the list of user selected patterns. It is useful if product preselects some and
    /// user then specify exact list of packages he wants.
    ///
    /// The automatic patterns are preserved.
    pub fn reset_user_patterns(&mut self) {
        self.0.retain(|(_name, typ), selection| {
            if typ != &ResolvableType::Pattern {
                return true;
            }

            selection != &ResolvableSelection::Selected
        });
    }

    /// Turns the list of resolvables into a vector.
    ///
    /// FIXME: return an interator instead.
    pub fn to_vec(&self) -> Vec<(String, ResolvableType, ResolvableSelection)> {
        let mut vector: Vec<_> = self
            .0
            .iter()
            .map(|(key, selection)| (key.0.to_string(), key.1, *selection))
            .collect();
        vector.sort_by(|a, b| a.0.cmp(&b.0));
        vector
    }
}

/// Define the wanted resolvable selection state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResolvableSelection {
    /// Selected by the user.
    Selected,
    /// Selected by the installer itself and whether it should be skipped if missing.
    AutoSelected { skip_if_missing: bool },
    /// Removed by the user. It allows to remove resolvables that might be auto-selected
    /// by the solver (e.g., recommended patterns).
    Removed,
}

impl ResolvableSelection {
    /// Returns true if the resolvable is auto-selected and should be skipped if missing.
    pub fn skip_if_missing(&self) -> bool {
        if let ResolvableSelection::AutoSelected { skip_if_missing } = self {
            return *skip_if_missing;
        }

        false
    }

    pub fn selected(&self) -> bool {
        matches!(
            self,
            ResolvableSelection::Selected | ResolvableSelection::AutoSelected { .. }
        )
    }
}

impl From<ResolvableSelection> for zypp_agama::ResolvableSelected {
    fn from(value: ResolvableSelection) -> Self {
        match value {
            ResolvableSelection::Selected => zypp_agama::ResolvableSelected::User,
            ResolvableSelection::AutoSelected { skip_if_missing: _ } => {
                zypp_agama::ResolvableSelected::Installation
            }
            ResolvableSelection::Removed => zypp_agama::ResolvableSelected::Not,
        }
    }
}

/// Software system options.
#[derive(Clone, Default, Debug)]
pub struct SoftwareOptions {
    /// Install only required packages (not recommended ones).
    pub only_required: bool,
}

#[derive(Clone)]
pub struct RegistrationState {
    pub product: String,
    pub version: String,
    // FIXME: the code should be optional.
    pub code: Option<String>,
    pub email: Option<String>,
    pub url: Option<Url>,
    pub addons: Vec<Addon>,
}

impl fmt::Debug for RegistrationState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            product,
            version,
            code,
            email,
            url,
            addons,
        } = self;

        f.debug_struct("RegistrationState")
            .field("product", product)
            .field("version", version)
            .field("code", &code.as_ref().map(|_| "[FILTERED]"))
            .field("email", email)
            .field("url", url)
            .field("addons", addons)
            .finish()
    }
}

#[derive(Clone)]
pub struct Addon {
    pub id: String,
    pub version: Option<String>,
    pub code: Option<String>,
}

impl fmt::Debug for Addon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { id, version, code } = self;

        f.debug_struct("Addon")
            .field("id", id)
            .field("version", version)
            .field("code", &code.as_ref().map(|_| "[FILTERED]"))
            .finish()
    }
}

impl Addon {
    pub fn new(id: &str, version: Option<String>, code: Option<String>) -> Self {
        Addon {
            id: id.to_string(),
            version,
            code,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use agama_utils::{
        api::software::{
            AddonConfig, Config, PatternsConfig, PatternsMap, ProductConfig, Repository,
            RepositoryConfig, SoftwareConfig,
        },
        kernel_cmdline::KernelCmdline,
        products::{ProductSpec, ProductTemplate},
    };
    use url::Url;

    use crate::model::{
        packages::ResolvableType,
        state::{Addon, RegistrationState, ResolvableSelection, SoftwareStateBuilder},
    };

    fn build_user_config(patterns: Option<PatternsConfig>) -> Config {
        let repo = RepositoryConfig {
            alias: "user-repo-0".to_string(),
            url: "http://example.net/repo".to_string(),
            name: None,
            product_dir: None,
            enabled: Some(true),
            priority: None,
            allow_unsigned: None,
            gpg_fingerprints: None,
        };

        let software = SoftwareConfig {
            patterns,
            extra_repositories: Some(vec![repo]),
            ..Default::default()
        };

        Config {
            software: Some(software),
            ..Default::default()
        }
    }

    fn build_product_spec(name: &str, mode: Option<&str>) -> ProductSpec {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../test/share/products.d/{}.yaml", name));
        let template = std::fs::read_to_string(&path).unwrap();
        let template: ProductTemplate = serde_yaml::from_str(&template).unwrap();
        template.to_product_spec(mode).unwrap()
    }

    #[tokio::test]
    async fn test_build_state() {
        let product = build_product_spec("tumbleweed", None);
        let config = Config::default();
        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .build()
            .await;

        assert_eq!(state.repositories.len(), 3);
        let aliases: Vec<_> = state.repositories.iter().map(|r| r.alias.clone()).collect();
        let expected_aliases = vec![
            "agama-0".to_string(),
            "agama-1".to_string(),
            "agama-2".to_string(),
        ];
        assert_eq!(expected_aliases, aliases);

        assert_eq!(state.product, "openSUSE".to_string());

        assert_eq!(
            state.resolvables.to_vec(),
            vec![
                (
                    "NetworkManager".to_string(),
                    ResolvableType::Package,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: false
                    }
                ),
                (
                    "enhanced_base".to_string(),
                    ResolvableType::Pattern,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: false
                    }
                ),
                (
                    "kernel-default".to_string(),
                    ResolvableType::Package,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: false
                    }
                ),
                (
                    "openSUSE-repos-Tumbleweed".to_string(),
                    ResolvableType::Package,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: false
                    }
                ),
                (
                    "os-prober".to_string(),
                    ResolvableType::Package,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: true
                    }
                ),
                (
                    "selinux".to_string(),
                    ResolvableType::Pattern,
                    ResolvableSelection::Selected
                ),
                (
                    "sudo-policy-wheel-auth-self".to_string(),
                    ResolvableType::Package,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: false
                    }
                )
            ]
        );
    }

    #[tokio::test]
    async fn test_add_user_repositories() {
        let product = build_product_spec("tumbleweed", None);
        let config = build_user_config(None);
        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .build()
            .await;

        assert_eq!(state.repositories.len(), 4);
        let aliases: Vec<_> = state.repositories.iter().map(|r| r.alias.clone()).collect();
        let expected_aliases = vec![
            "agama-0".to_string(),
            "agama-1".to_string(),
            "agama-2".to_string(),
            "user-repo-0".to_string(),
        ];
        assert_eq!(expected_aliases, aliases);
        assert_eq!(state.repositories[3].priority, None);
    }

    #[tokio::test]
    async fn test_add_user_repository_priority() {
        let product = build_product_spec("tumbleweed", None);
        let mut config = build_user_config(None);
        let repository = config
            .software
            .as_mut()
            .and_then(|s| s.extra_repositories.as_mut())
            .and_then(|r| r.first_mut())
            .unwrap();
        repository.priority = Some(30);

        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .build()
            .await;

        assert_eq!(state.repositories[3].priority, Some(30));
    }

    #[tokio::test]
    async fn test_add_patterns() {
        let product = build_product_spec("tumbleweed", None);
        let patterns = PatternsConfig::PatternsMap(PatternsMap {
            add: Some(vec!["gnome".to_string()]),
            remove: None,
        });
        let config = build_user_config(Some(patterns));

        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .build()
            .await;
        let patterns: Vec<_> = state
            .resolvables
            .to_vec()
            .into_iter()
            .filter(|(_, t, _)| *t == ResolvableType::Pattern)
            .collect();
        assert_eq!(
            patterns,
            vec![
                (
                    "enhanced_base".to_string(),
                    ResolvableType::Pattern,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: false
                    }
                ),
                (
                    "gnome".to_string(),
                    ResolvableType::Pattern,
                    ResolvableSelection::Selected
                ),
                (
                    "selinux".to_string(),
                    ResolvableType::Pattern,
                    ResolvableSelection::Selected
                ),
            ]
        );
    }

    #[tokio::test]
    async fn test_add_registration() {
        let product = build_product_spec("sles_161", Some("standard"));
        let mut config = build_user_config(None);
        config.product = ProductConfig {
            id: Some("SLES".to_string()),
            mode: Some("standard".to_string()),
            registration_code: Some("123456".to_string()),
            registration_url: Some(Url::parse("https://scc.suse.com").unwrap()),
            registration_email: Some("jane.doe@example.net".to_string()),
            addons: Some(vec![AddonConfig {
                id: "sle-ha".to_string(),
                version: Some("16.0".to_string()),
                registration_code: Some("ABCDEF".to_string()),
            }]),
        }
        .into();
        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .build()
            .await;

        let registration = state.registration.unwrap();
        assert_eq!(registration.code, Some("123456".to_string()));
        assert_eq!(
            registration.url,
            Some(Url::parse("https://scc.suse.com").unwrap())
        );
        assert_eq!(registration.email, Some("jane.doe@example.net".to_string()));

        let addon = registration.addons.first().unwrap();
        assert_eq!(&addon.id, "sle-ha");
        assert_eq!(addon.version, Some("16.0".to_string()));
        assert_eq!(addon.code, Some("ABCDEF".to_string()));
    }

    #[tokio::test]
    async fn test_remove_patterns() {
        let product = build_product_spec("tumbleweed", None);
        let patterns = PatternsConfig::PatternsMap(PatternsMap {
            add: None,
            remove: Some(vec!["selinux".to_string()]),
        });
        let config = build_user_config(Some(patterns));

        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .build()
            .await;
        let patterns: Vec<_> = state
            .resolvables
            .to_vec()
            .into_iter()
            .filter(|(_, t, _)| *t == ResolvableType::Pattern)
            .collect();
        assert_eq!(
            patterns,
            vec![
                (
                    "enhanced_base".to_string(),
                    ResolvableType::Pattern,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: false
                    }
                ),
                (
                    "selinux".to_string(),
                    ResolvableType::Pattern,
                    ResolvableSelection::Removed
                )
            ]
        );
    }

    #[tokio::test]
    async fn test_remove_mandatory_patterns() {
        let product = build_product_spec("tumbleweed", None);
        let patterns = PatternsConfig::PatternsMap(PatternsMap {
            add: None,
            remove: Some(vec!["enhanced_base".to_string()]),
        });
        let config = build_user_config(Some(patterns));

        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .build()
            .await;
        let patterns: Vec<_> = state
            .resolvables
            .to_vec()
            .into_iter()
            .filter(|(_, t, _)| *t == ResolvableType::Pattern)
            .collect();
        assert_eq!(
            patterns,
            vec![
                (
                    "enhanced_base".to_string(),
                    ResolvableType::Pattern,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: false
                    }
                ),
                (
                    "selinux".to_string(),
                    ResolvableType::Pattern,
                    ResolvableSelection::Selected
                )
            ]
        );
    }

    #[tokio::test]
    async fn test_replace_patterns_list() {
        let product = build_product_spec("tumbleweed", None);
        let patterns = PatternsConfig::PatternsList(vec!["gnome".to_string()]);
        let config = build_user_config(Some(patterns));

        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .build()
            .await;
        let patterns: Vec<_> = state
            .resolvables
            .to_vec()
            .into_iter()
            .filter(|(_, t, _)| *t == ResolvableType::Pattern)
            .collect();
        assert_eq!(
            patterns,
            vec![
                (
                    "enhanced_base".to_string(),
                    ResolvableType::Pattern,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: false
                    }
                ),
                (
                    "gnome".to_string(),
                    ResolvableType::Pattern,
                    ResolvableSelection::Selected,
                )
            ]
        );
    }

    #[tokio::test]
    async fn test_use_base_repositories() {
        let product = build_product_spec("tumbleweed", None);
        let patterns = PatternsConfig::PatternsList(vec!["gnome".to_string()]);
        let config = build_user_config(Some(patterns));

        let base_repo = Repository {
            alias: "install".to_string(),
            name: "install".to_string(),
            url: "hd:/run/initramfs/install".to_string(),
            enabled: false,
            predefined: true,
            autorefresh: false,
        };

        let repos = vec![base_repo];

        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .with_predefined_repositories(repos)
            .build()
            .await;

        let aliases: Vec<_> = state.repositories.iter().map(|r| r.alias.clone()).collect();
        let expected_aliases = vec![
            "agama-0".to_string(),
            "agama-1".to_string(),
            "agama-2".to_string(),
            "install".to_string(),
            "user-repo-0".to_string(),
        ];
        assert_eq!(expected_aliases, aliases);
    }

    #[tokio::test]
    async fn test_skips_unreachable_product_repositories_when_installation_media_present() {
        let product = build_product_spec("tumbleweed", None);
        let config = Config::default();

        let install_repo = Repository {
            alias: crate::service::INSTALLATION_REPO_ALIAS.to_string(),
            name: crate::service::INSTALLATION_REPO_ALIAS.to_string(),
            url: "hd:/install".to_string(),
            enabled: true,
            predefined: true,
            autorefresh: false,
        };

        let prober = Arc::new(crate::probe::MockRepoProber::all_unreachable());

        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .with_predefined_repositories(vec![install_repo])
            .with_prober(prober)
            .build()
            .await;

        let aliases: Vec<_> = state.repositories.iter().map(|r| r.alias.clone()).collect();
        assert_eq!(
            aliases,
            vec![crate::service::INSTALLATION_REPO_ALIAS.to_string()]
        );
    }

    #[tokio::test]
    async fn test_adds_reachable_product_repositories_when_installation_media_present() {
        let product = build_product_spec("tumbleweed", None);
        let config = Config::default();

        let install_repo = Repository {
            alias: crate::service::INSTALLATION_REPO_ALIAS.to_string(),
            name: crate::service::INSTALLATION_REPO_ALIAS.to_string(),
            url: "hd:/install".to_string(),
            enabled: true,
            predefined: true,
            autorefresh: false,
        };

        let prober = Arc::new(crate::probe::MockRepoProber::all_reachable());

        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .with_predefined_repositories(vec![install_repo])
            .with_prober(prober)
            .build()
            .await;

        let aliases: Vec<_> = state.repositories.iter().map(|r| r.alias.clone()).collect();
        assert_eq!(
            aliases,
            vec![
                "agama-0".to_string(),
                "agama-1".to_string(),
                "agama-2".to_string(),
                crate::service::INSTALLATION_REPO_ALIAS.to_string(),
            ]
        );
    }

    #[tokio::test]
    async fn test_partially_reachable_product_repositories_when_installation_media_present() {
        let product = build_product_spec("tumbleweed", None);
        let config = Config::default();

        let install_repo = Repository {
            alias: crate::service::INSTALLATION_REPO_ALIAS.to_string(),
            name: crate::service::INSTALLATION_REPO_ALIAS.to_string(),
            url: "hd:/install".to_string(),
            enabled: true,
            predefined: true,
            autorefresh: false,
        };

        let first_repo_url = product.software.repositories()[0].url.clone();
        let prober = Arc::new(crate::probe::MockRepoProber::with_reachable(&[
            &first_repo_url,
        ]));

        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .with_predefined_repositories(vec![install_repo])
            .with_prober(prober)
            .build()
            .await;

        let aliases: Vec<_> = state.repositories.iter().map(|r| r.alias.clone()).collect();
        assert_eq!(
            aliases,
            vec![
                "agama-0".to_string(),
                crate::service::INSTALLATION_REPO_ALIAS.to_string(),
            ],
            "only the product repository {} should be reachable, got repositories: {:#?}",
            first_repo_url,
            state.repositories
        );
    }

    #[tokio::test]
    async fn test_keeps_product_repositories_without_installation_media() {
        let product = build_product_spec("tumbleweed", None);
        let config = Config::default();

        let dud_repo = Repository {
            alias: "AgamaDriverUpdate".to_string(),
            name: "AgamaDriverUpdate".to_string(),
            url: "hd:/dud".to_string(),
            enabled: true,
            predefined: true,
            autorefresh: false,
        };

        let prober = Arc::new(crate::probe::MockRepoProber::all_unreachable());

        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .with_predefined_repositories(vec![dud_repo])
            .with_prober(prober)
            .build()
            .await;

        let aliases: Vec<_> = state.repositories.iter().map(|r| r.alias.clone()).collect();
        assert_eq!(
            aliases,
            vec![
                "agama-0".to_string(),
                "agama-1".to_string(),
                "agama-2".to_string(),
                "AgamaDriverUpdate".to_string(),
            ]
        );
    }

    #[tokio::test]
    async fn test_keeps_kernel_cmdline_repositories_with_installation_media_present() {
        let product = build_product_spec("tumbleweed", None);
        let kernel_cmdline = KernelCmdline::parse_str("inst.install_url=http://example.com/repo1");

        let install_repo = Repository {
            alias: crate::service::INSTALLATION_REPO_ALIAS.to_string(),
            name: crate::service::INSTALLATION_REPO_ALIAS.to_string(),
            url: "hd:/install".to_string(),
            enabled: true,
            predefined: true,
            autorefresh: false,
        };

        let prober = Arc::new(crate::probe::MockRepoProber::all_unreachable());

        let state = SoftwareStateBuilder::for_product(&product)
            .with_kernel_cmdline(kernel_cmdline)
            .with_predefined_repositories(vec![install_repo])
            .with_prober(prober)
            .build()
            .await;

        let aliases: Vec<_> = state.repositories.iter().map(|r| r.alias.clone()).collect();
        assert_eq!(
            aliases,
            vec![
                "agama-0".to_string(),
                crate::service::INSTALLATION_REPO_ALIAS.to_string(),
            ]
        );
    }

    #[test]
    fn test_extra_repositories_have_autorefresh_enabled() {
        let repo_config = RepositoryConfig {
            alias: "extra_repo".to_string(),
            name: None,
            url: "http://example.com/repo".to_string(),
            product_dir: None,
            enabled: Some(true),
            priority: None,
            allow_unsigned: None,
            gpg_fingerprints: None,
        };
        let repo = super::Repository::from(&repo_config);
        assert!(repo.autorefresh);
    }

    #[test]
    fn test_predefined_repositories_autorefresh_preserved() {
        let install_repo = Repository {
            alias: crate::service::INSTALLATION_REPO_ALIAS.to_string(),
            name: crate::service::INSTALLATION_REPO_ALIAS.to_string(),
            url: "hd:/install".to_string(),
            enabled: true,
            predefined: true,
            autorefresh: false,
        };
        let repo = super::Repository::from(&install_repo);
        assert!(!repo.autorefresh);

        let online_repo = Repository {
            alias: "remote_repo".to_string(),
            name: "remote_repo".to_string(),
            url: "http://example.com/repo".to_string(),
            enabled: true,
            predefined: true,
            autorefresh: true,
        };
        let repo = super::Repository::from(&online_repo);
        assert!(repo.autorefresh);
    }

    #[tokio::test]
    async fn test_mandatory_packages() {
        let product = build_product_spec("tumbleweed", None);
        let config = Config::default();
        let state = SoftwareStateBuilder::for_product(&product)
            .with_config(&config)
            .build()
            .await;

        let packages: Vec<_> = state
            .resolvables
            .to_vec()
            .into_iter()
            .filter(|(_, t, _)| *t == ResolvableType::Package)
            .collect();

        assert_eq!(
            packages,
            vec![
                (
                    "NetworkManager".to_string(),
                    ResolvableType::Package,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: false
                    }
                ),
                (
                    "kernel-default".to_string(),
                    ResolvableType::Package,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: false
                    }
                ),
                (
                    "openSUSE-repos-Tumbleweed".to_string(),
                    ResolvableType::Package,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: false
                    }
                ),
                (
                    "os-prober".to_string(),
                    ResolvableType::Package,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: true
                    }
                ),
                (
                    "sudo-policy-wheel-auth-self".to_string(),
                    ResolvableType::Package,
                    ResolvableSelection::AutoSelected {
                        skip_if_missing: false
                    }
                )
            ]
        );
    }

    #[tokio::test]
    async fn test_system_adds_default_kernel() {
        let product = build_product_spec("tumbleweed", None);

        let state = SoftwareStateBuilder::for_product(&product).build().await;

        let kernel = state
            .resolvables
            .to_vec()
            .into_iter()
            .find(|(name, r#type, _)| {
                name == "kernel-default" && *r#type == ResolvableType::Package
            });

        assert_eq!(
            kernel,
            Some((
                "kernel-default".to_string(),
                ResolvableType::Package,
                ResolvableSelection::AutoSelected {
                    skip_if_missing: false
                }
            ))
        );
    }

    #[tokio::test]
    async fn test_system_adds_custom_kernel() {
        let mut product = build_product_spec("tumbleweed", None);
        product.software.kernel = Some("kernel-rt".to_string());

        let state = SoftwareStateBuilder::for_product(&product).build().await;

        let kernel = state
            .resolvables
            .to_vec()
            .into_iter()
            .find(|(name, r#type, _)| name == "kernel-rt" && *r#type == ResolvableType::Package);

        assert_eq!(
            kernel,
            Some((
                "kernel-rt".to_string(),
                ResolvableType::Package,
                ResolvableSelection::AutoSelected {
                    skip_if_missing: false
                }
            ))
        );
    }

    #[tokio::test]
    async fn test_repositories_from_kernel_cmdline() {
        let product = build_product_spec("tumbleweed", None);
        let kernel_cmdline = KernelCmdline::parse_str(
            "inst.install_url=http://example.com/repo1,http://example.com/repo2",
        );

        let state = SoftwareStateBuilder::for_product(&product)
            .with_kernel_cmdline(kernel_cmdline)
            .build()
            .await;

        assert_eq!(state.repositories.len(), 2);
        assert_eq!(state.repositories[0].url, "http://example.com/repo1");
        assert_eq!(state.repositories[0].alias, "agama-0");
        assert_eq!(state.repositories[1].url, "http://example.com/repo2");
        assert_eq!(state.repositories[1].alias, "agama-1");
    }

    #[tokio::test]
    async fn test_single_repository_from_kernel_cmdline() {
        let product = build_product_spec("tumbleweed", None);
        let kernel_cmdline = KernelCmdline::parse_str("inst.install_url=http://example.com/repo1");

        let state = SoftwareStateBuilder::for_product(&product)
            .with_kernel_cmdline(kernel_cmdline)
            .build()
            .await;

        assert_eq!(state.repositories.len(), 1);
        assert_eq!(state.repositories[0].url, "http://example.com/repo1");
        assert_eq!(state.repositories[0].alias, "agama-0");
    }

    #[tokio::test]
    async fn test_repositories_fallback_to_product() {
        let product = build_product_spec("tumbleweed", None);
        let kernel_cmdline = KernelCmdline::default();

        let state = SoftwareStateBuilder::for_product(&product)
            .with_kernel_cmdline(kernel_cmdline)
            .build()
            .await;

        assert_eq!(state.repositories.len(), 3);
    }

    #[test]
    fn test_registration_state_debug() {
        let state = RegistrationState {
            product: "SLES".to_string(),
            version: "16.1".to_string(),
            code: Some("secret_code".to_string()),
            email: None,
            url: None,
            addons: vec![Addon {
                id: "sle-ha".to_string(),
                version: Some("16.0".to_string()),
                code: Some("secret_addon_code".to_string()),
            }],
        };

        let debug_output = format!("{:?}", state);
        assert!(debug_output.contains("code: Some(\"[FILTERED]\")"));
        assert!(!debug_output.contains("secret_code"));
        assert!(!debug_output.contains("secret_addon_code"));

        let state_no_code = RegistrationState {
            product: "SLES".to_string(),
            version: "16.1".to_string(),
            code: None,
            email: None,
            url: None,
            addons: vec![],
        };
        let debug_output_no_code = format!("{:?}", state_no_code);
        assert!(debug_output_no_code.contains("code: None"));
    }

    #[test]
    fn test_addon_debug() {
        let addon = Addon {
<<<<<<< HEAD
            id: "sle-ha".to_string(),
            version: Some("16.0".to_string()),
=======
            id: "sle-module-desktop-applications".to_string(),
            version: Some("16.1".to_string()),
>>>>>>> origin/SLE-16.1
            code: Some("secret_addon_code".to_string()),
        };

        let debug_output = format!("{:?}", addon);
        assert!(debug_output.contains("code: Some(\"[FILTERED]\")"));
        assert!(!debug_output.contains("secret_addon_code"));

        let addon_no_code = Addon {
<<<<<<< HEAD
            id: "sle-ha".to_string(),
            version: None,
=======
            id: "sle-module-basesystem".to_string(),
            version: Some("16.1".to_string()),
>>>>>>> origin/SLE-16.1
            code: None,
        };
        let debug_output_no_code = format!("{:?}", addon_no_code);
        assert!(debug_output_no_code.contains("code: None"));
    }
}
