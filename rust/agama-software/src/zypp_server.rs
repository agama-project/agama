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

use agama_security as security;
use agama_utils::{
    actor::Handler,
    api::{
        l10n,
        question::QuestionSpec,
        software::{Pattern, SelectedBy, SoftwareProposal, SystemInfo},
        Issue, Progress, Scope,
    },
    helpers::copy_dir_all,
    kernel_cmdline::KernelCmdline,
    products::ProductSpec,
    progress, question,
};
use camino::{Utf8Path, Utf8PathBuf};
use gettextrs::gettext;
use std::collections::HashMap;
use tokio::sync::{
    mpsc::{self, UnboundedSender},
    oneshot,
};
use zypp_agama::{errors::ZyppResult, ZyppError};

use crate::{
    callbacks::{self, ask_software_question},
    model::{
        packages::ResolvableTypeExt,
        registration::RegistrationError,
        state::{self, SoftwareState, AGAMA_REPO_PREFIX},
        WriteIssues,
    },
    service::DUD_REPO_ALIAS,
    state::{Addon, RegistrationState, RepoKey, ResolvableSelection, ResolvablesState},
    Registration, ResolvableType,
};

const GPG_KEYS: &str = "/usr/lib/rpm/gnupg/keys/gpg-*";

/// Whether the repository with the given alias is an installer-only repository
/// that must not end up in the target system.
fn is_installation_repo(alias: &str) -> bool {
    alias.starts_with(AGAMA_REPO_PREFIX) || alias == DUD_REPO_ALIAS
}

#[derive(thiserror::Error, Debug)]
pub enum ZyppDispatchError {
    #[error(transparent)]
    Zypp(#[from] ZyppError),
    #[error("libzypp error: {0}")]
    ZyppServer(#[from] Box<ZyppServerError>),
    #[error("Response channel closed")]
    ResponseChannelClosed,
    #[error("Target creation failed: {0}")]
    TargetCreationFailed(#[source] std::io::Error),
    #[error(transparent)]
    Progress(#[from] progress::service::Error),
}

impl From<ZyppServerError> for ZyppDispatchError {
    fn from(err: ZyppServerError) -> Self {
        Self::ZyppServer(Box::new(err))
    }
}

#[derive(thiserror::Error, Debug)]
pub enum ZyppServerError {
    #[error("Response channel closed")]
    ResponseChannelClosed,

    #[error("Receiver error: {0}")]
    RecvError(#[from] oneshot::error::RecvError),

    #[error("Sender error: {0}")]
    SendError(#[from] Box<mpsc::error::SendError<SoftwareAction>>),

    #[error("Error from libzypp: {0}")]
    ZyppError(#[from] zypp_agama::ZyppError),

    #[error("Could not find a mount point to calculate the used space")]
    MissingMountPoint,

    #[error("SSL error: {0}")]
    SSL(#[from] openssl::error::ErrorStack),

    #[error("Failed to copy to target system: {0}")]
    IO(#[from] std::io::Error),
}

impl From<mpsc::error::SendError<SoftwareAction>> for ZyppServerError {
    fn from(err: mpsc::error::SendError<SoftwareAction>) -> Self {
        Self::SendError(Box::new(err))
    }
}

pub type ZyppServerResult<R> = Result<R, ZyppServerError>;

pub enum SoftwareAction {
    Install(
        oneshot::Sender<ZyppServerResult<bool>>,
        Handler<progress::Service>,
        Handler<question::Service>,
    ),
    Finish(oneshot::Sender<ZyppServerResult<()>>),
    GetSystemInfo(ProductSpec, oneshot::Sender<ZyppServerResult<SystemInfo>>),
    GetProposal(
        ProductSpec,
        oneshot::Sender<ZyppServerResult<SoftwareProposal>>,
    ),
    Write {
        state: SoftwareState,
        progress: Handler<progress::Service>,
        l10n: Option<l10n::Proposal>,
        question: Handler<question::Service>,
        security: Handler<security::Service>,
        tx: oneshot::Sender<ZyppServerResult<WriteIssues>>,
    },
}

/// Registration status.
#[derive(Default)]
pub enum RegistrationStatus {
    #[default]
    NotRegistered,
    Registered(Box<Registration>),
    Failed(RegistrationError),
}

/// Software service server.
pub struct ZyppServer {
    receiver: mpsc::UnboundedReceiver<SoftwareAction>,
    registration: RegistrationStatus,
    root_dir: Utf8PathBuf,
    install_dir: Utf8PathBuf,
    trusted_keys: Vec<RepoKey>,
    unsigned_repos: Vec<String>,
    only_required: bool,
    save_solver_testcase: bool,
    ignore_dud_gpg: bool,
}

impl ZyppServer {
    /// Starts the software service loop and returns a client.
    ///
    /// The service runs on a separate thread and gets the client requests using a channel.
    pub fn start<P: AsRef<Utf8Path>>(
        root_dir: P,
        install_dir: P,
        cmdline: &KernelCmdline,
    ) -> ZyppServerResult<UnboundedSender<SoftwareAction>> {
        let (sender, receiver) = mpsc::unbounded_channel();

        let server = Self {
            receiver,
            root_dir: root_dir.as_ref().to_path_buf(),
            install_dir: install_dir.as_ref().to_path_buf(),
            registration: Default::default(),
            trusted_keys: vec![],
            unsigned_repos: vec![],
            only_required: false,
            save_solver_testcase: cmdline.get_last("inst.solver_testcase") == Some("1".to_string()),
            ignore_dud_gpg: cmdline.get_last("inst.dud_packages.gpg").as_deref() == Some("0"),
        };

        // drop the returned JoinHandle: the thread will be detached
        // but that's OK for it to run until the process dies
        std::thread::spawn(move || server.run());
        Ok(sender)
    }

    /// Runs the server dispatching the actions received through the input channel.
    fn run(mut self) -> Result<(), ZyppDispatchError> {
        let zypp = self.initialize_target_dir()?;

        loop {
            // what happens here is that we need synchronized code
            // and only for small async interface run it in blocking way. Receiver handling is done to explicit passing
            // of ownership as receiver do not implement Copy.
            // It creates own runtime here as we are on dedicated zypp thread and there is no tokio runtime yet. So we
            // create a new one with single thread to run tasks in its own dedicated thread.
            // unwrap OK: unwrap is fine as if we eat all IO resources, we are doomed, so failing is good solution
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let res = rt.spawn(async move { (self.receiver.recv().await, self.receiver) });
            // unwrap OK: receiver hopefuly should not panic when just receiving message
            let (action, receiver) = rt.block_on(res).unwrap();
            self.receiver = receiver;

            let Some(action) = action else {
                tracing::info!("Software action channel closed. So time for rest in peace.");
                break;
            };

            match self.dispatch(action, &zypp) {
                Ok(false) => {
                    break;
                }
                Err(error) => {
                    tracing::error!("Software dispatch error: {:?}", error);
                }
                _ => {}
            };
        }

        // drop explicitly zypp to release lock ASAP
        drop(zypp);
        Ok(())
    }

    /// Forwards the action to the appropriate handler.
    fn dispatch(
        &mut self,
        action: SoftwareAction,
        zypp: &zypp_agama::Zypp,
    ) -> Result<bool, ZyppDispatchError> {
        match action {
            SoftwareAction::Write {
                state,
                progress,
                l10n,
                question,
                security: security_srv,
                tx,
            } => {
                let mut security_callback = callbacks::Security::new(question.clone());
                self.write(
                    state,
                    progress,
                    l10n,
                    question,
                    security_srv,
                    &mut security_callback,
                    tx,
                    zypp,
                )?;
            }
            SoftwareAction::GetSystemInfo(product_spec, tx) => {
                self.system_info(product_spec, tx, zypp)?;
            }
            SoftwareAction::Install(tx, progress, question) => {
                tx.send(self.install(zypp, progress, question))
                    .map_err(|_| ZyppDispatchError::ResponseChannelClosed)?;
            }
            SoftwareAction::Finish(tx) => {
                self.finish(zypp, tx)?;
                // stop server after finish action to release zypp lock ASAP.
                return Ok(false);
            }
            SoftwareAction::GetProposal(product_spec, sender) => {
                self.proposal(product_spec, sender, zypp)?
            }
        }
        Ok(true)
    }

    // Install rpms
    fn install(
        &self,
        zypp: &zypp_agama::Zypp,
        progress: Handler<progress::Service>,
        question: Handler<question::Service>,
    ) -> ZyppServerResult<bool> {
        let mut download_callback =
            callbacks::CommitDownload::new(progress.clone(), question.clone());
        download_callback.set_ignore_dud_gpg(self.ignore_dud_gpg);
        let mut install_callback = callbacks::Install::new(progress.clone(), question.clone());
        let mut security_callback = callbacks::Security::new(question.clone());
        security_callback.set_trusted_gpg_keys(self.trusted_keys.clone());
        security_callback.set_unsigned_repos(self.unsigned_repos.clone());

        let packages_count = zypp.packages_count();
        // use packages count *2 as we need to download package and also install it
        let steps = (packages_count * 2) as usize;

        zypp.switch_target(self.install_dir.as_ref())?;
        let mut result;
        loop {
            // cast set progress as if we retry it can result in DupliciteProgress
            let _ = progress.cast(progress::message::SetProgress::new(Progress::new(
                Scope::Software,
                steps,
                gettext("Starting packages installation"),
            )));
            result = zypp.commit(
                &mut download_callback,
                &mut install_callback,
                &mut security_callback,
            )?;
            tracing::info!("libzypp commit ends with {}", result);
            if result {
                break;
            }

            let text =
                gettext("Packages download and installation failed. Would you like to retry?");
            let question_spec = QuestionSpec::new(&text, "retryInstallation").with_yes_no_actions();
            // TODO: it would be nice if we can in backend split between auto selected option and focused option
            // TODO: if needed we would need to extend C API to get more details about failure
            let answer = ask_software_question(&question, question_spec);
            // if there is error during asking question, then just consider it as not want to retry
            let Ok(answer) = answer else {
                break;
            };
            if answer.action == "No" {
                break;
            }
        }
        let res = progress.cast(progress::message::Finish::new(Scope::Software));
        tracing::info!("Software install finished. Progress result {:#?}", res);
        Ok(result)
    }

    fn read(&self, zypp: &zypp_agama::Zypp) -> Result<SoftwareState, ZyppError> {
        let repositories = zypp
            .list_repositories()?
            .into_iter()
            // filter out service managed repositories
            .filter(|repo| repo.service.is_none())
            .map(|repo| state::Repository {
                name: repo.user_name,
                alias: repo.alias,
                url: repo.url,
                enabled: repo.enabled,
                priority: None,
                autorefresh: repo.autorefresh,
            })
            .collect();

        // FIXME: read the real product. It is not a problem because it is replaced
        // later.
        let mut state = SoftwareState::new("SLES");
        state.repositories = repositories;
        Ok(state)
    }

    #[allow(clippy::too_many_arguments)]
    fn write(
        &mut self,
        state: SoftwareState,
        progress: Handler<progress::Service>,
        l10n: Option<l10n::Proposal>,
        _questions: Handler<question::Service>,
        security_srv: Handler<security::Service>,
        security: &mut callbacks::Security,
        tx: oneshot::Sender<ZyppServerResult<WriteIssues>>,
        zypp: &zypp_agama::Zypp,
    ) -> Result<(), ZyppDispatchError> {
        let mut issues = WriteIssues::default();
        let mut steps = vec![
            gettext("Updating the list of repositories"),
            gettext("Refreshing metadata from the repositories"),
            gettext("Calculating the software proposal"),
        ];
        if state.registration.is_some() {
            steps.insert(0, gettext("Registering the system"));
        }

        _ = progress.cast(progress::message::StartWithSteps::new(
            Scope::Software,
            steps,
        ));

        // TODO: add information about the current registration state
        let old_state = self.read(zypp)?;
        if let Some(registration_config) = &state.registration {
            self.update_registration(
                registration_config,
                zypp,
                security,
                &security_srv,
                &mut issues,
            );

            if !issues.is_empty() {
                return Self::send_issues_and_finish(issues, tx, progress);
            }

            // registration phase finishes
            progress.cast(progress::message::Next::new(Scope::Software))?;
        }

        self.trusted_keys = state.trusted_gpg_keys;
        security.set_trusted_gpg_keys(self.trusted_keys.clone());
        self.unsigned_repos = state.unsigned_repos;
        security.set_unsigned_repos(self.unsigned_repos.clone());

        let old_aliases: Vec<_> = old_state
            .repositories
            .iter()
            .map(|r| r.alias.clone())
            .collect();
        let aliases: Vec<_> = state.repositories.iter().map(|r| r.alias.clone()).collect();

        let to_add: Vec<_> = state
            .repositories
            .iter()
            .filter(|r| !old_aliases.contains(&r.alias))
            .collect();

        let to_remove: Vec<_> = old_state
            .repositories
            .iter()
            .filter(|r| !aliases.contains(&r.alias))
            .collect();
        for repo in &to_add {
            let result = zypp.add_repository(
                &repo.alias,
                &repo.url,
                repo.priority,
                repo.autorefresh,
                |percent, alias| {
                    tracing::info!("Adding repository {} ({}%)", alias, percent);
                    true
                },
            );

            if let Err(error) = result {
                let message = format!("Could not add the repository {}", repo.alias);
                issues
                    .software
                    .push(Issue::new("addRepo", &message).with_details(&error.to_string()));
            }
        }

        for repo in &to_remove {
            let result = zypp.remove_repository(&repo.alias, |percent, alias| {
                tracing::info!("Removing repository {} ({}%)", alias, percent);
                true
            });

            if let Err(error) = result {
                // TRANSLATORS: %s is the alias of the repository.
                let message = gettext("Could not remove the repository %s")
                    .as_str()
                    .replace("%s", &repo.alias);
                issues
                    .software
                    .push(Issue::new("removeRepo", &message).with_details(&error.to_string()));
            }
        }

        // all repos are added or removed as needed
        progress.cast(progress::message::Next::new(Scope::Software))?;
        let result = zypp.load_source(
            |percent, alias| {
                tracing::info!("Refreshing repositories: {} ({}%)", alias, percent);
                true
            },
            security,
        );

        if let Err(error) = result {
            let message = gettext("Could not read the repositories");
            issues
                .software
                .push(Issue::new("loadSource", &message).with_details(&error.to_string()));
        }

        // repositories refresh finished
        progress.cast(progress::message::Next::new(Scope::Software))?;

        // reset everything to start from scratch
        zypp.reset_resolvables();

        tracing::info!("Selecting base product: {}", &state.product);

        // FIXME: hotfix/workaround for bsc#1259311 - this should be removed after fixing the solver
        let result = match Self::find_release_package(&state.resolvables) {
            Some(package) => zypp.select_resolvable(
                &package,
                zypp_agama::ResolvableKind::Package,
                zypp_agama::ResolvableSelected::Installation,
            ),
            None => zypp.select_resolvable(
                &state.product,
                zypp_agama::ResolvableKind::Product,
                zypp_agama::ResolvableSelected::Installation,
            ),
        };

        if let Err(error) = result {
            tracing::info!(
                "Failed to find the product {} in the repositories: {}",
                &state.product,
                &error
            );

            let issue = if state.allow_registration && !self.is_registered() {
                let message = gettext("Failed to find the product in the repositories. You might need to register the system.");
                Issue::new("missingRegistration", &message).with_details(&error.to_string())
            } else {
                let message = gettext("Failed to find the product in the repositories.");
                Issue::new("missingProduct", &message).with_details(&error.to_string())
            };

            issues.software.push(issue);

            return Self::send_issues_and_finish(issues, tx, progress);
        }

        for (name, r#type, selection) in &state.resolvables.to_vec() {
            match selection {
                ResolvableSelection::AutoSelected { skip_if_missing } => {
                    issues.software.append(&mut self.select_resolvable(
                        zypp,
                        name,
                        *r#type,
                        zypp_agama::ResolvableSelected::Installation,
                        *skip_if_missing,
                    ));
                }
                ResolvableSelection::Selected => {
                    issues.software.append(&mut self.select_resolvable(
                        zypp,
                        name,
                        *r#type,
                        zypp_agama::ResolvableSelected::User,
                        false,
                    ));
                }
                // the removal is handled in a separate iteration to unselect resolvables selected
                // by dependencies
                ResolvableSelection::Removed => {}
            };
        }

        if let Some(proposal) = l10n {
            let locale = proposal.locale;
            zypp.select_locale(locale.language, locale.territory);
        }

        // if registered select products from add-on services
        if let RegistrationStatus::Registered(boxed_registration) = &self.registration {
            let registration = boxed_registration.as_ref();
            for name in registration.addon_product_service_names() {
                zypp.select_products_from_service(&name)?;
            }
        }

        self.only_required = state.options.only_required;
        tracing::info!("Install only required packages: {}", self.only_required);

        // run the solver to select the dependencies, ignore the errors, the solver runs again later
        // do not save the solver testcase in this intermediate step
        let _ = zypp.run_solver(self.only_required, false);

        // unselect packages including the autoselected dependencies
        for (name, r#type, selection) in &state.resolvables.to_vec() {
            if selection == &ResolvableSelection::Removed {
                self.unselect_resolvable(zypp, name, *r#type)
            };
        }

        if let Ok(false) = zypp.run_solver(self.only_required, self.save_solver_testcase) {
            let message = gettext("There are conflicts in the software selection");
            issues.software.push(Issue::new("conflict", &message));
        }

        Self::send_issues_and_finish(issues, tx, progress)
    }

    fn select_resolvable(
        &self,
        zypp: &zypp_agama::Zypp,
        name: &str,
        r#type: ResolvableType,
        reason: zypp_agama::ResolvableSelected,
        skip_if_missing: bool,
    ) -> Vec<Issue> {
        let mut issues = vec![];
        let result = zypp.select_resolvable(name, r#type.to_zypp_kind(), reason);

        if let Err(error) = result {
            if skip_if_missing {
                tracing::info!(
                    "Could not select '{}' but it should be skipped if missing.",
                    name
                );
            } else {
                // TRANSLATORS: the first %s is the kind of resolvable (e.g., "package")
                // and the second %s is the name of the resolvable.
                let message = gettext("Could not select %s '%s' for installation")
                    .as_str()
                    .replacen("%s", &r#type.to_string(), 1)
                    .replace("%s", name);
                issues.push(
                    Issue::new("selectResolvable", &message).with_details(&error.to_string()),
                );
            }
        }
        issues
    }

    fn unselect_resolvable(&self, zypp: &zypp_agama::Zypp, name: &str, r#type: ResolvableType) {
        if let Err(error) = zypp.unselect_resolvable(
            name,
            r#type.to_zypp_kind(),
            zypp_agama::ResolvableSelected::User,
        ) {
            tracing::info!("Could not unselect '{name}': {error}");
        }
    }

    fn finish(
        &mut self,
        zypp: &zypp_agama::Zypp,
        tx: oneshot::Sender<ZyppServerResult<()>>,
    ) -> Result<(), ZyppDispatchError> {
        if let Err(error) = self.remove_installation_only_repos(zypp) {
            tracing::warn!("Failed to remove the installation repositories: {error}");
            tx.send(Err(error))
                .map_err(|_| ZyppDispatchError::ResponseChannelClosed)?;
            return Ok(());
        }
        if let Err(error) = self.disable_local_repos(zypp) {
            tracing::warn!("Failed to disable local repositories: {error}");
            tx.send(Err(error))
                .map_err(|_| ZyppDispatchError::ResponseChannelClosed)?;
            return Ok(());
        }
        let _ = self.registration_finish(); // TODO: move it outside of zypp server as it do not need zypp lock

        self.modify_zypp_conf();

        if let Err(error) = self.modify_full_repo(zypp) {
            tracing::warn!("Failed to modify the full repository: {error}");
            tx.send(Err(error))
                .map_err(|_| ZyppDispatchError::ResponseChannelClosed)?;
            return Ok(());
        }
        if let Err(error) = self.copy_files() {
            tracing::warn!("Failed to copy zypp files: {error}");
            tx.send(Err(error))
                .map_err(|_| ZyppDispatchError::ResponseChannelClosed)?;
            return Ok(());
        }

        // if we fail to send ok, lets just ignore it
        let _ = tx.send(Ok(()));
        Ok(())
    }

    const ZYPP_DIRS: [&str; 5] = [
        "etc/zypp/services.d",
        "etc/zypp/repos.d",
        "etc/zypp/credentials.d",
        "var/cache/zypp",
        // the credentials from URLs are stored in the ~/.zypp/credentials.cat file
        "root/.zypp",
    ];
    fn copy_files(&self) -> ZyppServerResult<()> {
        for path in Self::ZYPP_DIRS {
            let source_path = self.root_dir.join(path);
            let target_path = self.install_dir.join(path);
            if source_path.exists() {
                copy_dir_all(&source_path, &target_path)?;
            }
        }
        Ok(())
    }

    fn modify_full_repo(&self, zypp: &zypp_agama::Zypp) -> ZyppServerResult<()> {
        let repos = zypp.list_repositories()?;
        // if url is invalid, then do not disable it and do not touch it
        let repos = repos
            .iter()
            .filter(|r| r.url.starts_with("dvd:/install?devices="));
        for r in repos {
            zypp.set_repository_url(&r.alias, "dvd:/install")?;
        }
        Ok(())
    }

    /// Removes the installer-only repositories (see [`is_installation_repo`]) so
    /// their `.repo` files and cached metadata are not copied to the target
    /// system by `copy_files`.
    ///
    /// This covers the installation repositories aliased `agama-0`, `agama-1`,
    /// etc. (see `build_repo` in `model::state`) as well as the Driver Update
    /// Disk repository. The exception is local repositories, as they are only disabled
    /// so it can be easily readd later for offline scenarios (bsc#1277466)
    fn remove_installation_only_repos(&self, zypp: &zypp_agama::Zypp) -> ZyppServerResult<()> {
        let repos = zypp.list_repositories()?;
        let installation_repos = repos.iter().filter(|r| is_installation_repo(&r.alias));
        for repo in installation_repos {
            // local repositories are disabled later, so do not remove them
            // invalid url is considered as remote and should be removed
            if repo.is_local().unwrap_or(false) {
                continue;
            }
            tracing::info!("Removing the installation repository {}", repo.alias);
            // Log the error and keep going: failing to remove one repository
            // should not prevent removing the rest.
            if let Err(error) = zypp.remove_repository(&repo.alias, |_, _| true) {
                tracing::warn!(
                    "Failed to remove the installation repository {}: {error}",
                    repo.alias
                );
            }
        }
        Ok(())
    }

    fn disable_local_repos(&self, zypp: &zypp_agama::Zypp) -> ZyppServerResult<()> {
        let repos = zypp.list_repositories()?;
        // if url is invalid, then do not disable it and do not touch it
        let repos = repos.iter().filter(|r| r.is_local().unwrap_or(false));
        for r in repos {
            zypp.disable_repository(&r.alias)?;
        }
        Ok(())
    }

    fn registration_finish(&mut self) -> ZyppServerResult<()> {
        let RegistrationStatus::Registered(registration) = &mut self.registration else {
            tracing::info!(
                "Skipping the copy of registration files because the system was not registered"
            );
            return Ok(());
        };

        if let Err(error) = registration.finish(&self.install_dir) {
            // just log error and continue as registration config is recoverable
            tracing::error!("Failed to finish the registration: {error}");
        };
        Ok(())
    }

    fn is_registered(&self) -> bool {
        matches!(self.registration, RegistrationStatus::Registered(_))
    }

    fn modify_zypp_conf(&self) {
        // write only if different from default
        if self.only_required {
            let contents = "# Use only hard dependencies as configured in installer\n[main]\nsolver.onlyRequires = true\n";
            let path = self.install_dir.join("etc/zypp/zypp.conf.d/installer.conf");
            let write_result = std::fs::write(path.as_path(), contents);
            if write_result.is_err() {
                tracing::error!("Failed to write {path}: {write_result:?}");
            }
        }
    }

    fn system_info(
        &self,
        product: ProductSpec,
        tx: oneshot::Sender<ZyppServerResult<SystemInfo>>,
        zypp: &zypp_agama::Zypp,
    ) -> Result<(), ZyppDispatchError> {
        let patterns = self.patterns(&product, zypp)?;
        // let registration = self.registration.as_ref().map(|r| r.to_registration_info());
        let registration = match &self.registration {
            RegistrationStatus::Registered(registration) => {
                Some(registration.to_registration_info())
            }
            _ => None,
        };

        let system_info = SystemInfo {
            patterns,
            registration,
        };

        tx.send(Ok(system_info))
            .map_err(|_| ZyppDispatchError::ResponseChannelClosed)?;
        Ok(())
    }

    fn user_patterns<'a>(
        &self,
        product: &'a ProductSpec,
        zypp: &zypp_agama::Zypp,
    ) -> ZyppResult<impl Iterator<Item = zypp_agama::Pattern> + use<'a, '_>> {
        let product_pattern_names: Vec<_> = product
            .software
            .user_patterns
            .iter()
            .map(|p| p.name())
            .collect();
        let repositories = zypp.list_repositories()?;
        let zypp_patterns = zypp.list_patterns()?;

        Ok(zypp_patterns.into_iter().filter(move |p| {
            // lets explain here logic for user selectable patterns
            // if pattern is listed in product pattern names then use it
            // else include only patterns coming from repository that is
            // NOT predefined as agama-* one neither from repository
            // added by base product registration
            if product_pattern_names.contains(&p.name.as_str()) {
                return true;
            }

            let repository = repositories.iter().find(|r| r.alias == p.repo_alias);
            let Some(repository) = repository else {
                tracing::error!(
                    "Unknown alias {} found in pattern selectable.",
                    p.repo_alias
                );
                return false;
            };
            if repository.alias.starts_with(AGAMA_REPO_PREFIX) {
                return false;
            }

            if let RegistrationStatus::Registered(registration) = &self.registration {
                repository.service.is_some()
                    && repository.service != registration.base_product_service_name()
            } else {
                false
            }
        }))
    }

    fn patterns(&self, product: &ProductSpec, zypp: &zypp_agama::Zypp) -> ZyppResult<Vec<Pattern>> {
        let preselected_patterns: Vec<_> = product
            .software
            .user_patterns
            .iter()
            .filter(|p| p.preselected())
            .map(|p| p.name())
            .collect();
        let desktop_patterns: Vec<_> = product
            .software
            .user_patterns
            .iter()
            .filter(|p| p.desktop())
            .map(|p| p.name())
            .collect();

        let patterns = self
            .user_patterns(product, zypp)?
            .map(|p| {
                let preselected = preselected_patterns.contains(&p.name.as_str());
                let desktop = desktop_patterns.contains(&p.name.as_str());
                Pattern {
                    name: p.name,
                    category: p.category,
                    description: p.description,
                    summary: p.summary,
                    order: p.order,
                    preselected,
                    desktop,
                }
            })
            .collect();
        Ok(patterns)
    }

    fn initialize_target_dir(&self) -> Result<zypp_agama::Zypp, ZyppDispatchError> {
        let target_dir = self.root_dir.as_path();
        if target_dir.exists() {
            _ = std::fs::remove_dir_all(target_dir);
        }

        std::fs::create_dir_all(target_dir.as_str())
            .map_err(ZyppDispatchError::TargetCreationFailed)?;

        let zypp = zypp_agama::Zypp::init_target(target_dir.as_str(), |text, step, total| {
            tracing::info!("Initializing target: {} ({}/{})", text, step, total);
        })?;

        self.import_gpg_keys(&zypp);
        tracing::info!("zypp initialized");
        Ok(zypp)
    }

    fn import_gpg_keys(&self, zypp: &zypp_agama::Zypp) {
        // unwrap OK: glob pattern is created by us
        for file in glob::glob(GPG_KEYS).unwrap() {
            match file {
                Ok(file) => {
                    if let Err(e) = zypp.import_gpg_key(&file.to_string_lossy()) {
                        tracing::error!("Failed to import GPG key: {}", e);
                    }
                }
                Err(e) => {
                    tracing::error!("Could not read GPG key file: {}", e);
                }
            }
        }
    }

    fn proposal(
        &self,
        product: ProductSpec,
        tx: oneshot::Sender<ZyppServerResult<SoftwareProposal>>,
        zypp: &zypp_agama::Zypp,
    ) -> Result<(), ZyppDispatchError> {
        let proposal = SoftwareProposal {
            used_space: self.used_space(zypp)?,
            patterns: self.patterns_selection(&product, zypp)?,
        };

        tx.send(Ok(proposal))
            .map_err(|_| ZyppDispatchError::ResponseChannelClosed)?;
        Ok(())
    }

    fn used_space(&self, zypp: &zypp_agama::Zypp) -> Result<i64, ZyppServerError> {
        // TODO: for now it just compute total size, but it can get info about partitions from storage and pass it to libzypp
        let mount_points = vec![zypp_agama::MountPoint {
            directory: "/".to_string(),
            filesystem: "btrfs".to_string(),
            grow_only: false, // not sure if it has effect as we install everything fresh
            used_size: 0,
        }];
        let computed_mount_points = zypp.count_disk_usage(mount_points)?;
        computed_mount_points
            .first()
            .map(|m| m.used_size)
            .ok_or(ZyppServerError::MissingMountPoint)
    }

    fn patterns_selection(
        &self,
        product: &ProductSpec,
        zypp: &zypp_agama::Zypp,
    ) -> Result<HashMap<String, SelectedBy>, ZyppServerError> {
        self.user_patterns(product, zypp)
            .map(|patterns| {
                patterns
                    .map(|pattern| {
                        // NOTE: cannot be implemented From as one lives in agama-utils which does not depend on zypp-agama and should not
                        // and other way it also does not make sense
                        let tag = match pattern.selected {
                            zypp_agama::ResolvableSelected::Installation => SelectedBy::Auto,
                            zypp_agama::ResolvableSelected::Not => SelectedBy::None,
                            zypp_agama::ResolvableSelected::Solver => SelectedBy::Auto,
                            zypp_agama::ResolvableSelected::User => SelectedBy::User,
                            zypp_agama::ResolvableSelected::Removed => SelectedBy::Removed,
                        };
                        (pattern.name.clone(), tag)
                    })
                    .collect()
            })
            .map_err(|e| e.into())
    }

    /// Update the registration status.
    ///
    /// Register the system and the add-ons. If it was not possible to register the system
    /// on a previous call to this function, do not try again. Otherwise, it might fail
    /// again.
    ///
    /// - `state`: wanted registration state.
    /// - `zypp`: zypp instance.
    /// - `issues`: list of issues to update.
    fn update_registration(
        &mut self,
        state: &RegistrationState,
        zypp: &zypp_agama::Zypp,
        security: &mut callbacks::Security,
        security_srv: &Handler<security::Service>,
        issues: &mut WriteIssues,
    ) {
        match &self.registration {
            RegistrationStatus::Failed(_) | RegistrationStatus::NotRegistered => {
                self.register_base_system(state, zypp, security, security_srv, issues);
            }
            RegistrationStatus::Registered(_) => {}
        };

        if !state.addons.is_empty() {
            self.register_addons(&state.addons, zypp, security, issues);
        }
    }

    fn register_base_system(
        &mut self,
        state: &RegistrationState,
        zypp: &zypp_agama::Zypp,
        security: &mut callbacks::Security,
        security_srv: &Handler<security::Service>,
        issues: &mut WriteIssues,
    ) {
        let mut registration =
            Registration::builder(self.root_dir.clone(), &state.product, &state.version);

        if let Some(code) = &state.code {
            registration = registration.with_code(code);
        }

        if let Some(email) = &state.email {
            registration = registration.with_email(email);
        }

        if let Some(url) = &state.url {
            registration = registration.with_url(url);
        }

        match registration.register(zypp, security, security_srv) {
            Ok(registration) => {
                self.registration = RegistrationStatus::Registered(Box::new(registration));
            }
            Err(error) => {
                issues.product.push(
                    Issue::new(
                        "systemRegistrationFailed",
                        &gettext("Failed to register the system"),
                    )
                    .with_details(&error.to_string()),
                );
                self.registration = RegistrationStatus::Failed(error);
            }
        }
    }

    fn register_addons(
        &mut self,
        addons: &Vec<Addon>,
        zypp: &zypp_agama::Zypp,
        security: &mut callbacks::Security,
        issues: &mut WriteIssues,
    ) {
        let RegistrationStatus::Registered(registration) = &mut self.registration else {
            tracing::error!("Could not register addons because the base system is not registered");
            return;
        };

        for addon in addons {
            if registration.is_addon_registered(addon) {
                tracing::info!("Skipping already registered add-on {}", &addon.id);
                continue;
            }
            if let Err(error) = registration.register_addon(zypp, security, addon) {
                let message = format!("Failed to register the add-on {}", addon.id);
                let issue_id = format!("addonRegistrationFailed[{}]", addon.id);
                let issue = Issue::new(&issue_id, &message).with_details(&error.to_string());
                issues.product.push(issue);
            }
        }
    }

    /// Ancillary function to send the issues and finish the progress early.
    fn send_issues_and_finish(
        issues: WriteIssues,
        tx: oneshot::Sender<ZyppServerResult<WriteIssues>>,
        progress: Handler<progress::Service>,
    ) -> Result<(), ZyppDispatchError> {
        if let Err(e) = tx.send(Ok(issues)) {
            tracing::error!("failed to send list of issues after write: {:?}", e);
            // It is OK to return ok, when tx is closed, we have no other way to indicate issue.
        }
        _ = progress.cast(progress::message::Finish::new(Scope::Software));
        Ok(())
    }

    // FIXME: hotfix/workaround for bsc#1259311 - check if a *-release package is selected to install
    // and if so then do not select the product to install, this should be removed after fixing the solver
    fn find_release_package(resolvables: &ResolvablesState) -> Option<String> {
        for (name, r#type, selection) in resolvables.to_vec() {
            if r#type == ResolvableType::Package
                && name.ends_with("-release")
                // uh, the "lsb-release" package actually does not provide any product...
                && name != "lsb-release"
                && selection.selected()
            {
                return Some(name);
            }
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::is_installation_repo;

    #[test]
    fn test_is_installation_repo() {
        // Aliases generated by the installer (see `build_repo`).
        assert!(is_installation_repo("agama-0"));
        assert!(is_installation_repo("agama-1"));
        assert!(is_installation_repo("agama-42"));
        // Any alias using the reserved prefix is considered installer-only.
        assert!(is_installation_repo("agama-extra"));
        // The Driver Update Disk repository is installer-only too.
        assert!(is_installation_repo("AgamaDriverUpdate"));

        // Repositories not managed by the installer are left untouched.
        assert!(!is_installation_repo("signed_repo"));
        assert!(!is_installation_repo("repo-agama-0"));
        assert!(!is_installation_repo(""));
    }

    // this test combines two tests as libzypp does not allow parallel tests, so I embed two into one
    #[test]
    fn test_remove_installation_only_repos_and_disable_local() {
        let temp_dir = tempfile::tempdir().unwrap();
        let root_dir = temp_dir.path().to_str().unwrap();

        // Init a RPM database to prevent init_target from failing
        let _ = std::process::Command::new("rpmdb")
            .args(["--root", root_dir, "--initdb"])
            .status();

        let repos_dir = temp_dir.path().join("etc/zypp/repos.d");
        std::fs::create_dir_all(&repos_dir).unwrap();

        std::fs::write(
            repos_dir.join("agama-1.repo"),
            "[agama-1]\nenabled=1\nbaseurl=dir:/tmp\n",
        )
        .unwrap();
        std::fs::write(
            repos_dir.join("agama-2.repo"),
            "[agama-2]\nenabled=1\nbaseurl=http://example.com\n",
        )
        .unwrap();
        std::fs::write(
            repos_dir.join("agama-3.repo"),
            "[agama-3]\nenabled=1\nbaseurl=test://invalid_url\n",
        )
        .unwrap();
        std::fs::write(
            repos_dir.join("other-repo.repo"),
            "[other-repo]\nenabled=1\nbaseurl=http://example.com/other\n",
        )
        .unwrap();

        let zypp = zypp_agama::Zypp::init_target(root_dir, |_, _, _| {}).unwrap();

        let server = super::ZyppServer {
            receiver: tokio::sync::mpsc::unbounded_channel().1,
            root_dir: temp_dir.path().to_path_buf().try_into().unwrap(),
            install_dir: temp_dir.path().to_path_buf().try_into().unwrap(),
            registration: Default::default(),
            trusted_keys: vec![],
            unsigned_repos: vec![],
            only_required: false,
            save_solver_testcase: false,
            ignore_dud_gpg: false,
        };

        server.remove_installation_only_repos(&zypp).unwrap();

        let remaining_repos = zypp.list_repositories().unwrap();
        let remaining_aliases: Vec<_> = remaining_repos.into_iter().map(|r| r.alias).collect();

        // agama-local should be kept because it is local
        assert!(remaining_aliases.contains(&"agama-1".to_string()));
        // agama-remote should be removed because it is remote and installation-only
        assert!(!remaining_aliases.contains(&"agama-2".to_string()));
        // agama-invalid should be removed because it is invalid (treated as remote) and installation-only
        assert!(!remaining_aliases.contains(&"agama-3".to_string()));
        // other-repo should be kept because it is not an installation-only repository
        assert!(remaining_aliases.contains(&"other-repo".to_string()));

        server.disable_local_repos(&zypp).unwrap();
        let remaining_repos = zypp.list_repositories().unwrap();
        let disabled_repos: Vec<_> = remaining_repos
            .iter()
            .filter(|r| !r.enabled)
            .map(|r| r.alias.clone())
            .collect();
        assert!(disabled_repos.len() == 1);
        assert!(disabled_repos.contains(&"agama-1".to_string()));

        let enabled_repos: Vec<_> = remaining_repos
            .into_iter()
            .filter(|r| r.enabled)
            .map(|r| r.alias)
            .collect();
        assert!(enabled_repos.len() == 1);
        assert!(enabled_repos.contains(&"other-repo".to_string()));
    }

    #[test]
    fn test_ignore_dud_packages_gpg_cmdline() {
        use agama_utils::kernel_cmdline::KernelCmdline;

        let cmdline = KernelCmdline::parse_str("inst.dud_packages.gpg=0");
        assert_eq!(
            cmdline.get_last("inst.dud_packages.gpg").as_deref(),
            Some("0")
        );

        let cmdline = KernelCmdline::parse_str("inst.dud_packages.gpg=1");
        assert_ne!(
            cmdline.get_last("inst.dud_packages.gpg").as_deref(),
            Some("0")
        );

        let cmdline = KernelCmdline::parse_str("inst.dud_packages.gpg=false");
        assert_ne!(
            cmdline.get_last("inst.dud_packages.gpg").as_deref(),
            Some("0")
        );

        let cmdline = KernelCmdline::parse_str("");
        assert_ne!(
            cmdline.get_last("inst.dud_packages.gpg").as_deref(),
            Some("0")
        );
    }
}
