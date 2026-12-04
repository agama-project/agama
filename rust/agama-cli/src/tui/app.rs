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

//! TUI application state and event handling.

use std::{net::IpAddr, time::Duration};

use agama_lib::{
    http::BaseHTTPClient,
    manager::ManagerHTTPClient,
    monitor::{InstallationStatus, MonitorUpdate},
    questions::http_client::HTTPClient as QuestionsHTTPClient,
};
use agama_utils::api::{question::Answer, status::Stage};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use gettextrs::gettext;
use i18n_format::i18n_format;
use ratatui::{
    layout::{Constraint, Layout, Rect},
    Frame,
};
use tokio::sync::mpsc;

use super::{
    data::{LicenseContent, ScreenData},
    editor::EditOutcome,
    l10n::{L10nOutcome, L10nScreen, L10nView},
    languages::Language,
    network::{uses_address, NetworkForm, NetworkOutcome, NetworkScreen, NetworkView},
    network_config::{
        apply_values, editable_definition, find_connection, network_update, wifi_definition,
        NotEditable,
    },
    quick_setup::{
        settings::{
            changes_product, config_request, rewrite_storage, sends_storage, ConfigRequest,
            ExistingContent, Values,
        },
        QuickSetup, QuickSetupOutcome, QuickSetupView,
    },
    screens::{self, IdleScreen},
    widgets::{action_for_key, Action, Dialog, Footer, Menu, Scroll, TextPopup},
    workflow::{decide, Decision, ScreenKind},
};
use crate::monitor::{MonitorOutcome, MonitorScreen, Products};

/// Time to wait for Agama to become busy after sending changes.
const OPERATION_TIMEOUT: Duration = Duration::from_secs(3);
/// How often the data is read again while the network screen is displayed (Agama does not
/// report network changes to the TUI).
const NETWORK_REFRESH: Duration = Duration::from_secs(5);

/// Messages processed by the application.
#[derive(Debug)]
pub enum Message {
    /// Terminal event.
    Terminal(Event),
    /// Update from the monitor.
    Monitor(MonitorUpdate),
    /// Data for the idle screens.
    Data(Box<Result<ScreenData, String>>),
    /// Agama did not become busy after an operation.
    OperationTimeout(u64),
    /// Time to read the data again for the network screen.
    NetworkRefresh(u64),
}

/// Why the application exits.
#[derive(Debug, PartialEq)]
pub enum Exit {
    /// The user quit.
    Quit,
    /// The installation finished or failed.
    Finished(InstallationStatus),
    /// The connection was lost.
    Disconnected,
    /// The monitor failed.
    Error(String),
}

/// What the event loop must do after handling a message.
#[derive(Debug, PartialEq)]
pub enum Command {
    /// Nothing special.
    None,
    /// Exit the application.
    Exit(Exit),
    /// Edit the configuration, starting from the given text (or the current configuration).
    Edit(Option<String>),
}

/// Popups displayed on top of the screens.
#[derive(Clone, Debug, PartialEq)]
pub enum Overlay {
    /// Configure menu.
    Configure { selected: usize },
    /// Message (e.g., an error).
    Message { title: String, text: String },
    /// The edited configuration is invalid.
    InvalidConfig { error: String, text: String },
    /// Text of a license.
    License { title: String, text: String },
    /// Confirmation to change the product (it resets the configuration).
    ConfirmProductChange(Box<Values>),
    /// Confirmation to change the connection the TUI uses (holds the configuration update and
    /// the connection id).
    ConfirmNetworkChange(Box<serde_json::Value>, String),
}

/// `network` sections of the configuration.
#[derive(Clone, Debug, Default)]
pub struct NetworkConfigs {
    /// From `/extended_config`: every connection, with its complete definition.
    pub extended: Option<serde_json::Value>,
    /// From `/config`: what the user configured.
    pub configured: Option<serde_json::Value>,
}

/// Operations against the server, abstracted to make the application testable.
#[allow(async_fn_in_trait)]
pub trait Backend {
    /// Fetches the data for the idle screens in the background. The result must be sent as
    /// [Message::Data].
    fn fetch_data(&self, sender: mpsc::Sender<Message>);
    /// Answers a question.
    async fn answer_question(&self, id: u32, answer: Answer) -> anyhow::Result<()>;
    /// Returns the current stage and whether there are issues.
    async fn install_check(&self) -> anyhow::Result<(Stage, bool)>;
    /// Starts the installation.
    async fn install(&self) -> anyhow::Result<()>;
    /// Sends a new configuration.
    async fn patch_config(&self, config: serde_json::Value) -> anyhow::Result<()>;
    /// Changes the locale and/or keymap of the installer.
    async fn configure_l10n(
        &self,
        locale: Option<String>,
        keymap: Option<String>,
    ) -> anyhow::Result<()>;
    /// Changes the language of the TUI texts. If the locale is not available on this machine,
    /// the language does not change.
    fn set_language(&self, locale: &str);
    /// Replaces the configuration.
    async fn put_config(&self, config: serde_json::Value) -> anyhow::Result<()>;
    /// Reads the text of a license.
    async fn fetch_license(&self, id: &str) -> anyhow::Result<LicenseContent>;
    /// Reads the storage config in use (the one set or the one generated for the product).
    async fn fetch_storage_config(&self) -> anyhow::Result<Option<serde_json::Value>>;
    /// Asks Agama to probe the storage devices (they are not known until a product is set).
    async fn probe_storage(&self) -> anyhow::Result<()>;
    /// Reads the `network` sections of the configuration.
    async fn fetch_network_configs(&self) -> anyhow::Result<NetworkConfigs>;
}

/// [Backend] using the HTTP API.
pub struct HttpBackend {
    pub http: BaseHTTPClient,
}

impl Backend for HttpBackend {
    fn fetch_data(&self, sender: mpsc::Sender<Message>) {
        let http = self.http.clone();
        tokio::spawn(async move {
            let result = ScreenData::fetch(&http).await.map_err(|e| format!("{e:#}"));
            let _ = sender.send(Message::Data(Box::new(result))).await;
        });
    }

    async fn answer_question(&self, id: u32, answer: Answer) -> anyhow::Result<()> {
        QuestionsHTTPClient::new(self.http.clone())
            .answer_question(id, answer)
            .await?;
        Ok(())
    }

    async fn install_check(&self) -> anyhow::Result<(Stage, bool)> {
        let manager = ManagerHTTPClient::new(self.http.clone());
        let status = manager.status().await?;
        let issues = manager.issues().await?;
        Ok((status.stage, !issues.is_empty()))
    }

    async fn install(&self) -> anyhow::Result<()> {
        ManagerHTTPClient::new(self.http.clone()).install().await?;
        Ok(())
    }

    async fn patch_config(&self, config: serde_json::Value) -> anyhow::Result<()> {
        crate::config::patch_config(&self.http, config).await
    }

    async fn configure_l10n(
        &self,
        locale: Option<String>,
        keymap: Option<String>,
    ) -> anyhow::Result<()> {
        let action =
            agama_utils::api::Action::ConfigureL10n(agama_utils::api::l10n::SystemConfig {
                locale,
                keymap,
            });
        self.http.post_void("/action", &action).await?;
        Ok(())
    }

    fn set_language(&self, locale: &str) {
        // A failure (locale missing on this machine) keeps the current language.
        let _ = gettextrs::setlocale(gettextrs::LocaleCategory::LcAll, locale);
    }

    async fn put_config(&self, config: serde_json::Value) -> anyhow::Result<()> {
        self.http.put_void("/config", &config).await?;
        Ok(())
    }

    async fn fetch_license(&self, id: &str) -> anyhow::Result<LicenseContent> {
        Ok(self.http.get(&format!("/licenses/{id}")).await?)
    }

    async fn fetch_storage_config(&self) -> anyhow::Result<Option<serde_json::Value>> {
        let config: serde_json::Value = self.http.get("/extended_config").await?;
        Ok(config.get("storage").filter(|s| !s.is_null()).cloned())
    }

    async fn probe_storage(&self) -> anyhow::Result<()> {
        let action = agama_utils::api::Action::Probe {
            only: Some(vec![agama_utils::api::scope::Scope::Storage]),
        };
        self.http.post_void("/action", &action).await?;
        Ok(())
    }

    async fn fetch_network_configs(&self) -> anyhow::Result<NetworkConfigs> {
        let (extended, configured) = tokio::try_join!(
            self.http.get::<serde_json::Value>("/extended_config"),
            self.http.get::<serde_json::Value>("/config"),
        )?;
        let network = |config: serde_json::Value| config.get("network").cloned();
        Ok(NetworkConfigs {
            extended: network(extended),
            configured: network(configured),
        })
    }
}

/// TUI application state.
pub struct App<B: Backend> {
    backend: B,
    sender: mpsc::Sender<Message>,
    monitor: MonitorScreen,
    data: Option<ScreenData>,
    data_error: Option<String>,
    screen: ScreenKind,
    scroll: Scroll,
    overlay: Option<Overlay>,
    pending_operation: Option<u64>,
    next_operation: u64,
    page: u16,
    l10n: L10nScreen,
    l10n_configured: bool,
    quick_setup: Option<QuickSetup>,
    /// Quick setup values whose storage must be sent once Agama reports the product.
    pending_storage: Option<Box<Values>>,
    /// Whether the quick setup screen was entered without a product (it gives way to the
    /// overview once Agama reports one, e.g. set from the JSON editor or another client).
    quick_setup_without_product: bool,
    /// Timer started when Agama is idle but does not report the quick setup product yet (it
    /// is refreshed a bit later than the end of the tasks).
    product_wait: Option<u64>,
    /// Screen to go back to after the monitor, when Agama got busy on its own (not because of
    /// an operation started by the TUI) while the user was on the language or quick setup
    /// screen. E.g., picking a language makes Agama adapt the proposal to it.
    resume_screen: Option<ScreenKind>,
    network: NetworkScreen,
    /// Screen the network screen was opened from (Back returns to it).
    network_origin: ScreenKind,
    /// Pending timer to refresh the network screen.
    network_refresh: Option<u64>,
    /// Whether the storage probing was already requested for quick setup.
    storage_probe_requested: bool,
    /// Addresses of the installer the TUI connects to (empty when it runs on it).
    remote_addresses: Vec<IpAddr>,
}

impl<B: Backend> App<B> {
    /// Creates the application.
    ///
    /// * `backend`: server operations.
    /// * `sender`: channel to send messages to the event loop.
    /// * `status`: initial installation status.
    /// * `products`: known products.
    /// * `settings`: connection and localization settings.
    pub fn new(
        backend: B,
        sender: mpsc::Sender<Message>,
        status: InstallationStatus,
        products: Products,
        settings: AppSettings,
    ) -> Self {
        Self {
            backend,
            sender,
            monitor: MonitorScreen::new(status, products),
            data: None,
            data_error: None,
            screen: ScreenKind::Monitor,
            scroll: Scroll::default(),
            overlay: None,
            pending_operation: None,
            next_operation: 0,
            page: 10,
            l10n: L10nScreen::new(settings.language, settings.local),
            l10n_configured: settings.l10n_configured,
            quick_setup: None,
            pending_storage: None,
            quick_setup_without_product: false,
            product_wait: None,
            resume_screen: None,
            network: NetworkScreen::default(),
            network_origin: ScreenKind::Overview,
            network_refresh: None,
            storage_probe_requested: false,
            remote_addresses: settings.remote_addresses,
        }
    }

    /// Current installation status.
    pub fn status(&self) -> &InstallationStatus {
        self.monitor.status()
    }

    /// Screen currently displayed.
    #[cfg(test)]
    pub fn screen(&self) -> ScreenKind {
        self.screen
    }

    /// Popup currently displayed.
    #[cfg(test)]
    pub fn overlay(&self) -> Option<&Overlay> {
        self.overlay.as_ref()
    }

    /// Requests the data for the idle screens.
    pub fn fetch_data(&self) {
        self.backend.fetch_data(self.sender.clone());
    }

    /// Chooses the screen from Agama's state. Returns the reason to exit, if any.
    pub fn refresh_screen(&mut self) -> Option<Exit> {
        if self.pending_operation.is_some() || self.pending_storage.is_some() {
            self.set_screen(ScreenKind::Monitor);
            return None;
        }

        let current = match self.resume_screen.unwrap_or(self.screen) {
            ScreenKind::QuickSetup
                if self.quick_setup_without_product && self.status().has_product() =>
            {
                None
            }
            screen => Some(screen),
        };
        match decide(self.status(), current, self.l10n_configured) {
            Decision::Exit => Some(Exit::Finished(self.status().clone())),
            Decision::Show(ScreenKind::Monitor) => {
                if matches!(
                    self.screen,
                    ScreenKind::L10n | ScreenKind::QuickSetup | ScreenKind::Network
                ) {
                    self.resume_screen = Some(self.screen);
                }
                self.set_screen(ScreenKind::Monitor);
                None
            }
            Decision::Show(kind) => {
                if self.resume_screen.take() == Some(kind) {
                    // Back where the user was, with the choices made so far.
                    self.screen = kind;
                } else {
                    self.set_screen(kind);
                }
                None
            }
        }
    }

    fn set_screen(&mut self, kind: ScreenKind) {
        if kind == self.screen {
            return;
        }
        self.screen = kind;
        self.scroll = Scroll::default();
        if kind == ScreenKind::L10n {
            self.l10n.reset();
        }
        match kind {
            // The values entered are kept while sending them (and when coming back on errors),
            // and while looking at the network.
            ScreenKind::Monitor | ScreenKind::Network => {}
            ScreenKind::QuickSetup => {
                self.quick_setup_without_product = !self.status().has_product();
                if self.quick_setup.is_none() {
                    self.quick_setup = self.data.as_ref().map(QuickSetup::new);
                }
            }
            _ => self.quick_setup = None,
        }
        if kind == ScreenKind::Monitor && matches!(self.overlay, Some(Overlay::Configure { .. })) {
            self.overlay = None;
        }
    }

    fn exit_or_none(exit: Option<Exit>) -> Command {
        match exit {
            Some(exit) => Command::Exit(exit),
            None => Command::None,
        }
    }

    /// Handles a message.
    pub async fn update(&mut self, message: Message) -> Command {
        let command = self.handle_message(message).await;
        if command == Command::None && self.pending_storage.is_some() {
            return self.send_pending_storage().await;
        }
        if command == Command::None {
            self.probe_storage_if_needed().await;
        }
        command
    }

    /// Without a product, Agama does not probe the storage devices, so quick setup could not
    /// offer any disk: ask for it once. Agama gets busy for a moment (the monitor is displayed)
    /// and quick setup comes back with the disks.
    async fn probe_storage_if_needed(&mut self) {
        let Some(data) = self.data.as_ref() else {
            return;
        };
        if self.storage_probe_requested
            || self.screen != ScreenKind::QuickSetup
            || data.system.storage.probed
            || self.status().has_product()
            || is_busy(self.status())
        {
            return;
        }
        self.storage_probe_requested = true;
        if let Err(error) = self.backend.probe_storage().await {
            // TRANSLATORS: title of a TUI error message
            self.show_message(gettext("Could not read the disks"), error);
        }
    }

    async fn handle_message(&mut self, message: Message) -> Command {
        match message {
            Message::Monitor(update) => self.handle_monitor_update(update),
            Message::Data(result) => {
                match *result {
                    Ok(data) => {
                        // Once configured, it stays so: a late answer to an older request must
                        // not bring the language screen back.
                        self.l10n_configured |= data.user_config.has_l10n();
                        if self.screen == ScreenKind::QuickSetup && self.quick_setup.is_none() {
                            self.quick_setup = Some(QuickSetup::new(&data));
                        }
                        if let Some(screen) = self.quick_setup.as_mut() {
                            screen.data_updated(&data);
                        }
                        self.data = Some(data);
                        self.data_error = None;
                    }
                    Err(error) => self.data_error = Some(error),
                }
                Command::None
            }
            Message::OperationTimeout(id) if self.product_wait == Some(id) => {
                self.product_wait = None;
                if is_busy(self.status()) || self.pending_operation.is_some() {
                    // Still working: wait again once it is idle.
                    return Command::None;
                }
                if self.pending_storage.take().is_some() {
                    return self.quick_setup_failed(gettext(
                        // TRANSLATORS: TUI error message
                        "The product could not be selected.",
                    ));
                }
                Command::None
            }
            Message::OperationTimeout(id) => {
                if self.pending_operation == Some(id) {
                    self.pending_operation = None;
                    let exit = self.refresh_screen();
                    if self.screen == ScreenKind::Network {
                        // Agama may apply network changes without getting busy.
                        self.fetch_data();
                    }
                    return Self::exit_or_none(exit);
                }
                Command::None
            }
            Message::NetworkRefresh(id) => {
                if self.network_refresh == Some(id) {
                    self.network_refresh = None;
                    let on_network = self.screen == ScreenKind::Network
                        || self.resume_screen == Some(ScreenKind::Network);
                    if on_network {
                        // While busy, the data is read anyway once Agama is idle again.
                        if !is_busy(self.status()) {
                            self.fetch_data();
                        }
                        self.schedule_network_refresh();
                    }
                }
                Command::None
            }
            Message::Terminal(event) => self.handle_terminal_event(event).await,
        }
    }

    fn handle_monitor_update(&mut self, update: MonitorUpdate) -> Command {
        match update {
            MonitorUpdate::Status(status) => {
                let old = self.status();
                let was_busy = is_busy(old);
                let now_busy = is_busy(&status);
                let issues_changed = old.issues != status.issues
                    || old.system_info.product_id != status.system_info.product_id;

                if !status.is_idle() || status.status.stage != Stage::Configuring {
                    // Agama is working on the operation.
                    self.pending_operation = None;
                }
                self.monitor.update_status(status);

                if (was_busy && !now_busy) || issues_changed {
                    self.fetch_data();
                }
                Self::exit_or_none(self.refresh_screen())
            }
            MonitorUpdate::Finished => Command::None,
            MonitorUpdate::Disconnected => Command::Exit(Exit::Disconnected),
            MonitorUpdate::Error(error) => Command::Exit(Exit::Error(error)),
        }
    }

    async fn handle_terminal_event(&mut self, event: Event) -> Command {
        let Event::Key(key) = event else {
            return Command::None;
        };
        if key.kind != KeyEventKind::Press {
            return Command::None;
        }
        if key.code == KeyCode::Char('c') && key.modifiers == KeyModifiers::CONTROL {
            return Command::Exit(Exit::Quit);
        }

        if self.overlay.is_some() {
            return self.handle_overlay_key(key).await;
        }

        if self.screen == ScreenKind::Monitor {
            return match self.monitor.handle_event(event) {
                MonitorOutcome::None => Command::None,
                MonitorOutcome::Quit => Command::Exit(Exit::Quit),
                MonitorOutcome::Answer {
                    question_id,
                    answer,
                } => {
                    if let Err(error) = self.backend.answer_question(question_id, answer).await {
                        // TRANSLATORS: title of a TUI error message
                        self.show_message(gettext("Could not answer the question"), error);
                    }
                    Command::None
                }
            };
        }

        if self.screen == ScreenKind::L10n {
            return self.handle_l10n_key(key).await;
        }

        if self.screen == ScreenKind::QuickSetup {
            return self.handle_quick_setup_key(key).await;
        }

        if self.screen == ScreenKind::Network {
            return self.handle_network_key(key).await;
        }

        let available = screens::actions(self.screen, self.status());
        if let Some(action) = action_for_key(&key, &available) {
            return self.perform(action).await;
        }
        self.scroll.handle_key(&key, self.page);
        Command::None
    }

    async fn handle_overlay_key(&mut self, key: KeyEvent) -> Command {
        match self.overlay.clone() {
            Some(Overlay::Configure { selected }) => {
                let items = screens::configure_items();
                match key.code {
                    KeyCode::Esc => self.overlay = None,
                    KeyCode::Down => {
                        self.overlay = Some(Overlay::Configure {
                            selected: (selected + 1).min(items.len().saturating_sub(1)),
                        })
                    }
                    KeyCode::Up => {
                        self.overlay = Some(Overlay::Configure {
                            selected: selected.saturating_sub(1),
                        })
                    }
                    KeyCode::Enter => {
                        if let Some(action) = items.get(selected).copied() {
                            self.overlay = None;
                            return self.perform(action).await;
                        }
                    }
                    _ => {
                        if let Some(action) = action_for_key(&key, &items) {
                            self.overlay = None;
                            return self.perform(action).await;
                        }
                    }
                }
                Command::None
            }
            Some(Overlay::Message { .. }) => {
                if action_for_key(&key, &[Action::Dismiss]).is_some() {
                    self.overlay = None;
                    return Self::exit_or_none(self.refresh_screen());
                }
                Command::None
            }
            Some(Overlay::License { .. }) => {
                if matches!(key.code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q')) {
                    self.overlay = None;
                } else {
                    self.scroll.handle_key(&key, self.page);
                }
                Command::None
            }
            Some(Overlay::ConfirmProductChange(values)) => {
                match action_for_key(&key, &[Action::Confirm, Action::Back]) {
                    Some(Action::Confirm) => {
                        self.overlay = None;
                        self.send_quick_setup(*values).await;
                    }
                    Some(Action::Back) => self.overlay = None,
                    _ => {}
                }
                Command::None
            }
            Some(Overlay::ConfirmNetworkChange(update, id)) => {
                match action_for_key(&key, &[Action::Confirm, Action::Back]) {
                    Some(Action::Confirm) => {
                        self.overlay = None;
                        self.send_network(*update, id).await;
                    }
                    Some(Action::Back) => self.overlay = None,
                    _ => {}
                }
                Command::None
            }
            Some(Overlay::InvalidConfig { text, .. }) => {
                match action_for_key(&key, &[Action::EditAgain, Action::Discard]) {
                    Some(Action::EditAgain) => {
                        self.overlay = None;
                        Command::Edit(Some(text))
                    }
                    Some(Action::Discard) => {
                        self.overlay = None;
                        Self::exit_or_none(self.refresh_screen())
                    }
                    _ => Command::None,
                }
            }
            None => Command::None,
        }
    }

    async fn handle_l10n_key(&mut self, key: KeyEvent) -> Command {
        let previous_language = self.l10n.language;
        let previous_keymap = self.l10n.keymap.clone();
        match self.l10n.handle_key(&key, self.data.as_ref()) {
            L10nOutcome::None => {}
            L10nOutcome::Language(language) => {
                let locale = language.locale();
                match self
                    .backend
                    .configure_l10n(Some(locale.clone()), None)
                    .await
                {
                    Ok(()) => {
                        self.backend.set_language(&locale);
                        // Texts provided by the server follow the new language.
                        self.fetch_data();
                    }
                    Err(error) => {
                        self.l10n.language = previous_language;
                        // TRANSLATORS: title of a TUI error message
                        self.show_message(gettext("Could not change the language"), error);
                    }
                }
            }
            L10nOutcome::Keymap(keymap) => {
                if let Err(error) = self.backend.configure_l10n(None, Some(keymap)).await {
                    self.l10n.keymap = previous_keymap;
                    // TRANSLATORS: title of a TUI error message
                    self.show_message(gettext("Could not change the keyboard"), error);
                }
            }
            L10nOutcome::Continue => return self.perform(Action::Continue).await,
            L10nOutcome::Network => self.open_network(),
            L10nOutcome::Quit => return Command::Exit(Exit::Quit),
        }
        Command::None
    }

    async fn handle_quick_setup_key(&mut self, key: KeyEvent) -> Command {
        let (Some(screen), Some(data)) = (self.quick_setup.as_mut(), self.data.as_ref()) else {
            // Still loading: only the actions that do not need the form.
            let available = [Action::ConfigureNetwork, Action::EditJson, Action::Quit];
            return match action_for_key(&key, &available) {
                Some(Action::ConfigureNetwork) => {
                    self.open_network();
                    Command::None
                }
                Some(Action::EditJson) => Command::Edit(None),
                Some(Action::Quit) => Command::Exit(Exit::Quit),
                _ => Command::None,
            };
        };
        match screen.handle_key(&key, data) {
            QuickSetupOutcome::None => {}
            QuickSetupOutcome::Continue(values) => {
                if screen.reopened && changes_product(&values, &screen.current) {
                    self.overlay = Some(Overlay::ConfirmProductChange(values));
                } else {
                    self.send_quick_setup(*values).await;
                }
            }
            QuickSetupOutcome::ReadLicense(id) => match self.backend.fetch_license(&id).await {
                Ok(license) => {
                    self.scroll = Scroll::default();
                    self.overlay = Some(Overlay::License {
                        title: license.name,
                        text: license.body,
                    });
                }
                Err(error) => {
                    // TRANSLATORS: title of a TUI error message
                    self.show_message(gettext("Could not read the license"), error);
                }
            },
            QuickSetupOutcome::EditJson => return Command::Edit(None),
            QuickSetupOutcome::Network => self.open_network(),
            QuickSetupOutcome::Back => {
                self.set_screen(ScreenKind::Overview);
                return Self::exit_or_none(self.refresh_screen());
            }
            QuickSetupOutcome::Quit => return Command::Exit(Exit::Quit),
        }
        Command::None
    }

    async fn handle_network_key(&mut self, key: KeyEvent) -> Command {
        match self.network.handle_key(&key, self.data.as_ref()) {
            NetworkOutcome::None => {}
            NetworkOutcome::Submit => self.submit_network().await,
            NetworkOutcome::NotEditable(id, reason) => {
                let text = match reason {
                    NotEditable::Controller => i18n_format!(
                        // TRANSLATORS: TUI message, {0} is a network connection name
                        "{0} is a bond or a bridge. Change it by editing the JSON configuration \
                         or in the web interface.",
                        &id
                    ),
                    NotEditable::Unknown => i18n_format!(
                        // TRANSLATORS: TUI message, {0} is a network connection name
                        "{0} cannot be edited here. Change it by editing the JSON configuration \
                         or in the web interface.",
                        &id
                    ),
                };
                // TRANSLATORS: title of a TUI message
                self.show_message(gettext("Connection not editable"), text);
            }
            NetworkOutcome::Back => return self.close_network(),
            NetworkOutcome::EditJson => return Command::Edit(None),
            NetworkOutcome::Quit => return Command::Exit(Exit::Quit),
        }
        Command::None
    }

    /// Builds the configuration update from the network form and sends it (asking first when
    /// it may cut the connection of the TUI).
    async fn submit_network(&mut self) {
        // TRANSLATORS: title of a TUI error message
        let title = gettext("Could not apply the network settings");
        let configs = match self.backend.fetch_network_configs().await {
            Ok(configs) => configs,
            Err(error) => return self.show_message(title, error),
        };
        let (id, definition) = match &self.network.form {
            Some(NetworkForm::Connection(form)) => {
                match editable_definition(configs.extended.as_ref(), &form.id) {
                    Ok(definition) => (form.id.clone(), apply_values(definition, &form.values())),
                    Err(_) => {
                        let text = i18n_format!(
                            // TRANSLATORS: TUI error message, {0} is a network connection name
                            "The connection {0} does not exist anymore.",
                            &form.id
                        );
                        return self.show_message(title, text);
                    }
                }
            }
            Some(NetworkForm::Wifi(form)) => {
                let existing = find_connection(configs.extended.as_ref(), &form.ssid);
                let definition =
                    wifi_definition(&form.ssid, form.security(), form.password(), existing);
                (form.ssid.clone(), definition)
            }
            None => return,
        };
        let update = serde_json::json!({
            "network": network_update(configs.configured.as_ref(), definition)
        });
        let in_use = self
            .data
            .as_ref()
            .is_some_and(|d| uses_address(&d.system.network, &id, &self.remote_addresses));
        if in_use {
            self.overlay = Some(Overlay::ConfirmNetworkChange(Box::new(update), id));
        } else {
            self.send_network(update, id).await;
        }
    }

    /// Sends a network update; the network screen is displayed again once it is applied, with
    /// the changed connection (`id`) selected.
    async fn send_network(&mut self, update: serde_json::Value, id: String) {
        match self.backend.patch_config(update).await {
            Ok(()) => {
                self.network.form = None;
                self.network.select_connection(&id);
                self.start_operation();
                self.resume_screen = Some(ScreenKind::Network);
            }
            Err(error) => {
                // TRANSLATORS: title of a TUI error message
                self.show_message(gettext("Could not apply the network settings"), error);
            }
        }
    }

    /// Sends the product, location and accounts of the quick setup; the storage follows once
    /// Agama reports the product (see [Self::send_pending_storage]).
    async fn send_quick_setup(&mut self, values: Values) {
        let Some(screen) = self.quick_setup.as_ref() else {
            return;
        };
        let request = config_request(&values, &screen.current);
        let storage = sends_storage(&values, &screen.initial, &screen.current);
        let result = match request {
            ConfigRequest::Patch(update) => self.backend.patch_config(update).await,
            ConfigRequest::Put(config) => self.backend.put_config(config).await,
        };
        match result {
            Ok(()) => {
                if storage {
                    self.pending_storage = Some(Box::new(values));
                }
                self.start_operation();
            }
            Err(error) => {
                // TRANSLATORS: title of a TUI error message
                self.show_message(gettext("Could not apply the settings"), error);
            }
        }
    }

    /// Sends the storage of the quick setup when Agama is idle and reports the product.
    async fn send_pending_storage(&mut self) -> Command {
        if self.pending_operation.is_some() || is_busy(self.status()) {
            return Command::None;
        }
        let Some(values) = self.pending_storage.take() else {
            return Command::None;
        };
        if self.status().system_info.product_id != values.product {
            // Agama reports the product a bit later; give up if it does not.
            self.pending_storage = Some(values);
            if self.product_wait.is_none() {
                self.product_wait = Some(self.start_timer());
            }
            return Command::None;
        }
        self.product_wait = None;
        let storage = match self.backend.fetch_storage_config().await {
            Ok(storage) => storage,
            Err(error) => return self.quick_setup_failed(format!("{error:#}")),
        };
        let disk = values.disk.clone().unwrap_or_default();
        let existing = values.existing.unwrap_or(ExistingContent::Delete);
        let Some(storage) = storage.and_then(|s| rewrite_storage(&s, &disk, existing)) else {
            return self.quick_setup_failed(gettext(
                // TRANSLATORS: TUI error message
                "The product does not propose a storage setup to place on the disk.",
            ));
        };
        let update = serde_json::json!({ "storage": storage });
        match self.backend.patch_config(update).await {
            Ok(()) => {
                self.start_operation();
                Command::None
            }
            Err(error) => self.quick_setup_failed(format!("{error:#}")),
        }
    }

    /// Goes back to the quick setup screen (with the values entered) and shows the error.
    fn quick_setup_failed(&mut self, error: String) -> Command {
        self.set_screen(ScreenKind::QuickSetup);
        // TRANSLATORS: title of a TUI error message
        self.show_message(gettext("Could not set up the storage"), error);
        Command::None
    }

    /// Copies the localization settings to the system to install and goes on.
    async fn apply_l10n(&mut self) {
        let settings = self.l10n.system_settings(self.data.as_ref());
        match self.backend.patch_config(settings).await {
            Ok(()) => {
                self.l10n_configured = true;
                self.start_operation();
            }
            Err(error) => {
                // TRANSLATORS: title of a TUI error message
                self.show_message(gettext("Could not apply the configuration"), error);
            }
        }
    }

    async fn perform(&mut self, action: Action) -> Command {
        match action {
            Action::Install => self.set_screen(ScreenKind::Install),
            Action::Issues => self.set_screen(ScreenKind::Issues),
            Action::Back => self.set_screen(ScreenKind::Overview),
            Action::Configure => self.overlay = Some(Overlay::Configure { selected: 0 }),
            Action::Quit => return Command::Exit(Exit::Quit),
            Action::Confirm => self.start_installation().await,
            Action::EditJson => return Command::Edit(None),
            Action::Language => self.set_screen(ScreenKind::L10n),
            Action::Network | Action::ConfigureNetwork => self.open_network(),
            Action::QuickSetup => {
                self.quick_setup = None;
                self.set_screen(ScreenKind::QuickSetup);
            }
            Action::Continue => self.apply_l10n().await,
            Action::EditAgain
            | Action::Discard
            | Action::Dismiss
            | Action::EditConnection
            | Action::Connect
            | Action::SwitchList
            | Action::Accept
            | Action::Cancel => {}
        }
        Command::None
    }

    async fn start_installation(&mut self) {
        match self.backend.install_check().await {
            Ok((Stage::Configuring, false)) => {}
            Ok(_) => {
                self.set_screen(ScreenKind::Overview);
                return;
            }
            Err(error) => {
                // TRANSLATORS: title of a TUI error message
                self.show_message(gettext("Could not start the installation"), error);
                return;
            }
        }

        match self.backend.install().await {
            Ok(()) => self.start_operation(),
            Err(error) => {
                self.show_message(gettext("Could not start the installation"), error);
            }
        }
    }

    /// Opens the network screen, remembering where to go back.
    fn open_network(&mut self) {
        if self.screen != ScreenKind::Network {
            self.network_origin = self.screen;
        }
        self.set_screen(ScreenKind::Network);
        if self.network_refresh.is_none() {
            self.schedule_network_refresh();
        }
    }

    /// Sends [Message::NetworkRefresh] after [NETWORK_REFRESH].
    fn schedule_network_refresh(&mut self) {
        self.next_operation += 1;
        let id = self.next_operation;
        self.network_refresh = Some(id);
        let sender = self.sender.clone();
        tokio::spawn(async move {
            tokio::time::sleep(NETWORK_REFRESH).await;
            let _ = sender.send(Message::NetworkRefresh(id)).await;
        });
    }

    /// Goes back to the screen the network screen was opened from, as it was left.
    fn close_network(&mut self) -> Command {
        // Not through set_screen: it would reset the language screen.
        self.screen = self.network_origin;
        self.scroll = Scroll::default();
        Self::exit_or_none(self.refresh_screen())
    }

    /// Displays the monitor until Agama becomes busy (or a timeout expires).
    fn start_operation(&mut self) {
        // The operation decides what comes next, not the screen it was started from.
        self.resume_screen = None;
        self.pending_operation = Some(self.start_timer());
        self.set_screen(ScreenKind::Monitor);
    }

    /// Sends [Message::OperationTimeout] with the returned id after [OPERATION_TIMEOUT].
    fn start_timer(&mut self) -> u64 {
        self.next_operation += 1;
        let id = self.next_operation;
        let sender = self.sender.clone();
        tokio::spawn(async move {
            tokio::time::sleep(OPERATION_TIMEOUT).await;
            let _ = sender.send(Message::OperationTimeout(id)).await;
        });
        id
    }

    fn show_message(&mut self, title: String, error: impl std::fmt::Display) {
        self.overlay = Some(Overlay::Message {
            title,
            text: format!("{error:#}"),
        });
    }

    /// Displays an error that happened before running the editor.
    pub fn show_edit_error(&mut self, error: impl std::fmt::Display) {
        // TRANSLATORS: title of a TUI error message
        self.show_message(gettext("Could not edit the configuration"), error);
    }

    /// Applies the result of editing the configuration.
    pub async fn apply_edit(&mut self, outcome: EditOutcome) -> Command {
        match outcome {
            EditOutcome::CannotStart(error) => {
                // TRANSLATORS: title of a TUI error message
                self.show_message(gettext("Could not start the editor"), error);
            }
            EditOutcome::Failed => {
                self.overlay = Some(Overlay::Message {
                    // TRANSLATORS: title of a TUI message
                    title: gettext("Changes ignored"),
                    text: gettext(
                        // TRANSLATORS: TUI message after closing the editor with an error
                        "Ignoring the changes because the editor was closed with an error code.",
                    ),
                });
            }
            EditOutcome::Unchanged => return Self::exit_or_none(self.refresh_screen()),
            EditOutcome::Invalid { error, text } => {
                self.overlay = Some(Overlay::InvalidConfig { error, text });
            }
            EditOutcome::Valid(config) => match self.backend.patch_config(config).await {
                Ok(()) => self.start_operation(),
                Err(error) => {
                    // TRANSLATORS: title of a TUI error message
                    self.show_message(gettext("Could not apply the configuration"), error);
                }
            },
        }
        Command::None
    }

    /// Draws the application.
    pub fn draw(&mut self, frame: &mut Frame) {
        let area = frame.area();
        self.page = area.height.saturating_sub(8).max(1);
        let product_name = self.monitor.product_name();

        if self.screen == ScreenKind::QuickSetup {
            let view = QuickSetupView {
                data: self.data.as_ref(),
                data_error: self.data_error.as_deref(),
                product_name,
            };
            frame.render_stateful_widget(view, area, &mut self.quick_setup);
        } else if self.screen == ScreenKind::Network {
            let view = NetworkView {
                data: self.data.as_ref(),
                data_error: self.data_error.as_deref(),
                product_name,
            };
            frame.render_stateful_widget(view, area, &mut self.network);
        } else if self.screen == ScreenKind::L10n {
            let view = L10nView {
                data: self.data.as_ref(),
                product_name,
            };
            frame.render_stateful_widget(view, area, &mut self.l10n);
        } else if self.screen == ScreenKind::Monitor {
            let layout = screens::layout(area, "");
            screens::render_title(product_name.as_deref(), layout.title, frame.buffer_mut());
            let [monitor_area] = Layout::vertical([Constraint::Fill(1)]).areas(layout.content);
            frame.render_widget(&mut self.monitor, monitor_area);
            if self.monitor.pending_question().is_none() {
                frame.render_widget(Footer::new(&[Action::Quit]), layout.footer);
            }
        } else {
            let screen = IdleScreen {
                kind: self.screen,
                status: self.monitor.status(),
                data: self.data.as_ref(),
                data_error: self.data_error.as_deref(),
                product_name,
            };
            frame.render_stateful_widget(screen, area, &mut self.scroll);
        }

        self.draw_overlay(frame, area);
    }

    fn draw_overlay(&mut self, frame: &mut Frame, area: Rect) {
        match &self.overlay {
            Some(Overlay::Configure { selected }) => {
                let items = screens::configure_items();
                // TRANSLATORS: title of the TUI configure menu
                let title = gettext("Configure");
                frame.render_widget(Menu::new(&title, &items, *selected), area);
            }
            Some(Overlay::Message { title, text }) => {
                frame.render_widget(Dialog::new(title, text, &[Action::Dismiss]), area);
            }
            Some(Overlay::InvalidConfig { error, .. }) => {
                // TRANSLATORS: title of the TUI message shown when the edited configuration is
                // not valid
                let title = gettext("Invalid configuration");
                frame.render_widget(
                    Dialog::new(&title, error, &[Action::EditAgain, Action::Discard]),
                    area,
                );
            }
            Some(Overlay::License { title, text }) => {
                frame.render_stateful_widget(TextPopup::new(title, text), area, &mut self.scroll);
            }
            Some(Overlay::ConfirmNetworkChange(..)) => {
                // TRANSLATORS: title of the TUI dialog to confirm changing a network connection
                let title = gettext("Change the connection in use?");
                let text = gettext(
                    // TRANSLATORS: TUI dialog to confirm changing a network connection
                    "This program is connected to the installer through this connection. \
                     Changing it may cut the session.",
                );
                frame.render_widget(
                    Dialog::new(&title, &text, &[Action::Confirm, Action::Back]),
                    area,
                );
            }
            Some(Overlay::ConfirmProductChange(_)) => {
                // TRANSLATORS: title of the TUI dialog to confirm changing the product
                let title = gettext("Change the product?");
                let text = gettext(
                    // TRANSLATORS: TUI dialog to confirm changing the product
                    "Settings not set here, such as software or network, go back to the defaults \
                     of the new product.",
                );
                frame.render_widget(
                    Dialog::new(&title, &text, &[Action::Confirm, Action::Back]),
                    area,
                );
            }
            None => {}
        }
    }
}

/// Settings to create the [App].
pub struct AppSettings {
    /// Whether the TUI runs on the installation machine.
    pub local: bool,
    /// Whether the configuration has localization settings.
    pub l10n_configured: bool,
    /// Language of the TUI texts.
    pub language: &'static Language,
    /// Addresses of the installer, when the TUI runs on another machine (changing the
    /// connection that has one of them may cut the session).
    pub remote_addresses: Vec<IpAddr>,
}

/// Whether Agama is busy or waiting for an answer.
fn is_busy(status: &InstallationStatus) -> bool {
    !status.is_idle() || status.questions.iter().any(|q| q.answer.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::test_fixtures::*;
    use crate::tui::data::{StorageAction, StorageProposal};
    use crate::tui::l10n::test_l10n_data as l10n_data;
    use crate::tui::languages::language_for_locale;
    use crate::tui::network::{test_network_data, NetworkList};
    use crate::tui::quick_setup::tests::quick_setup_data;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Calls {
        fetches: usize,
        answers: Vec<(u32, Answer)>,
        installs: usize,
        patches: Vec<serde_json::Value>,
        l10n_actions: Vec<(Option<String>, Option<String>)>,
        languages: Vec<String>,
        puts: Vec<serde_json::Value>,
        licenses: Vec<String>,
        storage_probes: usize,
        network_fetches: usize,
    }

    #[derive(Clone)]
    struct FakeBackend {
        calls: Arc<Mutex<Calls>>,
        stage: Stage,
        has_issues: bool,
        storage: Option<serde_json::Value>,
        fail_patch: bool,
        network: NetworkConfigs,
    }

    impl FakeBackend {
        fn new() -> Self {
            Self {
                calls: Arc::new(Mutex::new(Calls::default())),
                stage: Stage::Configuring,
                has_issues: false,
                storage: Some(serde_json::json!({ "drives": [{
                    "search": "/dev/vda",
                    "partitions": [{ "search": "*", "delete": true }, { "generate": "default" }]
                }] })),
                fail_patch: false,
                network: NetworkConfigs {
                    extended: test_network_data().config.network,
                    configured: Some(serde_json::json!({
                        "connections": [{ "id": "other", "method4": "disabled" }]
                    })),
                },
            }
        }
    }

    impl Backend for FakeBackend {
        fn fetch_data(&self, _sender: mpsc::Sender<Message>) {
            self.calls.lock().unwrap().fetches += 1;
        }

        async fn answer_question(&self, id: u32, answer: Answer) -> anyhow::Result<()> {
            self.calls.lock().unwrap().answers.push((id, answer));
            Ok(())
        }

        async fn install_check(&self) -> anyhow::Result<(Stage, bool)> {
            Ok((self.stage, self.has_issues))
        }

        async fn install(&self) -> anyhow::Result<()> {
            self.calls.lock().unwrap().installs += 1;
            Ok(())
        }

        async fn patch_config(&self, config: serde_json::Value) -> anyhow::Result<()> {
            if self.fail_patch {
                anyhow::bail!("rejected");
            }
            self.calls.lock().unwrap().patches.push(config);
            Ok(())
        }

        async fn configure_l10n(
            &self,
            locale: Option<String>,
            keymap: Option<String>,
        ) -> anyhow::Result<()> {
            self.calls
                .lock()
                .unwrap()
                .l10n_actions
                .push((locale, keymap));
            Ok(())
        }

        fn set_language(&self, locale: &str) {
            self.calls
                .lock()
                .unwrap()
                .languages
                .push(locale.to_string());
        }

        async fn put_config(&self, config: serde_json::Value) -> anyhow::Result<()> {
            self.calls.lock().unwrap().puts.push(config);
            Ok(())
        }

        async fn fetch_license(&self, id: &str) -> anyhow::Result<LicenseContent> {
            self.calls.lock().unwrap().licenses.push(id.to_string());
            Ok(LicenseContent {
                id: id.to_string(),
                name: "SLES license".to_string(),
                body: "You may use it.".to_string(),
            })
        }

        async fn fetch_storage_config(&self) -> anyhow::Result<Option<serde_json::Value>> {
            Ok(self.storage.clone())
        }

        async fn probe_storage(&self) -> anyhow::Result<()> {
            self.calls.lock().unwrap().storage_probes += 1;
            Ok(())
        }

        async fn fetch_network_configs(&self) -> anyhow::Result<NetworkConfigs> {
            self.calls.lock().unwrap().network_fetches += 1;
            Ok(self.network.clone())
        }
    }

    fn settings(local: bool, l10n_configured: bool) -> AppSettings {
        AppSettings {
            local,
            l10n_configured,
            language: language_for_locale("en_US.UTF-8").unwrap(),
            remote_addresses: vec![],
        }
    }

    fn app_with(
        backend: FakeBackend,
        status: InstallationStatus,
    ) -> (App<FakeBackend>, mpsc::Receiver<Message>) {
        app_with_settings(backend, status, settings(true, true))
    }

    fn app_with_settings(
        backend: FakeBackend,
        status: InstallationStatus,
        settings: AppSettings,
    ) -> (App<FakeBackend>, mpsc::Receiver<Message>) {
        let (tx, rx) = mpsc::channel(16);
        let mut app = App::new(backend, tx, status, products(), settings);
        app.refresh_screen();
        (app, rx)
    }

    fn no_product_status() -> InstallationStatus {
        let mut status = idle_status();
        status.system_info.product_id = None;
        status
    }

    /// App on the language screen with the l10n data loaded.
    async fn l10n_app(
        status: InstallationStatus,
        local: bool,
    ) -> (App<FakeBackend>, FakeBackend, mpsc::Receiver<Message>) {
        let backend = FakeBackend::new();
        let (mut app, rx) = app_with_settings(backend.clone(), status, settings(local, false));
        app.update(Message::Data(Box::new(Ok(l10n_data())))).await;
        if app.screen() != ScreenKind::L10n {
            app.update(char('c')).await;
            app.update(char('l')).await;
        }
        assert_eq!(app.screen(), ScreenKind::L10n);
        (app, backend, rx)
    }

    fn app(status: InstallationStatus) -> App<FakeBackend> {
        app_with(FakeBackend::new(), status).0
    }

    fn key(code: KeyCode) -> Message {
        Message::Terminal(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
    }

    fn char(c: char) -> Message {
        key(KeyCode::Char(c))
    }

    fn status(status: InstallationStatus) -> Message {
        Message::Monitor(MonitorUpdate::Status(status))
    }

    #[tokio::test]
    async fn test_initial_screens() {
        assert_eq!(app(idle_status()).screen(), ScreenKind::Overview);
        assert_eq!(app(busy_status()).screen(), ScreenKind::Monitor);
        assert_eq!(app(question_status()).screen(), ScreenKind::Monitor);
        let mut no_product = idle_status();
        no_product.system_info.product_id = None;
        assert_eq!(app(no_product).screen(), ScreenKind::QuickSetup);
    }

    #[tokio::test]
    async fn test_finished_exits_with_status() {
        let mut finished = idle_status();
        finished.status.stage = Stage::Finished;
        let mut app = app(busy_status());
        let command = app.update(status(finished.clone())).await;
        assert_eq!(command, Command::Exit(Exit::Finished(finished)));
    }

    #[tokio::test]
    async fn test_disconnected_and_error() {
        let mut app = app(idle_status());
        assert_eq!(
            app.update(Message::Monitor(MonitorUpdate::Disconnected))
                .await,
            Command::Exit(Exit::Disconnected)
        );
        assert_eq!(
            app.update(Message::Monitor(MonitorUpdate::Error("boom".to_string())))
                .await,
            Command::Exit(Exit::Error("boom".to_string()))
        );
    }

    #[tokio::test]
    async fn test_switch_to_monitor_and_back_on_external_changes() {
        let backend = FakeBackend::new();
        let (mut app, _rx) = app_with(backend.clone(), idle_status());
        app.update(status(busy_status())).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
        app.update(status(idle_status())).await;
        assert_eq!(app.screen(), ScreenKind::Overview);
        // Data is refreshed when Agama becomes idle.
        assert_eq!(backend.calls.lock().unwrap().fetches, 1);
    }

    #[tokio::test]
    async fn test_issues_change_refreshes_data() {
        let backend = FakeBackend::new();
        let (mut app, _rx) = app_with(backend.clone(), idle_status());
        app.update(status(issues_status())).await;
        assert_eq!(backend.calls.lock().unwrap().fetches, 1);
        assert_eq!(
            screens::actions(app.screen(), app.status()),
            [Action::Issues, Action::Configure, Action::Quit]
        );
    }

    #[tokio::test]
    async fn test_answer_question() {
        let backend = FakeBackend::new();
        let mut question = idle_status();
        question.questions = vec![yes_no_question(3)];
        let (mut app, _rx) = app_with(backend.clone(), question);
        app.update(key(KeyCode::Enter)).await;
        assert_eq!(
            backend.calls.lock().unwrap().answers,
            [(3, Answer::new("yes"))]
        );
    }

    #[tokio::test]
    async fn test_quit_and_ctrl_c() {
        let mut app = app(idle_status());
        assert_eq!(app.update(char('q')).await, Command::Exit(Exit::Quit));

        let mut app = super::tests::app(question_status());
        let ctrl_c = Message::Terminal(Event::Key(KeyEvent::new(
            KeyCode::Char('c'),
            KeyModifiers::CONTROL,
        )));
        assert_eq!(app.update(ctrl_c).await, Command::Exit(Exit::Quit));
    }

    #[tokio::test]
    async fn test_navigation() {
        let mut app = app(issues_status());
        app.update(char('i')).await;
        assert_eq!(app.screen(), ScreenKind::Issues);
        app.update(key(KeyCode::Esc)).await;
        assert_eq!(app.screen(), ScreenKind::Overview);

        let mut app = super::tests::app(idle_status());
        app.update(char('i')).await;
        assert_eq!(app.screen(), ScreenKind::Install);
        app.update(char('b')).await;
        assert_eq!(app.screen(), ScreenKind::Overview);
    }

    #[tokio::test]
    async fn test_unavailable_action_does_nothing() {
        let mut app = app(idle_status());
        // "Back" is not available on the overview.
        assert_eq!(app.update(char('b')).await, Command::None);
        assert_eq!(app.screen(), ScreenKind::Overview);
        // Confirm is only available on the install screen.
        app.update(char('c')).await;
        assert!(matches!(app.overlay(), Some(Overlay::Configure { .. })));
    }

    #[tokio::test]
    async fn test_issues_screen_returns_to_overview_when_resolved() {
        let mut app = app(issues_status());
        app.update(char('i')).await;
        app.update(status(idle_status())).await;
        assert_eq!(app.screen(), ScreenKind::Overview);
    }

    #[tokio::test]
    async fn test_install_screen_returns_to_overview_when_issues_appear() {
        let backend = FakeBackend::new();
        let (mut app, _rx) = app_with(backend.clone(), idle_status());
        app.update(char('i')).await;
        app.update(status(issues_status())).await;
        assert_eq!(app.screen(), ScreenKind::Overview);
        assert_eq!(backend.calls.lock().unwrap().installs, 0);
    }

    #[tokio::test]
    async fn test_confirm_installation() {
        let backend = FakeBackend::new();
        let (mut app, _rx) = app_with(backend.clone(), idle_status());
        app.update(char('i')).await;
        app.update(char('c')).await;
        assert_eq!(backend.calls.lock().unwrap().installs, 1);
        assert_eq!(app.screen(), ScreenKind::Monitor);

        // It stays on the monitor even if the next status is still idle...
        app.update(status(idle_status())).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
        // ...until Agama reports the installation.
        let mut installing = busy_status();
        installing.status.stage = Stage::Installing;
        app.update(status(installing)).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
    }

    #[tokio::test]
    async fn test_confirm_blocked_by_new_issues() {
        let mut backend = FakeBackend::new();
        backend.has_issues = true;
        let (mut app, _rx) = app_with(backend.clone(), idle_status());
        app.update(char('i')).await;
        app.update(char('c')).await;
        assert_eq!(backend.calls.lock().unwrap().installs, 0);
        assert_eq!(app.screen(), ScreenKind::Overview);
    }

    #[tokio::test]
    async fn test_operation_timeout() {
        let backend = FakeBackend::new();
        let (mut app, mut rx) = app_with(backend.clone(), idle_status());
        let command = app
            .apply_edit(EditOutcome::Valid(serde_json::json!({ "a": 1 })))
            .await;
        assert_eq!(command, Command::None);
        assert_eq!(app.screen(), ScreenKind::Monitor);
        assert_eq!(backend.calls.lock().unwrap().patches.len(), 1);

        tokio::time::pause();
        let message = rx.recv().await.unwrap();
        assert!(matches!(message, Message::OperationTimeout(1)));
        app.update(message).await;
        assert_eq!(app.screen(), ScreenKind::Overview);
    }

    #[tokio::test]
    async fn test_configure_menu() {
        let mut app = app(idle_status());
        app.update(char('c')).await;
        assert_eq!(app.overlay(), Some(&Overlay::Configure { selected: 0 }));
        app.update(key(KeyCode::Esc)).await;
        assert_eq!(app.overlay(), None);
        assert_eq!(app.screen(), ScreenKind::Overview);

        app.update(char('c')).await;
        app.update(key(KeyCode::Down)).await;
        app.update(key(KeyCode::Down)).await;
        app.update(key(KeyCode::Down)).await;
        assert_eq!(app.update(key(KeyCode::Enter)).await, Command::Edit(None));
        assert_eq!(app.overlay(), None);

        app.update(char('c')).await;
        app.update(key(KeyCode::Down)).await;
        app.update(key(KeyCode::Enter)).await;
        assert_eq!(app.screen(), ScreenKind::L10n);

        let mut app = super::tests::app(idle_status());
        app.update(char('c')).await;
        app.update(char('s')).await;
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
    }

    #[tokio::test]
    async fn test_start_on_l10n_screen() {
        let backend = FakeBackend::new();
        let (app, _rx) =
            app_with_settings(backend.clone(), no_product_status(), settings(true, false));
        assert_eq!(app.screen(), ScreenKind::L10n);

        let (app, _rx) =
            app_with_settings(backend.clone(), no_product_status(), settings(true, true));
        assert_eq!(app.screen(), ScreenKind::QuickSetup);

        let (app, _rx) = app_with_settings(backend, idle_status(), settings(true, false));
        assert_eq!(app.screen(), ScreenKind::Overview);
    }

    #[tokio::test]
    async fn test_pick_language() {
        let (mut app, backend, _rx) = l10n_app(no_product_status(), true).await;
        let fetches = backend.calls.lock().unwrap().fetches;

        // Moving the selection sends nothing.
        app.update(key(KeyCode::Right)).await;
        assert!(backend.calls.lock().unwrap().l10n_actions.is_empty());

        app.update(key(KeyCode::Enter)).await;
        let calls = backend.calls.lock().unwrap();
        assert_eq!(
            calls.l10n_actions,
            [(Some("es_ES.UTF-8".to_string()), None)]
        );
        assert_eq!(calls.languages, ["es_ES.UTF-8"]);
        assert_eq!(calls.fetches, fetches + 1);
        drop(calls);
        assert_eq!(app.screen(), ScreenKind::L10n);
    }

    #[tokio::test]
    async fn test_pick_keymap() {
        let (mut app, backend, _rx) = l10n_app(no_product_status(), true).await;
        app.update(key(KeyCode::Tab)).await;
        app.update(key(KeyCode::Enter)).await;
        for c in "spa".chars() {
            app.update(char(c)).await;
        }
        app.update(key(KeyCode::Enter)).await;
        assert_eq!(
            backend.calls.lock().unwrap().l10n_actions,
            [(None, Some("es".to_string()))]
        );
    }

    #[tokio::test]
    async fn test_keymap_read_only_remotely() {
        let (mut app, backend, _rx) = l10n_app(no_product_status(), false).await;
        app.update(key(KeyCode::Tab)).await;
        app.update(key(KeyCode::Enter)).await;
        // Enter picked the selected language, not a keymap.
        let calls = backend.calls.lock().unwrap();
        assert_eq!(
            calls.l10n_actions,
            [(Some("en_US.UTF-8".to_string()), None)]
        );
    }

    #[tokio::test]
    async fn test_l10n_screen_kept_while_idle() {
        let (mut app, _backend, _rx) = l10n_app(idle_status(), true).await;
        app.update(status(issues_status())).await;
        assert_eq!(app.screen(), ScreenKind::L10n);
        app.update(status(busy_status())).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
    }

    #[tokio::test]
    async fn test_continue_without_product() {
        let (mut app, backend, mut rx) = l10n_app(no_product_status(), true).await;
        app.update(key(KeyCode::Right)).await;
        app.update(key(KeyCode::Enter)).await;
        app.update(char('c')).await;
        assert_eq!(
            backend.calls.lock().unwrap().patches,
            [serde_json::json!({ "l10n": { "locale": "es_ES.UTF-8", "keymap": "us" } })]
        );
        assert_eq!(app.screen(), ScreenKind::Monitor);

        tokio::time::pause();
        let message = loop {
            let message = rx.recv().await.unwrap();
            if matches!(message, Message::OperationTimeout(_)) {
                break message;
            }
        };
        app.update(message).await;
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
    }

    #[tokio::test]
    async fn test_continue_with_product_and_nothing_to_copy() {
        let (mut app, backend, _rx) = l10n_app(idle_status(), false).await;
        // German is not offered by the product and the connection is remote.
        app.update(key(KeyCode::Left)).await;
        app.update(key(KeyCode::Enter)).await;
        app.update(char('c')).await;
        assert_eq!(
            backend.calls.lock().unwrap().patches,
            [serde_json::json!({ "l10n": {} })]
        );
        assert_eq!(app.screen(), ScreenKind::Monitor);
        app.update(status(busy_status())).await;
        app.update(status(idle_status())).await;
        assert_eq!(app.screen(), ScreenKind::Overview);
    }

    #[tokio::test]
    async fn test_edit_from_quick_setup() {
        let (mut app, _backend, _rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        assert_eq!(app.update(char('e')).await, Command::Edit(None));
    }

    #[tokio::test]
    async fn test_edit_unchanged() {
        let backend = FakeBackend::new();
        let (mut app, _rx) = app_with(backend.clone(), idle_status());
        assert_eq!(app.apply_edit(EditOutcome::Unchanged).await, Command::None);
        assert_eq!(app.screen(), ScreenKind::Overview);
        assert_eq!(app.overlay(), None);
        assert!(backend.calls.lock().unwrap().patches.is_empty());
    }

    #[tokio::test]
    async fn test_edit_failed_and_cannot_start() {
        let mut app = app(idle_status());
        app.apply_edit(EditOutcome::Failed).await;
        assert!(
            matches!(app.overlay(), Some(Overlay::Message { text, .. }) if text.contains("error code"))
        );
        app.update(key(KeyCode::Enter)).await;
        assert_eq!(app.overlay(), None);

        app.apply_edit(EditOutcome::CannotStart("No such file".to_string()))
            .await;
        assert!(matches!(
            app.overlay(),
            Some(Overlay::Message { title, text }) if title == "Could not start the editor" && text == "No such file"
        ));
    }

    #[tokio::test]
    async fn test_edit_invalid() {
        let backend = FakeBackend::new();
        let (mut app, _rx) = app_with(backend.clone(), idle_status());
        app.apply_edit(EditOutcome::Invalid {
            error: "invalid".to_string(),
            text: "{ bad".to_string(),
        })
        .await;
        assert_eq!(
            app.update(char('e')).await,
            Command::Edit(Some("{ bad".to_string()))
        );

        app.apply_edit(EditOutcome::Invalid {
            error: "invalid".to_string(),
            text: "{ bad".to_string(),
        })
        .await;
        assert_eq!(app.update(key(KeyCode::Esc)).await, Command::None);
        assert_eq!(app.overlay(), None);
        assert!(backend.calls.lock().unwrap().patches.is_empty());
    }

    #[tokio::test]
    async fn test_data_messages() {
        let mut app = app(idle_status());
        app.update(Message::Data(Box::new(Err("refused".to_string()))))
            .await;
        assert_eq!(app.data_error.as_deref(), Some("refused"));

        let mut data = ScreenData::default();
        data.proposal.storage = Some(StorageProposal {
            actions: vec![StorageAction::default()],
        });
        app.update(Message::Data(Box::new(Ok(data)))).await;
        assert!(app.data.is_some());
        assert!(app.data_error.is_none());
    }

    #[tokio::test]
    async fn test_draw_monitor_and_overlay() {
        use ratatui::{backend::TestBackend, Terminal};

        let mut app = app(busy_status());
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|f| app.draw(f)).unwrap();
        let lines = buffer_lines(terminal.backend().buffer());
        assert_eq!(lines[0], " Agama - openSUSE Tumbleweed");
        assert!(lines.iter().any(|l| l.contains("Status: Busy")));
        assert_eq!(lines[23], " [Q] Quit");

        let mut app = super::tests::app(idle_status());
        app.update(char('c')).await;
        terminal.draw(|f| app.draw(f)).unwrap();
        let text = buffer_lines(terminal.backend().buffer()).join("\n");
        assert!(text.contains("Quick setup [S]"));
        assert!(text.contains("Language and keyboard [L]"));
        assert!(text.contains("Network [N]"));
        assert!(text.contains("Edit JSON configuration [E]"));
        assert!(text.contains("Esc to close"));
    }

    /// App on the quick setup screen with the quick setup data loaded.
    async fn quick_setup_app(
        status: InstallationStatus,
        config: serde_json::Value,
    ) -> (App<FakeBackend>, FakeBackend, mpsc::Receiver<Message>) {
        quick_setup_app_with(FakeBackend::new(), status, config).await
    }

    async fn quick_setup_app_with(
        backend: FakeBackend,
        status: InstallationStatus,
        config: serde_json::Value,
    ) -> (App<FakeBackend>, FakeBackend, mpsc::Receiver<Message>) {
        let (mut app, rx) = app_with_settings(backend.clone(), status, settings(true, true));
        app.update(Message::Data(Box::new(Ok(quick_setup_data(config)))))
            .await;
        if app.screen() != ScreenKind::QuickSetup {
            app.update(char('c')).await;
            app.update(char('s')).await;
        }
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        (app, backend, rx)
    }

    async fn keys(app: &mut App<FakeBackend>, codes: &[KeyCode]) {
        for code in codes {
            app.update(key(*code)).await;
        }
    }

    async fn type_text(app: &mut App<FakeBackend>, text: &str) {
        for c in text.chars() {
            app.update(char(c)).await;
        }
    }

    /// Fills the form for a new installation: Tumbleweed, sda with the given keys for its
    /// content (Right: delete, Right Right: resize), root password "secret".
    async fn fill_new_installation(app: &mut App<FakeBackend>, existing: &[KeyCode]) {
        use KeyCode::*;
        keys(app, &[Enter, Enter, Tab, Enter, Enter, Tab]).await;
        keys(app, existing).await;
        keys(app, &[Tab, Right, Right, Right, Tab]).await;
        type_text(app, "secret").await;
        keys(app, &[Tab]).await;
        type_text(app, "secret").await;
        keys(app, &[Tab]).await;
    }

    fn with_product(product: &str) -> InstallationStatus {
        let mut status = idle_status();
        status.system_info.product_id = Some(product.to_string());
        status
    }

    fn quick_setup_values(app: &App<FakeBackend>) -> Values {
        app.quick_setup
            .as_ref()
            .unwrap()
            .values(app.data.as_ref().unwrap())
    }

    #[tokio::test]
    async fn test_quick_setup_new_installation() {
        let (mut app, backend, _rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        fill_new_installation(&mut app, &[KeyCode::Right]).await;
        app.update(char('c')).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
        assert_eq!(
            backend.calls.lock().unwrap().patches,
            [serde_json::json!({
                "product": { "id": "Tumbleweed" },
                "l10n": { "timezone": "Europe/Berlin" },
                "root": { "password": "secret", "hashedPassword": false }
            })]
        );

        // Agama works on it, then reports the product: the storage follows.
        app.update(status(busy_status())).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
        app.update(status(with_product("Tumbleweed"))).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
        assert_eq!(
            backend.calls.lock().unwrap().patches[1],
            serde_json::json!({ "storage": { "drives": [{
                "search": "/dev/sda",
                "partitions": [{ "search": "*", "delete": true }, { "generate": "default" }]
            }] } })
        );

        app.update(status(busy_status())).await;
        app.update(status(with_product("Tumbleweed"))).await;
        assert_eq!(app.screen(), ScreenKind::Overview);
        assert_eq!(backend.calls.lock().unwrap().patches.len(), 2);
    }

    #[tokio::test]
    async fn test_quick_setup_keeping_existing_data() {
        let (mut app, backend, _rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        fill_new_installation(&mut app, &[KeyCode::Right, KeyCode::Right]).await;
        app.update(char('c')).await;
        app.update(status(busy_status())).await;
        app.update(status(with_product("Tumbleweed"))).await;
        let patches = backend.calls.lock().unwrap().patches.clone();
        assert_eq!(
            patches[1]["storage"]["drives"][0]["partitions"][0],
            serde_json::json!({ "search": "*", "size": { "min": 0, "max": "current" } })
        );
    }

    #[tokio::test]
    async fn test_quick_setup_missing_values_sends_nothing() {
        let (mut app, backend, _rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        app.update(char('c')).await;
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        assert!(!app.quick_setup.as_ref().unwrap().problems.is_empty());
        assert!(backend.calls.lock().unwrap().patches.is_empty());
    }

    #[tokio::test]
    async fn test_quick_setup_failing_request() {
        let mut backend = FakeBackend::new();
        backend.fail_patch = true;
        let (mut app, _backend, _rx) = quick_setup_app_with(
            backend,
            no_product_status(),
            serde_json::json!({ "l10n": {} }),
        )
        .await;
        fill_new_installation(&mut app, &[KeyCode::Right]).await;
        app.update(char('c')).await;
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        assert!(matches!(
            app.overlay(),
            Some(Overlay::Message { text, .. }) if text.contains("rejected")
        ));
        // The values entered are still there.
        assert_eq!(quick_setup_values(&app).root_password, "secret");
    }

    #[tokio::test]
    async fn test_quick_setup_product_reported_later() {
        let (mut app, backend, _rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        fill_new_installation(&mut app, &[KeyCode::Right]).await;
        app.update(char('c')).await;
        app.update(status(busy_status())).await;
        // Idle, but the product is refreshed later (on IssuesChanged).
        app.update(status(no_product_status())).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
        app.update(status(with_product("Tumbleweed"))).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
        let patches = backend.calls.lock().unwrap().patches.clone();
        assert_eq!(patches.len(), 2);
        assert_eq!(patches[1]["storage"]["drives"][0]["search"], "/dev/sda");
    }

    #[tokio::test]
    async fn test_quick_setup_product_not_reported() {
        let (mut app, backend, mut rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        fill_new_installation(&mut app, &[KeyCode::Right]).await;
        app.update(char('c')).await;
        app.update(status(busy_status())).await;
        app.update(status(no_product_status())).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);

        tokio::time::pause();
        while app.screen() == ScreenKind::Monitor {
            let message = rx.recv().await.unwrap();
            if matches!(message, Message::OperationTimeout(_)) {
                app.update(message).await;
            }
        }
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        assert!(matches!(app.overlay(), Some(Overlay::Message { .. })));
        assert_eq!(backend.calls.lock().unwrap().patches.len(), 1);
        assert_eq!(quick_setup_values(&app).root_password, "secret");
    }

    #[tokio::test]
    async fn test_quick_setup_license() {
        let (mut app, backend, _rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        use KeyCode::*;
        // SLES, then the license line (after the mode).
        keys(&mut app, &[Enter, Down, Enter, Tab, Tab, Enter]).await;
        assert_eq!(backend.calls.lock().unwrap().licenses, ["license.sles"]);
        assert_eq!(
            app.overlay(),
            Some(&Overlay::License {
                title: "SLES license".to_string(),
                text: "You may use it.".to_string()
            })
        );
        keys(&mut app, &[Esc]).await;
        assert_eq!(app.overlay(), None);
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
    }

    #[tokio::test]
    async fn test_quick_setup_reopened_back() {
        let config = serde_json::json!({ "product": { "id": "Tumbleweed" }, "l10n": {} });
        let (mut app, backend, _rx) = quick_setup_app(with_product("Tumbleweed"), config).await;
        assert!(app.quick_setup.as_ref().unwrap().reopened);
        keys(&mut app, &[KeyCode::Esc]).await;
        assert_eq!(app.screen(), ScreenKind::Overview);
        assert!(backend.calls.lock().unwrap().patches.is_empty());
    }

    #[tokio::test]
    async fn test_quick_setup_reopened_keeps_custom_settings() {
        let config = serde_json::json!({
            "product": { "id": "Tumbleweed" },
            "root": { "password": "$6$x", "hashedPassword": true },
            "storage": { "drives": [{ "search": "/dev/sda" }, { "search": "/dev/sdb" }] }
        });
        let (mut app, backend, _rx) = quick_setup_app(with_product("Tumbleweed"), config).await;
        app.update(char('c')).await;
        assert_eq!(
            backend.calls.lock().unwrap().patches,
            [serde_json::json!({ "l10n": { "timezone": "Europe/Berlin" } })]
        );
        // No storage step: the overview follows the monitor.
        app.update(status(busy_status())).await;
        app.update(status(with_product("Tumbleweed"))).await;
        assert_eq!(app.screen(), ScreenKind::Overview);
        assert_eq!(backend.calls.lock().unwrap().patches.len(), 1);
    }

    #[tokio::test]
    async fn test_quick_setup_product_change_confirmation() {
        let config = serde_json::json!({
            "product": { "id": "Tumbleweed" },
            "l10n": { "locale": "es_ES.UTF-8" },
            "root": { "password": "secret" },
            "storage": { "drives": [{
                "search": "/dev/sda",
                "partitions": [{ "search": "*", "delete": true }, { "generate": "default" }]
            }] }
        });
        let (mut app, backend, _rx) = quick_setup_app(with_product("Tumbleweed"), config).await;
        use KeyCode::*;
        // SLES: choose a mode and accept its license.
        keys(&mut app, &[Enter, Down, Enter, Tab, Right, Tab, Char(' ')]).await;
        app.update(char('c')).await;
        assert!(matches!(
            app.overlay(),
            Some(Overlay::ConfirmProductChange(_))
        ));
        // Back: nothing sent.
        keys(&mut app, &[Esc]).await;
        assert_eq!(app.overlay(), None);
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        assert!(backend.calls.lock().unwrap().puts.is_empty());

        app.update(char('c')).await;
        app.update(char('c')).await;
        assert_eq!(
            backend.calls.lock().unwrap().puts,
            [serde_json::json!({
                "product": { "id": "SLES", "mode": "standard" },
                "l10n": { "locale": "es_ES.UTF-8", "timezone": "Europe/Berlin" },
                "root": { "password": "secret", "hashedPassword": false }
            })]
        );
        assert_eq!(app.screen(), ScreenKind::Monitor);
        // The storage is placed again on the disk, for the new product.
        app.update(status(busy_status())).await;
        app.update(status(with_product("SLES"))).await;
        assert_eq!(
            backend.calls.lock().unwrap().patches[0]["storage"]["drives"][0]["search"],
            "/dev/sda"
        );
    }

    #[tokio::test]
    async fn test_quick_setup_kept_while_issues_change() {
        let (mut app, _backend, _rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        keys(&mut app, &[KeyCode::Enter, KeyCode::Enter]).await;
        let mut issues = issues_status();
        issues.system_info.product_id = None;
        app.update(status(issues)).await;
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        assert_eq!(
            quick_setup_values(&app).product.as_deref(),
            Some("Tumbleweed")
        );
    }

    #[tokio::test]
    async fn test_quick_setup_shortcuts_in_text_inputs() {
        let (mut app, _backend, _rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        use KeyCode::*;
        // Product, disk, authentication ("Administrator user"), full name.
        keys(&mut app, &[Tab, Tab, Right, Right, Tab]).await;
        assert_eq!(app.update(char('q')).await, Command::None);
        assert_eq!(app.update(char('e')).await, Command::None);
        assert_eq!(app.update(char('c')).await, Command::None);
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        assert_eq!(quick_setup_values(&app).full_name, "qec");
        let ctrl_c = Message::Terminal(Event::Key(KeyEvent::new(
            KeyCode::Char('c'),
            KeyModifiers::CONTROL,
        )));
        assert_eq!(app.update(ctrl_c).await, Command::Exit(Exit::Quit));
    }

    #[tokio::test]
    async fn test_quick_setup_leaves_when_a_product_is_set_elsewhere() {
        let (mut app, _backend, _rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        app.update(status(with_product("Tumbleweed"))).await;
        assert_eq!(app.screen(), ScreenKind::Overview);
    }

    #[tokio::test]
    async fn test_l10n_screen_kept_when_agama_gets_busy() {
        // With a product, picking a language makes Agama busy (it adapts the proposal).
        let (mut app, backend, _rx) = l10n_app(idle_status(), true).await;
        app.update(key(KeyCode::Right)).await;
        app.update(key(KeyCode::Enter)).await;
        let language = app.l10n.language;
        assert_eq!(backend.calls.lock().unwrap().l10n_actions.len(), 1);
        app.update(status(busy_status())).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
        app.update(status(idle_status())).await;
        assert_eq!(app.screen(), ScreenKind::L10n);
        assert_eq!(app.l10n.language, language);

        // Continue still goes on to the overview.
        app.update(char('c')).await;
        app.update(status(busy_status())).await;
        app.update(status(idle_status())).await;
        assert_eq!(app.screen(), ScreenKind::Overview);
    }

    #[tokio::test]
    async fn test_quick_setup_kept_when_agama_gets_busy() {
        let (mut app, _backend, _rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        keys(&mut app, &[KeyCode::Enter, KeyCode::Enter]).await;
        let mut busy = busy_status();
        busy.system_info.product_id = None;
        app.update(status(busy)).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
        app.update(status(no_product_status())).await;
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        assert_eq!(
            quick_setup_values(&app).product.as_deref(),
            Some("Tumbleweed")
        );
    }

    #[tokio::test]
    async fn test_network_from_the_configure_menu() {
        let (mut app, _rx) = app_with(FakeBackend::new(), idle_status());
        app.update(Message::Data(Box::new(Ok(test_network_data()))))
            .await;
        app.update(char('c')).await;
        app.update(char('n')).await;
        assert_eq!(app.screen(), ScreenKind::Network);
        // Moving the selection does not leave the screen.
        app.update(key(KeyCode::Down)).await;
        assert_eq!(app.screen(), ScreenKind::Network);
        assert_eq!(app.update(char('e')).await, Command::Edit(None));
        app.update(key(KeyCode::Esc)).await;
        assert_eq!(app.screen(), ScreenKind::Overview);
    }

    #[tokio::test]
    async fn test_network_from_the_language_screen() {
        let (mut app, backend, _rx) = l10n_app(no_product_status(), true).await;
        app.update(key(KeyCode::Tab)).await;
        assert_eq!(app.l10n.focus(), crate::tui::l10n::Focus::Keyboard);
        app.update(char('n')).await;
        assert_eq!(app.screen(), ScreenKind::Network);
        app.update(key(KeyCode::Esc)).await;
        assert_eq!(app.screen(), ScreenKind::L10n);
        // Not reset: the focus is still on the keyboard.
        assert_eq!(app.l10n.focus(), crate::tui::l10n::Focus::Keyboard);
        assert!(backend.calls.lock().unwrap().patches.is_empty());
    }

    #[tokio::test]
    async fn test_network_from_quick_setup_keeps_the_values() {
        let (mut app, backend, _rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        keys(&mut app, &[KeyCode::Enter, KeyCode::Enter]).await;
        app.update(char('n')).await;
        assert_eq!(app.screen(), ScreenKind::Network);
        app.update(key(KeyCode::Esc)).await;
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        assert_eq!(
            quick_setup_values(&app).product.as_deref(),
            Some("Tumbleweed")
        );
        assert!(backend.calls.lock().unwrap().patches.is_empty());
    }

    #[tokio::test]
    async fn test_network_screen_kept_while_idle_and_after_the_monitor() {
        let (mut app, _backend, _rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        keys(&mut app, &[KeyCode::Enter, KeyCode::Enter]).await;
        app.update(char('n')).await;
        let mut issues = issues_status();
        issues.system_info.product_id = None;
        app.update(status(issues)).await;
        assert_eq!(app.screen(), ScreenKind::Network);

        let mut busy = busy_status();
        busy.system_info.product_id = None;
        app.update(status(busy)).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
        app.update(status(no_product_status())).await;
        assert_eq!(app.screen(), ScreenKind::Network);

        // Back still returns to quick setup, with the values.
        app.update(key(KeyCode::Esc)).await;
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        assert_eq!(
            quick_setup_values(&app).product.as_deref(),
            Some("Tumbleweed")
        );
    }

    #[tokio::test]
    async fn test_quick_setup_network_key_typed_in_text_inputs() {
        let (mut app, _backend, _rx) =
            quick_setup_app(no_product_status(), serde_json::json!({ "l10n": {} })).await;
        use KeyCode::*;
        keys(&mut app, &[Tab, Tab, Right, Right, Tab]).await;
        app.update(char('n')).await;
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        assert_eq!(quick_setup_values(&app).full_name, "n");
    }

    #[tokio::test]
    async fn test_quick_setup_actions_while_loading() {
        let mut app = app(no_product_status());
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        assert_eq!(app.update(char('e')).await, Command::Edit(None));
        app.update(char('n')).await;
        assert_eq!(app.screen(), ScreenKind::Network);
        app.update(key(KeyCode::Esc)).await;
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
    }

    #[tokio::test]
    async fn test_quick_setup_probes_the_storage_without_disks() {
        let backend = FakeBackend::new();
        let (mut app, _rx) =
            app_with_settings(backend.clone(), no_product_status(), settings(true, true));
        let mut data = quick_setup_data(serde_json::json!({ "l10n": {} }));
        let probed = data.system.storage.clone();
        data.system.storage = Default::default();
        app.update(Message::Data(Box::new(Ok(data.clone())))).await;
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        assert_eq!(backend.calls.lock().unwrap().storage_probes, 1);

        // Agama probes: monitor, then quick setup again with the disks.
        let mut busy = busy_status();
        busy.system_info.product_id = None;
        app.update(status(busy)).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
        app.update(status(no_product_status())).await;
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        // A single candidate disk is preselected once known.
        let mut storage = probed;
        storage.candidate_drives = vec![3];
        data.system.storage = storage;
        app.update(Message::Data(Box::new(Ok(data)))).await;
        assert_eq!(quick_setup_values(&app).disk.as_deref(), Some("/dev/sdb"));
        assert_eq!(backend.calls.lock().unwrap().storage_probes, 1);
    }

    #[tokio::test]
    async fn test_quick_setup_probes_the_storage_only_once() {
        let backend = FakeBackend::new();
        let (mut app, _rx) =
            app_with_settings(backend.clone(), no_product_status(), settings(true, true));
        let mut data = quick_setup_data(serde_json::json!({ "l10n": {} }));
        data.system.storage = Default::default();
        app.update(Message::Data(Box::new(Ok(data.clone())))).await;
        app.update(Message::Data(Box::new(Ok(data)))).await;
        assert_eq!(backend.calls.lock().unwrap().storage_probes, 1);
    }

    #[tokio::test]
    async fn test_no_storage_probe_with_a_product() {
        let mut data = quick_setup_data(serde_json::json!({ "product": { "id": "Tumbleweed" } }));
        data.system.storage = Default::default();
        let backend = FakeBackend::new();
        let (mut app, _rx) = app_with_settings(
            backend.clone(),
            with_product("Tumbleweed"),
            settings(true, true),
        );
        app.update(Message::Data(Box::new(Ok(data)))).await;
        app.update(char('c')).await;
        app.update(char('s')).await;
        assert_eq!(app.screen(), ScreenKind::QuickSetup);
        assert_eq!(backend.calls.lock().unwrap().storage_probes, 0);
    }

    #[tokio::test]
    async fn test_network_screen_refreshed_periodically() {
        let backend = FakeBackend::new();
        let (mut app, mut rx) = app_with(backend.clone(), idle_status());
        app.update(Message::Data(Box::new(Ok(test_network_data()))))
            .await;
        app.update(char('c')).await;
        app.update(char('n')).await;
        let fetches = backend.calls.lock().unwrap().fetches;

        tokio::time::pause();
        for round in 1..=2 {
            let message = loop {
                let message = rx.recv().await.unwrap();
                if matches!(message, Message::NetworkRefresh(_)) {
                    break message;
                }
            };
            app.update(message).await;
            assert_eq!(backend.calls.lock().unwrap().fetches, fetches + round);
        }

        // Once left, the refresh stops.
        app.update(key(KeyCode::Esc)).await;
        let message = loop {
            let message = rx.recv().await.unwrap();
            if matches!(message, Message::NetworkRefresh(_)) {
                break message;
            }
        };
        app.update(message).await;
        assert_eq!(backend.calls.lock().unwrap().fetches, fetches + 2);
        assert!(app.network_refresh.is_none());
    }

    async fn network_app(
        backend: FakeBackend,
        remote_addresses: Vec<IpAddr>,
    ) -> (App<FakeBackend>, mpsc::Receiver<Message>) {
        let mut settings = settings(remote_addresses.is_empty(), true);
        settings.remote_addresses = remote_addresses;
        let (mut app, rx) = app_with_settings(backend, idle_status(), settings);
        app.update(Message::Data(Box::new(Ok(test_network_data()))))
            .await;
        app.update(char('c')).await;
        app.update(char('n')).await;
        assert_eq!(app.screen(), ScreenKind::Network);
        (app, rx)
    }

    /// Makes eth0 static (192.168.1.10, gateway 192.168.1.1) and accepts.
    async fn make_eth0_static(app: &mut App<FakeBackend>) {
        use KeyCode::*;
        keys(app, &[Enter, Right, Right, Tab]).await;
        type_text(app, "192.168.1.10").await;
        keys(app, &[Tab]).await;
        type_text(app, "192.168.1.1").await;
        keys(app, &[Enter]).await;
    }

    #[tokio::test]
    async fn test_network_edit_applied() {
        let backend = FakeBackend::new();
        let (mut app, mut rx) = network_app(backend.clone(), vec![]).await;
        make_eth0_static(&mut app).await;
        assert_eq!(backend.calls.lock().unwrap().network_fetches, 1);
        assert_eq!(
            backend.calls.lock().unwrap().patches,
            [serde_json::json!({ "network": { "connections": [
                { "id": "other", "method4": "disabled" },
                { "id": "eth0", "interface": "enp1s0", "method4": "manual", "method6": "auto",
                  "persistent": true, "addresses": ["192.168.1.10/24"],
                  "gateway4": "192.168.1.1" }
            ] } })]
        );
        assert_eq!(app.screen(), ScreenKind::Monitor);

        // Agama applies it and gets idle again: back to the network screen, without the form.
        app.update(status(busy_status())).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
        app.update(status(idle_status())).await;
        assert_eq!(app.screen(), ScreenKind::Network);
        assert!(app.network.form.is_none());
        // Back still returns to the overview.
        app.update(key(KeyCode::Esc)).await;
        assert_eq!(app.screen(), ScreenKind::Overview);
        drop(rx.try_recv());
    }

    #[tokio::test]
    async fn test_network_back_after_the_timeout() {
        let backend = FakeBackend::new();
        let (mut app, mut rx) = network_app(backend.clone(), vec![]).await;
        make_eth0_static(&mut app).await;
        assert_eq!(app.screen(), ScreenKind::Monitor);
        let fetches = backend.calls.lock().unwrap().fetches;
        tokio::time::pause();
        loop {
            let message = rx.recv().await.unwrap();
            if matches!(message, Message::OperationTimeout(_)) {
                app.update(message).await;
                break;
            }
        }
        assert_eq!(app.screen(), ScreenKind::Network);
        // The data is read again, as Agama may apply it without getting busy.
        assert_eq!(backend.calls.lock().unwrap().fetches, fetches + 1);
    }

    #[tokio::test]
    async fn test_network_join_wifi() {
        let backend = FakeBackend::new();
        let (mut app, _rx) = network_app(backend.clone(), vec![]).await;
        keys(&mut app, &[KeyCode::Tab, KeyCode::Enter]).await;
        type_text(&mut app, "s3cret").await;
        keys(&mut app, &[KeyCode::Enter]).await;
        assert_eq!(
            backend.calls.lock().unwrap().patches,
            [serde_json::json!({ "network": { "connections": [
                { "id": "other", "method4": "disabled" },
                { "id": "HomeNet", "method4": "auto", "method6": "auto",
                  "wireless": { "ssid": "HomeNet", "security": "wpa-psk",
                                "password": "s3cret", "mode": "infrastructure" } }
            ] } })]
        );
        assert_eq!(app.screen(), ScreenKind::Monitor);
        // Back on the network screen, the new connection is selected.
        let mut data = test_network_data();
        let mut homenet = data.system.network.connections[0].clone();
        homenet.id = "HomeNet".to_string();
        data.system.network.connections.push(homenet);
        app.update(Message::Data(Box::new(Ok(data.clone())))).await;
        app.update(status(busy_status())).await;
        app.update(status(idle_status())).await;
        assert_eq!(app.screen(), ScreenKind::Network);
        let network = &data.system.network;
        assert_eq!(app.network.list(network), NetworkList::Connections);
        assert_eq!(app.network.selected(network).unwrap().id, "HomeNet");
    }

    #[tokio::test]
    async fn test_network_rejected_change_keeps_the_form() {
        let mut backend = FakeBackend::new();
        backend.fail_patch = true;
        let (mut app, _rx) = network_app(backend.clone(), vec![]).await;
        make_eth0_static(&mut app).await;
        assert!(matches!(
            app.overlay(),
            Some(Overlay::Message { title, text })
                if title == "Could not apply the network settings" && text == "rejected"
        ));
        app.update(key(KeyCode::Enter)).await;
        assert_eq!(app.screen(), ScreenKind::Network);
        let Some(NetworkForm::Connection(form)) = &app.network.form else {
            panic!("the form is gone");
        };
        assert_eq!(form.values().ipv4.addresses, "192.168.1.10");
    }

    #[tokio::test]
    async fn test_network_cancel_and_invalid_values_send_nothing() {
        let backend = FakeBackend::new();
        let (mut app, _rx) = network_app(backend.clone(), vec![]).await;
        use KeyCode::*;
        keys(&mut app, &[Enter, Right, Right, Tab]).await;
        type_text(&mut app, "192.168.1.300").await;
        keys(&mut app, &[Enter]).await;
        assert!(app.network.form.is_some());
        keys(&mut app, &[Esc]).await;
        assert!(app.network.form.is_none());
        assert_eq!(app.screen(), ScreenKind::Network);
        let calls = backend.calls.lock().unwrap();
        assert!(calls.patches.is_empty());
        assert_eq!(calls.network_fetches, 0);
    }

    #[tokio::test]
    async fn test_network_bond_is_not_editable() {
        let (mut app, _rx) = network_app(FakeBackend::new(), vec![]).await;
        let mut data = test_network_data();
        data.system.network.connections[0].bond = Some(serde_json::json!({}));
        app.update(Message::Data(Box::new(Ok(data)))).await;
        app.update(key(KeyCode::Enter)).await;
        assert!(app.network.form.is_none());
        assert!(matches!(
            app.overlay(),
            Some(Overlay::Message { text, .. }) if text.starts_with("eth0 is a bond or a bridge.")
        ));
    }

    #[tokio::test]
    async fn test_network_confirm_changing_the_connection_in_use() {
        let backend = FakeBackend::new();
        let host: IpAddr = "192.168.122.10".parse().unwrap();
        let (mut app, _rx) = network_app(backend.clone(), vec![host]).await;
        make_eth0_static(&mut app).await;
        assert!(matches!(
            app.overlay(),
            Some(Overlay::ConfirmNetworkChange(_, id)) if id == "eth0"
        ));
        assert!(backend.calls.lock().unwrap().patches.is_empty());
        // Back: nothing sent, the form stays.
        app.update(char('b')).await;
        assert!(app.overlay().is_none());
        assert!(app.network.form.is_some());
        assert!(backend.calls.lock().unwrap().patches.is_empty());
        // Confirm: sent.
        app.update(key(KeyCode::Enter)).await;
        assert!(matches!(
            app.overlay(),
            Some(Overlay::ConfirmNetworkChange(..))
        ));
        app.update(char('c')).await;
        assert_eq!(backend.calls.lock().unwrap().patches.len(), 1);
        assert_eq!(app.screen(), ScreenKind::Monitor);
    }

    #[tokio::test]
    async fn test_network_no_confirmation_for_other_connections() {
        let backend = FakeBackend::new();
        let host: IpAddr = "192.168.122.10".parse().unwrap();
        let (mut app, _rx) = network_app(backend.clone(), vec![host]).await;
        // static-lan does not have the address of the installer.
        keys(&mut app, &[KeyCode::Down, KeyCode::Enter, KeyCode::Enter]).await;
        assert!(app.overlay().is_none());
        assert_eq!(backend.calls.lock().unwrap().patches.len(), 1);
    }

    #[tokio::test]
    async fn test_draw_network_confirmation() {
        let host: IpAddr = "192.168.122.10".parse().unwrap();
        let (mut app, _rx) = network_app(FakeBackend::new(), vec![host]).await;
        make_eth0_static(&mut app).await;
        let backend = ratatui::backend::TestBackend::new(80, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let text = buffer_text(terminal.backend().buffer());
        assert!(text.contains("Change the connection in use?"));
        assert!(text.contains("[C] Confirm"));
    }
}
