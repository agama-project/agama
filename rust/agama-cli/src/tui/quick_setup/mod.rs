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

//! Quick setup screen: product, installation disk, authentication and location.

pub mod settings;
mod view;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use gettextrs::gettext;
use serde_json::Value;

use super::{
    data::{Device, Product, ScreenData, UserConfig},
    inputs::{move_focus, RadioGroup, TextInput},
    pickers::{DropdownOutcome, DropdownState, Item},
    widgets::{action_for_key, Action},
};
use settings::{
    account_is_editable, recognize_storage, validate, Authentication, ExistingContent,
    StorageSetup, Values,
};
pub use view::QuickSetupView;

/// Fields of the form, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Product,
    Mode,
    License(usize),
    Disk,
    Existing,
    Authentication,
    FullName,
    UserName,
    UserPassword,
    UserPasswordConfirmation,
    RootPassword,
    RootPasswordConfirmation,
    Timezone,
}

impl Field {
    fn is_text(&self) -> bool {
        matches!(
            self,
            Field::FullName
                | Field::UserName
                | Field::UserPassword
                | Field::UserPasswordConfirmation
                | Field::RootPassword
                | Field::RootPasswordConfirmation
        )
    }
}

/// Options of the existing content radio group, in display order.
const EXISTING: [ExistingContent; 2] = [ExistingContent::Delete, ExistingContent::Resize];
/// Options of the authentication radio group, in display order.
const AUTHENTICATION: [Authentication; 3] = [
    Authentication::Later,
    Authentication::User,
    Authentication::Root,
];

/// What the user did on the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum QuickSetupOutcome {
    None,
    /// The values are valid and must be sent.
    Continue(Box<Values>),
    /// Read the license with the given id.
    ReadLicense(String),
    EditJson,
    /// Open the network screen.
    Network,
    Back,
    Quit,
}

/// State of the quick setup screen.
#[derive(Clone, Debug)]
pub struct QuickSetup {
    /// Whether it was reopened (there is a product already).
    pub reopened: bool,
    /// Configuration when the screen was opened.
    pub current: UserConfig,
    /// Values the form started with.
    pub initial: Values,
    product: Option<String>,
    mode: RadioGroup,
    accepted_licenses: Vec<String>,
    disk: Option<String>,
    existing: RadioGroup,
    custom_storage: Vec<String>,
    keeps_accounts: bool,
    authentication: RadioGroup,
    full_name: TextInput,
    user_name: TextInput,
    user_password: TextInput,
    user_password_confirmation: TextInput,
    root_password: TextInput,
    root_password_confirmation: TextInput,
    timezone: Option<String>,
    dropdown: DropdownState,
    focus: Field,
    /// First visible line of the form.
    offset: usize,
    /// Problems found when trying to continue.
    pub problems: Vec<String>,
}

impl QuickSetup {
    /// Creates the screen state from the current settings.
    pub fn new(data: &ScreenData) -> Self {
        let current = data.user_config.clone();
        let current_product = current.product.as_ref().and_then(|p| p.id.clone());
        let reopened = current_product.is_some();
        let products = &data.system.products;

        let product = current_product
            .clone()
            .or_else(|| match products.as_slice() {
                [single] => Some(single.id.clone()),
                _ => None,
            });
        let mode = if reopened {
            current.product.as_ref().and_then(|p| p.mode.clone())
        } else {
            None
        };
        let accepted_licenses = current_product
            .as_ref()
            .and_then(|id| products.iter().find(|p| &p.id == id))
            .map(|p| p.licenses.clone())
            .unwrap_or_default();

        // Storage: without a product there is no storage setup yet.
        let (mut disk, mut existing, mut custom_storage) = (None, None, vec![]);
        if reopened {
            let set = current.storage.as_ref();
            match set.or(data.config.storage.as_ref()).map(recognize_storage) {
                Some(StorageSetup::Quick {
                    disk: d,
                    existing: e,
                }) => {
                    disk = d;
                    existing = e;
                }
                Some(StorageSetup::Custom(disks)) if set.is_some() => custom_storage = disks,
                _ => {}
            }
        }
        if disk.is_none() && custom_storage.is_empty() {
            if let [single] = data.system.storage.candidate_disks().as_slice() {
                disk = Some(single.name.clone());
            }
        }

        // Accounts: kept as they are when quick setup cannot display them.
        let account = |key: &str| current.raw.get(key).filter(|v| !v.is_null()).cloned();
        let (user, root) = (account("user"), account("root"));
        let (user, root) = (user.as_ref(), root.as_ref());
        let keeps_accounts = [user, root]
            .iter()
            .flatten()
            .any(|a| !account_is_editable(a));
        let text = |value: Option<&Value>, key: &str| {
            TextInput::new(
                value
                    .and_then(|v| v.get(key))
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            )
        };
        let authentication = if keeps_accounts {
            None
        } else if user.is_some() {
            Some(Authentication::User)
        } else if root.is_some_and(|r| r.get("password").is_some()) {
            Some(Authentication::Root)
        } else {
            None
        };

        let timezone = current
            .l10n
            .as_ref()
            .and_then(|l| l.get("timezone"))
            .and_then(Value::as_str)
            .map(String::from)
            .or_else(|| {
                data.proposal
                    .l10n
                    .as_ref()
                    .map(|l| l.timezone.clone())
                    .filter(|t| !t.is_empty())
            })
            .or_else(|| Some(data.system.l10n.timezone.clone()).filter(|t| !t.is_empty()));

        let mut screen = Self {
            reopened,
            current,
            initial: Values::default(),
            product,
            mode: RadioGroup::default(),
            accepted_licenses,
            disk,
            existing: RadioGroup::new(existing.and_then(|e| EXISTING.iter().position(|o| *o == e))),
            custom_storage,
            keeps_accounts,
            authentication: RadioGroup::new(
                authentication.and_then(|a| AUTHENTICATION.iter().position(|o| *o == a)),
            ),
            full_name: text(user, "fullName"),
            user_name: text(user, "userName"),
            user_password: text(user, "password"),
            user_password_confirmation: text(user, "password"),
            root_password: text(root, "password"),
            root_password_confirmation: text(root, "password"),
            timezone,
            dropdown: DropdownState::default(),
            focus: Field::Product,
            offset: 0,
            problems: vec![],
        };
        screen.mode = RadioGroup::new(
            screen
                .selected_product(data)
                .and_then(|p| p.modes.iter().position(|m| Some(&m.id) == mode.as_ref())),
        );
        screen.initial = screen.values(data);
        screen
    }

    /// Product picked in the form.
    pub fn selected_product<'a>(&self, data: &'a ScreenData) -> Option<&'a Product> {
        let id = self.product.as_ref()?;
        data.system.products.iter().find(|p| &p.id == id)
    }

    /// Disk picked in the form.
    pub fn selected_disk<'a>(&self, data: &'a ScreenData) -> Option<&'a Device> {
        data.system.storage.disk(self.disk.as_ref()?)
    }

    /// Current values of the form.
    pub fn values(&self, data: &ScreenData) -> Values {
        let product = self.selected_product(data);
        Values {
            product: self.product.clone(),
            mode: product.and_then(|p| {
                self.mode
                    .selected
                    .and_then(|i| p.modes.get(i))
                    .map(|m| m.id.clone())
            }),
            accepted_licenses: self.accepted_licenses.clone(),
            disk: if self.custom_storage.is_empty() {
                self.disk.clone()
            } else {
                None
            },
            existing: if self.selected_disk(data).is_some_and(Device::is_empty) {
                Some(ExistingContent::Delete)
            } else {
                self.existing.selected.map(|i| EXISTING[i])
            },
            custom_storage: self.custom_storage.clone(),
            authentication: self.authentication.selected.map(|i| AUTHENTICATION[i]),
            keeps_accounts: self.keeps_accounts,
            full_name: self.full_name.value.clone(),
            user_name: self.user_name.value.clone(),
            user_password: self.user_password.value.clone(),
            user_password_confirmation: self.user_password_confirmation.value.clone(),
            root_password: self.root_password.value.clone(),
            root_password_confirmation: self.root_password_confirmation.value.clone(),
            timezone: self.timezone.clone(),
        }
    }

    /// Field with the focus.
    #[cfg(test)]
    pub fn focus(&self) -> Field {
        self.focus
    }

    /// Visible fields, in display order (the focus moves among them).
    pub fn fields(&self, data: &ScreenData) -> Vec<Field> {
        let mut fields = vec![Field::Product];
        if let Some(product) = self.selected_product(data) {
            if !product.modes.is_empty() {
                fields.push(Field::Mode);
            }
            fields.extend((0..product.licenses.len()).map(Field::License));
        }
        if self.custom_storage.is_empty() {
            fields.push(Field::Disk);
            if self.selected_disk(data).is_some_and(|d| !d.is_empty()) {
                fields.push(Field::Existing);
            }
        }
        if !self.keeps_accounts {
            fields.push(Field::Authentication);
            match self.authentication.selected.map(|i| AUTHENTICATION[i]) {
                Some(Authentication::User) => fields.extend([
                    Field::FullName,
                    Field::UserName,
                    Field::UserPassword,
                    Field::UserPasswordConfirmation,
                ]),
                Some(Authentication::Root) => {
                    fields.extend([Field::RootPassword, Field::RootPasswordConfirmation])
                }
                _ => {}
            }
        }
        fields.push(Field::Timezone);
        fields
    }

    /// Adapts the state to new data: a single candidate disk is preselected once the disks are
    /// known (they may be read after the screen is displayed).
    pub fn data_updated(&mut self, data: &ScreenData) {
        if self.disk.is_none() && self.custom_storage.is_empty() {
            if let [single] = data.system.storage.candidate_disks().as_slice() {
                self.disk = Some(single.name.clone());
            }
        }
    }

    /// Footer actions.
    pub fn actions(&self) -> Vec<Action> {
        let mut actions = vec![Action::Continue];
        if self.reopened {
            actions.push(Action::Back);
        }
        actions.extend([Action::ConfigureNetwork, Action::EditJson, Action::Quit]);
        actions
    }

    fn dropdown_items(&self, field: Field, data: &ScreenData) -> Vec<Item> {
        match field {
            Field::Product => data
                .system
                .products
                .iter()
                .map(|p| Item {
                    id: p.id.clone(),
                    label: p.name.clone(),
                })
                .collect(),
            Field::Disk => data
                .system
                .storage
                .candidate_disks()
                .iter()
                .map(|d| Item {
                    id: d.name.clone(),
                    label: d.label(),
                })
                .collect(),
            Field::Timezone => {
                let mut items: Vec<Item> = data
                    .system
                    .l10n
                    .timezones
                    .iter()
                    .map(|t| Item {
                        id: t.id.clone(),
                        label: t.label(),
                    })
                    .collect();
                items.sort_by(|a, b| a.label.cmp(&b.label));
                items
            }
            _ => vec![],
        }
    }

    fn dropdown_value(&self, field: Field) -> Option<&String> {
        match field {
            Field::Product => self.product.as_ref(),
            Field::Disk => self.disk.as_ref(),
            Field::Timezone => self.timezone.as_ref(),
            _ => None,
        }
    }

    fn pick(&mut self, field: Field, id: String) {
        match field {
            Field::Product => {
                if self.product.as_ref() != Some(&id) {
                    self.mode = RadioGroup::default();
                }
                self.product = Some(id);
            }
            Field::Disk => self.disk = Some(id),
            Field::Timezone => self.timezone = Some(id),
            _ => {}
        }
    }

    fn text_input(&mut self, field: Field) -> Option<&mut TextInput> {
        match field {
            Field::FullName => Some(&mut self.full_name),
            Field::UserName => Some(&mut self.user_name),
            Field::UserPassword => Some(&mut self.user_password),
            Field::UserPasswordConfirmation => Some(&mut self.user_password_confirmation),
            Field::RootPassword => Some(&mut self.root_password),
            Field::RootPasswordConfirmation => Some(&mut self.root_password_confirmation),
            _ => None,
        }
    }

    /// Handles a key.
    pub fn handle_key(&mut self, key: &KeyEvent, data: &ScreenData) -> QuickSetupOutcome {
        if key.kind != KeyEventKind::Press {
            return QuickSetupOutcome::None;
        }
        let fields = self.fields(data);
        if !fields.contains(&self.focus) {
            self.focus = move_focus(&fields, self.focus, true);
        }

        if self.dropdown.open {
            let items = self.dropdown_items(self.focus, data);
            let current = self.dropdown_value(self.focus).cloned().unwrap_or_default();
            if let DropdownOutcome::Picked(id) = self.dropdown.handle_key(key, &items, &current) {
                self.pick(self.focus, id);
            }
            return QuickSetupOutcome::None;
        }

        match key.code {
            KeyCode::Tab | KeyCode::Down => {
                self.focus = move_focus(&fields, self.focus, true);
                return QuickSetupOutcome::None;
            }
            KeyCode::BackTab | KeyCode::Up => {
                self.focus = move_focus(&fields, self.focus, false);
                return QuickSetupOutcome::None;
            }
            _ => {}
        }

        let focus = self.focus;
        if let Some(input) = self.text_input(focus) {
            if input.handle_key(key) {
                return QuickSetupOutcome::None;
            }
        } else {
            match focus {
                Field::Product | Field::Disk | Field::Timezone => {
                    if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                        let items = self.dropdown_items(focus, data);
                        let current = self.dropdown_value(focus).cloned().unwrap_or_default();
                        self.dropdown.handle_key(key, &items, &current);
                        return QuickSetupOutcome::None;
                    }
                }
                Field::Mode => {
                    let len = self.selected_product(data).map_or(0, |p| p.modes.len());
                    if self.mode.handle_key(key, len) {
                        return QuickSetupOutcome::None;
                    }
                }
                Field::Existing => {
                    if self.existing.handle_key(key, EXISTING.len()) {
                        return QuickSetupOutcome::None;
                    }
                }
                Field::Authentication => {
                    if self.authentication.handle_key(key, AUTHENTICATION.len()) {
                        return QuickSetupOutcome::None;
                    }
                }
                Field::License(index) => {
                    let license = self
                        .selected_product(data)
                        .and_then(|p| p.licenses.get(index))
                        .cloned();
                    if let Some(license) = license {
                        match key.code {
                            KeyCode::Char(' ') => {
                                if let Some(pos) =
                                    self.accepted_licenses.iter().position(|l| *l == license)
                                {
                                    self.accepted_licenses.remove(pos);
                                } else {
                                    self.accepted_licenses.push(license);
                                }
                                return QuickSetupOutcome::None;
                            }
                            KeyCode::Enter => return QuickSetupOutcome::ReadLicense(license),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }

        // Footer actions, unless the key was typed in a text input.
        if focus.is_text() && key.code != KeyCode::Esc {
            return QuickSetupOutcome::None;
        }
        match action_for_key(key, &self.actions()) {
            Some(Action::Continue) => self.submit(data),
            Some(Action::Back) => QuickSetupOutcome::Back,
            Some(Action::EditJson) => QuickSetupOutcome::EditJson,
            Some(Action::ConfigureNetwork) => QuickSetupOutcome::Network,
            Some(Action::Quit) => QuickSetupOutcome::Quit,
            _ => QuickSetupOutcome::None,
        }
    }

    /// Checks the values; returns them if they can be sent.
    fn submit(&mut self, data: &ScreenData) -> QuickSetupOutcome {
        let values = self.values(data);
        let disk_is_empty = self.selected_disk(data).is_some_and(Device::is_empty);
        self.problems = validate(&values, self.selected_product(data), disk_is_empty);
        if self.problems.is_empty() {
            QuickSetupOutcome::Continue(Box::new(values))
        } else {
            QuickSetupOutcome::None
        }
    }
}

/// Header of the screen.
pub fn header(reopened: bool) -> String {
    if reopened {
        // TRANSLATORS: TUI quick setup header when it is opened again
        gettext("Change the product or adjust the basic settings.")
    } else {
        // TRANSLATORS: TUI quick setup header for a new installation
        gettext("Choose what every installation needs. Everything else can be adjusted later.")
    }
}

#[cfg(test)]
pub mod tests;
