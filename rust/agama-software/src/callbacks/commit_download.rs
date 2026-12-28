use std::{ffi::OsStr, path::Path};

use agama_l10n::helpers::gettext_noop;
use agama_utils::{
    actor::Handler,
    api::{question::QuestionSpec, Scope},
    progress,
    question::{self},
};
use zypp_agama::callbacks::pkg_download::{Callback, DownloadError};

use crate::{callbacks::ask_software_question, service::DUD_REPO_URL};

#[derive(Clone)]
pub struct CommitDownload {
    progress: Handler<progress::Service>,
    questions: Handler<question::Service>,
    ignore_dud_gpg: bool,
    dud_repo_url: String,
}

impl CommitDownload {
    pub fn new(
        progress: Handler<progress::Service>,
        questions: Handler<question::Service>,
    ) -> Self {
        Self {
            progress,
            questions,
            ignore_dud_gpg: false,
            dud_repo_url: DUD_REPO_URL.to_string(),
        }
    }

    pub fn set_ignore_dud_gpg(&mut self, ignore_dud_gpg: bool) {
        self.ignore_dud_gpg = ignore_dud_gpg;
    }

    #[cfg(test)]
    pub fn set_dud_repo_url(&mut self, url: String) {
        self.dud_repo_url = url;
    }
}

impl Callback for CommitDownload {
    fn start_preload(&self) {
        tracing::info!("Start preload");
    }

    fn problem(
        &self,
        name: String,
        error: DownloadError,
        description: String,
    ) -> zypp_agama::callbacks::ProblemResponse {
        let error_str = error.to_string();
        let question = QuestionSpec::new(description.as_str(), "packageProvideError")
            // TODO: make it generic for any problemResponse questions
            // TODO: we need support for abort and make it default action
            .with_action_ids(&[gettext_noop("Retry"), gettext_noop("Ignore")])
            .with_data(&[
                ("package", name.as_str()),
                ("error_code", error_str.as_str()),
            ]);
        let result = ask_software_question(&self.questions, question);
        let Ok(answer) = result else {
            tracing::warn!("Failed to ask question {:?}", result);
            return zypp_agama::callbacks::ProblemResponse::ABORT;
        };

        answer
            .action
            .as_str()
            .parse::<zypp_agama::callbacks::ProblemResponse>()
            .unwrap_or(zypp_agama::callbacks::ProblemResponse::ABORT)
    }

    fn gpg_check(
        &self,
        resolvable_name: String,
        repo_url: String,
        check_result: zypp_agama::callbacks::pkg_download::GPGCheckResult,
    ) -> Option<zypp_agama::callbacks::ProblemResponse> {
        if check_result == zypp_agama::callbacks::pkg_download::GPGCheckResult::Ok {
            // GPG is happy, so we are also happy and lets just continue
            return None;
        }

        // do not log URL here as it can contain sensitive info and it is visible from other logs
        tracing::warn!(
            "GPG check failed for {:?} with {:?}",
            resolvable_name,
            check_result
        );

        if self.ignore_dud_gpg
            && repo_url.trim_end_matches('/') == self.dud_repo_url.trim_end_matches('/')
        {
            tracing::info!("Ignoring the GPG check failure for a DUD package");
            return Some(zypp_agama::callbacks::ProblemResponse::IGNORE);
        }

        None
    }

    fn finish_preload(
        &self,
        _url: String,
        local_path: String,
        error: zypp_agama::callbacks::pkg_download::PreloadError,
        error_details: String,
    ) {
        let file = Path::new(&local_path);
        let file_str = file
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("package");

        if error == zypp_agama::callbacks::pkg_download::PreloadError::NoError {
            let msg = format!("Finished downloading {}", file_str);
            // just ignore issues with reporting progress
            let _ = self
                .progress
                .cast(progress::message::NextWithStep::new(Scope::Software, &msg));
        } else {
            // just log that download failed as libzypp will automatically use next mirror
            // so we should not bother user. But also do not update progress otherwise it will
            // mess us steps.
            tracing::info!("preload failed with {:?}", error_details);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agama_utils::{
        actor, api::event::Event, progress::service::Starter as ProgressStarter,
        question::service::Service as QuestionService,
    };
    use tokio::sync::broadcast;
    use zypp_agama::callbacks::{pkg_download::GPGCheckResult, ProblemResponse};

    fn test_callback() -> CommitDownload {
        let (event_tx, _event_rx) = broadcast::channel::<Event>(10);
        let progress = ProgressStarter::new(event_tx.clone()).start();
        let questions = actor::spawn(QuestionService::new(event_tx));
        CommitDownload::new(progress, questions)
    }

    #[tokio::test]
    async fn test_gpg_check_ok() {
        let mut cb = test_callback();
        cb.set_ignore_dud_gpg(true);
        let result = cb.gpg_check(
            "test-pkg".to_string(),
            DUD_REPO_URL.to_string(),
            GPGCheckResult::Ok,
        );
        assert_eq!(result, None);
    }

    #[tokio::test]
    async fn test_gpg_check_failed_when_dud_gpg_not_ignored() {
        let cb = test_callback();
        assert!(!cb.ignore_dud_gpg);
        let result = cb.gpg_check(
            "test-pkg".to_string(),
            DUD_REPO_URL.to_string(),
            GPGCheckResult::NoKey,
        );
        assert_eq!(result, None);
    }

    #[tokio::test]
    async fn test_gpg_check_failed_for_regular_repo_when_dud_gpg_ignored() {
        let mut cb = test_callback();
        cb.set_ignore_dud_gpg(true);
        let result = cb.gpg_check(
            "test-pkg".to_string(),
            "http://example.com/repo".to_string(),
            GPGCheckResult::NoKey,
        );
        assert_eq!(result, None);
    }

    #[tokio::test]
    async fn test_gpg_check_failed_for_dud_repo_when_dud_gpg_ignored() {
        let mut cb = test_callback();
        cb.set_ignore_dud_gpg(true);
        let result = cb.gpg_check(
            "test-pkg".to_string(),
            DUD_REPO_URL.to_string(),
            GPGCheckResult::NoKey,
        );
        assert_eq!(result, Some(ProblemResponse::IGNORE));
    }

    #[tokio::test]
    async fn test_gpg_check_failed_for_dud_repo_with_trailing_slash() {
        let mut cb = test_callback();
        cb.set_ignore_dud_gpg(true);
        let result = cb.gpg_check(
            "test-pkg".to_string(),
            format!("{DUD_REPO_URL}/"),
            GPGCheckResult::Fail,
        );
        assert_eq!(result, Some(ProblemResponse::IGNORE));
    }

    #[tokio::test]
    async fn test_gpg_check_failed_for_custom_dud_repo_url() {
        let mut cb = test_callback();
        cb.set_ignore_dud_gpg(true);
        cb.set_dud_repo_url("dir:/custom/dud/repo".to_string());
        let result = cb.gpg_check(
            "test-pkg".to_string(),
            "dir:/custom/dud/repo".to_string(),
            GPGCheckResult::NoKey,
        );
        assert_eq!(result, Some(ProblemResponse::IGNORE));
    }
}
