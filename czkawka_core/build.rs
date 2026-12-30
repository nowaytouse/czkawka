fn main() {
    let rust_version = match rustc_version::version_meta() {
        Ok(meta) => {
            let rust_v = meta.semver.to_string();
            let rust_date = meta.commit_date.unwrap_or_default();
            format!("{rust_v} ({rust_date})")
        }
        Err(_) => "<unknown>".to_string(),
    };
    println!("cargo:rustc-env=RUST_VERSION_INTERNAL={rust_version}");

    if let Ok(encoded) = std::env::var("CARGO_ENCODED_RUSTFLAGS") {
        println!("cargo:rustc-env=UUSED_RUSTFLAGS={encoded}");
    }

    // Refresh the in-app revision even when only the workspace recipe changed.
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=i18n.toml");
    for name in [
        "CZKAWKA_OFFICIAL_BUILD",
        "CARGO_PROFILE_DEV_CODEGEN_BACKEND",
        "CARGO_PROFILE_RELEASE_CODEGEN_BACKEND",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git").args(args).output().ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    for name in [
        Some("HEAD".to_owned()),
        git(&["symbolic-ref", "-q", "HEAD"]),
        Some("packed-refs".to_owned()),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(path) = git(&["rev-parse", "--git-path", &name]) {
            let path = std::path::PathBuf::from(path);
            // A commit on a packed branch creates a loose ref without touching HEAD or packed-refs.
            let watch = if name.starts_with("refs/") {
                path.ancestors().find(|p| p.exists())
            } else {
                path.is_file().then_some(path.as_path())
            };
            if let Some(watch) = watch {
                println!("cargo:rerun-if-changed={}", watch.display());
            }
        }
    }

    // Get Git commit hash
    let git_commit = git(&["rev-parse", "HEAD"]).unwrap_or_else(|| "<unknown>".to_string());
    println!("cargo:rustc-env=CZKAWKA_GIT_COMMIT={git_commit}");

    // Get short Git commit hash
    let git_commit_short = if git_commit != "<unknown>" && git_commit.len() >= 10 {
        git_commit.chars().take(10).collect::<String>()
    } else {
        git_commit
    };
    println!("cargo:rustc-env=CZKAWKA_GIT_COMMIT_SHORT={git_commit_short}");

    // Commit date
    let git_commit_date =
        git(&["log", "-1", "--format=%cd", "--date=format:%Y-%m-%d"]).unwrap_or_else(|| "<unknown>".to_string());
    println!("cargo:rustc-env=CZKAWKA_GIT_COMMIT_DATE={git_commit_date}");

    // Official build flag
    if std::env::var("CZKAWKA_OFFICIAL_BUILD") == Ok("1".to_string()) {
        println!("cargo:rustc-env=CZKAWKA_OFFICIAL_BUILD=1");
    } else {
        println!("cargo:rustc-env=CZKAWKA_OFFICIAL_BUILD=0");
    }

    let using_cranelift = std::env::var("CARGO_PROFILE_DEV_CODEGEN_BACKEND").as_deref() == Ok("cranelift")
        || std::env::var("CARGO_PROFILE_RELEASE_CODEGEN_BACKEND").as_deref() == Ok("cranelift");

    if using_cranelift {
        println!("cargo:rustc-env=USING_CRANELIFT=1");
    }

    if cfg!(target_os = "linux") {
        if let Ok(ver) = glibc_musl_version::get_os_libc_versions() {
            println!("cargo:rustc-env=CZKAWKA_LIBC_VERSIONS={ver}");
        }

        if cfg!(target_env = "gnu") {
            println!("cargo:rustc-env=CZKAWKA_LIBC=glibc");
        } else if cfg!(target_env = "musl") {
            println!("cargo:rustc-env=CZKAWKA_LIBC=musl");
        } else {
            println!("cargo:rustc-env=CZKAWKA_LIBC=unknown");
        }
    }
}
