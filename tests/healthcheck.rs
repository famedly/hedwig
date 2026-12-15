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
//! Tests for the health check and its executable.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::{error::Error, net::Ipv4Addr, process::Output};

use axum::{Router, http::StatusCode, routing::get};
use matrix_hedwig::healthcheck::{DEFAULT_SERVICE_PORT, SERVICE_PORT_ENV, check, service_port};
use tokio::{net::TcpListener, process::Command};

/// Serve `/health` with `status` on a free port and return that port.
async fn serve_health(status: StatusCode) -> Result<u16, Box<dyn Error>> {
	let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
	let port = listener.local_addr()?.port();
	let router = Router::new().route("/health", get(move || async move { status }));

	tokio::spawn(async move { axum::serve(listener, router).await });

	Ok(port)
}

/// Run the health check executable against `port`.
async fn run_healthcheck(port: u16) -> Result<Output, Box<dyn Error>> {
	Ok(Command::new(env!("CARGO_BIN_EXE_hedwig-healthcheck"))
		.env(SERVICE_PORT_ENV, port.to_string())
		.output()
		.await?)
}

/// Return a port nothing is listening on.
async fn unused_port() -> Result<u16, Box<dyn Error>> {
	let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
	let port = listener.local_addr()?.port();
	drop(listener);

	Ok(port)
}

#[tokio::test]
async fn healthy_service_passes_the_check() -> Result<(), Box<dyn Error>> {
	let port = serve_health(StatusCode::OK).await?;

	check(port).await?;

	Ok(())
}

#[tokio::test]
async fn unreachable_service_fails_the_check() -> Result<(), Box<dyn Error>> {
	let port = unused_port().await?;

	let error = check(port).await.expect_err("the check should fail without a service");
	assert!(error.to_string().contains(&port.to_string()), "unexpected error: {error}");

	Ok(())
}

#[tokio::test]
async fn error_status_fails_the_check() -> Result<(), Box<dyn Error>> {
	let port = serve_health(StatusCode::INTERNAL_SERVER_ERROR).await?;

	let error = check(port).await.expect_err("the check should fail on an error status");
	assert!(error.to_string().contains("500"), "unexpected error: {error}");

	Ok(())
}

#[test]
fn service_port_falls_back_to_the_sample_config_port() {
	temp_env::with_var_unset(SERVICE_PORT_ENV, || {
		assert_eq!(service_port().unwrap(), DEFAULT_SERVICE_PORT);
	});
}

#[test]
fn service_port_is_read_from_the_environment() {
	temp_env::with_var(SERVICE_PORT_ENV, Some("1234"), || {
		assert_eq!(service_port().unwrap(), 1234);
	});
}

#[test]
fn service_port_rejects_a_non_port() {
	temp_env::with_var(SERVICE_PORT_ENV, Some("seven"), || {
		assert!(service_port().is_err());
	});
}

#[tokio::test]
async fn the_executable_exits_successfully_for_a_healthy_service() -> Result<(), Box<dyn Error>> {
	let port = serve_health(StatusCode::OK).await?;

	let output = run_healthcheck(port).await?;
	assert!(output.status.success(), "unexpected exit: {:?}", output.status);

	Ok(())
}

#[tokio::test]
async fn the_executable_fails_for_an_unreachable_service() -> Result<(), Box<dyn Error>> {
	let port = unused_port().await?;

	let output = run_healthcheck(port).await?;
	assert!(!output.status.success(), "the check should fail without a service");

	Ok(())
}
