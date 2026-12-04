//! Hedwig settings

/*
 *   Matrix Hedwig
 *   Copyright (C) 2019, 2020, 2021, 2022 Famedly GmbH
 *
 *   This program is free software: you can redistribute it and/or modify
 *   it under the terms of the GNU Affero General Public License as
 *   published by the Free Software Foundation, either version 3 of the
 *   License, or (at your option) any later version.
 *
 *   This program is distributed in the hope that it will be useful,
 *   but WITHOUT ANY WARRANTY; without even the implied warranty of
 *   MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
 *   GNU Affero General Public License for more details.
 *
 *   You should have received a copy of the GNU Affero General Public License
 *   along with this program.  If not, see <https://www.gnu.org/licenses/>.
 */

use std::{fmt, net::IpAddr, path::PathBuf};

use a2::PushType;
use config::{Config, ConfigError, Environment, File};
use firebae_cm::{Color, LightSettings, NotificationPriority, Visibility};
use rust_telemetry::config::OtelConfig;
use serde::{Deserialize, Deserializer, de};

use crate::models::{ApnsHeaders, ApnsPayload};

/// FCM notification Android-specific configuration
/// https://firebase.google.com/docs/reference/fcm/rest/v1/projects.messages#androidnotification
#[derive(Debug, Deserialize)]
pub struct FcmNotificationAndroid {
	/// Notification icon
	pub icon: String,
	/// Notification tag
	pub tag: String,
	/// ID of the android channel
	pub channel_id: String,
	/// The notification's icon color, expressed in #rrggbb format
	pub color: Option<String>,
	/// The key to the body string in the app's string resources to use to
	/// localize the body text to the user's current localization
	pub body_loc_key: Option<String>,
	/// Variable string values to be used in place of the format specifiers in
	/// body_loc_key to use to localize the body text to the user's current
	/// localization
	pub body_loc_args: Option<Vec<String>>,
	/// The key to the title string in the app's string resources to use to
	/// localize the title text to the user's current localization
	pub title_loc_key: Option<String>,
	/// Variable string values to be used in place of the format specifiers in
	/// title_loc_key to use to localize the title text to the user's current
	/// localization
	pub title_loc_args: Option<Vec<String>>,
	/// Sets the "ticker" text, which is sent to accessibility services. Prior
	/// to API level 21 (Lollipop), sets the text that is displayed in the
	/// status bar when the notification first arrives.
	pub ticker: Option<String>,
	/// When set to false or unset, the notification is automatically dismissed
	/// when the user clicks it in the panel. When set to true, the notification
	/// persists even when the user clicks it.
	pub sticky: Option<bool>,
	/// Set the time that the event in the notification occurred. Notifications
	/// in the panel are sorted by this time.
	pub event_time: Option<time::OffsetDateTime>,
	/// Set whether or not this notification is relevant only to the current
	/// device. Some notifications can be bridged to other devices for remote
	/// display, such as a Wear OS watch.
	pub local_only: Option<bool>,
	/// If set to true, use the Android framework's default sound for the
	/// notification.
	pub default_sound: Option<bool>,
	/// Set the relative priority for this notification
	#[serde(default, deserialize_with = "deserialize_fcm_enum")]
	pub notification_priority: Option<NotificationPriority>,
	/// If set to true, use the Android framework's default vibrate pattern for
	/// the notification.
	pub default_vibrate_timings: Option<bool>,
	/// If set to true, use the Android framework's default LED light settings
	/// for the notification.
	pub default_light_settings: Option<bool>,
	/// Set the vibration pattern to use, as durations like `"0.5s"`; parsed to
	/// seconds.
	#[serde(default, deserialize_with = "deserialize_durations")]
	pub vibrate_timings: Option<Vec<f64>>,
	/// Set the Notification.visibility of the notification.
	#[serde(default, deserialize_with = "deserialize_fcm_enum")]
	pub visibility: Option<Visibility>,
	/// Settings to control the notification's LED.
	#[serde(default, deserialize_with = "deserialize_light_settings")]
	pub light_settings: Option<LightSettings>,
	/// Contains the URL of an image that is going to be displayed in a
	/// notification.
	pub image: Option<String>,
}

/// Deserializes an FCM enum in any case. FCM expects the protobuf names
/// (`PRIORITY_HIGH`), which firebae-cm uses since 0.5, while configurations
/// written for older versions use snake case (`priority_high`).
fn deserialize_fcm_enum<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
	D: Deserializer<'de>,
	T: Deserialize<'de>,
{
	Option::<String>::deserialize(deserializer)?
		.map(|value| T::deserialize(de::value::StringDeserializer::new(value.to_uppercase())))
		.transpose()
}

/// Parses a duration like `"3.5s"` into seconds.
fn parse_duration<E: de::Error>(duration: &str) -> Result<f64, E> {
	duration
		.strip_suffix('s')
		.and_then(|seconds| seconds.parse::<f64>().ok())
		.filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
		.ok_or_else(|| {
			de::Error::custom(format!(
				"invalid duration {duration:?}, expected a non-negative number of seconds, e.g. \"0.5s\""
			))
		})
}

/// Deserializes protobuf durations like `"3.5s"` into seconds
fn deserialize_durations<'de, D>(deserializer: D) -> Result<Option<Vec<f64>>, D::Error>
where
	D: Deserializer<'de>,
{
	Option::<Vec<String>>::deserialize(deserializer)?
		.map(|durations| durations.iter().map(|duration| parse_duration(duration)).collect())
		.transpose()
}

/// Deserializes [`LightSettings`], which firebae-cm requires all three fields
/// of since 0.5, from configurations that may set only some of them.
/// A missing field keeps the meaning it had.
fn deserialize_light_settings<'de, D>(deserializer: D) -> Result<Option<LightSettings>, D::Error>
where
	D: Deserializer<'de>,
{
	/// The light settings as a configuration spells them, every field optional.
	#[derive(Deserialize)]
	struct LightSettingsConfig {
		/// The colour of the LED.
		#[serde(default)]
		color: Option<Color>,
		/// How long the LED stays on, as a duration like `"1s"`.
		#[serde(default)]
		light_on_duration: Option<String>,
		/// How long the LED stays off, as a duration like `"0.5s"`.
		#[serde(default)]
		light_off_duration: Option<String>,
	}

	/// Seconds of a configured duration, zero when it was left out.
	fn seconds<E: de::Error>(duration: Option<String>) -> Result<f64, E> {
		duration.as_deref().map(parse_duration).transpose().map(Option::unwrap_or_default)
	}

	Option::<LightSettingsConfig>::deserialize(deserializer)?
		.map(|settings| {
			Ok(LightSettings::new(
				settings.color.unwrap_or_default(),
				seconds(settings.light_on_duration)?,
				seconds(settings.light_off_duration)?,
			))
		})
		.transpose()
}

/// Hedwig configuration
#[derive(Debug, Deserialize)]
pub struct Hedwig {
	/// Application ID prefix for validating regular (non-VoIP) pushers.
	pub app_id: String,
	/// Application ID prefix for validating VoIP devices. Kept separate
	/// from `app_id` since a VoIP device's `app_id` is used verbatim as the
	/// `apns-topic` (must be the real bundle id + `.voip`), unlike the
	/// arbitrary `app_id` used for regular routing.
	pub voip_app_id: String,
	/// Maximum amount of attempts hedwig should make
	pub push_max_retries: i64,
	/// The text to display in a notification (replaces <count> tag with a
	/// notification count
	pub notification_title: String,
	/// The text to display as a notification body
	pub notification_body: String,
	/// What sound should be played as a part of notification
	pub notification_sound: String,
	/// FCM notification Android-specific configuration
	pub notification_android: FcmNotificationAndroid,
	/// Headers sent to APNS
	pub apns_headers: ApnsHeaders,
	/// Payload sent to APNS
	pub apns_payload: ApnsPayload,

	/// Action to trigger on the notification click
	pub notification_click_action: String,
	/// Path to the APNs key file
	pub apns_key_file_path: Option<PathBuf>,
	/// Path to the FCM credentials file
	pub fcm_credentials_file_path: PathBuf,
	/// Team ID of the APNs key
	#[serde(default)]
	pub apns_team_id: Option<String>,
	/// Key ID of the APNs key
	#[serde(default)]
	pub apns_key_id: Option<String>,
	/// Whether to use the sandbox environment
	pub apns_sandbox: bool,
	/// Maximum accepted length for NotificationRequests via push
	///
	/// Defaults to [Settings::DEFAULT_NOTIFICATION_REQUEST_BODY_SIZE_LIMIT]
	pub notification_request_body_size_limit: u64,
}

/// Credentials needed for talking to APNS directly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApnsCredentials {
	/// Path to the APNs key file
	pub key_file_path: PathBuf,
	/// Team ID of the APNs key
	pub team_id: String,
	/// Key ID of the APNs key
	pub key_id: String,
}

/// Names of the settings that configure direct APNS, in configuration order.
const APNS_SETTINGS: [&str; 3] = ["apns_key_file_path", "apns_team_id", "apns_key_id"];

/// Direct APNS is configured only in part: some of [`APNS_SETTINGS`] are set
/// while the others are missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncompleteApnsConfigError {
	/// The APNS settings that are absent, in configuration order.
	pub missing: Vec<&'static str>,
}

impl fmt::Display for IncompleteApnsConfigError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(
			f,
			"incomplete APNS configuration: {} missing; configure all of {} or none of them",
			self.missing.join(", "),
			APNS_SETTINGS.join(", ")
		)
	}
}

impl std::error::Error for IncompleteApnsConfigError {}

impl Hedwig {
	/// Credentials for talking to APNS directly, or `None` when none of
	/// [`APNS_SETTINGS`] is configured and direct APNS is therefore switched off.
	///
	/// The three settings are optional so that FCM-only deployments don't need to
	/// invent placeholder credentials, but they are only optional together: a
	/// half-configured APNS section is a mistake worth failing on rather than
	/// quietly falling back to FCM-only operation.
	///
	/// # Errors
	///
	/// If some but not all of [`APNS_SETTINGS`] are configured.
	pub fn apns_credentials(&self) -> Result<Option<ApnsCredentials>, IncompleteApnsConfigError> {
		let key_file_path =
			self.apns_key_file_path.as_deref().filter(|path| !path.as_os_str().is_empty());
		let team_id = self.apns_team_id.as_deref().filter(|id| !id.is_empty());
		let key_id = self.apns_key_id.as_deref().filter(|id| !id.is_empty());

		match (key_file_path, team_id, key_id) {
			(None, None, None) => Ok(None),
			(Some(key_file_path), Some(team_id), Some(key_id)) => Ok(Some(ApnsCredentials {
				key_file_path: key_file_path.to_path_buf(),
				team_id: team_id.to_owned(),
				key_id: key_id.to_owned(),
			})),
			(key_file_path, team_id, key_id) => {
				let configured = [key_file_path.is_some(), team_id.is_some(), key_id.is_some()];
				Err(IncompleteApnsConfigError {
					missing: APNS_SETTINGS
						.iter()
						.zip(configured)
						.filter(|(_, is_configured)| !is_configured)
						.map(|(setting, _)| *setting)
						.collect(),
				})
			}
		}
	}
}

/// We need this to implement the Deserialize trait for PushType
/// Ideally, the Deserialize trait should be implemented in the a2 crate
/// directly
#[derive(Debug, Clone)]
pub struct DeserializablePushType(pub PushType);

impl fmt::Display for DeserializablePushType {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		self.0.fmt(f)
	}
}

impl<'de> Deserialize<'de> for DeserializablePushType {
	fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
	where
		D: Deserializer<'de>,
	{
		let s = String::deserialize(deserializer)?.to_lowercase();

		let push_type = match s.as_str() {
			"alert" => PushType::Alert,
			"background" => PushType::Background,
			// "location" => PushType::Location,
			// "voip" is intentionally not configurable: it is set internally for
			// `data_message: ios_voip` devices and would break regular notifications.
			// "fileprovider" => PushType::FileProvider,
			// "mdm" => PushType::Mdm,
			// "liveactivity" => PushType::LiveActivity,
			// "pushtotalk" => PushType::PushToTalk,
			_ => return Err(de::Error::custom(format!("Unknown PushType: '{s}'",))),
		};

		Ok(DeserializablePushType(push_type))
	}
}

/// Push gateway server configuration
#[derive(Debug, Deserialize)]
pub struct Server {
	/// Push gateway port
	pub port: u16,
	/// IP address the server is listening on
	pub bind_address: IpAddr,
}

/// Log settings
#[derive(Debug, Deserialize)]
pub struct Log {
	/// Log level (DEBUG, INFO, ERROR etc.)
	pub level: String,
}

/// Main settings struct
///
/// The default constants usually get overwritten by the defaults set in
/// "config.sample.yaml"
#[derive(Debug, Deserialize)]
pub struct Settings {
	/// Log settings
	pub log: Log,
	/// Server settings
	pub server: Server,
	/// Hedwig settings
	pub hedwig: Hedwig,
	/// rust-telemetry settings
	pub telemetry: OtelConfig,
}

impl Settings {
	/// Default length limit for the matrix push notifications
	pub const DEFAULT_NOTIFICATION_REQUEST_BODY_SIZE_LIMIT: u64 = 15000;
	/// Hedwig default log level
	pub const DEFAULT_LOG_LEVEL: &'static str = "INFO";
	/// Config filename
	pub const CONFIG_FILENAME: &'static str = "config.yaml";

	/// Load settings from file
	pub fn load(filename: &str) -> Result<Self, ConfigError> {
		Config::builder()
			.add_source(File::with_name(filename).required(false))
			.add_source(Environment::with_prefix("pushgw").prefix_separator("__").separator("__"))
			.set_default("log.level", Self::DEFAULT_LOG_LEVEL)?
			.set_default(
				"hedwig.notification_request_body_size_limit",
				Self::DEFAULT_NOTIFICATION_REQUEST_BODY_SIZE_LIMIT,
			)?
			.build()?
			.try_deserialize()
	}
}
