use crate::run;
use anyhow::{Context, Result, ensure};
use std::{net::SocketAddrV4, path::Path, process::Command};

pub fn run_tests(targets: &[&str]) -> Result<()> {
    run_tests_at(Path::new("."), targets, false)
}
pub fn run_load_test() -> Result<()> {
    run_tests_at(Path::new("."), &["process"], true)
}

pub fn run_tests_at(directory: &Path, targets: &[&str], load: bool) -> Result<()> {
    let requires_mail = targets.contains(&"process");
    let external_database = std::env::var("TEST_DATABASE_URL").ok();
    let infrastructure = if external_database.is_none() {
        Some(Infrastructure::start(
            directory,
            targets.contains(&"files") || targets.contains(&"content") || load,
        )?)
    } else {
        None
    };
    let mut command = Command::new("cargo");
    command.current_dir(directory).args(["test", "--locked"]);
    command.env(
        "CARGO_TARGET_DIR",
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("target"),
    );
    for target in targets {
        command.args(["--test", target]);
    }
    let job_load = targets.contains(&"job_load");
    let parallel_test_cases = if targets.contains(&"jobs") || job_load {
        1
    } else {
        2
    };
    if job_load {
        match std::env::var("JOB_LOAD_RELEASE").as_deref() {
            Ok("true") => {
                command.arg("--release");
            }
            Err(std::env::VarError::NotPresent) | Ok("false") => {}
            _ => anyhow::bail!("JOB_LOAD_RELEASE must be true or false"),
        }
    }
    command
        .arg("--")
        .arg("--ignored")
        .arg(format!("--test-threads={parallel_test_cases}"));
    if load {
        command
            .args(["load::mixed_workload", "--nocapture"])
            .env("RUN_K6", "true");
    } else {
        command.args(["--skip", "load::mixed_workload"]);
    }
    if job_load {
        command.arg("--nocapture");
    }
    if let Some(infrastructure) = &infrastructure {
        command
            .env(
                "TEST_DATABASE_URL",
                format!(
                    "postgres://kit:local-development-only@localhost:{}/kit",
                    infrastructure.host_port("postgres", 5432)?
                ),
            )
            .env(
                "TEST_SMTP_PORT",
                infrastructure.host_port("mailpit", 1025)?.to_string(),
            )
            .env(
                "TEST_MAILPIT_URL",
                format!(
                    "http://localhost:{}",
                    infrastructure.host_port("mailpit", 8025)?
                ),
            );
        if infrastructure.files {
            command
                .env(
                    "TEST_S3_ENDPOINT",
                    format!(
                        "http://localhost:{}",
                        infrastructure.host_port("seaweedfs", 8333)?
                    ),
                )
                .env(
                    "TEST_MEILISEARCH_URL",
                    format!(
                        "http://localhost:{}",
                        infrastructure.host_port("meilisearch", 7700)?
                    ),
                );
        }
    } else if requires_mail {
        ensure!(
            std::env::var_os("TEST_SMTP_PORT").is_some()
                && std::env::var_os("TEST_MAILPIT_URL").is_some(),
            "external process tests require TEST_SMTP_PORT and TEST_MAILPIT_URL"
        );
    }
    if infrastructure.is_none() && load {
        ensure!(
            std::env::var_os("TEST_S3_ENDPOINT").is_some()
                && std::env::var_os("TEST_MEILISEARCH_URL").is_some(),
            "external load tests require TEST_S3_ENDPOINT and TEST_MEILISEARCH_URL"
        );
    }
    let result = run(&mut command);
    if result.is_err()
        && let Some(infrastructure) = &infrastructure
        && infrastructure.files
    {
        let _ = infrastructure
            .command()
            .args([
                "logs",
                "--no-color",
                "--tail",
                "100",
                "seaweedfs",
                "meilisearch",
            ])
            .status();
    }
    result
}

struct Infrastructure {
    directory: std::path::PathBuf,
    project: String,
    files: bool,
}
impl Infrastructure {
    fn start(directory: &Path, files: bool) -> Result<Self> {
        let infrastructure = Self {
            directory: directory.to_path_buf(),
            project: format!("kit-check-{}", uuid::Uuid::now_v7().simple()),
            files,
        };
        run(infrastructure
            .command()
            .args(["up", "-d", "--wait", "--wait-timeout", "90"]))?;
        Ok(infrastructure)
    }
    fn host_port(&self, service: &str, container_port: u16) -> Result<u16> {
        let output = self
            .command()
            .args(["port", service])
            .arg(container_port.to_string())
            .output()
            .with_context(|| format!("could not query the port for {service}"))?;
        ensure!(
            output.status.success(),
            "could not read the container port for {service}"
        );
        let address: SocketAddrV4 = std::str::from_utf8(&output.stdout)?
            .trim()
            .parse()
            .with_context(|| format!("Docker returned an invalid address for {service}"))?;
        ensure!(
            address.ip().is_loopback() && address.port() != 0,
            "{service} must publish a loopback port"
        );
        Ok(address.port())
    }

    fn command(&self) -> Command {
        let mut command = Command::new("docker");
        command
            .current_dir(&self.directory)
            .args([
                "compose",
                "-f",
                "compose/compose.local.yml",
                "-p",
                &self.project,
            ])
            .env("POSTGRES_PORT", "0")
            .env("SMTP_PORT", "0")
            .env("MAILPIT_PORT", "0")
            .env("S3_PORT", "0")
            .env("MEILISEARCH_PORT", "0");
        if self.files {
            command.args(["--profile", "files", "--profile", "search"]);
        }
        command
    }
}
impl Drop for Infrastructure {
    fn drop(&mut self) {
        if !self
            .command()
            .args(["down", "--volumes", "--remove-orphans"])
            .status()
            .is_ok_and(|status| status.success())
        {
            eprintln!(
                "could not remove test infrastructure; inspect Docker Compose project {}",
                self.project
            );
        }
    }
}
