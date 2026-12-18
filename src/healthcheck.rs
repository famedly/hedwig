//! Health check for a locally running hedwig instance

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

use std::env;

use color_eyre::{
	Report,
	eyre::{WrapErr, bail},
};

/// Environment variable holding the port the service is reachable on.
pub const SERVICE_PORT_ENV: &str = "SERVICE_PORT";

/// Port used when [`SERVICE_PORT_ENV`] is not set; matches the port in
/// `config.sample.yaml`.
pub const DEFAULT_SERVICE_PORT: u16 = 7022;

/// The port the health check talks to, taken from [`SERVICE_PORT_ENV`] and
/// falling back to [`DEFAULT_SERVICE_PORT`].
pub fn service_port() -> Result<u16, Report> {
	match env::var(SERVICE_PORT_ENV) {
		Ok(port) => port
			.parse()
			.wrap_err_with(|| format!("`{SERVICE_PORT_ENV}` is not a port number: {port:?}")),
		Err(env::VarError::NotPresent) => Ok(DEFAULT_SERVICE_PORT),
		Err(error) => Err(error).wrap_err(format!("Failed to read `{SERVICE_PORT_ENV}`")),
	}
}

/// Query the `/health` endpoint of the instance listening on `port`.
pub async fn check(port: u16) -> Result<(), Report> {
	let url = format!("http://localhost:{port}/health");

	// Built explicitly instead of using `reqwest::get`, so that the check does not
	// pick up whatever defaults the rest of the dependency tree enables, like
	// sending a request for the local service through `$HTTP_PROXY`
	let client = reqwest::Client::builder()
		.no_proxy()
		.build()
		.wrap_err("Failed to build the http client")?;

	let response =
		client.get(&url).send().await.wrap_err_with(|| format!("Failed to query {url}"))?;

	let status = response.status();
	if !status.is_success() {
		bail!("{url} answered with {status}");
	}

	Ok(())
}
