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

use super::*;
use crate::monitor::test_fixtures::buffer_lines;
use crate::tui::data::UserConfig;
use crossterm::event::KeyModifiers;
use ratatui::{buffer::Buffer, layout::Rect, widgets::StatefulWidget};
use serde_json::json;

/// Data for a system with two products, two disks and a few time zones.
pub fn quick_setup_data(config: serde_json::Value) -> ScreenData {
    let mut data = ScreenData {
        system: serde_json::from_value(json!({
            "products": [
                { "id": "Tumbleweed", "name": "openSUSE Tumbleweed",
                  "description": "The rolling release." },
                { "id": "SLES", "name": "SUSE Linux Enterprise Server",
                  "licenses": ["license.sles"],
                  "modes": [
                      { "id": "standard", "name": "Standard", "description": "" },
                      { "id": "immutable", "name": "Immutable", "description": "" }
                  ] }
            ],
            "licenses": [{ "id": "license.sles", "name": "SLES license" }],
            "l10n": {
                "timezones": [
                    { "id": "Europe/Berlin", "parts": ["Europe", "Berlin"], "country": "Germany" },
                    { "id": "Atlantic/Canary", "parts": ["Atlantic", "Canary"], "country": "Spain" }
                ]
            },
            "storage": {
                "devices": [
                    { "sid": 1, "name": "/dev/sda", "block": { "size": 53687091200u64, "systems": [] },
                      "partitions": [
                        { "sid": 2, "name": "/dev/sda1", "block": { "size": 1, "systems": ["Windows 11"] } }
                      ] },
                    { "sid": 3, "name": "/dev/sdb", "block": { "size": 1073741824 } }
                ],
                "candidateDrives": [1, 3]
            }
        }))
        .unwrap(),
        user_config: UserConfig::from_value(config),
        ..Default::default()
    };
    data.proposal = serde_json::from_value(json!({
        "l10n": { "locale": "en_US.UTF-8", "keymap": "us", "timezone": "Europe/Berlin" }
    }))
    .unwrap();
    data
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn test_timezone_from_the_system_without_proposal() {
    let mut data = quick_setup_data(json!({}));
    data.proposal.l10n = None;
    data.system.l10n.timezone = "Atlantic/Canary".to_string();
    let screen = QuickSetup::new(&data);
    assert_eq!(
        screen.values(&data).timezone.as_deref(),
        Some("Atlantic/Canary")
    );
}

fn press(screen: &mut QuickSetup, data: &ScreenData, codes: &[KeyCode]) -> QuickSetupOutcome {
    let mut outcome = QuickSetupOutcome::None;
    for code in codes {
        outcome = screen.handle_key(&key(*code), data);
    }
    outcome
}

fn type_text(screen: &mut QuickSetup, data: &ScreenData, text: &str) {
    for c in text.chars() {
        screen.handle_key(&key(KeyCode::Char(c)), data);
    }
}

pub fn render(screen: &mut QuickSetup, data: &ScreenData, width: u16, height: u16) -> Vec<String> {
    let mut buf = Buffer::empty(Rect::new(0, 0, width, height));
    let mut state = Some(screen.clone());
    QuickSetupView {
        data: Some(data),
        data_error: None,
        product_name: None,
    }
    .render(buf.area, &mut buf, &mut state);
    *screen = state.unwrap();
    buffer_lines(&buf)
}

#[test]
fn test_new_installation_initial_values() {
    let data = quick_setup_data(json!({ "l10n": {} }));
    let screen = QuickSetup::new(&data);
    assert!(!screen.reopened);
    let values = screen.values(&data);
    assert_eq!(values.product, None);
    assert_eq!(values.disk, None);
    assert_eq!(values.authentication, None);
    assert_eq!(values.timezone.as_deref(), Some("Europe/Berlin"));
    assert_eq!(
        screen.fields(&data),
        [
            Field::Product,
            Field::Disk,
            Field::Authentication,
            Field::Timezone
        ]
    );
}

#[test]
fn test_single_product_and_disk_preselected() {
    let mut data = quick_setup_data(json!({}));
    data.system.products.truncate(1);
    data.system.storage.candidate_drives = vec![3];
    let values = QuickSetup::new(&data).values(&data);
    assert_eq!(values.product.as_deref(), Some("Tumbleweed"));
    assert_eq!(values.disk.as_deref(), Some("/dev/sdb"));
    // An empty disk is always used whole.
    assert_eq!(values.existing, Some(ExistingContent::Delete));
}

#[test]
fn test_render_new_installation() {
    let data = quick_setup_data(json!({}));
    let mut screen = QuickSetup::new(&data);
    let lines = render(&mut screen, &data, 80, 24);
    let text = lines.join("\n");
    assert!(lines[2].contains("Choose what every installation needs."));
    assert!(text.contains("Product\n   [Choose..."));
    assert!(text.contains("Installation disk\n   [Choose..."));
    assert!(text.contains("( ) Configure it later  ( ) Administrator user  ( ) Root password"));
    assert!(text.contains("Location\n   [Europe / Berlin (Germany)"));
    assert_eq!(
        lines[23].trim_end(),
        " [C] Continue  [N] Configure network  [E] Edit JSON configuration  [Q] Quit"
    );
}

#[test]
fn test_choosing_fields_changes_the_focus_order() {
    let data = quick_setup_data(json!({}));
    let mut screen = QuickSetup::new(&data);
    // Pick SLES (second product): modes and the license appear.
    press(
        &mut screen,
        &data,
        &[KeyCode::Enter, KeyCode::Down, KeyCode::Enter],
    );
    assert_eq!(screen.values(&data).product.as_deref(), Some("SLES"));
    // Pick the first disk (with Windows): the content choice appears.
    press(
        &mut screen,
        &data,
        &[KeyCode::Tab, KeyCode::Tab, KeyCode::Tab],
    );
    assert_eq!(screen.focus(), Field::Disk);
    press(&mut screen, &data, &[KeyCode::Enter, KeyCode::Enter]);
    // Administrator user adds its inputs.
    press(&mut screen, &data, &[KeyCode::Tab, KeyCode::Tab]);
    assert_eq!(screen.focus(), Field::Authentication);
    press(&mut screen, &data, &[KeyCode::Right, KeyCode::Right]);
    assert_eq!(
        screen.fields(&data),
        [
            Field::Product,
            Field::Mode,
            Field::License(0),
            Field::Disk,
            Field::Existing,
            Field::Authentication,
            Field::FullName,
            Field::UserName,
            Field::UserPassword,
            Field::UserPasswordConfirmation,
            Field::Timezone
        ]
    );
}

#[test]
fn test_small_area_scrolls_to_the_focused_field() {
    let data = quick_setup_data(json!({}));
    let mut screen = QuickSetup::new(&data);
    press(
        &mut screen,
        &data,
        &[KeyCode::Tab, KeyCode::Tab, KeyCode::Tab],
    );
    assert_eq!(screen.focus(), Field::Timezone);
    let lines = render(&mut screen, &data, 60, 12);
    assert!(screen.offset > 0);
    assert!(lines
        .iter()
        .any(|l| l.contains("[Europe / Berlin (Germany)")));
}

#[test]
fn test_typing_in_inputs_does_not_trigger_actions() {
    let data = quick_setup_data(json!({}));
    let mut screen = QuickSetup::new(&data);
    press(&mut screen, &data, &[KeyCode::Tab, KeyCode::Tab]);
    press(
        &mut screen,
        &data,
        &[KeyCode::Right, KeyCode::Right, KeyCode::Right],
    );
    press(&mut screen, &data, &[KeyCode::Tab]);
    assert_eq!(screen.focus(), Field::RootPassword);
    type_text(&mut screen, &data, "qce");
    assert_eq!(screen.values(&data).root_password, "qce");
    let text = render(&mut screen, &data, 80, 24).join("\n");
    assert!(text.contains("Password         [***"));
    assert!(!text.contains("qce"));
    // Outside a text input, the shortcuts work.
    press(&mut screen, &data, &[KeyCode::BackTab]);
    assert_eq!(
        screen.handle_key(&key(KeyCode::Char('e')), &data),
        QuickSetupOutcome::EditJson
    );
    assert_eq!(
        screen.handle_key(&key(KeyCode::Char('q')), &data),
        QuickSetupOutcome::Quit
    );
}

#[test]
fn test_continue_with_missing_values() {
    let data = quick_setup_data(json!({}));
    let mut screen = QuickSetup::new(&data);
    assert_eq!(
        screen.handle_key(&key(KeyCode::Char('c')), &data),
        QuickSetupOutcome::None
    );
    let text = render(&mut screen, &data, 80, 24).join("\n");
    assert!(text.contains("Choose the product."));
    assert!(text.contains("Choose the installation disk."));
    assert!(text.contains("Choose how to log in."));
}

#[test]
fn test_license_lines() {
    let data = quick_setup_data(json!({}));
    let mut screen = QuickSetup::new(&data);
    press(
        &mut screen,
        &data,
        &[KeyCode::Enter, KeyCode::Down, KeyCode::Enter],
    );
    press(&mut screen, &data, &[KeyCode::Tab, KeyCode::Tab]);
    assert_eq!(screen.focus(), Field::License(0));
    assert_eq!(
        screen.handle_key(&key(KeyCode::Enter), &data),
        QuickSetupOutcome::ReadLicense("license.sles".to_string())
    );
    press(&mut screen, &data, &[KeyCode::Char(' ')]);
    assert_eq!(screen.values(&data).accepted_licenses, ["license.sles"]);
    let text = render(&mut screen, &data, 80, 30).join("\n");
    assert!(text.contains("[x] I accept the SLES license (Enter to read it)"));
}

#[test]
fn test_complete_form_continues() {
    let data = quick_setup_data(json!({}));
    let mut screen = QuickSetup::new(&data);
    // Tumbleweed, disk sda keeping data, root password.
    press(
        &mut screen,
        &data,
        &[KeyCode::Enter, KeyCode::Enter, KeyCode::Tab],
    );
    press(
        &mut screen,
        &data,
        &[KeyCode::Enter, KeyCode::Enter, KeyCode::Tab],
    );
    press(
        &mut screen,
        &data,
        &[KeyCode::Right, KeyCode::Right, KeyCode::Tab],
    );
    press(
        &mut screen,
        &data,
        &[KeyCode::Right, KeyCode::Right, KeyCode::Right, KeyCode::Tab],
    );
    type_text(&mut screen, &data, "secret");
    press(&mut screen, &data, &[KeyCode::Tab]);
    type_text(&mut screen, &data, "secret");
    press(&mut screen, &data, &[KeyCode::Tab]);
    let QuickSetupOutcome::Continue(values) = screen.handle_key(&key(KeyCode::Char('c')), &data)
    else {
        panic!("problems: {:?}", screen.problems);
    };
    assert_eq!(values.product.as_deref(), Some("Tumbleweed"));
    assert_eq!(values.disk.as_deref(), Some("/dev/sda"));
    assert_eq!(values.existing, Some(ExistingContent::Resize));
    assert_eq!(values.authentication, Some(Authentication::Root));
    assert_eq!(values.root_password, "secret");
    let text = render(&mut screen, &data, 80, 30).join("\n");
    assert!(text.contains("Partitions on sda are shrunk as needed to make room; nothing is"));
}

#[test]
fn test_reopened_with_quick_setup_storage() {
    let data = quick_setup_data(json!({
        "product": { "id": "SLES", "mode": "immutable" },
        "root": { "password": "secret", "hashedPassword": false },
        "l10n": { "timezone": "Atlantic/Canary" },
        "storage": { "drives": [{
            "search": "/dev/sda",
            "partitions": [{ "search": "*", "delete": true }, { "generate": "default" }]
        }] }
    }));
    let mut screen = QuickSetup::new(&data);
    assert!(screen.reopened);
    let values = screen.values(&data);
    assert_eq!(values.mode.as_deref(), Some("immutable"));
    assert_eq!(values.accepted_licenses, ["license.sles"]);
    assert_eq!(values.disk.as_deref(), Some("/dev/sda"));
    assert_eq!(values.existing, Some(ExistingContent::Delete));
    assert_eq!(values.authentication, Some(Authentication::Root));
    assert_eq!(values.root_password_confirmation, "secret");
    assert_eq!(values.timezone.as_deref(), Some("Atlantic/Canary"));
    let lines = render(&mut screen, &data, 80, 30);
    assert!(lines[2].contains("Change the product or adjust the basic settings."));
    assert!(lines
        .join("\n")
        .contains("Everything on sda will be deleted, including Windows 11."));
    assert_eq!(
        screen.handle_key(&key(KeyCode::Esc), &data),
        QuickSetupOutcome::Back
    );
}

#[test]
fn test_reopened_with_product_default_storage() {
    let mut data = quick_setup_data(json!({ "product": { "id": "Tumbleweed" } }));
    data.config.storage = Some(json!({ "drives": [{
        "search": "/dev/sdb",
        "partitions": [{ "generate": "default" }]
    }] }));
    let values = QuickSetup::new(&data).values(&data);
    assert_eq!(values.disk.as_deref(), Some("/dev/sdb"));
    assert!(values.custom_storage.is_empty());
}

#[test]
fn test_reopened_with_custom_storage_and_hashed_password() {
    let data = quick_setup_data(json!({
        "product": { "id": "Tumbleweed" },
        "root": { "password": "$6$abc", "hashedPassword": true },
        "storage": { "drives": [{ "search": "/dev/sda" }, { "search": "/dev/sdb" }] }
    }));
    let mut screen = QuickSetup::new(&data);
    let values = screen.values(&data);
    assert_eq!(values.custom_storage, ["/dev/sda", "/dev/sdb"]);
    assert_eq!(values.disk, None);
    assert!(values.keeps_accounts);
    assert_eq!(screen.fields(&data), [Field::Product, Field::Timezone]);
    let text = render(&mut screen, &data, 80, 24).join("\n");
    assert!(text.contains("Custom setup on sda, sdb is kept."));
    assert!(text.contains("The accounts already configured are kept."));
    assert!(matches!(
        screen.handle_key(&key(KeyCode::Char('c')), &data),
        QuickSetupOutcome::Continue(_)
    ));
}
