# Main concepts

Agama manages four main concepts: *system info*, *config*, *extended config* and *proposal*. They are exposed by the [HTTP API](./http_api.md) and each one has its own endpoint and JSON schema.

| Concept         | Endpoint                | Schema                                | Who changes it                      |
|-----------------|-------------------------|---------------------------------------|-------------------------------------|
| System info     | `GET /system`           | `rust/out/schemas/system.schema.json` | Nobody (only indirectly by actions) |
| Config          | `GET PUT PATCH /config` | `rust/out/schemas/config.schema.json` | The user                            |
| Extended config | `GET /extended_config`  | `rust/out/schemas/config.schema.json` | Nobody (it is calculated)           |
| Proposal        | `GET /proposal`         | `rust/out/schemas/proposal.schema.json` | Nobody (it is calculated)         |

## Definitions

### System info

What the running system is and what it offers: hardware, available products, storage devices, network connections, available locales, etc. It is read from the system, not derived from the config. It is read-only for the clients, although some actions (e.g., activating an iSCSI target or reloading the system) can change it.

### Config

What the user asked for, nothing else. It is provided by the user with the web UI, with the CLI (e.g., `agama config load`) or with a profile. Every value is optional: if the user does not set something, then it is not part of the config. For example, if the user only sets the locale, then the config has no keymap.

The manager stores the config as it was given. `PUT /config` replaces it and `PATCH /config` merges the given changes into it.

### Extended config

The complete config used to configure the target system. It is the config provided by the user plus the values inferred from the system info and from the selected product. For example, if the user only set the locale, then the extended config also has a keymap and a timezone inferred from the system.

The extended config has exactly the same shape as the config (both use `config.schema.json`), but the values that the user did not set are filled in. Each service calculates its part of the extended config, and the manager only collects them in `GET /extended_config`.

### Proposal

What is planned to be done in the target system as a result of applying the extended config, in particular, the things that cannot be expressed as config. For example, the actions to perform on the storage devices or the packages to install with all their dependencies and the space they need.

The proposal is read-only and it has its own schema. It is not available until a product is selected.

## How they are related

~~~
                        ┌─────────────┐
                        │ system info │
                        └──────┬──────┘
                               │ defaults inferred from system info and selected product
                               ▼
┌────────┐   merge     ┌─────────────────┐        calculate        ┌──────────┐
│ config ├────────────►│ extended config ├────────────────────────►│ proposal │
└────────┘             └─────────────────┘                         └──────────┘
~~~

## Example

The user sets the following config:

~~~json
{
  "l10n": { "locale": "es_ES.UTF-8" },
  "storage": { "drives": [{ "search": "/dev/vda" }] }
}
~~~

* The *config* is exactly that.
* The *extended config* also contains the values inferred by Agama, for instance, the keymap and the timezone from the system, or the partitions that the product requires for the selected drive.
* The *proposal* contains what would be done with those values, for instance, the list of storage actions (create a partition, format it, etc.) or the patterns and space needed by the software.

## Where does a new piece of data belong?

* If it is something that the user could set, then it belongs to the config, and its resolved value belongs to the extended config.
* If it is a fact about the running system or something it offers (e.g., the available keymaps), then it belongs to the system info.
* Only if it is a result that cannot be expressed as a setting, then it belongs to the proposal.

Following these rules, a proposal should not repeat what the extended config already says.

## Scopes

Each scope (l10n, storage, etc.) takes part in these concepts in a different way. In the sub-services, `GetConfig` already returns the scope's extended config, while the manager keeps the config as given by the user.

| Scope      | Extended config | Proposal                                    |
|------------|-----------------|---------------------------------------------|
| access     | yes             | yes (mirrors the extended config)           |
| bootloader | yes             | yes (mirrors the extended config, see below) |
| files      | no (not part of the extended config) | no                      |
| hostname   | yes             | yes (resolved values)                       |
| iscsi      | yes             | no                                          |
| l10n       | yes             | yes (resolved values)                       |
| network    | yes             | yes (connections and state to use)          |
| ntp        | yes             | no                                          |
| proxy      | yes             | no                                          |
| questions  | yes             | no                                          |
| s390       | yes             | no                                          |
| security   | yes (as set by the user) | no                                 |
| software   | yes             | yes (patterns and used space)               |
| storage    | yes             | yes (actions, devices)                      |
| users      | yes             | yes (mirrors the extended config)           |
