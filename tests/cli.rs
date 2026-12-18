//! Tests for the command line interface.

#![allow(clippy::unwrap_used)]

use std::{env, process::Command};

/// `--version` prints the cargo package version and exits successfully, without
/// reading a configuration file.
#[test]
fn version_flag_prints_the_package_version() {
	let output = Command::new(env!("CARGO_BIN_EXE_matrix-hedwig"))
		// no config.yaml in there
		.current_dir(env::temp_dir())
		.arg("--version")
		.output()
		.unwrap();

	assert!(
		output.status.success(),
		"`--version` exited with {}: {}",
		output.status,
		String::from_utf8_lossy(&output.stderr)
	);
	assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), env!("CARGO_PKG_VERSION"));
}
