# Network `problems` or `issues`?

This document is meant to discuss whether the list of non-blocking errors that the network service reports in its system information (see #4335) should be named `system.network.problems` or `system.network.issues`.

It is only about the name. The behavior (the list lives in the network service, it does not block the installation, and each apply replaces it) is not under discussion.

## Context

Network errors found when applying a configuration were only logged (#4095). #4335 reports them in the network system information, as a `problems` list, and they never block the installation.

Every entry of Agama's central `issue::Service` blocks the installation: the manager refuses to start it (`Error::PendingIssues`) and the web UI disables the Install button. For that reason the network errors cannot be registered there, and they are kept in the network service.

A generic severity for issues, so that a non-blocking issue can go through the central service, was considered and rejected by the team because it changes the issues API for every service. It is not part of this discussion either.

## What is there today

- Storage already exposes non-blocking issues in its system information: `system.storage.issues` (`Agama::Storage::Manager#system_issues`). They describe the state of the system and they do not enter `issue::Service`.
- Network exposes `system.network.problems` in #4335, with `class`, `description`, `details` and, optionally, `connection` and `device`.
- The wire shape of both is nearly the same: an `Issue` is `class`, `description` and optional `details`, and a network problem adds the connection and the device it is about.
- The network crate already uses `agama_utils::issue` (and has an `Error::Issue` variant for `issue::service::Error`).

## Reasons to rename it to `issues`

- **Consistency.** `system.storage.issues` is already a non-blocking list in the system information. Clients (the web UI, the CLI, scripts) would find the same name and shape in both areas, and a shared component or helper would not need to map the field.
- **One concept.** Agama would have one word for "something the user should know about", and the blocking behavior would be a property of where it is registered, not of its name.
- **Easier future alignment.** If the generic issue model gets a severity or a non-blocking variant later, the network list could be moved to it without changing the public API.
- **No new vocabulary.** There would be no new `Problem` and `ProblemClass` schemas to document, translate and keep in sync with `Issue`.

## Reasons to keep it as `problems`

- **Blocking expectations.** In Agama, "issue" has a strong meaning: it blocks the installation. A client seeing `system.network.issues` could assume the same, and a developer could assume it is registered in `issue::Service`. The name `problems` avoids that.
- **Same crate, two meanings.** The network crate uses the `issue` module of `agama-utils`. A `NetworkIssue` type or an `issues` field next to `issue::Service` and `Error::Issue` is easy to confuse when reading the code.
- **Different semantics.** Storage issues describe a state that can be recomputed. Network problems describe something that happened, and they have their own lifecycle: they last until the connection reaches the state it failed to reach, the connection is gone, or a newer problem about the same operation replaces them. They also point to a connection and a device, which issues cannot do.
- **Cost of changing later.** The name is part of the HTTP API, the OpenAPI schema and the `SystemChanged(Network)` payload. Renaming it after clients use it is a breaking change, while keeping `problems` and mapping it to `issues` later (if the generic model changes) can be done in one place.

## Options

1. **Keep `problems`.** No change. The documentation should say clearly why it is not called `issues`.
2. **Rename to `issues`.** The list becomes `system.network.issues`, with types such as `NetworkIssue` (to avoid the clash with `issue::Issue`), and the documentation says clearly that they do not block the installation.
3. **Keep `problems` now, decide when the generic model changes.** Nothing is lost, but it postpones a public API rename to a moment when clients exist.

## Questions for the discussion

- Is the name `issues` for a non-blocking list acceptable, given that storage already does it?
- If the network list is called `issues`, should storage's non-blocking list say it does not block, in the API documentation?
- Do we want to share the type (`Issue`) and extend it with optional fields, or keep a network-specific type under a consistent name?
- If we rename, should it happen in #4335, before the API is used by any client?
