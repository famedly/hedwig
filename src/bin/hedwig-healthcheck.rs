//! Health check executable for the hedwig push gateway, so that container
//! health checks do not need an http client in the image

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

use color_eyre::Report;
use matrix_hedwig::healthcheck;

// A single request does not need worker threads
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Report> {
	healthcheck::check(healthcheck::service_port()?).await
}
