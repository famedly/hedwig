//! A matrix push gateway implementation using FCM with support for both Android
//! and iOS notifications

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

mod api;
mod apns;
mod error;
mod fcm;
mod metrics;
mod models;
mod pusher;
mod settings;

use color_eyre::{Report, eyre::WrapErr};
use tracing::info;

use crate::{api::VERSION, apns::APNSSenderImpl, fcm::FcmSenderImpl};

#[tokio::main]
// Need to be able to print errors before the logger is up, and the version
#[allow(clippy::print_stderr, clippy::print_stdout)]
async fn main() -> Result<(), Report> {
	if std::env::args().skip(1).any(|arg| arg == "--version") {
		println!("{VERSION}");
		return Ok(());
	}

	// Complete failure if config file is missing
	let settings = settings::Settings::load(settings::Settings::CONFIG_FILENAME)?;

	rust_telemetry::init_otel(&settings.telemetry, "Hedwig", VERSION, "Hedwig")?;

	info!("Launching with settings: {:?}", settings);

	let fcm_auth = FcmSenderImpl::new(&settings.hedwig.fcm_credentials_file_path)
		.await
		.wrap_err("Fcm setup failed")?;

	let apns_auth = settings
		.hedwig
		.apns_credentials()?
		.map(|credentials| {
			APNSSenderImpl::new(
				credentials.key_file_path,
				credentials.team_id,
				credentials.key_id,
				settings.hedwig.apns_sandbox,
			)
		})
		.transpose()
		.wrap_err("APNS authentication failed")?;
	info!("Starting server");
	api::run_server(settings, Box::new(fcm_auth), apns_auth).await?;

	Ok(())
}
