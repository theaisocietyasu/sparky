//! Configuration defaults, layering, and validation.

use crate::core::config::{Agent, Config, Trace};

/// The values sparky.toml leaves to .env, so the committed file can be loaded on its own.
const SECRETS: &str = r#"
[app]
env = "test"
http_addr = "127.0.0.1:0"
[engine]
service_token = "t"
[discord]
guild_id = 1
[model]
base_url = "http://localhost:8000/v1"
api_key = ""
[platform]
url = "https://platform.example.org"
token = "plat_x"
[memory]
key = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc="
"#;

#[test]
fn traces_default_to_the_sparky_state_directory() {
    assert_eq!(Trace::default().dir, ".sparky/traces");
}

#[test]
fn every_section_budget_fits_inside_the_prompt_budget() {
    let a = Agent::default();
    for section in [a.history_budget_tokens, a.memory_budget_tokens] {
        assert!(section <= a.prompt_budget_tokens);
    }
}

#[test]
fn the_committed_sparky_toml_loads_and_validates() {
    use figment::providers::{Format, Toml};

    // The committed sparky.toml loads and validates.
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../sparky.toml");
    let config: Result<Config, String> = figment::Figment::new()
        .merge(Toml::string(SECRETS))
        .merge(Toml::file(file))
        .extract()
        .map_err(|error| error.to_string());
    match config {
        Ok(config) => {
            if let Err(error) = config.validate() {
                unreachable!("sparky.toml does not validate: {error}")
            }
        }
        Err(error) => unreachable!("sparky.toml does not load: {error}"),
    }
}

/// The SPARKY_SECTION__KEY lines of .env.example as the TOML layer they stand for.
fn env_example_as_toml() -> String {
    use std::collections::BTreeMap;
    use std::fmt::Write as _;

    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.env.example");
    let Ok(text) = std::fs::read_to_string(path) else {
        unreachable!(".env.example is committed beside sparky.toml")
    };
    let mut sections: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Some(rest) = key.trim().strip_prefix("SPARKY_") else {
            continue;
        };
        let Some((section, field)) = rest.split_once("__") else {
            continue;
        };
        sections
            .entry(section.to_lowercase())
            .or_default()
            .push((field.to_lowercase(), value.trim().to_owned()));
    }
    let mut out = String::new();
    for (section, fields) in sections {
        let _ = writeln!(out, "[{section}]");
        for (field, value) in fields {
            // A value figment would coerce from the environment is written as that scalar.
            if value.parse::<i64>().is_ok() || value.parse::<bool>().is_ok() {
                let _ = writeln!(out, "{field} = {value}");
            } else {
                let _ = writeln!(
                    out,
                    "{field} = \"{}\"",
                    value.replace('\\', "\\\\").replace('"', "\\\"")
                );
            }
        }
    }
    out
}

#[test]
fn a_fresh_clone_boots_on_sparky_toml_plus_the_env_example() {
    use figment::providers::{Format, Toml};

    // The committed settings plus .env.example with nothing filled in load and validate.
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../sparky.toml");
    let config: Result<Config, String> = figment::Figment::new()
        .merge(Toml::file(file))
        .merge(Toml::string(&env_example_as_toml()))
        .extract()
        .map_err(|error| error.to_string());
    match config {
        Ok(config) => {
            if let Err(error) = config.validate() {
                unreachable!(
                    "a clone that copied .env.example does not boot: {error}. \
                     Add the setting to .env.example, or change the default it fights."
                )
            }
        }
        Err(error) => unreachable!("sparky.toml plus .env.example does not load: {error}"),
    }
}

/// Loads a config from the sections that have no defaults plus extra.
fn load(extra: &str) -> Result<Config, String> {
    use figment::providers::{Format, Toml};

    let base = r#"
[app]
env = "test"
http_addr = "127.0.0.1:0"
log_level = "info"
[engine]
service_token = "t"
[discord]
guild_id = 1
[model]
base_url = "http://localhost:8000/v1"
api_key = ""
name = "m"
max_tokens = 256
[platform]
url = "https://platform.example.org"
token = "plat_x"
[memory]
key = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc="
"#;
    let config: Config = figment::Figment::new()
        .merge(Toml::string(base))
        .merge(Toml::string(extra))
        .extract()
        .map_err(|error| error.to_string())?;
    config.validate().map_err(|error| error.to_string())?;
    Ok(config)
}

/// The config extra produces, or a failure naming why it did not load.
fn ok(extra: &str) -> Config {
    match load(extra) {
        Ok(config) => config,
        Err(error) => unreachable!("expected a valid config, got {error}"),
    }
}

/// The rejection extra produces, or a failure saying it was accepted.
fn load_error(extra: &str) -> String {
    match load(extra) {
        Ok(_) => unreachable!("expected {extra:?} to be rejected"),
        Err(error) => error,
    }
}

#[test]
fn a_bare_config_is_valid_and_takes_every_default() {
    let config = ok("");
    assert_eq!(config.agent.chars_per_token, 4);
    assert!(config.trace.enabled);
    assert_eq!(config.policy.write_roles, vec!["MANAGE_GUILD".to_owned()]);
}

#[test]
fn a_section_budget_above_the_prompt_budget_is_rejected() {
    let error = load_error("[agent]\nprompt_budget_tokens = 1000\nhistory_budget_tokens = 4000\n");
    assert!(error.contains("history_budget_tokens"), "{error}");
}

#[test]
fn a_sample_ratio_outside_zero_to_one_is_rejected() {
    let error = load_error("[telemetry]\nsample_ratio = 2.0\n");
    assert!(error.contains("sample_ratio"), "{error}");
}

#[test]
fn an_empty_provider_name_is_rejected() {
    let error = load_error("[telemetry]\nprovider_name = \" \"\n");
    assert!(error.contains("provider_name"), "{error}");
}

#[test]
fn an_empty_project_name_is_rejected() {
    let error = load_error("[telemetry]\nproject_name = \" \"\n");
    assert!(error.contains("project_name"), "{error}");
}

#[test]
fn telemetry_exports_nothing_until_phoenix_is_set() {
    use secrecy::ExposeSecret;

    let config = ok("");
    assert!(config.telemetry.phoenix_url.is_none());
    assert_eq!(config.telemetry.phoenix_api_key.expose_secret().len(), 0);
    assert_eq!(config.telemetry.project_name, "sparky");
    assert_eq!(config.telemetry.provider_name, "llama.cpp");
}

#[test]
fn no_mcp_server_is_configured_by_default_and_an_empty_url_is_dropped() {
    assert!(ok("").mcp.resolved_servers().is_empty());
    let config = ok("[[mcp.servers]]\nname = \"a\"\nurl = \"\"\n\
                  [[mcp.servers]]\nname = \"b\"\nurl = \"http://one/mcp\"\n");
    let servers = config.mcp.resolved_servers();
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0].name, "b");
}

#[test]
fn two_servers_sharing_a_name_are_rejected() {
    let error = load_error(
        "[[mcp.servers]]\nname = \"a\"\nurl = \"http://one\"\n\
                 [[mcp.servers]]\nname = \"a\"\nurl = \"http://two\"\n",
    );
    assert!(error.contains("two servers named"), "{error}");
}

/// The provider request body built from [model], or a failure naming why it was not.
fn params(config: &Config) -> serde_json::Value {
    match config.model.additional_params() {
        Ok(value) => value,
        Err(error) => unreachable!("expected a request body, got {error}"),
    }
}

#[test]
fn sampling_sends_only_what_is_set() {
    // Everything unset is left to the server defaults.
    let config = ok("[model.sampling]\ntop_p = 0.9\nseed = 7\n");
    let sent = params(&config);
    assert_eq!(sent["top_p"], 0.9);
    assert_eq!(sent["seed"], 7);
    assert!(sent.get("top_k").is_none(), "unset fields are not sent");
    assert!(
        sent.get("chat_template_kwargs").is_none(),
        "thinking is set per call"
    );
}

#[test]
fn thinking_is_automatic_by_default_and_takes_a_fixed_mode() {
    use crate::core::types::agent::thinking::ThinkingMode;

    assert_eq!(ok("").agent.thinking.mode, ThinkingMode::Auto);
    let config = ok("[agent.thinking]\nmode = \"off\"\n");
    assert_eq!(config.agent.thinking.mode, ThinkingMode::Off);
    assert!(load_error("[agent.thinking]\nmode = \"sometimes\"\n").contains("mode"));
}

#[test]
fn a_prompt_estimate_headroom_out_of_range_is_rejected() {
    let error = load_error("[agent]\nprompt_estimate_headroom = -0.1\n");
    assert!(error.contains("prompt_estimate_headroom"), "{error}");
}

#[test]
fn a_completion_budget_of_zero_is_rejected() {
    let error = load_error("[model]\nmax_tokens_without_thinking = 0\n");
    assert!(error.contains("max_tokens_without_thinking"), "{error}");
    assert_eq!(ok("").model.max_tokens_without_thinking, 1024);
}

#[test]
fn a_thinking_cue_with_no_word_is_rejected() {
    let error = load_error("[agent.thinking]\ncues = [\"why\", \" ? \"]\n");
    assert!(error.contains("agent.thinking.cues"), "{error}");
}

#[test]
fn extra_params_json_may_not_set_thinking() {
    let config = ok(
        "[model]\nextra_params_json = \"{\\\"chat_template_kwargs\\\": {\\\"enable_thinking\\\": true}}\"\n",
    );
    match config.model.additional_params() {
        Ok(value) => unreachable!("thinking is not a static field, got {value}"),
        Err(error) => assert!(error.to_string().contains("agent.thinking.mode"), "{error}"),
    }
    let kept = ok(
        "[model]\nextra_params_json = \"{\\\"chat_template_kwargs\\\": {\\\"custom\\\": 1}}\"\n",
    );
    assert_eq!(params(&kept)["chat_template_kwargs"]["custom"], 1);
}

#[test]
fn extra_params_json_wins_over_sampling() {
    let config = ok("[model]\nextra_params_json = \"{\\\"top_p\\\": 0.1}\"\n\
                  [model.sampling]\ntop_p = 0.9\n");
    assert_eq!(params(&config)["top_p"], 0.1);
}

#[test]
fn extra_params_that_is_not_a_json_object_is_reported() {
    let config = ok("[model]\nextra_params_json = \"[1,2]\"\n");
    match config.model.additional_params() {
        Ok(value) => unreachable!("an array is not a request body, got {value}"),
        Err(error) => assert!(error.to_string().contains("JSON object"), "{error}"),
    }
}

/// The system prompt config resolves to, or a failure naming why it did not resolve.
fn prompt(config: &Config) -> String {
    match config.system_prompt("built-in") {
        Ok(text) => text,
        Err(error) => unreachable!("expected a prompt, got {error}"),
    }
}

#[test]
fn the_system_prompt_falls_back_then_yields_to_config_then_to_a_file() {
    assert_eq!(prompt(&ok("")), "built-in");
    assert_eq!(prompt(&ok("[prompt]\nsystem = \"  inline  \"\n")), "inline");

    let dir = std::env::temp_dir().join(format!("sparky-prompt-{}", uuid::Uuid::new_v4()));
    let Ok(()) = std::fs::create_dir_all(&dir) else {
        unreachable!("could not create a temp directory")
    };
    let path = dir.join("system.md");
    let Ok(()) = std::fs::write(&path, "from a file\n") else {
        unreachable!("could not write the prompt file")
    };
    let config = ok(&format!(
        "[prompt]\nsystem = \"inline\"\nsystem_file = \"{}\"\n",
        path.display()
    ));
    assert_eq!(
        prompt(&config),
        "from a file",
        "the file wins over `system`"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_system_prompt_file_fails_at_boot() {
    // A named system_file that cannot be read fails the boot.
    let config = ok("[prompt]\nsystem_file = \"/nonexistent/sparky-prompt.md\"\n");
    assert!(config.system_prompt("built-in").is_err());
}

#[test]
fn a_setting_that_moved_sections_fails_the_boot_rather_than_being_ignored() {
    // A key that moved sections is rejected and named; other unknown keys are not.
    let stale = "SPARKY_AGENT__TRACE_DIR";
    match Config::reject_renamed(|key| key == stale) {
        Ok(()) => unreachable!("a moved setting must not be ignored"),
        Err(error) => {
            let message = error.to_string();
            assert!(message.contains(stale), "{message}");
            assert!(
                message.contains("SPARKY_TRACE__DIR"),
                "it names its replacement: {message}"
            );
        }
    }
    assert!(
        Config::reject_renamed(|_| false).is_ok(),
        "nothing stale set"
    );
}

#[test]
fn a_leftover_profile_section_still_loads() {
    let config =
        ok("[profile]\nenabled = true\nlist_limit = 0\n[profile.detector]\nmin_words = 4\n");
    assert_eq!(config.memory.max_per_user, 50);
}

#[test]
fn old_search_retrieval_and_embedding_settings_still_load() {
    let config = ok(
        "[tools]\nlive_default_source = \"web\"\nstale_note = \"x\"\n\
                  [retrieval]\ndense = false\n[embedding]\nname = \"e\"\n",
    );
    assert!(config.tools.search);
}

#[test]
fn sandbox_egress_names_its_network_and_proxy() {
    let error = load_error("[sandbox]\nenabled = true\negress = true\negress_network = \" \"\n");
    assert!(error.contains("sandbox.egress_network"), "{error}");
    let error = load_error("[sandbox]\nenabled = true\negress = true\negress_proxy_image = \"\"\n");
    assert!(error.contains("sandbox.egress_proxy_image"), "{error}");
    assert!(load("[sandbox]\nenabled = true\negress = true\n").is_ok());
}

#[test]
fn a_risk_pinned_outside_the_exposed_tools_is_rejected() {
    let error = load_error(
        "[[mcp.servers]]\nname = \"c\"\nurl = \"http://one/mcp\"\n\
                 tools = [\"list_events\"]\n\
                 [mcp.servers.risks]\ncreate_event = \"external_write\"\n",
    );
    assert!(error.contains("create_event"), "{error}");
    ok("[[mcp.servers]]\nname = \"c\"\nurl = \"http://one/mcp\"\n\
        [mcp.servers.risks]\ncreate_event = \"external_write\"\n");
}

#[test]
fn platform_tools_need_an_http_mcp_url() {
    let on = "[platform]\nurl = \"http://127.0.0.1:8000\"\ntoken = \"plat_x\"\n";
    assert_eq!(ok(on).platform.mcp_endpoint(), None);
    let with = format!("{on}mcp_url = \" http://127.0.0.1:8001/mcp \"\n");
    assert_eq!(
        ok(&with).platform.mcp_endpoint(),
        Some("http://127.0.0.1:8001/mcp")
    );
    let error = load_error(&format!("{on}mcp_url = \"127.0.0.1:8001\"\n"));
    assert!(error.contains("platform.mcp_url"), "{error}");
}

#[test]
fn the_store_defaults_to_the_sqlite_file_with_backups_off() {
    let config = ok("");
    assert_eq!(config.store.path, ".sparky/sparky.db");
    assert_eq!(config.store.backup_dir, "");
}

#[test]
fn a_store_that_cannot_open_or_back_up_is_rejected() {
    let error = load_error("[store]\npath = \"\"\n");
    assert!(error.contains("store.path"), "{error}");
    let error = load_error("[store]\nmax_connections = 0\n");
    assert!(error.contains("store.max_connections"), "{error}");
    let error = load_error("[store]\nbackup_dir = \"b\"\nbackups_kept = 0\n");
    assert!(error.contains("store.backups_kept"), "{error}");
}

#[test]
fn the_memory_key_must_be_32_bytes_of_base64() {
    let error = load_error("[memory]\nkey = \"not base64!\"\n");
    assert!(error.contains("SPARKY_MEMORY__KEY"), "{error}");
    let error = load_error("[memory]\nkey = \"AAAA\"\n");
    assert!(error.contains("32 bytes"), "{error}");
}

#[test]
fn memory_limits_and_the_prune_interval_must_be_positive() {
    let error = load_error("[memory]\nmax_per_user = 0\n");
    assert!(error.contains("memory.max_per_user"), "{error}");
    let error = load_error("[memory]\nmax_chars = 0\n");
    assert!(error.contains("memory.max_chars"), "{error}");
    let error = load_error("[store]\nprune_every_hours = 0\n");
    assert!(error.contains("store.prune_every_hours"), "{error}");
    let config = ok("");
    assert_eq!(config.store.conversation_idle_days, 0);
    assert!(config.memory.tools);
    assert_eq!(config.memory.max_per_user, 50);
}

#[test]
fn the_web_sign_in_needs_its_app_key_urls_and_a_listed_site() {
    let on = |extra: &str| {
        format!(
            "[web]\nenabled = true\ndiscord_client_id = \"1\"\ndiscord_client_secret = \"s\"\n\
             session_key = \"BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=\"\n\
             public_url = \"https://engine.example.org\"\nsite_url = \"https://sparky.example.org\"\n{extra}"
        )
    };
    let listed = "[http]\ncors_origins = [\"https://sparky.example.org\"]\n";
    let config = ok(&on(listed));
    assert!(config.web.enabled);
    assert_eq!(config.web.session_hours, 12);
    let error = load_error(&on(""));
    assert!(error.contains("cors_origins must list"), "{error}");
    let error = load_error(&on(
        "[http]\ncors_origins = [\"https://sparky.example.org\", \"*\"]\n",
    ));
    assert!(error.contains("must not be *"), "{error}");
    let error = load_error(&on(listed).replace(
        "discord_client_secret = \"s\"",
        "discord_client_secret = \"\"",
    ));
    assert!(
        error.contains("SPARKY_WEB__DISCORD_CLIENT_SECRET"),
        "{error}"
    );
    let error = load_error(&on(listed).replace("https://engine", "http://engine"));
    assert!(error.contains("SPARKY_WEB__PUBLIC_URL"), "{error}");
    let error =
        load_error(&on(listed).replace("BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=", "AAAA"));
    assert!(
        error.contains("32 bytes") || error.contains("SESSION_KEY"),
        "{error}"
    );
    let numeric = ok(&on(listed).replace(
        "discord_client_id = \"1\"",
        "discord_client_id = 1302499768966185012",
    ));
    assert_eq!(
        numeric.web.discord_client_id.as_deref(),
        Some("1302499768966185012"),
        "an unquoted id, as an env var parses it, is read as text"
    );
    assert!(!ok("").web.enabled);
}

#[test]
fn a_wasm_sandbox_has_no_egress_and_names_its_folders() {
    let error = load_error("[sandbox]\nenabled = true\nruntime = \"wasm\"\negress = true\n");
    assert!(error.contains("no network"), "{error}");
    let error = load_error("[sandbox]\nenabled = true\nruntime = \"wasm\"\nwasm_work = \"\"\n");
    assert!(error.contains("sandbox.wasm_work"), "{error}");
    assert!(load("[sandbox]\nenabled = true\nruntime = \"wasm\"\n").is_ok());
}

#[test]
fn the_turn_room_is_what_the_fixed_sections_and_history_leave() {
    let agent = Agent {
        prompt_budget_tokens: 5_000,
        history_budget_tokens: 1_000,
        memory_budget_tokens: 300,
        reply_budget_tokens: 200,
        tool_result_to_file_chars: 4_000,
        chars_per_token: 4,
        ..Agent::default()
    };
    assert_eq!(agent.turn_room(&[("system", 2_000)]), Ok(1_500));
}

#[test]
fn a_prompt_with_no_room_for_history_and_a_result_fails_and_names_its_parts() {
    let agent = Agent {
        prompt_budget_tokens: 5_000,
        history_budget_tokens: 1_000,
        memory_budget_tokens: 300,
        reply_budget_tokens: 200,
        tool_result_to_file_chars: 4_000,
        chars_per_token: 4,
        ..Agent::default()
    };
    let error = agent
        .turn_room(&[("system", 2_000), ("tool schemas", 1_000)])
        .err()
        .unwrap_or_default();
    assert!(error.contains("tool schemas 1000"), "{error}");
    assert!(
        error.contains("agent.history_budget_tokens 1000"),
        "{error}"
    );
    assert!(error.contains("leaves 500"), "{error}");
}
