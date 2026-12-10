//! Add build information.
#![allow(clippy::expect_used)]

use vergen_gitcl::{Build, Cargo, Emitter, Gitcl, Rustc};

fn main() -> anyhow::Result<()> {
	Emitter::default()
		.add_instructions(&Build::all_build())?
		.add_instructions(&Cargo::all_cargo())?
		.add_instructions(&Rustc::all_rustc())?
		.add_instructions(&Gitcl::all_git())?
		.emit()
}
