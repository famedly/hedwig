//! Tests for the settings module.

#![allow(clippy::unwrap_used)]

use std::{fs, path::PathBuf};

use firebae_cm::{Color, LightSettings, NotificationPriority, Visibility};
use matrix_hedwig::settings;
use tempfile::Builder as TempFileBuilder;

/// Writes `config` to a temporary yaml file and loads it with the APNS
/// environment overrides unset, so the ambient environment can't influence the
/// result.
fn try_load_config(config: &str) -> Result<settings::Settings, String> {
	let config_file = TempFileBuilder::new().suffix(".yaml").tempfile().unwrap();
	fs::write(config_file.path(), config).unwrap();

	temp_env::with_vars_unset(
		[
			"PUSHGW__HEDWIG__APNS_KEY_FILE_PATH",
			"PUSHGW__HEDWIG__APNS_TEAM_ID",
			"PUSHGW__HEDWIG__APNS_KEY_ID",
			"PUSHGW__HEDWIG__APNS_SANDBOX",
		],
		|| settings::Settings::load(config_file.path().to_str().unwrap()),
	)
	.map_err(|err| err.to_string())
}

/// [`try_load_config`] for configurations that are expected to load.
fn load_config(config: &str) -> settings::Settings {
	try_load_config(config).unwrap()
}

/// Loads `config.sample.yaml` with the given settings removed, so configs
/// missing optional values can be exercised without keeping near-duplicates of
/// the sample config around.
fn load_sample_without(dropped_settings: &[&str]) -> settings::Settings {
	let prefixes: Vec<String> =
		dropped_settings.iter().map(|setting| format!("{setting}:")).collect();
	let config = fs::read_to_string("config.sample.yaml")
		.unwrap()
		.lines()
		.filter(|line| {
			let line = line.trim_start();
			!prefixes.iter().any(|prefix| line.starts_with(prefix))
		})
		.collect::<Vec<_>>()
		.join("\n");

	load_config(&config)
}

#[test]
/// The sample config loads, garbage doesn't.
fn load_settings() {
	settings::Settings::load("config.sample.yaml").unwrap();
	settings::Settings::load("tests/config-bad.yaml").unwrap_err();
}

#[test]
/// With none of the APNS settings configured there is nothing to authenticate
/// with, so direct APNS stays switched off instead of erroring.
fn apns_credentials_are_absent_without_any_apns_settings() {
	let settings = load_sample_without(&["apns_key_file_path", "apns_team_id", "apns_key_id"]);

	assert_eq!(settings.hedwig.apns_key_file_path, None);
	assert_eq!(settings.hedwig.apns_team_id, None);
	assert_eq!(settings.hedwig.apns_key_id, None);
	assert!(settings.hedwig.apns_sandbox);
	assert_eq!(settings.hedwig.apns_credentials().unwrap(), None);
}

#[test]
/// A fully configured APNS section yields the credentials.
fn apns_credentials_are_returned_when_fully_configured() {
	let settings = load_sample_without(&[]);

	let credentials = settings.hedwig.apns_credentials().unwrap().unwrap();
	assert_eq!(credentials.key_file_path, PathBuf::from("path/to/apns_key.p8"));
	assert_eq!(credentials.team_id, "YOUR_TEAM_ID");
	assert_eq!(credentials.key_id, "YOUR_KEY_ID");
}

#[test]
/// The three APNS settings are only optional together: every partial
/// combination is rejected rather than silently disabling direct APNS or
/// ignoring leftover credentials.
fn partial_apns_configuration_is_rejected() {
	for dropped in [
		vec!["apns_key_file_path"],
		vec!["apns_team_id"],
		vec!["apns_key_id"],
		vec!["apns_key_file_path", "apns_team_id"],
		vec!["apns_key_file_path", "apns_key_id"],
		vec!["apns_team_id", "apns_key_id"],
	] {
		let settings = load_sample_without(&dropped);

		let error = settings.hedwig.apns_credentials().unwrap_err();
		assert_eq!(error.missing, dropped, "wrong settings reported as missing");
	}
}

#[test]
/// Deployment tooling that substitutes an unset variable
/// (`APNS_TEAM_ID=${APNS_TEAM_ID}`) hands hedwig empty strings rather than
/// nothing at all. They mean "unset", so an FCM-only deployment still starts.
fn empty_apns_settings_count_as_unset() {
	let mut settings = load_sample_without(&["apns_key_file_path", "apns_team_id", "apns_key_id"]);
	settings.hedwig.apns_key_file_path = Some(PathBuf::new());
	settings.hedwig.apns_team_id = Some(String::new());
	settings.hedwig.apns_key_id = Some(String::new());

	assert_eq!(settings.hedwig.apns_credentials().unwrap(), None);
}

#[test]
/// An empty setting next to configured ones is still a partial configuration,
/// and is reported as missing rather than as set-but-blank.
fn empty_apns_setting_is_reported_as_missing() {
	let mut settings = load_sample_without(&[]);
	settings.hedwig.apns_team_id = Some(String::new());

	let error = settings.hedwig.apns_credentials().unwrap_err();
	assert_eq!(error.missing, vec!["apns_team_id"]);
}

/// Loads `config.sample.yaml` with the given Android notification settings
/// replaced.
fn load_sample_with_android(replacements: &[(&str, &str)]) -> Result<settings::Settings, String> {
	let mut config = fs::read_to_string("config.sample.yaml").unwrap();
	for (setting, value) in replacements {
		config = config.replace(&format!("{setting}: null"), &format!("{setting}: {value}"));
	}

	try_load_config(&config)
}

#[test]
/// FCM enums load in the snake case older configs use as well as in the
/// protobuf names FCM expects, and vibrate timings load as seconds.
fn android_notification_settings_load_in_any_case() {
	for (priority, visibility) in [("priority_high", "public"), ("PRIORITY_HIGH", "PUBLIC")] {
		let settings = load_sample_with_android(&[
			("notification_priority", priority),
			("visibility", visibility),
			("vibrate_timings", r#"["0.5s", "1s"]"#),
		])
		.unwrap();
		let android = settings.hedwig.notification_android;

		assert_eq!(android.notification_priority, Some(NotificationPriority::PriorityHigh));
		assert_eq!(android.visibility, Some(Visibility::Public));
		assert_eq!(android.vibrate_timings, Some(vec![0.5, 1.0]));
	}
}

#[test]
/// A vibrate timing that is not a duration fails at startup, not per push.
fn invalid_vibrate_timings_fail_to_load() {
	let err = load_sample_with_android(&[("vibrate_timings", r#"["500ms"]"#)]).unwrap_err();
	assert!(err.contains("invalid duration"), "{err}");
}

#[test]
/// Durations FCM cannot represent are rejected at startup too.
fn unrepresentable_vibrate_timings_fail_to_load() {
	for timing in ["-1s", "NaNs", "infs"] {
		let err = load_sample_with_android(&[("vibrate_timings", &format!(r#"["{timing}"]"#))])
			.unwrap_err();
		assert!(err.contains("invalid duration"), "{timing} loaded: {err}");
	}
}

#[test]
/// Light settings load with all three fields set.
fn light_settings_load() {
	let settings = load_sample_with_android(&[(
		"light_settings",
		r#"{color: {red: 1.0, green: 0.0, blue: 0.0}, light_on_duration: "1s", light_off_duration: "0.5s"}"#,
	)])
	.unwrap();

	assert_eq!(
		settings.hedwig.notification_android.light_settings,
		Some(LightSettings::new(Color::rgb(1.0, 0.0, 0.0), 1.0, 0.5))
	);
}

#[test]
/// firebae-cm requires all three light settings since 0.5, but configurations
/// written against older versions set only some of them and still have to
/// load.
fn partial_light_settings_still_load() {
	let only_color = load_sample_with_android(&[(
		"light_settings",
		r#"{color: {red: 1.0, green: 0.0, blue: 0.0}}"#,
	)])
	.unwrap();
	assert_eq!(
		only_color.hedwig.notification_android.light_settings,
		Some(LightSettings::new(Color::rgb(1.0, 0.0, 0.0), 0.0, 0.0))
	);

	let only_durations = load_sample_with_android(&[(
		"light_settings",
		r#"{light_on_duration: "1s", light_off_duration: "0.5s"}"#,
	)])
	.unwrap();
	assert_eq!(
		only_durations.hedwig.notification_android.light_settings,
		Some(LightSettings::new(Color::new(), 1.0, 0.5))
	);
}

#[test]
/// A light settings duration that is not a duration fails at startup.
fn invalid_light_settings_duration_fails_to_load() {
	let err = load_sample_with_android(&[(
		"light_settings",
		r#"{light_on_duration: "1", light_off_duration: "0.5s"}"#,
	)])
	.unwrap_err();
	assert!(err.contains("invalid duration"), "{err}");
}
