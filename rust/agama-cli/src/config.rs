// Copyright (c) [2024] SUSE LLC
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

use std::{
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process,
    time::Duration,
};

use agama_lib::{
    http::{BaseHTTPClient, WebSocketClient},
    profile::{ProfileHTTPClient, ProfileValidator, UnsupportedElement, ValidationOutcome},
    utils::FileFormat,
};
use agama_utils::api::{self, files, ProblemDetails};
use agama_utils::make_long;
use anyhow::{anyhow, Context};
use clap::{Arg, ArgAction, ArgMatches, Command};
use fluent_uri::Uri;
use gettextrs::gettext;
use i18n_format::i18n_format;
use tempfile::{Builder, NamedTempFile};
use tokio::time::sleep;

use crate::{
    api_url, build_clients, build_http_client, cli_input::CliInput, cli_output::CliOutput,
    context::InstallationContext, show_progress, GlobalOpts,
};

const DEFAULT_EDITOR: &str = "/usr/bin/vi";

pub fn build_config_cmd() -> Command {
    // TRANSLATORS: CLI help for: agama config
    let about = gettext("Inspect or change the installation settings");
    // TRANSLATORS: CLI help for: agama config (details)
    let long_about = make_long(&about, &gettext("\
        You can inspect and change installation settings from the command-line. The \"show\" \
        subcommand generates a \"profile\" which is a JSON document describing the current \
        configuration.\n\
        \n\
        If you want to change any configuration value, you can load a profile (complete or partial) \
        using the \"load\" subcommand."));
    Command::new("config")
        .subcommand_required(true)
        .arg_required_else_help(true)
        .about(&about)
        .long_about(long_about)
        .subcommand(build_config_show_cmd())
        .subcommand(
            Command::new("load")
                // TRANSLATORS: CLI help for: agama config load
                .about(gettext("Read and load a profile"))
                .arg(
                    Arg::new("url_or_path")
                        .value_name("URL_OR_PATH")
                        .value_parser(clap::value_parser!(CliInput))
                        // TRANSLATORS: CLI help for: agama config load <URL_OR_PATH>
                        .help(gettext("JSON file: URL or path or `-` for standard input")),
                ),
        )
        .subcommand(build_config_validate_cmd())
        .subcommand(build_config_generate_cmd())
        .subcommand(build_config_edit_cmd())
}

fn build_config_show_cmd() -> Command {
    // TRANSLATORS: CLI help for: agama config show
    let about = gettext("Generate an installation profile with the current settings");
    let long_about = make_long(
        &about,
        &gettext(
            // TRANSLATORS: CLI help for: agama config show (details)
            "\
        It is possible that many configuration settings do not have a value. Those settings \
        are not included in the output.\n\
        \n\
        The output of command can be used as input for the \"agama config load\".",
        ),
    );
    Command::new("show")
        .about(&about)
        .long_about(long_about)
        .arg(
            Arg::new("output")
                .short('o')
                .long("output")
                .value_name("FILE_PATH")
                .value_parser(clap::value_parser!(CliOutput))
                .help(gettext(
                    // TRANSLATORS: CLI help for: agama config show --output <FILE_PATH>
                    "Save the output here (goes to stdout if not given)",
                )),
        )
}

fn build_config_validate_cmd() -> Command {
    // TRANSLATORS: CLI help for: agama config validate
    let about = gettext("Validate a profile using JSON Schema");
    let long_about = make_long(
        &about,
        &gettext(
            // TRANSLATORS: CLI help for: agama config validate (details)
            "\
        Schema is available at /usr/share/agama/openapi/nightly/schemas/config.schema.json \
        Note: validation is always done as part of all other \"agama config\" commands.",
        ),
    );
    Command::new("validate")
        .about(&about)
        .long_about(long_about)
        .arg(
            Arg::new("url_or_path")
                .value_name("URL_OR_PATH")
                .required(true)
                .value_parser(clap::value_parser!(CliInput))
                // TRANSLATORS: CLI help for: agama config validate <URL_OR_PATH>
                .help(gettext("JSON file, URL or path or `-` for standard input"))
        )
        .arg(
            Arg::new("local")
                .long("local")
                .action(ArgAction::SetTrue)
                .default_value("false")
                // TRANSLATORS: CLI help for: agama config validate --local
                .help(gettext("Run subcommands (if possible) in local mode - without trying to connect to remote agama server"))
        )
}

fn build_config_generate_cmd() -> Command {
    let about =
        // TRANSLATORS: CLI help for: agama config generate
        gettext("Generate and print a native Agama JSON configuration from any kind and location");
    // TRANSLATORS: CLI help for: agama config generate (details)
    let long_about = make_long(&about,&gettext("\
        Kinds:\n\
        - JSON\n\
        - Jsonnet, injecting the hardware information\n\
        - AutoYaST profile, including ERB and rules/classes\n\
        \n\
        Locations:\n\
        - path\n\
        - URL (including AutoYaST specific schemes)\n\
        \n\
        For an example of Jsonnet-based profile, see\n\
        https://github.com/openSUSE/agama/blob/master/rust/agama-lib/share/examples/profile.jsonnet"));
    Command::new("generate")
        .about(&about)
        .long_about(long_about)
        .arg(
            Arg::new("url_or_path")
                .value_name("URL_OR_PATH")
                .value_parser(clap::value_parser!(CliInput))
                // TRANSLATORS: CLI help for: agama config generate <URL_OR_PATH>
                .help(gettext("JSON file: URL or path or `-` for standard input")),
        )
}

fn build_config_edit_cmd() -> Command {
    // TRANSLATORS: CLI help for: agama config edit
    let about = gettext("Edit and update installation option using an external editor");
    let long_about = make_long(
        &about,
        &gettext(
            // TRANSLATORS: CLI help for: agama config edit (details)
            "\
        The changes are not applied if the editor exits with an error code.\n\
        \n\
        If the edited content is not valid or the configuration cannot be applied, the error is \
        displayed and you can choose to open the editor again with your changes. If you decide to \
        quit, the content is saved to a temporary file (readable only by you) and its path is \
        displayed. You can resume editing it later with the --resume option.\n\
        \n\
        If an editor is not specified, it honors the EDITOR environment variable. It falls back to \
        `/usr/bin/vi` as a last resort.",
        ),
    );
    Command::new("edit")
        .about(&about)
        .long_about(long_about)
        .arg(
            Arg::new("editor")
                .value_name("EDITOR")
                .short('e')
                .long("editor")
                .help(gettext(
                    // TRANSLATORS: CLI help for: agama config edit --editor <EDITOR>
                    "Editor command (including additional arguments if needed)",
                )),
        )
        .arg(
            Arg::new("resume")
                .value_name("PATH")
                .long("resume")
                .value_parser(clap::value_parser!(PathBuf))
                .help(gettext(
                    // TRANSLATORS: CLI help for: agama config edit --resume <PATH>
                    "Start editing from a file saved by a previous run instead of the current \
                    configuration",
                )),
        )
}

pub async fn run(sub_matches: &ArgMatches, opts: GlobalOpts) -> anyhow::Result<()> {
    let api_url = api_url(opts.clone().host)?;

    match sub_matches.subcommand() {
        Some(("show", matches)) => {
            let output = matches.get_one::<CliOutput>("output").cloned();
            let http_client = build_http_client(api_url, opts.insecure, true).await?;
            let response: serde_json::Value = http_client.get("/config").await?;
            let json = serde_json::to_string_pretty(&response)?;
            let destination = output.unwrap_or(CliOutput::Stdout);
            destination.write(&json)?;
        }
        Some(("load", matches)) => {
            let url_or_path = matches.get_one::<CliInput>("url_or_path").cloned();
            let (http_client, ws) = build_clients(api_url, opts.insecure).await?;
            let url_or_path = url_or_path.unwrap_or(CliInput::Stdin);
            let contents = url_or_path.read_to_string(opts.insecure)?;
            let Ok(config) = serde_json::from_str(&contents) else {
                return Err(anyhow!(gettext("It is not a valid JSON file")));
            };
            patch_config(&http_client, config).await?;
            monitor_progress(http_client, ws).await?;
        }
        Some(("validate", matches)) => {
            let url_or_path = matches.get_one::<CliInput>("url_or_path").unwrap().clone();
            let local = matches.get_flag("local");
            if !local {
                let http_client = build_http_client(api_url, opts.insecure, true).await?;
                validate(&http_client, url_or_path).await?;
            } else {
                validate_local(url_or_path, opts.insecure)?;
            };
        }
        Some(("generate", matches)) => {
            let url_or_path = matches.get_one::<CliInput>("url_or_path").cloned();
            let http_client = build_http_client(api_url, opts.insecure, true).await?;
            let url_or_path = url_or_path.unwrap_or(CliInput::Stdin);

            generate(&http_client, url_or_path, opts.insecure).await?;
        }
        Some(("edit", matches)) => {
            let editor = matches.get_one::<String>("editor").cloned();
            let resume = matches.get_one::<PathBuf>("resume").cloned();
            // Read the file before connecting, so a wrong path fails early.
            let resumed = resume
                .as_ref()
                .map(|path| {
                    std::fs::read_to_string(path).with_context(|| {
                        // TRANSLATORS: {0} is a file path
                        i18n_format!("Could not read {0}", path.display())
                    })
                })
                .transpose()?;
            let (http_client, ws) = build_clients(api_url, opts.insecure).await?;
            let initial = match resumed {
                Some(content) => content,
                None => {
                    let response: serde_json::Value = http_client.get("/config").await?;
                    serde_json::to_string_pretty(&response)?
                }
            };
            let editor = editor
                .or_else(|| std::env::var("EDITOR").ok())
                .unwrap_or(DEFAULT_EDITOR.to_string());
            edit(&http_client, &initial, &editor, confirm_retry).await?;
            monitor_progress(http_client, ws).await?;
        }
        _ => {}
    }

    Ok(())
}

async fn patch_config(
    http_client: &BaseHTTPClient,
    model: serde_json::Value,
) -> Result<(), anyhow::Error> {
    let patch = api::Patch::with_update(model);
    http_client.patch_void("/config", &patch).await?;
    Ok(())
}

/// Validates a JSON profile with locally available tools only
fn validate_local(url_or_path: CliInput, insecure: bool) -> anyhow::Result<()> {
    let profile_string = url_or_path.read_to_string(insecure)?;
    let validator = ProfileValidator::default_schema().context("Setting up profile validator")?;
    let result = validator.validate_str(&profile_string)?;

    match result {
        ValidationOutcome::NotValid(messages) => {
            let problems = ProblemDetails::schema_validation_failed(messages);
            Err(anyhow!(problems))
        }
        ValidationOutcome::Valid => Ok(()),
    }
}

async fn validate(client: &BaseHTTPClient, url_or_path: CliInput) -> anyhow::Result<()> {
    let request = url_or_path.to_map();
    ProfileHTTPClient::new(client.clone())
        .validate(&request)
        .await?;
    Ok(())
}

fn is_autoyast(url_or_path: &CliInput) -> bool {
    let path = match url_or_path {
        CliInput::Path(pathbuf) => pathbuf.as_os_str().to_str().unwrap_or_default().to_string(),
        CliInput::Url(url_string) => {
            let url = Uri::parse(url_string.as_str()).unwrap_or_default();
            let path = url.path().to_string();
            path
        }
        _ => {
            return false;
        }
    };

    agama_lib::profile::is_autoyast_path(&path)
}

async fn generate(
    client: &BaseHTTPClient,
    url_or_path: CliInput,
    insecure: bool,
) -> anyhow::Result<()> {
    let context = match &url_or_path {
        CliInput::Stdin | CliInput::Full(_) => InstallationContext::from_env()?,
        CliInput::Url(url_str) => InstallationContext::from_url_str(url_str)?,
        CliInput::Path(pathbuf) => InstallationContext::from_file(pathbuf.as_path())?,
    };

    // the AutoYaST profile is always downloaded insecurely
    // (https://github.com/yast/yast-installation/blob/960c66658ab317007d2e241aab7b224657970bf9/src/lib/transfer/file_from_url.rb#L188)
    // we can ignore the insecure option value in that case
    let profile_json = if is_autoyast(&url_or_path) {
        // AutoYaST specific download and convert to JSON
        let result = match url_or_path {
            CliInput::Url(url_string) => {
                let url = Uri::parse(url_string).map_err(|(e, _)| e)?;

                ProfileHTTPClient::new(client.clone())
                    .from_autoyast(&url)
                    .await?
            }
            CliInput::Path(pathbuf) => {
                let canon_path = pathbuf.canonicalize()?;
                let url_string = format!("file://{}", canon_path.display());
                let url = Uri::parse(url_string).map_err(|(e, _)| e)?;

                ProfileHTTPClient::new(client.clone())
                    .from_autoyast(&url)
                    .await?
            }
            _ => panic!("is_autoyast returned true on unnamed input"),
        };
        report_unsupported_elements(&result.unsupported);
        serde_json::to_string_pretty(&result.profile)?
    } else {
        from_json_or_jsonnet(client, url_or_path, insecure).await?
    };

    if let Err(e) = validate(client, CliInput::Full(profile_json.clone())).await {
        println!("{profile_json}\n");
        return Err(e);
    }

    let mut profile: serde_json::Value = serde_json::from_str(&profile_json)?;
    files::resolve_urls_in_value(&mut profile, &context.source)?;
    let config_json = serde_json::to_string_pretty(&profile)?;

    println!("{}", config_json);

    Ok(())
}

/// Prints the AutoYaST unsupported elements (if any) to stderr.
fn report_unsupported_elements(elements: &[UnsupportedElement]) {
    if elements.is_empty() {
        return;
    }

    let keys = elements
        .iter()
        .map(|e| e.key.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    eprintln!(
        "{} {keys}.",
        gettext("Found unsupported elements in the AutoYaST profile:")
    );
}

/// Retrieve and preprocess the profile.
///
/// The profile can be a JSON or a Jsonnet file.
///
/// * If it is a JSON file, no preprocessing is needed.
/// * If it is a Jsonnet file, it is converted to JSON.
async fn from_json_or_jsonnet(
    client: &BaseHTTPClient,
    url_or_path: CliInput,
    insecure: bool,
) -> anyhow::Result<String> {
    let any_profile = url_or_path.read_to_string(insecure)?;

    match FileFormat::from_string(&any_profile) {
        FileFormat::Jsonnet => {
            let full_profile = CliInput::Full(any_profile.to_string());
            let request = full_profile.to_map();
            let json_string = ProfileHTTPClient::new(client.clone())
                .from_jsonnet(&request)
                .await?;

            Ok(json_string)
        }
        FileFormat::Json => Ok(any_profile),
        FileFormat::Unknown => Err(anyhow::Error::msg(
            "Unsupported file format. Expected JSON, or Jsonnet",
        )),
    }
}

/// Edit the installation settings using an external editor and apply them.
///
/// If the content cannot be applied (e.g., invalid JSON or rejected by the API), the error is
/// displayed and the user can decide to open the editor again. If the user quits or the editor
/// fails to start, the content is kept in a temporary file only readable by its owner. If the editor
/// returns an error code, the user is cancelling the edition and the content is discarded.
///
/// * `http_client`: for updating the configuration with the edited text
/// * `initial`: initial content of the file.
/// * `editor`: editor command.
/// * `retry`: function that decides whether to retry after an error.
async fn edit<R>(
    http_client: &BaseHTTPClient,
    initial: &str,
    editor: &str,
    retry: R,
) -> anyhow::Result<()>
where
    R: FnMut(&EditError) -> bool,
{
    let mut file = Builder::new()
        .prefix("agama-config-")
        .suffix(".json")
        .permissions(std::fs::Permissions::from_mode(0o600))
        .tempfile()?;
    write!(file, "{}", initial)?;
    file.flush()?;

    let result = edit_loop(
        file.path(),
        editor,
        |content| apply_config(http_client, content),
        retry,
    )
    .await;
    finish_edit(file, result)
}

/// Errors that might happen while editing the configuration.
#[derive(Debug, thiserror::Error)]
enum EditError {
    /// The editor exited with an error code (e.g., ":cq" in vim), which means that the user wants
    /// to cancel the edition.
    #[error("{}", gettext("Ignoring the changes."))]
    Cancelled,
    /// The editor could not be started.
    #[error(
        "{}",
        // TRANSLATORS: {0} is a command and {1} the reason why it failed.
        i18n_format!("Could not run {0}: {1}", .command, .source)
    )]
    Launch {
        command: String,
        source: std::io::Error,
    },
    /// The edited file could not be read.
    #[error(
        "{}",
        // TRANSLATORS: {0} is a file path and {1} the reason why it failed.
        i18n_format!("Could not read {0}: {1}", .path.display(), .source)
    )]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The content could not be applied (e.g., invalid JSON or rejected by the server).
    #[error("{0:#}")]
    Apply(anyhow::Error),
}

/// Keeps the file if the result is an error, so the user does not lose the content.
///
/// The file is removed when dropped, which happens if the result is successful or the user
/// cancelled the edition.
fn finish_edit(file: NamedTempFile, result: Result<(), EditError>) -> anyhow::Result<()> {
    let error = match result {
        Ok(()) => return Ok(()),
        Err(EditError::Cancelled) => return Err(EditError::Cancelled.into()),
        Err(error) => error,
    };

    let (_, path) = file.keep()?;
    Err(anyhow::Error::new(error).context(i18n_format!(
        // TRANSLATORS: {0} is a file path
        "The configuration was not applied. Your changes were saved to {0}. \
        Use \"agama config edit --resume {0}\" to continue editing them and \
        remove the file when you do not need it anymore",
        path.display()
    )))
}

/// Sets the content as the new configuration (the server validates it).
async fn apply_config(http_client: &BaseHTTPClient, content: String) -> anyhow::Result<()> {
    let config: serde_json::Value =
        serde_json::from_str(&content).context(gettext("The content is not valid JSON"))?;
    patch_config(http_client, config).await?;
    Ok(())
}

/// Runs the editor until the content is applied or the user gives up.
///
/// * `path`: path of the file to edit.
/// * `editor`: editor command.
/// * `apply`: function that applies the content of the file.
/// * `retry`: function that decides whether to retry after an error.
async fn edit_loop<A, R>(
    path: &Path,
    editor: &str,
    mut apply: A,
    mut retry: R,
) -> Result<(), EditError>
where
    A: AsyncFnMut(String) -> anyhow::Result<()>,
    R: FnMut(&EditError) -> bool,
{
    loop {
        let mut base_command = editor_command(editor);
        let command = base_command.arg(path.as_os_str());
        let status = command.status().map_err(|source| EditError::Launch {
            command: format!("{:?}", command),
            source,
        })?;
        if !status.success() {
            return Err(EditError::Cancelled);
        }

        let result = match std::fs::read_to_string(path) {
            Ok(content) => apply(content).await.map_err(EditError::Apply),
            Err(source) => Err(EditError::Read {
                path: path.to_path_buf(),
                source,
            }),
        };

        let Err(error) = result else { return Ok(()) };

        if !retry(&error) {
            return Err(error);
        }
    }
}

/// Shows the error and asks the user whether to open the editor again.
///
/// If the prompt cannot be shown (e.g., the standard input is not a terminal), it returns false.
fn confirm_retry(error: &EditError) -> bool {
    eprintln!("{}: {}", gettext("Error"), error);

    inquire::Confirm::new(&gettext("Do you want to edit the content again?"))
        .with_default(true)
        .prompt()
        .unwrap_or(false) // returns "false" if not running on a terminal
}

/// Return the Command to run the editor.
///
/// Separate the program and the arguments and build a Command struct.
///
/// * `command`: command to run as editor.
fn editor_command(command: &str) -> process::Command {
    let mut parts = command.split_whitespace();
    let program = parts.next().unwrap_or(DEFAULT_EDITOR);

    let mut command = process::Command::new(program);
    command.args(parts.collect::<Vec<&str>>());
    command
}

async fn monitor_progress(http: BaseHTTPClient, ws: WebSocketClient) -> anyhow::Result<()> {
    // wait a bit to settle it down and avoid quick actions blinking
    sleep(Duration::from_secs(1)).await;

    show_progress(http, ws, true).await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the command for the fake editor (see share/bin/fake-editor).
    ///
    /// It replaces the content of the file with the given texts, one per call.
    fn fake_editor(dir: &std::path::Path, contents: &[&str], exit_code: i32) -> String {
        for (i, content) in contents.iter().enumerate() {
            std::fs::write(dir.join(format!("content{i}")), content).unwrap();
        }
        let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../share/bin/fake-editor");
        format!("{} {} {}", script.display(), dir.display(), exit_code)
    }

    fn api_client(server: &httpmock::MockServer) -> BaseHTTPClient {
        BaseHTTPClient::new(server.base_url()).unwrap()
    }

    /// Extracts the path of the saved file from the error message.
    fn saved_path(error: &anyhow::Error) -> String {
        format!("{:#}", error)
            .split_whitespace()
            .map(|w| w.trim_end_matches('.'))
            .find(|w| w.contains("/") && w.ends_with(".json"))
            .unwrap()
            .to_string()
    }

    #[tokio::test]
    async fn test_edit_applies_the_content() {
        let server = httpmock::MockServer::start();
        let mock = server.mock(|when, then| {
            when.method(httpmock::Method::PATCH)
                .path("/config")
                .body_includes("\"hostname\"");
            then.status(204);
        });
        let dir = tempfile::tempdir().unwrap();
        let editor = fake_editor(dir.path(), &[r#"{"hostname": "test"}"#], 0);

        let result = edit(&api_client(&server), "{}", &editor, |_| false).await;

        assert!(result.is_ok());
        mock.assert();
        // The temporary file is removed.
        let path = std::fs::read_to_string(dir.path().join("path0")).unwrap();
        assert!(!std::path::Path::new(path.trim()).exists());
    }

    #[tokio::test]
    async fn test_edit_keeps_the_content_if_the_server_fails() {
        let server = httpmock::MockServer::start();
        let mock = server.mock(|when, then| {
            when.method(httpmock::Method::PATCH).path("/config");
            then.status(400)
                .header("content-type", "application/json")
                .body(r#"{"title": "Invalid configuration", "status": 400}"#);
        });
        let dir = tempfile::tempdir().unwrap();
        let editor = fake_editor(dir.path(), &[r#"{"hostname": "test"}"#], 0);

        let error = edit(&api_client(&server), "{}", &editor, |_| false)
            .await
            .unwrap_err();

        mock.assert();
        let path = saved_path(&error);
        let metadata = std::fs::metadata(&path).unwrap();
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            r#"{"hostname": "test"}"#
        );
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn test_edit_does_not_send_invalid_json() {
        let server = httpmock::MockServer::start();
        let mock = server.mock(|when, then| {
            when.method(httpmock::Method::PATCH).path("/config");
            then.status(204);
        });
        let dir = tempfile::tempdir().unwrap();
        let editor = fake_editor(dir.path(), &["{ invalid"], 0);

        let error = edit(&api_client(&server), "{}", &editor, |_| false)
            .await
            .unwrap_err();

        mock.assert_calls(0);
        let path = saved_path(&error);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ invalid");
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn test_edit_retries_after_an_error() {
        let server = httpmock::MockServer::start();
        let mock = server.mock(|when, then| {
            when.method(httpmock::Method::PATCH).path("/config");
            then.status(204);
        });
        let dir = tempfile::tempdir().unwrap();
        let editor = fake_editor(dir.path(), &["{ invalid", r#"{"hostname": "test"}"#], 0);

        let mut retried = false;
        let result = edit(&api_client(&server), "{}", &editor, |_| {
            retried = true;
            true
        })
        .await;

        assert!(result.is_ok());
        assert!(retried);
        mock.assert_calls(1);
        // The second editor run starts with the invalid content saved by the first one.
        let before = std::fs::read_to_string(dir.path().join("before1")).unwrap();
        assert_eq!(before, "{ invalid");
    }

    /// An editor that exits with an error code is how the user cancels the edition (e.g., ":cq" in
    /// vim). The changes are not applied, the user is not asked to retry and nothing is kept.
    #[tokio::test]
    async fn test_edit_editor_not_found() {
        let server = httpmock::MockServer::start();
        let mock = server.mock(|when, then| {
            when.method(httpmock::Method::PATCH).path("/config");
            then.status(204);
        });

        let error = edit(&api_client(&server), "{}", "/does/not/exist", |_| true)
            .await
            .unwrap_err();

        // The content is kept even though the editor could not be started.
        mock.assert_calls(0);
        let path = saved_path(&error);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
        std::fs::remove_file(path).unwrap();
    }
}
