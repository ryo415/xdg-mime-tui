use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandResult {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

pub trait CommandRunner {
    fn run(&self, program: &str, args: &[OsString]) -> Result<CommandResult>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct RealRunner;

impl CommandRunner for RealRunner {
    fn run(&self, program: &str, args: &[OsString]) -> Result<CommandResult> {
        let output = Command::new(program)
            .args(args)
            .output()
            .with_context(|| format!("failed to execute {program}"))?;

        Ok(CommandResult {
            status: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).trim().to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        })
    }
}

pub fn query_default(runner: &impl CommandRunner, mime_type: &str) -> Result<String> {
    ensure_mime(mime_type)?;
    let result = runner.run(
        "xdg-mime",
        &[
            OsString::from("query"),
            OsString::from("default"),
            OsString::from(mime_type),
        ],
    )?;
    ensure_success(result)
}

pub fn query_filetype(runner: &impl CommandRunner, path: &Path) -> Result<String> {
    let absolute = absolute_path(path)?;
    let result = runner.run(
        "xdg-mime",
        &[
            OsString::from("query"),
            OsString::from("filetype"),
            absolute.into_os_string(),
        ],
    )?;
    ensure_success(result)
}

pub fn set_default(
    runner: &impl CommandRunner,
    desktop_id: &str,
    mime_type: &str,
) -> Result<String> {
    ensure_desktop_id(desktop_id)?;
    ensure_mime(mime_type)?;
    let result = runner.run(
        "xdg-mime",
        &[
            OsString::from("default"),
            OsString::from(desktop_id),
            OsString::from(mime_type),
        ],
    )?;
    ensure_success(result)?;
    query_default(runner, mime_type)
}

pub fn install_mime_xml(runner: &impl CommandRunner, path: &Path) -> Result<String> {
    mime_xml_action(runner, "install", path)
}

pub fn uninstall_mime_xml(runner: &impl CommandRunner, path: &Path) -> Result<String> {
    mime_xml_action(runner, "uninstall", path)
}

fn mime_xml_action(runner: &impl CommandRunner, action: &str, path: &Path) -> Result<String> {
    let absolute = absolute_path(path)?;
    let result = runner.run(
        "xdg-mime",
        &[
            OsString::from(action),
            OsString::from("--mode"),
            OsString::from("user"),
            absolute.into_os_string(),
        ],
    )?;
    ensure_success(result)
}

fn ensure_success(result: CommandResult) -> Result<String> {
    if result.status == 0 {
        Ok(result.stdout.trim().to_string())
    } else {
        let message = if result.stderr.is_empty() {
            result.stdout
        } else {
            result.stderr
        };
        bail!("xdg-mime failed with status {}: {}", result.status, message);
    }
}

fn ensure_mime(mime_type: &str) -> Result<()> {
    let trimmed = mime_type.trim();
    if trimmed.is_empty() || !trimmed.contains('/') || trimmed.contains(char::is_whitespace) {
        bail!("invalid MIME type: {mime_type}");
    }
    Ok(())
}

fn ensure_desktop_id(desktop_id: &str) -> Result<()> {
    let trimmed = desktop_id.trim();
    if trimmed.is_empty() || !trimmed.ends_with(".desktop") || trimmed.contains('/') {
        bail!("invalid desktop id: {desktop_id}");
    }
    Ok(())
}

fn absolute_path(path: &Path) -> Result<PathBuf> {
    if path.as_os_str().is_empty() {
        bail!("path is empty");
    }
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Ok(std::env::current_dir()?.join(path))
    }
}

#[cfg(test)]
pub fn display_args(args: &[OsString]) -> String {
    args.iter()
        .map(|arg| arg.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::anyhow;
    use std::cell::RefCell;

    #[derive(Default)]
    struct FakeRunner {
        calls: RefCell<Vec<(String, Vec<OsString>)>>,
        results: RefCell<Vec<CommandResult>>,
    }

    impl FakeRunner {
        fn with_results(results: Vec<CommandResult>) -> Self {
            Self {
                calls: RefCell::new(Vec::new()),
                results: RefCell::new(results),
            }
        }
    }

    impl CommandRunner for FakeRunner {
        fn run(&self, program: &str, args: &[OsString]) -> Result<CommandResult> {
            self.calls
                .borrow_mut()
                .push((program.to_string(), args.to_vec()));
            if self.results.borrow().is_empty() {
                return Err(anyhow!("no fake result queued"));
            }
            Ok(self.results.borrow_mut().remove(0))
        }
    }

    #[test]
    fn query_default_passes_expected_args() {
        let runner = FakeRunner::with_results(vec![CommandResult {
            status: 0,
            stdout: "nvim.desktop\n".to_string(),
            stderr: String::new(),
        }]);

        let default = query_default(&runner, "text/plain").unwrap();

        assert_eq!(default, "nvim.desktop");
        let calls = runner.calls.borrow();
        assert_eq!(calls[0].0, "xdg-mime");
        assert_eq!(display_args(&calls[0].1), "query default text/plain");
    }

    #[test]
    fn set_default_verifies_by_querying_after_success() {
        let runner = FakeRunner::with_results(vec![
            CommandResult {
                status: 0,
                stdout: String::new(),
                stderr: String::new(),
            },
            CommandResult {
                status: 0,
                stdout: "vim.desktop".to_string(),
                stderr: String::new(),
            },
        ]);

        let default = set_default(&runner, "vim.desktop", "text/plain").unwrap();

        assert_eq!(default, "vim.desktop");
        let calls = runner.calls.borrow();
        assert_eq!(display_args(&calls[0].1), "default vim.desktop text/plain");
        assert_eq!(display_args(&calls[1].1), "query default text/plain");
    }

    #[test]
    fn install_uses_user_mode() {
        let runner = FakeRunner::with_results(vec![CommandResult {
            status: 0,
            stdout: String::new(),
            stderr: String::new(),
        }]);

        install_mime_xml(&runner, Path::new("/tmp/example.xml")).unwrap();

        let calls = runner.calls.borrow();
        assert_eq!(
            display_args(&calls[0].1),
            "install --mode user /tmp/example.xml"
        );
    }

    #[test]
    fn command_failure_returns_stderr() {
        let runner = FakeRunner::with_results(vec![CommandResult {
            status: 4,
            stdout: String::new(),
            stderr: "no permission".to_string(),
        }]);

        let err = query_default(&runner, "text/plain")
            .unwrap_err()
            .to_string();

        assert!(err.contains("no permission"));
    }
}
