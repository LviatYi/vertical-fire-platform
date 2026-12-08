use crate::constant::log::*;
use configparser::ini::Ini;
use formatx::formatx;
use std::path::Path;
use std::process::{Command, Stdio};

pub enum RunStatus {
    Running(Vec<u32>),
    Create,
    NotExist,
}

pub fn run_instance(
    home_path: &Path,
    package_name: &str,
    exe_file_name: &str,
    check_exe_file_name: &str,
    index: u32,
) -> RunStatus {
    let work_path = home_path.join(format!("{}{}", package_name, index));
    let exe_path = work_path.join(exe_file_name);
    let check_path = work_path.join(check_exe_file_name);
    println!(
        "{}",
        formatx!(OPERATION_RUN_CHECK, exe_path.display()).unwrap_or_default()
    );

    if !exe_path.is_file() {
        RunStatus::NotExist
    } else {
        let pids = check_running(&check_path);
        if !pids.is_empty() {
            return RunStatus::Running(pids);
        };

        match Command::new(exe_path).current_dir(work_path).spawn() {
            Ok(_) => RunStatus::Create,
            Err(_) => RunStatus::NotExist,
        }
    }
}

pub fn kill_by_pid(pid: u32) -> Result<(), String> {
    let status = Command::new("taskkill")
        .args(["/PID", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;

    if status.success() {
        Ok(())
    } else {
        Err(formatx!(ERR_FAILED_TO_KILL_PROCESS_WITH_PID, pid).unwrap_or_default())
    }
}

/// # Check running
///
/// check specified executable file is running or not.
///
/// ## Arguments
///
/// - `exe_path`: executable file path.
///
/// returns: Option<u32> - process id if running, None if not running.
pub fn check_running(exe_path: &Path) -> Vec<u32> {
    if let Some(p) = exe_path
        .exists()
        .then_some(exe_path)
        .and_then(|v| v.to_str())
        .map(|v| v.replace("\\", "\\\\"))
    {
        match Command::new("wmic")
            .args([
                "process",
                "where",
                format!(r#"executablepath='{}'"#, p).as_str(),
                "get",
                "ProcessId",
            ])
            .stderr(Stdio::null())
            .output()
        {
            Ok(output) => {
                let result = String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .map(|line| line.to_string())
                    .collect::<Vec<String>>();
                result
                    .iter()
                    .map(|line| line.trim().parse::<u32>())
                    .filter_map(|item| item.ok())
                    .collect()
            }
            Err(_) => {
                println!("{}", ERR_WMIC_FAILED);
                vec![]
            }
        }
    } else {
        vec![]
    }
}

pub fn set_server(
    home_path: &Path,
    package_name: &str,
    index: u32,
    mending_file_path: &str,
    server_str: &str,
) -> Result<(), String> {
    let work_path = home_path.join(format!("{}{}", package_name, index));
    let user_ini_path = work_path.join(mending_file_path);
    let (hostname, port) = server_str
        .rsplit_once(':')
        .filter(|(_, port)| !port.starts_with("//"))
        .unwrap_or((server_str, "8080"));
    let hostname = match hostname {
        "" | "local" | "localhost" => None,
        hostname => Some(hostname),
    };
    let (port, otsc_port) = (port.parse::<i32>().unwrap_or(8080), 8088);

    let mut config = Ini::new_cs();
    if config.load(&user_ini_path).is_ok() {
        config.set_default_section("NO_TREAT_default_AS_DEFAULT");
        match hostname {
            Some(hostname) => {
                config.set("default", "hostName", Some(format!("{hostname}:{port}")));
                config.set(
                    "default",
                    "outsourcing_host_name",
                    Some(format!("{hostname}:{otsc_port}")),
                );
            }
            None => {
                config.remove_key("default", "hostName");
                config.remove_key("default", "outsourcing_host_name");
            }
        }

        config
            .write(&user_ini_path)
            .map_err(|_| ERR_WHEN_WRITE_USER_INI.to_string())
    } else {
        Err(ERR_USER_INI_NOT_FOUNT.to_string())
    }
}

#[cfg(test)]
mod tests {
    use crate::run::{check_running, set_server};
    use configparser::ini::Ini;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn test_set_server_preserves_hostname_and_replaces_ports() {
        let home = tempfile::tempdir().unwrap();
        let work_path = home.path().join("package0");
        fs::create_dir(&work_path).unwrap();
        let ini_path = work_path.join("user.ini");

        for (server, expected_host, expected_outsourcing) in [
            (
                "http://example.com:9000",
                Some("http://example.com:9000"),
                Some("http://example.com:8088"),
            ),
            (
                "example.com",
                Some("example.com:8080"),
                Some("example.com:8088"),
            ),
            (
                "example.com:invalid",
                Some("example.com:8080"),
                Some("example.com:8088"),
            ),
            ("local", None, None),
            ("localhost:9000", None, None),
            ("", None, None),
        ] {
            fs::write(
                &ini_path,
                "[default]\nhostName=old:8080\noutsourcing_host_name=old:8088\n",
            )
            .unwrap();
            set_server(home.path(), "package", 0, "user.ini", server).unwrap();

            let mut config = Ini::new_cs();
            config.load(&ini_path).unwrap();
            assert_eq!(
                config.get("default", "hostName").as_deref(),
                expected_host,
                "{server}"
            );
            assert_eq!(
                config.get("default", "outsourcing_host_name").as_deref(),
                expected_outsourcing,
                "{server}"
            );
        }
    }

    #[test]
    fn test_check_running() {
        assert!(!check_running(PathBuf::from("C:\\Windows\\explorer.exe").as_path()).is_empty());
    }
}
